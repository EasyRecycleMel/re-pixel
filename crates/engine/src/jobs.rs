//! Background work: enhancement and export run on one worker thread, one at a time (one model run at a time keeps
//! the GPU's memory to one job's), exports before enhancements and otherwise in the order they were asked for. The engine sends work in and reads updates out with
//! [`crate::Engine::poll`]; nothing here touches the engine's state.

use repixel_core::{ImageId, JobId, ScaleRequest, UpscaleModel};
use repixel_enhancement::{Picture, TileRunner};
use repixel_image_io::{DisplayImage, ImportLimits};
use std::collections::BTreeMap;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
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
    pub detail: repixel_core::SourceDetail,
    pub model: UpscaleModel,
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
    Enhanced { job: JobId, image: ImageId, result: Arc<DisplayImage>, model: String, seconds: f32, detail: u32, passes: u32 },
    /// An export finished; the file's name (never its folder), size and what the format could not keep.
    Exported { job: JobId, name: String, bytes: u64, warnings: Vec<String> },
    /// It failed, in words a person can read.
    Failed { job: JobId, message: String },
    /// It stopped on request.
    Cancelled { job: JobId },
}

/// The work waiting for the worker. Exports go before enhancements, so a result saved as it is made leaves memory
/// before the next image is enlarged, and a batch never piles up unsaved results behind its own queue.
#[derive(Default)]
struct Pending {
    exports: VecDeque<Work>,
    enhances: VecDeque<Work>,
    /// The engine is gone: the thread ends once nothing is left.
    closed: bool,
}

#[derive(Default)]
struct Queue {
    pending: Mutex<Pending>,
    ready: Condvar,
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, Pending> {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The next work, exports first; `None` once closed and empty.
    fn next(&self) -> Option<Work> {
        let mut pending = self.lock();
        loop {
            if let Some(work) = pending.exports.pop_front().or_else(|| pending.enhances.pop_front()) {
                return Some(work);
            }
            if pending.closed {
                return None;
            }
            pending = self.ready.wait(pending).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// The worker thread and its queue. The thread starts with the first job and ends when the engine is dropped.
pub(crate) struct Worker {
    queue: Arc<Queue>,
    started: bool,
    updates: Receiver<Update>,
    report: Sender<Update>,
    runners: BTreeMap<UpscaleModel, Arc<dyn TileRunner>>,
    waker: Option<Waker>,
}

impl Worker {
    pub(crate) fn new(runners: BTreeMap<UpscaleModel, Arc<dyn TileRunner>>) -> Self {
        let (report, updates) = mpsc::channel();
        Worker { queue: Arc::new(Queue::default()), started: false, updates, report, runners, waker: None }
    }

    pub(crate) fn set_waker(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    /// Queues `work`. Errors when the worker thread could not be started.
    pub(crate) fn send(&mut self, work: Work) -> Result<(), String> {
        if !self.started {
            let (queue, report, runners, waker) = (self.queue.clone(), self.report.clone(), self.runners.clone(), self.waker.clone());
            std::thread::Builder::new()
                .name("repixel-jobs".to_owned())
                .spawn(move || {
                    while let Some(work) = queue.next() {
                        run(work, &runners, &report, waker.as_ref());
                    }
                })
                .map_err(|e| format!("the background worker could not start: {e}"))?;
            self.started = true;
        }
        {
            let mut pending = self.queue.lock();
            match work.task {
                Task::Export { .. } => pending.exports.push_back(work),
                Task::Enhance(_) => pending.enhances.push_back(work),
            }
        }
        self.queue.ready.notify_one();
        Ok(())
    }

    /// The updates since the last call, oldest first.
    pub(crate) fn drain(&self) -> Vec<Update> {
        self.updates.try_iter().collect()
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.queue.lock().closed = true;
        self.queue.ready.notify_all();
    }
}

fn run(work: Work, runners: &BTreeMap<UpscaleModel, Arc<dyn TileRunner>>, report: &Sender<Update>, waker: Option<&Waker>) {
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
        Task::Enhance(task) => enhance(job, work.image, &task, runners.get(&task.model).map(|r| r.as_ref()), &work.cancel, &send),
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
    match repixel_enhancement::upscale(runner, picture, task.request, task.detail, cancel, &mut progress) {
        Ok(out) => match DisplayImage::from_rgba(out.dimensions, out.rgba) {
            Some(result) => Update::Enhanced {
                job,
                image,
                result: Arc::new(result),
                model: out.model,
                seconds: started.elapsed().as_secs_f32(),
                detail: out.detail,
                passes: out.passes,
            },
            None => Update::Failed { job, message: "the result's pixels do not match its size".to_owned() },
        },
        Err(repixel_enhancement::EnhanceError::Cancelled) => Update::Cancelled { job },
        Err(e) => Update::Failed { job, message: e.to_string() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use repixel_core::{Dimensions, ExportSpec};

    fn work(job: u64, export: bool) -> Work {
        let task = if export {
            let image = DisplayImage::from_rgba(Dimensions::new(1, 1).unwrap(), vec![0; 4]).map(Arc::new);
            Task::Export { image: image.unwrap(), spec: ExportSpec::default(), source: PathBuf::from("a.png"), folder: PathBuf::from(".") }
        } else {
            Task::Enhance(EnhanceTask {
                path: PathBuf::from("a.png"),
                request: ScaleRequest::default(),
                detail: repixel_core::SourceDetail::Full,
                model: UpscaleModel::General,
                limits: ImportLimits::default(),
            })
        };
        Work { job: JobId::new(job), image: ImageId::new(1), task, cancel: Arc::new(AtomicBool::new(false)) }
    }

    #[test]
    fn exports_go_before_waiting_enhancements() {
        let queue = Queue::default();
        {
            let mut pending = queue.lock();
            pending.enhances.extend([work(1, false), work(2, false)]);
            pending.exports.push_back(work(3, true));
            pending.closed = true;
        }
        let order: Vec<u64> = std::iter::from_fn(|| queue.next()).map(|w| w.job.get()).collect();
        assert_eq!(order, [3, 1, 2]);
    }
}
