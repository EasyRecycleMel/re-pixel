//! RePixel's inference adapter (L2) over the shared Craft AI layer.
//!
//! RePixel does not run neural networks itself and keeps no model registry, downloader or provider framework
//! of its own: those belong to `craft-ai-integrations` (the client, the engines, the catalogue and the shared
//! model storage). This crate holds the [`AiClient`], declares the role RePixel asks it for — upscaling an
//! image, capability `image.upscale` — and turns the client's answer into RePixel's terms.
//!
//! Today no Craft engine has an upscaling runner, so [`Inference::upscale_status`] reports the role unavailable,
//! with the client's own reason. Adding the runner upstream (`ModelRunner` in `craft-ai-engine`, see
//! docs/model-integration.md) is what changes that; this crate then registers it and stays otherwise the same.

#![forbid(unsafe_code)]
// No panic path in production code: malformed input reports an error (Craft house rules).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use craft_ai_client::AiClient;
pub use craft_ai_client::RoleStatus;
use craft_ai_core::{AppId, CapabilityId, InputRole, Role, RoleId};
use craft_ai_native::secrets::EnvStore;
use craft_ai_native::shared::SharedStore;
use std::path::PathBuf;
use std::sync::Arc;
use thiserror::Error;

/// The id RePixel uses with the shared AI layer (`[a-z0-9-]`, also the agents' app id).
pub const APP_ID: &str = "repixel";

/// The role id of image upscaling in RePixel.
pub const UPSCALE_ROLE: &str = "upscale-image";

/// The well-known capability the upscale role asks for (craft-ai-core `capability::WELL_KNOWN`).
pub const UPSCALE_CAPABILITY: &str = "image.upscale";

/// Why the AI layer could not be set up.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum InferenceError {
    /// The shared AI layer refused a value or its store could not be opened.
    #[error("the shared AI layer could not be set up: {0}")]
    Setup(String),
}

/// Whether RePixel can upscale right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpscaleStatus {
    /// A model is bound and can run; `model` is its label for display.
    Ready { connection: String, model: String },
    /// It cannot, with a sentence the interface can show as it is.
    Unavailable { reason: String },
}

/// The upscale role: capability `image.upscale`, one source image in.
pub fn upscale_role() -> Result<Role, InferenceError> {
    let id = RoleId::new(UPSCALE_ROLE).map_err(|e| InferenceError::Setup(e.to_string()))?;
    let capability = CapabilityId::parse(UPSCALE_CAPABILITY).map_err(|e| InferenceError::Setup(e.to_string()))?;
    Ok(Role { id, label: "Upscale image".to_owned(), capability, inputs: vec![InputRole::Source] })
}

/// RePixel's handle on the shared AI client.
pub struct Inference {
    client: AiClient,
    upscale: Role,
}

impl Inference {
    /// The usual setup: the shared store at its standard per-OS location (shared with the other Craft apps and
    /// the launcher) and keys from the standard secret chain. Touches no network.
    pub fn standard() -> Result<Self, InferenceError> {
        let app = AppId::new(APP_ID).map_err(|e| InferenceError::Setup(e.to_string()))?;
        let client = AiClient::standard(app).map_err(|e| InferenceError::Setup(e.to_string()))?;
        Ok(Inference { client, upscale: upscale_role()? })
    }

    /// A client over the shared store file at `store`, with secrets read only from the environment: for tests,
    /// the CLI's `--ai-store` and isolated sessions.
    pub fn with_store(store: impl Into<PathBuf>) -> Result<Self, InferenceError> {
        let app = AppId::new(APP_ID).map_err(|e| InferenceError::Setup(e.to_string()))?;
        let client = AiClient::new(app, SharedStore::new(store), Arc::new(EnvStore::new()));
        Ok(Inference { client, upscale: upscale_role()? })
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

    /// With an empty shared store nothing is bound, and no engine has an upscaling runner: the client must say
    /// the role cannot run, never report it ready.
    #[test]
    fn an_empty_store_reports_upscaling_unavailable() {
        let dir = tempfile::tempdir().unwrap();
        let inference = Inference::with_store(dir.path().join("connections.json")).unwrap();
        match inference.upscale_status() {
            UpscaleStatus::Unavailable { reason } => assert!(!reason.is_empty()),
            ready => panic!("nothing can upscale yet, got {ready:?}"),
        }
    }
}
