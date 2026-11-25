//! The runner on the Craft AI engine contract: `ModelRunner` describes and loads, `LoadedModel` runs one request.

use crate::net::Net;
use crate::{ENGINE, MODEL_ID, MODEL_LABEL};
use burn::prelude::*;
use burn::tensor::TensorData;
use craft::image_codecs::{self as codecs, ChannelLayout, EncodeOptions, Format, Image, PngCompression};
use craft_ai_core::{AiError, CapabilityId, CapabilitySpec, ErrorKind, InputRole, ModelId, ModelInfo, Output, Payload, Request};
use craft_ai_engine::{LoadedModel, ModelRunner, RunContext};
use craft_ai_features::GpuVendor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

/// The largest weights file the runner loads.
const MAX_WEIGHTS_BYTES: u64 = 256 << 20;
/// The largest input the runner takes in one request, in pixels: a tile, not a whole photo (RePixel tiles).
pub const MAX_INPUT_PIXELS: u64 = 1024 * 1024;

/// Runs `work`, turning a panic inside Burn or the GPU layer into `None`. `AssertUnwindSafe` holds because a caller
/// that gets `None` drops everything the closure touched and reports an error.
fn guarded<T>(work: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(work)).ok()
}

/// Said when the GPU layer fails mid-way.
fn card_failed(what: &str) -> AiError {
    AiError::new(ErrorKind::Provider, format!("The graphics card stopped while {what}. Try again, or use the processor."))
}

/// Whether a graphics card answers one small calculation now. A computer without a usable card panics on the first
/// operation rather than at start-up, so one is tried, guarded.
pub fn graphics_card_answers() -> bool {
    guarded(|| {
        let device = Device::default();
        let probe = Tensor::<1>::from_data(TensorData::new(vec![1.0f32, 2.0], [2]), &device);
        probe.sum().into_data().try_to_vec::<f32>().ok().and_then(|v| v.first().copied()) == Some(3.0)
    })
    .unwrap_or(false)
}

/// Real-ESRGAN General v3 on Burn.
pub struct SrvggBurnRunner {
    info: ModelInfo,
}

impl SrvggBurnRunner {
    /// The runner: capability `image.upscale`, one `Source` picture in.
    pub fn new() -> Result<Self, AiError> {
        let id = ModelId::new(MODEL_ID).map_err(|e| AiError::invalid(e.to_string()))?;
        let capability = CapabilityId::parse("image.upscale").map_err(|e| AiError::invalid(e.to_string()))?;
        let info = ModelInfo::new(id, MODEL_LABEL).with(CapabilitySpec::new(capability).accepting(InputRole::Source, 1).requiring(InputRole::Source));
        Ok(SrvggBurnRunner { info })
    }
}

impl ModelRunner for SrvggBurnRunner {
    fn engine(&self) -> &str {
        ENGINE
    }

    fn model(&self) -> ModelInfo {
        self.info.clone()
    }

    fn accelerators(&self) -> &[GpuVendor] {
        // Measured on Apple Silicon only; other cards wgpu reaches are not claimed until they are measured.
        if cfg!(target_os = "macos") { &[GpuVendor::Apple] } else { &[] }
    }

    fn load(&self, weights: &Path) -> Result<Box<dyn LoadedModel>, AiError> {
        Ok(Box::new(LoadedBurn::load(weights)?))
    }

    fn memory_needed(&self, weights: &Path) -> Option<u64> {
        // The weights, plus the activations of one 1024-pixel-square tile: 64 features × 4 bytes, twice.
        let file = std::fs::metadata(weights).ok()?.len();
        Some(file + MAX_INPUT_PIXELS * 64 * 4 * 2)
    }
}

/// The loaded network on the GPU.
pub struct LoadedBurn {
    net: Net,
    device: Device,
}

impl LoadedBurn {
    /// Loads the safetensors file at `weights` onto the default GPU device, checking that it is this network.
    pub fn load(weights: &Path) -> Result<Self, AiError> {
        let len = std::fs::metadata(weights).map_err(|_| AiError::unsupported("The model file is not readable."))?.len();
        if len > MAX_WEIGHTS_BYTES {
            return Err(AiError::unsupported("The model file is far larger than Real-ESRGAN General v3."));
        }
        let bytes = std::fs::read(weights).map_err(|_| AiError::unsupported("The model file is not readable."))?;
        if !graphics_card_answers() {
            return Err(AiError::unsupported("No graphics card answered, so this route cannot run here. Use the processor route."));
        }
        let device = Device::default();
        let net = guarded(|| Net::from_safetensors(&bytes, &device))
            .ok_or_else(|| card_failed("loading the model"))?
            .map_err(|e| AiError::unsupported(format!("This is not Real-ESRGAN General v3: {e}")))?;
        Ok(LoadedBurn { net, device })
    }

    /// Upscales one RGB8 picture (`w × h × 3` bytes) by the model's scale.
    pub fn upscale_rgb(&self, rgb: &[u8], w: u32, h: u32) -> Result<Vec<u8>, AiError> {
        let (wu, hu) = (w as usize, h as usize);
        if rgb.len() != wu * hu * 3 || w == 0 || h == 0 {
            return Err(AiError::invalid("The picture's size and its pixels do not match."));
        }
        guarded(|| self.net.upscale_rgb(rgb, wu, hu, &self.device)).flatten().ok_or_else(|| card_failed("upscaling"))
    }

    /// The network's scale.
    pub fn scale(&self) -> u32 {
        self.net.scale as u32
    }
}

impl LoadedModel for LoadedBurn {
    fn run(&mut self, request: &Request, ctx: &RunContext) -> Result<Vec<Output>, AiError> {
        ctx.check_cancelled()?;
        let bytes = match request.inputs.iter().find(|i| i.role == InputRole::Source).map(|i| &i.payload) {
            Some(Payload::Inline { data, .. }) => data,
            _ => return Err(AiError::invalid("The picture must be sent inline.")),
        };
        let image = codecs::decode(bytes).map_err(|e| AiError::invalid(format!("The picture could not be read: {e}")))?;
        let (w, h) = image.dimensions();
        if u64::from(w) * u64::from(h) > MAX_INPUT_PIXELS {
            return Err(AiError::invalid("The picture is larger than one tile; send it in tiles."));
        }
        let rgb = image.convert(ChannelLayout::Rgb, codecs::SampleType::U8).into_data();
        ctx.progress(10);
        let out = self.upscale_rgb(&rgb, w, h)?;
        ctx.check_cancelled()?;
        let scale = self.scale();
        let result = Image::from_u8(w * scale, h * scale, ChannelLayout::Rgb, out).map_err(|e| AiError::invalid(e.to_string()))?;
        let options = EncodeOptions { png_compression: PngCompression::Fast, ..EncodeOptions::default() };
        let png = codecs::encode(&result, Format::Png, &options).map_err(|e| AiError::invalid(e.to_string()))?;
        ctx.progress(100);
        Ok(vec![Output { payload: Payload::inline("image/png", png)?, label: None }])
    }
}
