//! The desktop app: the engine, the framework shell and host around it, and the run entry point.

use crate::commands::AppCommands;
use crate::dock::{self, DockPanel, Specs};
use crate::loader::Loader;
use crate::panels;
use crate::tr::Tr;
use crate::viewport::Viewport;
use craft::behavior::dock::Workspace;
use craft::behavior::placement::Defaults;
use craft::dialogs::service::{FilePanels, FileService};
use craft::egui::{Context, Ui};
use craft::host::{AppInfo, Files, Host, Jobs, PickId, PickRequest, Picked, ThreadJobs, Wake};
use craft::theme::ModeChoice;
use craft::ui::bars::StatusItem;
use craft::ui::contract::CommandSet as _;
use craft::ui::contract::Tracked;
use craft::ui::runtime::env::{RootEnv, WindowKey};
use craft::ui::runtime::frame::{FrameInput, FrameOutput};
use craft::ui::shell::AppShell;
use craft::ui::shell::app::{AppSpec, ShellApp};
use raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle};
use repixel_engine::{Availability, Command, Engine, EngineError, Outcome, Services};
use std::path::PathBuf;
use std::sync::Arc;

/// The app id: the Wayland app id and the name the window placement is stored under.
pub const APP_ID: &str = "repixel";

/// The first window's size and the smallest window, in points.
const WINDOW: [f32; 2] = [1440.0, 900.0];
const WINDOW_MIN: [f32; 2] = [960.0, 600.0];

/// The image types the Open dialog offers: the formats `repixel-image-io` opens.
const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "tif", "tiff"];

/// Which Open dialog an answer belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pick {
    Images,
    Folder,
}

/// The desktop app's state: the engine, the translator, the host services and the presentation state.
pub struct RePixelApp {
    engine: Engine,
    tr: Tr,
    env: RootEnv,
    host: Option<Arc<Host>>,
    files: Option<(Arc<FileService>, FilePanels)>,
    picks: Vec<(PickId, Pick)>,
    pub(crate) loader: Option<Loader>,
    pub(crate) viewport: Viewport,
    /// Where the dock's panels sit; the dock writes people's moves and resizes back.
    pub(crate) workspace: Arc<Workspace<DockPanel>>,
    /// The dock's panel descriptions (taken out while the dock shows, so the panels can borrow the app).
    pub(crate) specs: Option<Tracked<Specs>>,
    /// The readout the status bar shows next to the zoom.
    pub(crate) status_item: StatusItem,
    /// The last command error, shown in the status bar until the next command succeeds.
    last_error: Option<String>,
    /// What `models.status` reported at start: read once, since it reads the shared store from disk.
    upscale: Availability,
}

impl RePixelApp {
    /// An app over `engine` without host services: no dialogs and no background decoding (tests).
    pub fn new(mut engine: Engine, tr: Tr) -> Self {
        let upscale = match engine.execute(Command::ModelsStatus) {
            Ok(Outcome::ModelsStatus { upscale }) => upscale,
            Ok(_) => Availability::Unavailable { reason: String::new() },
            Err(e) => Availability::Unavailable { reason: e.to_string() },
        };
        RePixelApp {
            engine,
            tr,
            env: dark_env(),
            host: None,
            files: None,
            picks: Vec::new(),
            loader: None,
            viewport: Viewport::new(),
            workspace: dock::workspace(),
            specs: Some(Tracked::new(Specs)),
            status_item: StatusItem::DocumentDimensions,
            last_error: None,
            upscale,
        }
    }

    /// With the framework host installed on `ctx`: native file dialogs and background jobs.
    pub fn with_host(mut self, ctx: &Context) -> Self {
        let wake = {
            let ctx = ctx.clone();
            Wake::new(move || ctx.request_repaint())
        };
        let (service, panels) = FileService::new(wake.clone());
        let service = Arc::new(service);
        let jobs: Arc<dyn Jobs> = Arc::new(ThreadJobs);
        let info = AppInfo { id: APP_ID, name: "RePixel", version: env!("CARGO_PKG_VERSION") };
        let host = Arc::new(Host::builder(info).files(service.clone()).jobs(jobs.clone()).build());
        (*host).clone().install(ctx);
        self.loader = Some(Loader::new(jobs, wake));
        self.files = Some((service, panels));
        self.host = Some(host);
        self
    }

    /// The engine (read only: change it with [`RePixelApp::dispatch`]).
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// The translator.
    pub fn tr(&self) -> &Tr {
        &self.tr
    }

    /// The last command error, if the last command failed.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Whether AI upscaling can run, as the engine reported at start.
    pub fn upscale(&self) -> &Availability {
        &self.upscale
    }

    /// Runs `command` on the engine; the one way the interface changes application state.
    pub fn dispatch(&mut self, command: Command) {
        match self.engine.execute(command) {
            Ok(Outcome::Opened { skipped, .. }) if !skipped.is_empty() => {
                let names: Vec<String> = skipped.iter().map(|s| s.name.clone()).collect();
                self.last_error = Some(format!("{} {}", self.tr.t("Not opened:"), names.join(", ")));
            }
            Ok(_) => self.last_error = None,
            Err(e) => self.last_error = Some(e.to_string()),
        }
        // The panels redraw from the state every pass; the events matter to automation, not to this window.
        let _ = self.engine.drain_events();
    }

    /// Runs a query command (one that reads state only) and returns its outcome or the error text. Refuses a
    /// change command, which must go through [`RePixelApp::dispatch`].
    pub fn engine_query(&mut self, command: Command) -> Result<Outcome, String> {
        if command.info().kind != repixel_engine::CommandKind::Query {
            return Err(format!("{} changes state; dispatch it", command.id()));
        }
        self.engine.execute(command).map_err(|e| e.to_string())
    }

    /// Why `command` cannot run now, or `None` when it can.
    pub fn unavailable(&self, command: &Command) -> Option<String> {
        self.engine.check(command).err().map(|e: EngineError| e.to_string())
    }

    /// Whether native file dialogs are available (they need the host).
    pub(crate) fn can_pick(&self) -> bool {
        self.files.is_some()
    }

    /// Shows the Open dialog for images (several at once) or for a folder. The answer is taken on a later pass.
    pub(crate) fn pick(&mut self, folder: bool) {
        let Some((service, _)) = &self.files else { return };
        let request = if folder {
            PickRequest::folder("images").title(self.tr.t("Open Folder"))
        } else {
            PickRequest::open_many("images").title(self.tr.t("Open Images")).filter(self.tr.t("Images"), IMAGE_EXTENSIONS)
        };
        let id = service.pick(request);
        self.picks.push((id, if folder { Pick::Folder } else { Pick::Images }));
    }

    /// Opens dropped files: folders as folders, everything else as image files, each on its own so one bad file
    /// does not keep the others out.
    pub(crate) fn open_dropped(&mut self, paths: Vec<PathBuf>) {
        let mut errors = Vec::new();
        for path in paths {
            let command = if path.is_dir() { Command::FileOpenFolder { path } } else { Command::FileOpen { paths: vec![path] } };
            self.dispatch(command);
            if let Some(e) = self.last_error.take() {
                errors.push(e);
            }
        }
        self.last_error = (!errors.is_empty()).then(|| errors.join("; "));
    }

    fn take_picks(&mut self) {
        let Some((service, _)) = &self.files else { return };
        let mut answered = Vec::new();
        self.picks.retain(|&(id, kind)| match service.take_answer(id) {
            Some(answer) => {
                answered.push((kind, answer));
                false
            }
            None => true,
        });
        for (kind, answer) in answered {
            match (kind, &answer) {
                (_, Picked::Cancelled) => {}
                (_, Picked::Unavailable(why) | Picked::Failed(why)) => self.last_error = Some(why.clone()),
                (Pick::Images, _) => {
                    let paths = answer.paths();
                    if !paths.is_empty() {
                        self.dispatch(Command::FileOpen { paths });
                    }
                }
                (Pick::Folder, _) => {
                    if let Some(path) = answer.first_path() {
                        self.dispatch(Command::FileOpenFolder { path });
                    }
                }
            }
        }
    }

    /// Shows the window's shell and its contents.
    pub fn show(&mut self, ui: &mut Ui) {
        if let Some(loader) = self.loader.as_mut() {
            loader.update(ui.ctx(), self.engine.state());
        }
        let body_label = self.tr.t("Workspace");
        AppShell::new(WindowKey::main())
            .window_title("RePixel")
            .body_label(body_label)
            .options_bar(true, |ui, _, app: &mut RePixelApp| panels::options_bar(ui, app))
            .status(true, |ui, _, app: &mut RePixelApp| panels::status(ui, app))
            .body(|ui, _, app: &mut RePixelApp| panels::body(ui, app))
            .show(ui, self);
    }
}

/// The root environment: dark by default, as image tools are, so the picture is what stands out.
fn dark_env() -> RootEnv {
    let mut env = RootEnv::default();
    env.mode = ModeChoice::Dark;
    env
}

/// The parent window the dialogs are given: none. `ShellApp::ui` gets no native window, so Open shows as a
/// free-standing panel, which craft-dialogs supports.
struct NoParent;

impl HasWindowHandle for NoParent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

impl HasDisplayHandle for NoParent {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

impl ShellApp for RePixelApp {
    fn frame_input(&mut self) -> FrameInput {
        let input = FrameInput::new(self.env.clone());
        match &self.host {
            Some(host) => input.host(host.clone()),
            None => input,
        }
    }

    fn output(&mut self, output: FrameOutput) {
        for fired in output.fired {
            match AppCommands::from_ref(&fired.command) {
                Some(AppCommands::OpenImages) => self.pick(false),
                Some(AppCommands::OpenFolder) => self.pick(true),
                None => {}
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui) {
        self.show(ui);
        if let Some((_, panels)) = self.files.as_mut() {
            panels.pump(None::<&NoParent>);
        }
        self.take_picks();
    }
}

/// Opens the RePixel window and runs until it closes. `services` are the engine's lower-layer services; the
/// desktop binary installs what this build has. `open` are files or folders to open at start (the command line),
/// opened as drops are: each on its own, folders as folders.
pub fn run(services: Services, open: Vec<PathBuf>) -> Result<(), String> {
    let tr = Tr::english();
    let spec = AppSpec::new(APP_ID, "RePixel", Defaults::new(WINDOW, WINDOW_MIN));
    craft::ui::shell::app::run(spec, move |ctx: &Context| {
        let mut app = RePixelApp::new(Engine::new(services), tr).with_host(ctx);
        if !open.is_empty() {
            app.open_dropped(open);
        }
        app
    })
    .map_err(|e| e.to_string())
}
