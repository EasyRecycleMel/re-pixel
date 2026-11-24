//! The runner on the Craft AI engine contract: `ModelRunner` describes and loads, `LoadedModel` runs one request.

use crate::net::Srvgg;
use crate::{ENGINE, MODEL_ID, MODEL_LABEL};
use candle_core::{DType, Device, Tensor};
use craft::image_codecs::{self as codecs, ChannelLayout, EncodeOptions, Format, Image, PngCompression};
use craft_ai_core::{AiError, CapabilityId, CapabilitySpec, InputRole, ModelId, ModelInfo, Output, Payload, Request};
use craft_ai_engine::{LoadedModel, ModelRunner, RunContext};
use craft_ai_features::GpuVendor;
use std::path::Path;

/// The largest weights file the runner loads.
const MAX_WEIGHTS_BYTES: u64 = 256 << 20;
/// The largest input the runner takes in one request, in pixels: a tile, not a whole photo (RePixel tiles).
pub const MAX_INPUT_PIXELS: u64 = 1024 * 1024;

/// Real-ESRGAN General v3 on Candle.
pub struct SrvggRunner {
    info: ModelInfo,
}

impl SrvggRunner {
    /// The runner: capability `image.upscale`, one `Source` picture in.
    pub fn new() -> Result<Self, AiError> {
        let id = ModelId::new(MODEL_ID).map_err(|e| AiError::invalid(e.to_string()))?;
        let capability = CapabilityId::parse("image.upscale").map_err(|e| AiError::invalid(e.to_string()))?;
        let info = ModelInfo::new(id, MODEL_LABEL).with(CapabilitySpec::new(capability).accepting(InputRole::Source, 1).requiring(InputRole::Source));
        Ok(SrvggRunner { info })
    }
}

impl ModelRunner for SrvggRunner {
    fn engine(&self) -> &str {
        ENGINE
    }

    fn model(&self) -> ModelInfo {
        self.info.clone()
    }

    fn accelerators(&self) -> &[GpuVendor] {
        if cfg!(target_os = "macos") { &[GpuVendor::Apple] } else { &[] }
    }

    fn load(&self, weights: &Path) -> Result<Box<dyn LoadedModel>, AiError> {
        Ok(Box::new(LoadedSrvgg::load(weights, device())?))
    }

    fn memory_needed(&self, weights: &Path) -> Option<u64> {
        // The weights, plus the activations of one 1024-pixel-square tile: 64 features × 4 bytes, twice.
        let file = std::fs::metadata(weights).ok()?.len();
        Some(file + MAX_INPUT_PIXELS * 64 * 4 * 2)
    }
}

/// The device the model runs on: the Metal GPU on macOS when there is one, else the processor.
pub fn device() -> Device {
    #[cfg(target_os = "macos")]
    if let Ok(d) = Device::new_metal(0) {
        return d;
    }
    Device::Cpu
}

/// Checks that `weights` is a safetensors file of this network, on the processor.
pub fn check_weights(weights: &Path) -> Result<(), AiError> {
    LoadedSrvgg::load(weights, Device::Cpu).map(drop)
}

/// What a person reads about where the model runs.
pub fn device_label(device: &Device) -> &'static str {
    if device.is_metal() { "Apple GPU (Metal)" } else { "processor (CPU)" }
}

/// The loaded network and its device.
pub struct LoadedSrvgg {
    net: Srvgg,
    device: Device,
}

impl LoadedSrvgg {
    /// Loads the safetensors file at `weights` onto `device`, checking that it is this network.
    pub fn load(weights: &Path, device: Device) -> Result<Self, AiError> {
        let len = std::fs::metadata(weights).map_err(|_| AiError::unsupported("The model file is not readable."))?.len();
        if len > MAX_WEIGHTS_BYTES {
            return Err(AiError::unsupported("The model file is far larger than Real-ESRGAN General v3."));
        }
        let bytes = std::fs::read(weights).map_err(|_| AiError::unsupported("The model file is not readable."))?;
        let tensors = candle_core::safetensors::load_buffer(&bytes, &Device::Cpu)
            .map_err(|e| AiError::unsupported(format!("The model file is not a safetensors file: {e}")))?;
        let net = Srvgg::from_tensors(&tensors, &device).map_err(|e| AiError::unsupported(format!("This is not Real-ESRGAN General v3: {e}")))?;
        Ok(LoadedSrvgg { net, device })
    }

    /// The device it runs on.
    pub fn device(&self) -> &Device {
        &self.device
    }

    /// Upscales one RGB8 picture (`w × h × 3` bytes) by the model's scale, on this model's device.
    pub fn upscale_rgb(&self, rgb: &[u8], w: u32, h: u32) -> Result<Vec<u8>, AiError> {
        let (wu, hu) = (w as usize, h as usize);
        if rgb.len() != wu * hu * 3 || w == 0 || h == 0 {
            return Err(AiError::invalid("The picture's size and its pixels do not match."));
        }
        let fail = |e: candle_core::Error| AiError::unsupported(format!("The model could not run: {e}"));
        let x = Tensor::from_vec(rgb.to_vec(), (hu, wu, 3), &Device::Cpu)
            .and_then(|t| t.to_dtype(DType::F32))
            .and_then(|t| t.affine(1.0 / 255.0, 0.0))
            .and_then(|t| t.permute((2, 0, 1)))
            .and_then(|t| t.unsqueeze(0))
            .and_then(|t| t.to_device(&self.device))
            .map_err(fail)?;
        let y = self
            .net
            .forward(&x)
            .and_then(|t| t.clamp(0.0f32, 1.0f32))
            .and_then(|t| t.affine(255.0, 0.5))
            .and_then(|t| t.squeeze(0))
            .and_then(|t| t.permute((1, 2, 0)))
            .and_then(|t| t.to_device(&Device::Cpu))
            .and_then(|t| t.to_dtype(DType::U8))
            .and_then(|t| t.flatten_all())
            .and_then(|t| t.to_vec1::<u8>())
            .map_err(fail)?;
        Ok(y)
    }

    /// The network's scale.
    pub fn scale(&self) -> u32 {
        self.net.scale as u32
    }

    /// The parameter count.
    pub fn parameters(&self) -> usize {
        self.net.parameters()
    }
}

impl LoadedModel for LoadedSrvgg {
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
