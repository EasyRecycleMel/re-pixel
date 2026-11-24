//! The desktop app: the engine, the framework shell around it and the run entry point.

use crate::panels;
use crate::tr::Tr;
use craft::behavior::placement::Defaults;
use craft::egui::{Context, Ui};
use craft::ui::runtime::env::{RootEnv, WindowKey};
use craft::ui::runtime::frame::FrameInput;
use craft::ui::shell::app::{AppSpec, ShellApp};
use craft::ui::shell::{AppShell, Slot, SlotSize};
use repixel_engine::{Availability, Command, Engine, EngineError, Outcome, Services};

/// The app id: the Wayland app id and the name the window placement is stored under.
pub const APP_ID: &str = "repixel";

/// The first window's size and the smallest window, in points.
const WINDOW: [f32; 2] = [1440.0, 900.0];
const WINDOW_MIN: [f32; 2] = [960.0, 600.0];

/// The desktop app's state: the engine, the translator and what the last command reported.
pub struct RePixelApp {
    engine: Engine,
    tr: Tr,
    env: RootEnv,
    /// The last command error, shown in the status bar until the next command succeeds.
    last_error: Option<String>,
    /// What `models.status` reported at start: read once, since it reads the shared store from disk.
    upscale: Availability,
}

impl RePixelApp {
    /// An app over `engine`.
    pub fn new(mut engine: Engine, tr: Tr) -> Self {
        let upscale = match engine.execute(Command::ModelsStatus) {
            Ok(Outcome::ModelsStatus { upscale }) => upscale,
            Ok(_) => Availability::Unavailable { reason: String::new() },
            Err(e) => Availability::Unavailable { reason: e.to_string() },
        };
        RePixelApp { engine, tr, env: RootEnv::default(), last_error: None, upscale }
    }

    /// Whether AI upscaling can run, as the engine reported at start.
    pub fn upscale(&self) -> &Availability {
        &self.upscale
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

    /// Runs `command` on the engine; the one way the interface changes application state.
    pub fn dispatch(&mut self, command: Command) {
        match self.engine.execute(command) {
            Ok(_) => self.last_error = None,
            Err(e) => self.last_error = Some(e.to_string()),
        }
        // The panels redraw from the state every pass; the events matter to automation, not to this window.
        let _ = self.engine.drain_events();
    }

    /// Runs a query command (one that reads state only) and returns its outcome or the error text. Refuses a
    /// change command, which must go through [`RePixelApp::dispatch`].
    pub fn engine_query(&mut self, command: Command) -> Result<repixel_engine::Outcome, String> {
        if command.info().kind != repixel_engine::CommandKind::Query {
            return Err(format!("{} changes state; dispatch it", command.id()));
        }
        self.engine.execute(command).map_err(|e| e.to_string())
    }

    /// Why `command` cannot run now, in the interface language, or `None` when it can.
    pub fn unavailable(&self, command: &Command) -> Option<String> {
        self.engine.check(command).err().map(|e: EngineError| e.to_string())
    }

    /// Shows the window's shell and its contents.
    pub fn show(&mut self, ui: &mut Ui) {
        let body_label = self.tr.t("Image");
        AppShell::new(WindowKey::main())
            .body_label(body_label)
            .options_bar(true, |ui, _, app: &mut RePixelApp| panels::options_bar(ui, app))
            .end(Slot::new("enhancement").size(SlotSize::RailWidth), |ui, _, app: &mut RePixelApp| panels::enhancement(ui, app))
            .status(true, |ui, _, app: &mut RePixelApp| panels::status(ui, app))
            .body(|ui, _, app: &mut RePixelApp| panels::viewport(ui, app))
            .show(ui, self);
    }
}

impl ShellApp for RePixelApp {
    fn frame_input(&mut self) -> FrameInput {
        FrameInput::new(self.env.clone())
    }

    fn ui(&mut self, ui: &mut Ui) {
        self.show(ui);
    }
}

/// Opens the RePixel window and runs until it closes. `services` are the engine's lower-layer services; the
/// desktop binary installs what this build has.
pub fn run(services: Services) -> Result<(), String> {
    let tr = Tr::english();
    let spec = AppSpec::new(APP_ID, "RePixel", Defaults::new(WINDOW, WINDOW_MIN));
    craft::ui::shell::app::run(spec, move |_ctx: &Context| RePixelApp::new(Engine::new(services), tr)).map_err(|e| e.to_string())
}
