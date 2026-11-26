//! RePixel's inference adapter (L2) over the shared Craft AI layer.
//!
//! RePixel keeps no model registry, downloader or provider framework of its own: those belong to
//! `craft-ai-integrations` (the client, the engines, the catalogue and the shared model storage). This crate holds
//! the [`AiClient`], declares the role RePixel asks it for — upscaling an image, capability `image.upscale` — and
//! turns the client's answers into RePixel's terms.
//!
//! The client is built with the Candle engine registered, running `repixel-upscale-candle`'s Real-ESRGAN runner.
//! [`Inference::install_upscaler`] makes a weights file the model the role uses (through the shared `ToolDesk`,
//! as the launcher would), and [`Inference::start_tile`] runs one tile as a job of the shared client, which loads
//! the model once, runs it on a worker thread and reports progress and cancellation.

#![forbid(unsafe_code)]
// No panic path in production code: malformed input reports an error (Craft house rules).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod download;
mod faces;
mod feature;
mod tile;

pub use download::{Download, Downloadable, Downloaded, Terms, download_terms};
pub use faces::FacesInstalled;
pub use feature::{
    FACE_DETECTOR_FILE, FACE_FILE, FACE_FOLDER, FACE_WEIGHTS_FILE, SOURCE_BYTES, SOURCE_FILE, SOURCE_SHA256, WEB_PHOTO_BYTES, WEB_PHOTO_FILE, WEB_PHOTO_SHA256,
    WEIGHTS_FILE, WEIGHTS_FOLDER, face_feature, upscale_feature, web_photo_feature,
};
pub use repixel_core::UpscaleModel;
pub use tile::{TileJob, TilePoll};

pub use craft_ai_client::RoleStatus;
use craft_ai_client::{AiClient, EngineRegistry, ProviderFactory, ToolDesk};
use craft_ai_core::{AppId, CapabilityId, ConsentLedger, InputRole, Payload, Request, Role, RoleId};
use craft_ai_native::secrets::EnvStore;
use craft_ai_native::shared::SharedStore;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thiserror::Error;

/// The id RePixel uses with the shared AI layer (`[a-z0-9-]`, also the agents' app id).
pub const APP_ID: &str = "repixel";

/// The role id of image upscaling in RePixel (the General model).
pub const UPSCALE_ROLE: &str = "upscale-image";

/// The role id of the web-photo model.
pub const WEB_PHOTO_ROLE: &str = "upscale-web-photo";

/// The role id of face restoration.
pub const FACE_ROLE: &str = "restore-faces";

/// The side of the aligned face the face tool takes and gives.
pub const FACE_SIDE: u32 = repixel_upscale_burn::FACE_SIDE as u32;

/// The well-known capability the upscale role asks for (craft-ai-core `capability::WELL_KNOWN`).
pub const UPSCALE_CAPABILITY: &str = "image.upscale";

/// The largest tile the runner takes, in pixels (core and context together).
pub const MAX_TILE_PIXELS: u64 = repixel_upscale_candle::MAX_INPUT_PIXELS;

/// Why the AI layer could not be set up or a model installed.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum InferenceError {
    /// The shared AI layer refused a value or its store could not be opened.
    #[error("the shared AI layer could not be set up: {0}")]
    Setup(String),
    /// A model file could not be installed.
    #[error("the model could not be installed: {0}")]
    Install(String),
    /// A tile could not be started.
    #[error("{0}")]
    Run(String),
}

/// Whether RePixel can upscale right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpscaleStatus {
    /// A model is bound and can run; `model` is its label for display.
    Ready { connection: String, model: String },
    /// It cannot, with a sentence the interface can show as it is.
    Unavailable { reason: String },
}

/// How a model's tiles are cut (see [`Inference::tiling`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tiling {
    /// Pixels of context around each tile's kept part (exact models) or the overlap tiles fade across (blended).
    pub context: u32,
    /// The largest tile, in pixels, context included.
    pub max_pixels: u64,
    /// Whether tiles are blended rather than joined exactly.
    pub blends: bool,
}

/// What an install did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// Which of RePixel's models the file is.
    pub which: UpscaleModel,
    /// The model's name for people.
    pub model: String,
    /// The weights file the runner loads.
    pub weights: PathBuf,
    /// Whether the upscale role now uses it. False when another model was already chosen, which is left alone.
    pub bound: bool,
}

/// The upscale role: capability `image.upscale`, one source image in.
pub fn upscale_role() -> Result<Role, InferenceError> {
    let id = RoleId::new(UPSCALE_ROLE).map_err(|e| InferenceError::Setup(e.to_string()))?;
    let capability = CapabilityId::parse(UPSCALE_CAPABILITY).map_err(|e| InferenceError::Setup(e.to_string()))?;
    Ok(Role { id, label: "Upscale image".to_owned(), capability, inputs: vec![InputRole::Source] })
}

/// The web-photo role: capability `image.upscale`, one source image in.
pub fn web_photo_role() -> Result<Role, InferenceError> {
    let id = RoleId::new(WEB_PHOTO_ROLE).map_err(|e| InferenceError::Setup(e.to_string()))?;
    let capability = CapabilityId::parse(UPSCALE_CAPABILITY).map_err(|e| InferenceError::Setup(e.to_string()))?;
    Ok(Role { id, label: "Upscale web photo".to_owned(), capability, inputs: vec![InputRole::Source] })
}

/// The face role: capability `image.restore-face`, one aligned face in.
pub fn face_role() -> Result<Role, InferenceError> {
    let id = RoleId::new(FACE_ROLE).map_err(|e| InferenceError::Setup(e.to_string()))?;
    let capability = CapabilityId::parse(repixel_upscale_burn::FACE_CAPABILITY).map_err(|e| InferenceError::Setup(e.to_string()))?;
    Ok(Role { id, label: "Restore faces".to_owned(), capability, inputs: vec![InputRole::Source] })
}

/// The provider factory: everything the shared layer builds in, plus RePixel's Candle and Burn runners.
fn factory() -> ProviderFactory {
    let mut factory = ProviderFactory::standard();
    let mut registry = EngineRegistry::new();
    for runner in repixel_upscale_candle::runners().into_iter().chain(repixel_upscale_burn::runners()) {
        registry.register_arc(runner);
    }
    factory.register_engines(registry);
    factory
}

/// RePixel's handle on the shared AI client.
pub struct Inference {
    app: AppId,
    client: AiClient,
    upscale: Role,
    web_photo: Role,
    faces: Role,
    /// The shared store file, for installs.
    store: PathBuf,
    /// Where installed weights go.
    models: PathBuf,
}

impl Inference {
    /// The usual setup: the shared store at its standard per-OS location (shared with the other Craft apps and
    /// the launcher), keys from the standard secret chain, installed models in the shared models folder. Touches
    /// no network.
    pub fn standard() -> Result<Self, InferenceError> {
        let app = AppId::new(APP_ID).map_err(|e| InferenceError::Setup(e.to_string()))?;
        let store = craft_ai_native::paths::store_path().ok_or_else(|| InferenceError::Setup("this system reports no settings folder".to_owned()))?;
        let models =
            craft_ai_native::paths::suggested_models_dir().ok_or_else(|| InferenceError::Setup("this system reports no settings folder".to_owned()))?;
        let client = AiClient::standard(app.clone()).map_err(|e| InferenceError::Setup(e.to_string()))?.with_factory(factory());
        Ok(Inference { app, client, upscale: upscale_role()?, web_photo: web_photo_role()?, faces: face_role()?, store, models })
    }

    /// A client over the shared store file at `store`, with secrets read only from the environment and installed
    /// models in `models` beside it: for tests, the CLI's `--ai-store` and isolated sessions.
    pub fn with_store(store: impl Into<PathBuf>) -> Result<Self, InferenceError> {
        let app = AppId::new(APP_ID).map_err(|e| InferenceError::Setup(e.to_string()))?;
        let store = store.into();
        let models = store.parent().map_or_else(|| PathBuf::from("models"), |p| p.join("models"));
        let client = AiClient::new(app.clone(), SharedStore::new(&store), Arc::new(EnvStore::new())).with_factory(factory());
        Ok(Inference { app, client, upscale: upscale_role()?, web_photo: web_photo_role()?, faces: face_role()?, store, models })
    }

    /// The role of `model`.
    pub fn role(&self, model: UpscaleModel) -> &Role {
        match model {
            UpscaleModel::General => &self.upscale,
            UpscaleModel::WebPhoto => &self.web_photo,
        }
    }

    /// Whether `model` can run now, as the shared client resolves its tool.
    pub fn status(&self, model: UpscaleModel) -> UpscaleStatus {
        match self.client.status(self.role(model)) {
            RoleStatus::Ready(ready) => UpscaleStatus::Ready { connection: ready.connection_label, model: ready.model_label },
            RoleStatus::Unavailable { reason } => UpscaleStatus::Unavailable { reason },
        }
    }

    /// Whether faces can be restored now, as the shared client resolves the face tool.
    pub fn face_status(&self) -> UpscaleStatus {
        match self.client.status(&self.faces) {
            RoleStatus::Ready(ready) => UpscaleStatus::Ready { connection: ready.connection_label, model: ready.model_label },
            RoleStatus::Unavailable { reason } => UpscaleStatus::Unavailable { reason },
        }
    }

    /// Starts restoring one aligned face — [`FACE_SIDE`] square RGB8 pixels — as a job of the shared client.
    pub fn start_face(&self, rgb: Vec<u8>) -> Result<TileJob, InferenceError> {
        let png = tile::encode_rgb(rgb, FACE_SIDE, FACE_SIDE).map_err(InferenceError::Run)?;
        let payload = Payload::inline("image/png", png).map_err(|e| InferenceError::Run(e.to_string()))?;
        let request = Request::new(self.faces.capability.clone()).with_input(InputRole::Source, payload);
        let plan = self.client.plan(&self.faces, request).map_err(|e| InferenceError::Run(e.to_string()))?;
        let job = self.client.start(&plan, &ConsentLedger::default()).map_err(|e| InferenceError::Run(e.to_string()))?;
        Ok(TileJob::new(job))
    }

    /// Where `model` runs on this computer, in a few words ("Metal GPU").
    pub fn devices_for(&self, model: UpscaleModel) -> Option<String> {
        self.devices_of(self.role(model))
    }

    /// Where the face tool runs on this computer, in a few words ("Metal GPU").
    pub fn face_devices(&self) -> Option<String> {
        self.devices_of(&self.faces)
    }

    /// Where `role`'s chosen route runs.
    fn devices_of(&self, role: &Role) -> Option<String> {
        let route = self.client.local_route_for(role).ok().flatten()?;
        match route.provider.as_str() {
            p if p == repixel_upscale_burn::ENGINE => Some(if cfg!(target_os = "macos") { "Metal GPU" } else { "graphics card" }.to_owned()),
            p if p == repixel_upscale_candle::ENGINE => Some(repixel_upscale_candle::devices_label(&repixel_upscale_candle::devices())),
            _ => None,
        }
    }

    /// How tiles of `model` are cut: the context around each (exact for General, the blend overlap for the web-photo
    /// model), the largest tile, and whether tiles are blended (the web-photo model normalises over the whole tile).
    pub fn tiling(&self, model: UpscaleModel) -> Tiling {
        match model {
            UpscaleModel::General => Tiling { context: repixel_upscale_candle::RECEPTIVE_RADIUS, max_pixels: MAX_TILE_PIXELS, blends: false },
            UpscaleModel::WebPhoto => {
                Tiling { context: repixel_upscale_burn::WEB_PHOTO_OVERLAP, max_pixels: repixel_upscale_burn::WEB_PHOTO_MAX_PIXELS, blends: true }
            }
        }
    }

    /// The role RePixel asks the client for.
    pub fn upscale_role(&self) -> &Role {
        &self.upscale
    }

    /// The shared client's own answer for the upscale role, for the shared `craft-ai-egui` widgets.
    pub fn role_status(&self) -> RoleStatus {
        self.client.status(&self.upscale)
    }

    /// Whether upscaling can run now, as the shared client resolves it.
    pub fn upscale_status(&self) -> UpscaleStatus {
        match self.role_status() {
            RoleStatus::Ready(ready) => UpscaleStatus::Ready { connection: ready.connection_label, model: ready.model_label },
            RoleStatus::Unavailable { reason } => UpscaleStatus::Unavailable { reason },
        }
    }

    /// Where the General model runs on this computer, in a few words ("Metal GPU", "Metal GPU + CPU").
    pub fn devices_label(&self) -> Option<String> {
        self.devices_for(UpscaleModel::General)
    }

    /// Whether installs make the graphics-card route RePixel's choice: where it was measured (macOS) and a card
    /// answers now. Elsewhere it is registered as a choice but not preferred until it is measured there.
    fn prefers_gpu() -> bool {
        cfg!(target_os = "macos") && repixel_upscale_burn::graphics_card_answers()
    }

    /// How many pixels of real context a tile needs around the part it keeps, so tiles join without seams.
    pub fn tile_context(&self) -> u32 {
        repixel_upscale_candle::RECEPTIVE_RADIUS
    }

    /// Makes `file` the upscale model: the publisher's `.pth` checkpoint (converted to safetensors in the models
    /// folder, without executing it) or an already converted `.safetensors`. Checks that it is the network before
    /// registering it with the shared client. The role is bound to it only if nothing else was chosen.
    pub fn install_upscaler(&self, file: &Path) -> Result<Installed, InferenceError> {
        let install = |e: String| InferenceError::Install(e);
        let extension = file.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
        if extension.as_deref() == Some("safetensors") && repixel_upscale_burn::Kind::of_file(file) == Some(repixel_upscale_burn::Kind::RealPlksr) {
            return self.install_web_photo(file);
        }
        let weights = match extension.as_deref() {
            Some("pth") => {
                let folder = self.models.join(WEIGHTS_FOLDER);
                std::fs::create_dir_all(&folder).map_err(|e| install(format!("the models folder could not be made: {}", e.kind())))?;
                let out = folder.join(WEIGHTS_FILE);
                repixel_upscale_candle::pth_to_safetensors(file, &out).map_err(|e| install(e.to_string()))?;
                out
            }
            Some("safetensors") => {
                // The runner refuses anything that is not this network; check now rather than at the first run.
                repixel_upscale_candle::check_weights(file).map_err(|e| install(e.to_string()))?;
                file.to_path_buf()
            }
            _ => return Err(install("choose the model's .pth or .safetensors file".to_owned())),
        };
        let weights = std::path::absolute(&weights).map_err(|e| install(e.kind().to_string()))?;
        let feature = upscale_feature().map_err(install)?;
        // A second client over the same store: the desk takes its client, and this one keeps serving.
        let desk_client = AiClient::new(self.app.clone(), SharedStore::new(&self.store), Arc::new(EnvStore::new()));
        let desk = ToolDesk::new(desk_client, SharedStore::new(&self.store), None);
        // Both routes read the same file. The preferred one is registered first, so it is the one bound when the tool
        // had no choice yet.
        let gpu = Inference::prefers_gpu();
        let card = repixel_upscale_burn::graphics_card_answers();
        let mut engines = vec![repixel_upscale_candle::ENGINE];
        if card {
            engines.insert(usize::from(!gpu), repixel_upscale_burn::ENGINE);
        }
        let mut bound = false;
        let mut connections = Vec::new();
        for engine in engines {
            let enabled = desk.enable_native_with(&feature, engine, &weights).map_err(|e| install(e.to_string()))?;
            bound |= enabled.bound;
            connections.push((engine, enabled.connection, enabled.model));
        }
        // An earlier install may have left this model on its processor route as the tool's choice. Where the graphics
        // card is preferred, RePixel's own choice moves to it; a model chosen elsewhere is never replaced.
        if gpu {
            let current = self.client.local_route_for(&self.upscale).ok().flatten();
            let ours = |engine: &str| connections.iter().find(|(e, ..)| *e == engine).map(|(_, c, m)| (c.clone(), m.clone()));
            if let (Some(route), Some((cpu, _)), Some((card_connection, model))) =
                (current, ours(repixel_upscale_candle::ENGINE), ours(repixel_upscale_burn::ENGINE))
                && route.connection == cpu
            {
                self.client.bind(&self.upscale, &card_connection, &model).map_err(|e| install(e.to_string()))?;
                bound = true;
            }
        }
        Ok(Installed { which: UpscaleModel::General, model: repixel_upscale_candle::MODEL_LABEL.to_owned(), weights, bound })
    }

    /// Installs a RealPLKSR safetensors file as the web-photo model: checked by loading it on the graphics card,
    /// copied into the shared models folder (beside the General model) and registered for its own tool.
    fn install_web_photo(&self, file: &Path) -> Result<Installed, InferenceError> {
        let install = |e: String| InferenceError::Install(e);
        if !repixel_upscale_burn::graphics_card_answers() {
            return Err(install("the web-photo model needs a graphics card, and none answered".to_owned()));
        }
        repixel_upscale_burn::LoadedBurn::load_as(file, repixel_upscale_burn::Kind::RealPlksr).map_err(|e| install(e.to_string()))?;
        let folder = self.models.join(WEIGHTS_FOLDER);
        std::fs::create_dir_all(&folder).map_err(|e| install(format!("the models folder could not be made: {}", e.kind())))?;
        let weights = std::path::absolute(folder.join(WEB_PHOTO_FILE)).map_err(|e| install(e.kind().to_string()))?;
        if std::path::absolute(file).ok().as_deref() != Some(weights.as_path()) {
            let partial = weights.with_extension("safetensors.partial");
            std::fs::copy(file, &partial).map_err(|e| install(format!("the model could not be copied: {}", e.kind())))?;
            std::fs::rename(&partial, &weights).map_err(|e| install(format!("the model could not be put in place: {}", e.kind())))?;
        }
        let feature = web_photo_feature().map_err(install)?;
        let desk_client = AiClient::new(self.app.clone(), SharedStore::new(&self.store), Arc::new(EnvStore::new()));
        let desk = ToolDesk::new(desk_client, SharedStore::new(&self.store), None);
        let enabled = desk.enable_native_with(&feature, repixel_upscale_burn::ENGINE, &weights).map_err(|e| install(e.to_string()))?;
        Ok(Installed { which: UpscaleModel::WebPhoto, model: repixel_upscale_burn::WEB_PHOTO_LABEL.to_owned(), weights, bound: enabled.bound })
    }

    /// Starts one tile — `w × h` RGB8 pixels — as a job of the shared client. The tile must be at most
    /// [`MAX_TILE_PIXELS`]; poll the returned job until it is done.
    pub fn start_tile(&self, rgb: Vec<u8>, w: u32, h: u32) -> Result<TileJob, InferenceError> {
        self.start_tile_for(UpscaleModel::General, rgb, w, h)
    }

    /// Starts one tile of `model`, as [`Inference::start_tile`] does for the General model.
    pub fn start_tile_for(&self, model: UpscaleModel, rgb: Vec<u8>, w: u32, h: u32) -> Result<TileJob, InferenceError> {
        if u64::from(w) * u64::from(h) > self.tiling(model).max_pixels {
            return Err(InferenceError::Run("the tile is larger than the model takes".to_owned()));
        }
        let role = self.role(model);
        let png = tile::encode_rgb(rgb, w, h).map_err(InferenceError::Run)?;
        let payload = Payload::inline("image/png", png).map_err(|e| InferenceError::Run(e.to_string()))?;
        let request = Request::new(role.capability.clone()).with_input(InputRole::Source, payload);
        let plan = self.client.plan(role, request).map_err(|e| InferenceError::Run(e.to_string()))?;
        // A local model sends nothing anywhere; the default ledger is enough for it (a remote route would need the
        // person's agreement, which this adapter never assumes).
        let job = self.client.start(&plan, &ConsentLedger::default()).map_err(|e| InferenceError::Run(e.to_string()))?;
        Ok(TileJob::new(job))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_role_asks_for_the_well_known_upscale_capability() {
        let role = upscale_role().unwrap();
        assert_eq!(role.capability.to_string(), UPSCALE_CAPABILITY);
        assert_eq!(role.inputs, vec![InputRole::Source]);
    }

    /// With an empty shared store nothing is bound: the client must say the role cannot run, never report it
    /// ready.
    #[test]
    fn an_empty_store_reports_upscaling_unavailable() {
        let dir = tempfile::tempdir().unwrap();
        let inference = Inference::with_store(dir.path().join("connections.json")).unwrap();
        match inference.upscale_status() {
            UpscaleStatus::Unavailable { reason } => assert!(!reason.is_empty()),
            ready => panic!("nothing is installed, got {ready:?}"),
        }
    }

    #[test]
    fn files_that_are_not_the_model_are_not_installed() {
        let dir = tempfile::tempdir().unwrap();
        let inference = Inference::with_store(dir.path().join("connections.json")).unwrap();
        let junk = dir.path().join("junk.pth");
        std::fs::write(&junk, b"not a checkpoint").unwrap();
        assert!(inference.install_upscaler(&junk).is_err());
        assert!(inference.install_upscaler(&dir.path().join("model.onnx")).is_err());
        assert!(matches!(inference.upscale_status(), UpscaleStatus::Unavailable { .. }), "nothing was registered");
    }
}
