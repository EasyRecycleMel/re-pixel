//! The upscale tool as the shared catalogue describes tools: which capability it needs, what it sends, and the
//! built-in routes that run it (Burn on the graphics card, `repixel-upscale-burn`; Candle on the processor,
//! `repixel-upscale-candle`).
//!
//! The shared client registers a model for a tool from this description (`ToolDesk::enable_native_with`), so
//! RePixel never writes connections or bindings itself.

use crate::{UPSCALE_CAPABILITY, UPSCALE_ROLE};
use craft_ai_core::{CapabilityId, InputRole};
use craft_ai_features::{AppStatus, AppUse, Feature, Licence, LocalRecipe, ModelFile, NativeRoute, Source};
use repixel_upscale_candle::{MODEL_ID, MODEL_LABEL};

/// The publisher's checkpoint this route is converted from: Real-ESRGAN release v0.2.5.0.
pub const SOURCE_FILE: &str = "realesr-general-x4v3.pth";
/// Its size in bytes.
pub const SOURCE_BYTES: u64 = 4_885_111;
/// Its SHA-256.
pub const SOURCE_SHA256: &str = "8dc7edb9ac80ccdc30c3a5dca6616509367f05fbc184ad95b731f05bece96292";
/// The file the runner loads, converted from the checkpoint on install.
pub const WEIGHTS_FILE: &str = "realesr-general-x4v3.safetensors";
/// The folder under the models directory that holds it.
pub const WEIGHTS_FOLDER: &str = "upscale_models";

/// The upscale tool: capability `image.upscale`, one source picture, run on this computer by Candle.
pub fn upscale_feature() -> Result<Feature, String> {
    let capability = CapabilityId::parse(UPSCALE_CAPABILITY).map_err(|e| e.to_string())?;
    let source = ModelFile {
        folder: WEIGHTS_FOLDER.to_owned(),
        filename: SOURCE_FILE.to_owned(),
        size_bytes: SOURCE_BYTES,
        sha256: SOURCE_SHA256.to_owned(),
        source: Source::Url { url: "https://github.com/xinntao/Real-ESRGAN/releases/download/v0.2.5.0/realesr-general-x4v3.pth".to_owned() },
        licence: Licence {
            name: "BSD-3-Clause (code); weights' terms not separately stated".to_owned(),
            url: Some("https://github.com/xinntao/Real-ESRGAN/blob/master/LICENSE".to_owned()),
            accept_required: false,
            note: Some("RePixel uses these weights for development only; see docs/model-licensing.md.".to_owned()),
        },
    };
    Ok(Feature {
        id: UPSCALE_ROLE.to_owned(),
        title: "Upscale image".to_owned(),
        summary: "Enlarges a picture with an AI model, adding plausible detail.".to_owned(),
        capability,
        inputs: vec![InputRole::Source],
        uses: vec![AppUse { app: crate::APP_ID.to_owned(), tool: UPSCALE_ROLE.to_owned(), status: AppStatus::Shipped }],
        locals: vec![LocalRecipe {
            label: MODEL_LABEL.to_owned(),
            usable: true,
            workflow: "realesrgan-upscale".to_owned(),
            comfyui: false,
            models: vec![source],
            packs: Vec::new(),
            min_vram_mb: None,
            // Two engines for the same file: Burn on the graphics card first, Candle on the processor (and the GPU
            // through Candle's own kernels) where no card answers.
            native: vec![
                NativeRoute {
                    provider: repixel_upscale_burn::ENGINE.to_owned(),
                    model: MODEL_ID.to_owned(),
                    label: format!("{MODEL_LABEL}, graphics card"),
                    models: Vec::new(),
                    note: Some("The checkpoint is converted to safetensors when it is installed.".to_owned()),
                    fast_on_processor: false,
                },
                NativeRoute {
                    provider: repixel_upscale_candle::ENGINE.to_owned(),
                    model: MODEL_ID.to_owned(),
                    label: format!("{MODEL_LABEL}, processor"),
                    models: Vec::new(),
                    note: Some("The checkpoint is converted to safetensors when it is installed.".to_owned()),
                    fast_on_processor: true,
                },
            ],
            components: Vec::new(),
        }],
        cloud: Vec::new(),
    })
}

/// The web-photo model's file, as published: Philip Hofmann's 4xNomosWebPhoto_RealPLKSR.
pub const WEB_PHOTO_FILE: &str = "4xNomosWebPhoto_RealPLKSR.safetensors";
/// Its size in bytes.
pub const WEB_PHOTO_BYTES: u64 = 29_590_440;
/// Its SHA-256.
pub const WEB_PHOTO_SHA256: &str = "9be0228f98156a100d6636d99b373ed2785b999723f9adc4cca504329ab157f2";

/// The web-photo tool: capability `image.upscale`, one source picture, run on the graphics card by Burn.
pub fn web_photo_feature() -> Result<Feature, String> {
    let capability = CapabilityId::parse(UPSCALE_CAPABILITY).map_err(|e| e.to_string())?;
    let file = ModelFile {
        folder: WEIGHTS_FOLDER.to_owned(),
        filename: WEB_PHOTO_FILE.to_owned(),
        size_bytes: WEB_PHOTO_BYTES,
        sha256: WEB_PHOTO_SHA256.to_owned(),
        source: Source::HuggingFace {
            repo: "Phips/4xNomosWebPhoto_RealPLKSR".to_owned(),
            file: WEB_PHOTO_FILE.to_owned(),
            revision: Some("49d5da19489e645e870eb076ea84815471f27ef4".to_owned()),
        },
        licence: Licence {
            name: "CC-BY-4.0".to_owned(),
            url: Some("https://creativecommons.org/licenses/by/4.0/".to_owned()),
            accept_required: false,
            note: Some("By Philip Hofmann (github.com/Phhofm/models); credit him where results are shown.".to_owned()),
        },
    };
    Ok(Feature {
        id: crate::WEB_PHOTO_ROLE.to_owned(),
        title: "Upscale web photo".to_owned(),
        summary: "Enlarges and cleans up downscaled, recompressed photos (JPEG and WebP artefacts, blur, noise).".to_owned(),
        capability,
        inputs: vec![InputRole::Source],
        uses: vec![AppUse { app: crate::APP_ID.to_owned(), tool: crate::WEB_PHOTO_ROLE.to_owned(), status: AppStatus::Shipped }],
        locals: vec![LocalRecipe {
            label: repixel_upscale_burn::WEB_PHOTO_LABEL.to_owned(),
            usable: true,
            workflow: "realplksr-upscale".to_owned(),
            comfyui: false,
            models: vec![file],
            packs: Vec::new(),
            min_vram_mb: None,
            native: vec![NativeRoute {
                provider: repixel_upscale_burn::ENGINE.to_owned(),
                model: repixel_upscale_burn::WEB_PHOTO_MODEL_ID.to_owned(),
                label: format!("{}, graphics card", repixel_upscale_burn::WEB_PHOTO_LABEL),
                models: Vec::new(),
                note: Some("Needs a graphics card.".to_owned()),
                fast_on_processor: false,
            }],
            components: Vec::new(),
        }],
        cloud: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_feature_is_the_role_repixel_asks_for() {
        let feature = upscale_feature().unwrap();
        assert_eq!(feature.role(), crate::upscale_role().ok());
        assert!(feature.engine_recipe(repixel_upscale_candle::ENGINE).is_some(), "the Candle route is usable");
        assert!(feature.engine_recipe(repixel_upscale_burn::ENGINE).is_some(), "the Burn route is usable");
        let web = web_photo_feature().unwrap();
        assert_eq!(web.role(), crate::web_photo_role().ok());
        assert_ne!(web.id, feature.id, "each model is its own tool, installed and bound on its own");
    }
}
