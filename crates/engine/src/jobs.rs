//! Background work: enhancement and export run on one worker thread, in the order they were asked for (one model
//! run at a time keeps the GPU's memory to one job's). The engine sends work in and reads updates out with
//! [`crate::Engine::poll`]; nothing here touches the engine's state.

use repixel_core::{ImageId, JobId, ScaleRequest};
use repixel_enhancement::{Picture, TileRunner};
use repixel_image_io::{DisplayImage, ImportLimits};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

/// Called from the worker after each update, so a window can repaint (and then call `poll`).
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// What a job does.
pub(crate) enum Task {
    /// Decode a source and enlarge it.
    Enhance(EnhanceTask),
    /// Write `image` beside (or instead into `folder`) the source at `source`, never over an existing file.
    Export { image: Arc<DisplayImage>, spec: repixel_core::ExportSpec, source: PathBuf, folder: PathBuf },
}

/// Decode the source at `path` and enlarge it as `request` asks.
pub(crate) struct EnhanceTask {
    pub path: PathBuf,
    pub request: ScaleRequest,
    pub limits: ImportLimits,
}

/// One job for the worker.
pub(crate) struct Work {
    pub job: JobId,
    pub image: ImageId,
    pub task: Task,
    pub cancel: Arc<AtomicBool>,
}

/// What the worker reports.
pub(crate) enum Update {
    /// Started or advanced: `done` of `total` units.
    Progress { job: JobId, done: u32, total: u32 },
    /// An enhancement finished.
    Enhanced { job: JobId, image: ImageId, result: Arc<DisplayImage>, model: String, seconds: f32 },
    /// An export finished; the file's name (never its folder), size and what the format could not keep.
    Exported { job: JobId, name: String, bytes: u64, warnings: Vec<String> },
    /// It failed, in words a person can read.
    Failed { job: JobId, message: String },
    /// It stopped on request.
    Cancelled { job: JobId },
}

/// The worker thread and its channels. The thread starts with the first job and ends when the engine is dropped.
pub(crate) struct Worker {
    work: Option<Sender<Work>>,
    updates: Receiver<Update>,
    report: Sender<Update>,
    runner: Option<Arc<dyn TileRunner>>,
    waker: Option<Waker>,
}

impl Worker {
    pub(crate) fn new(runner: Option<Arc<dyn TileRunner>>) -> Self {
        let (report, updates) = mpsc::channel();
        Worker { work: None, updates, report, runner, waker: None }
    }

    pub(crate) fn set_waker(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    /// Queues `work`. Errors when the worker thread could not be started.
    pub(crate) fn send(&mut self, work: Work) -> Result<(), String> {
        if self.work.is_none() {
            let (tx, rx) = mpsc::channel::<Work>();
            let (report, runner, waker) = (self.report.clone(), self.runner.clone(), self.waker.clone());
            std::thread::Builder::new()
                .name("repixel-jobs".to_owned())
                .spawn(move || {
                    for work in rx {
                        run(work, runner.as_deref(), &report, waker.as_ref());
                    }
                })
                .map_err(|e| format!("the background worker could not start: {e}"))?;
            self.work = Some(tx);
        }
        let tx = self.work.as_ref().ok_or_else(|| "the background worker is not running".to_owned())?;
        tx.send(work).map_err(|_| "the background worker has stopped".to_owned())
    }

    /// The updates since the last call, oldest first.
    pub(crate) fn drain(&self) -> Vec<Update> {
        self.updates.try_iter().collect()
    }
}

fn run(work: Work, runner: Option<&dyn TileRunner>, report: &Sender<Update>, waker: Option<&Waker>) {
    let send = |update: Update| {
        let _ = report.send(update);
        if let Some(wake) = waker {
            wake();
        }
    };
    let job = work.job;
    if work.cancel.load(Ordering::Acquire) {
        send(Update::Cancelled { job });
        return;
    }
    send(Update::Progress { job, done: 0, total: 0 });
    let update = match work.task {
        Task::Enhance(task) => enhance(job, work.image, &task, runner, &work.cancel, &send),
        Task::Export { image, spec, source, folder } => match repixel_image_io::write_export(&image, &spec, &source, &folder) {
            Ok(file) => Update::Exported {
                job,
                name: file.path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                bytes: file.bytes,
                warnings: file.warnings,
            },
            Err(e) => Update::Failed { job, message: e.to_string() },
        },
    };
    send(update);
}

fn enhance(job: JobId, image: ImageId, task: &EnhanceTask, runner: Option<&dyn TileRunner>, cancel: &AtomicBool, send: &dyn Fn(Update)) -> Update {
    let Some(runner) = runner else { return Update::Failed { job, message: "this build has no upscaler installed".to_owned() } };
    let started = Instant::now();
    let source = match repixel_image_io::load_display(&task.path, &task.limits) {
        Ok(s) => s,
        Err(e) => return Update::Failed { job, message: e.to_string() },
    };
    let picture = Picture { dimensions: source.dimensions, rgba: &source.rgba };
    let mut progress = |done: u32, total: u32| send(Update::Progress { job, done, total });
    match repixel_enhancement::upscale(runner, picture, task.request, cancel, &mut progress) {
        Ok(out) => match DisplayImage::from_rgba(out.dimensions, out.rgba) {
            Some(result) => Update::Enhanced { job, image, result: Arc::new(result), model: out.model, seconds: started.elapsed().as_secs_f32() },
            None => Update::Failed { job, message: "the result's pixels do not match its size".to_owned() },
        },
        Err(repixel_enhancement::EnhanceError::Cancelled) => Update::Cancelled { job },
        Err(e) => Update::Failed { job, message: e.to_string() },
    }
}
