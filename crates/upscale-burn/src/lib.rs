//! Real-ESRGAN's compact general-purpose upscaler (`realesr-general-x4v3`, SRVGGNetCompact, 4×) as a Craft AI
//! engine runner on Burn's GPU backend: wgpu, with native Metal shaders on macOS, kernels chosen by measurement
//! (autotune) and element-wise passes fused.
//!
//! - [`SrvggBurnRunner`] implements `craft_ai_engine::ModelRunner` (engine `burn`, model `realesr-general-x4v3`,
//!   capability `image.upscale`, one `Source` image in as a PNG, one PNG out), like the Candle runner, and reads the
//!   same safetensors file. A request is one tile.
//! - Every call into Burn is guarded: the GPU layer panics on conditions no caller can foresee (a card that goes
//!   away), and a guarded call turns that into an error a person can read.
//!
//! Written to the shared engine contract so it can move into craft-ai-integrations as is.

#![forbid(unsafe_code)]
// No panic path in production code: malformed input reports an error (Craft house rules).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod net;
mod runner;

pub use net::NetError;
pub use runner::{LoadedBurn, MAX_INPUT_PIXELS, SrvggBurnRunner, graphics_card_answers};

use std::sync::Arc;

/// The engine name, as the catalogue's `NativeRoute.provider` writes it (the shared Burn engine's name).
pub const ENGINE: &str = "burn";
/// The model id, the same as the Candle runner's: one model, two engines.
pub const MODEL_ID: &str = "realesr-general-x4v3";
/// The model's name for people.
pub const MODEL_LABEL: &str = "Real-ESRGAN General v3 (4\u{d7})";

/// The runners this crate offers, for an `EngineRegistry`.
pub fn runners() -> Vec<Arc<dyn craft_ai_engine::ModelRunner>> {
    SrvggBurnRunner::new().map(|r| vec![Arc::new(r) as Arc<dyn craft_ai_engine::ModelRunner>]).unwrap_or_default()
}
