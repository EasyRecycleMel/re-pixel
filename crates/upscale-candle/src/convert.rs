//! The publisher's PyTorch checkpoint to safetensors, once, on the user's computer.
//!
//! Real-ESRGAN publishes its weights as `.pth` files: a zip of a Python pickle and raw tensor data. RePixel never
//! loads a pickle when it runs a model. This converter reads one with Candle's pickle reader, which interprets the
//! pickle's data opcodes to find the tensors and never executes code, checks that the tensors form this network, and
//! writes them as safetensors (plain arrays with a JSON header). The running app reads only the safetensors file.

use crate::net::{ShapeError, Srvgg};
use candle_core::{Device, Tensor};
use std::collections::HashMap;
use std::path::Path;
use thiserror::Error;

/// The largest checkpoint the converter reads: the compact models are about 5 MB.
const MAX_PTH_BYTES: u64 = 128 << 20;

/// Why a checkpoint was not converted.
#[derive(Debug, Error)]
pub enum ConvertError {
    #[error("the file could not be read: {0}")]
    Read(String),
    #[error("the file is {0} bytes; a compact upscaler is far smaller")]
    TooLarge(u64),
    #[error("not a PyTorch checkpoint this converter reads: {0}")]
    Pickle(String),
    #[error("the checkpoint is not Real-ESRGAN's compact network: {0}")]
    Shape(#[from] ShapeError),
    #[error("the converted file could not be written: {0}")]
    Write(String),
}

/// What a conversion produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converted {
    /// The tensors written.
    pub tensors: usize,
    /// The network's scale.
    pub scale: usize,
}

/// Converts the checkpoint at `pth` into `out` (safetensors), replacing `out` only once the whole file is written.
pub fn pth_to_safetensors(pth: &Path, out: &Path) -> Result<Converted, ConvertError> {
    let len = std::fs::metadata(pth).map_err(|e| ConvertError::Read(e.kind().to_string()))?.len();
    if len > MAX_PTH_BYTES {
        return Err(ConvertError::TooLarge(len));
    }
    // Real-ESRGAN keeps the weights under "params" (or "params_ema"); a bare state dict has neither.
    let tensors = ["params_ema", "params"]
        .iter()
        .find_map(|key| candle_core::pickle::read_all_with_key(pth, Some(key)).ok().filter(|t| !t.is_empty()))
        .map_or_else(|| candle_core::pickle::read_all(pth).map_err(|e| ConvertError::Pickle(e.to_string())), Ok)?;
    let map: HashMap<String, Tensor> = tensors.into_iter().collect();
    let net = Srvgg::from_tensors(&map, &Device::Cpu)?;
    let tmp = out.with_extension("safetensors.partial");
    candle_core::safetensors::save(&map, &tmp).map_err(|e| ConvertError::Write(e.to_string()))?;
    std::fs::rename(&tmp, out).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        ConvertError::Write(e.kind().to_string())
    })?;
    Ok(Converted { tensors: map.len(), scale: net.scale })
}
