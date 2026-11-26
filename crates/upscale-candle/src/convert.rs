//! The publisher's PyTorch checkpoint to safetensors, once, on the user's computer.
//!
//! Real-ESRGAN publishes its weights as `.pth` files: a zip of a Python pickle and raw tensor data. RePixel never
//! loads a pickle when it runs a model. This converter reads one with Candle's pickle reader, which interprets the
//! pickle's data opcodes to find the tensors and never executes code, checks that the tensors form this network, and
//! writes them as safetensors (plain arrays with a JSON header). The running app reads only the safetensors file.
//!
//! GFPGAN's weights use PyTorch's older layout instead of the zip, as the file itself shows: five pickles in a row (a
//! magic number, the format version, the writer's byte order and type sizes, the object, the list of storage keys),
//! then each storage in that list's order as an 8-byte little-endian element count and the raw elements. The same
//! pickle reader interprets the pickles; [`face_pth_to_safetensors`] reads the storages by those counts, checking every
//! tensor's offset, shape and stride against its storage before copying a byte.

use crate::net::{ShapeError, Srvgg};
use candle_core::pickle::{Object, Stack};
use candle_core::{Device, Tensor};
use std::collections::HashMap;
use std::io::{BufRead, Cursor};
use std::path::Path;
use thiserror::Error;

/// The largest checkpoint the converter reads: the compact models are about 5 MB.
const MAX_PTH_BYTES: u64 = 128 << 20;
/// The largest face-restoration checkpoint it reads: GFPGAN v1.4 is 349 MB.
const MAX_FACE_PTH_BYTES: u64 = 512 << 20;
/// The first pickle of the older layout, whole: protocol 2, then the format's 10-byte magic number, then STOP.
const LEGACY_MAGIC: [u8; 15] = [0x80, 0x02, 0x8a, 0x0a, 0x6c, 0xfc, 0x9c, 0x46, 0xf9, 0x20, 0x6a, 0xa8, 0x50, 0x19, 0x2e];
/// The format version the older layout's second pickle holds.
const LEGACY_VERSION: i64 = 1001;

/// Why a checkpoint was not converted.
#[derive(Debug, Error)]
pub enum ConvertError {
    #[error("the file could not be read: {0}")]
    Read(String),
    #[error("the file is {0} bytes, far larger than this model")]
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

/// Converts a face restorer's checkpoint at `pth` (GFPGAN's: the older PyTorch layout, or the zip one) into `out`
/// (safetensors) with the tensors under `params_ema` (or `params`), names as published without that prefix. The network
/// is not checked here: the runner checks every name and shape when it loads the file. Returns how many tensors were
/// written. `out` is replaced only once the whole file is written.
pub fn face_pth_to_safetensors(pth: &Path, out: &Path) -> Result<usize, ConvertError> {
    let len = std::fs::metadata(pth).map_err(|e| ConvertError::Read(e.kind().to_string()))?.len();
    if len > MAX_FACE_PTH_BYTES {
        return Err(ConvertError::TooLarge(len));
    }
    let bytes = std::fs::read(pth).map_err(|e| ConvertError::Read(e.kind().to_string()))?;
    let map: HashMap<String, Tensor> = if bytes.starts_with(&LEGACY_MAGIC) {
        // Candle's reader is not written for hostile input everywhere; a panic inside it is an unreadable file.
        std::panic::catch_unwind(|| read_legacy(&bytes)).map_err(|_| ConvertError::Pickle("the checkpoint's pickle could not be read".to_owned()))??
    } else {
        ["params_ema", "params"]
            .iter()
            .find_map(|key| candle_core::pickle::read_all_with_key(pth, Some(key)).ok().filter(|t| !t.is_empty()))
            .map_or_else(|| candle_core::pickle::read_all(pth).map_err(|e| ConvertError::Pickle(e.to_string())), Ok)?
            .into_iter()
            .collect()
    };
    if map.is_empty() {
        return Err(ConvertError::Pickle("the checkpoint holds no tensors".to_owned()));
    }
    let tmp = out.with_extension("safetensors.partial");
    candle_core::safetensors::save(&map, &tmp).map_err(|e| ConvertError::Write(e.to_string()))?;
    std::fs::rename(&tmp, out).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        ConvertError::Write(e.kind().to_string())
    })?;
    Ok(map.len())
}

fn pickle_error(what: &str) -> ConvertError {
    ConvertError::Pickle(what.to_owned())
}

/// One pickle from `r`, interpreted (never executed).
fn read_pickle(r: &mut Cursor<&[u8]>) -> Result<Object, ConvertError> {
    let mut stack = Stack::empty();
    stack.read_loop(r).map_err(|e| ConvertError::Pickle(e.to_string()))?;
    stack.finalize().map_err(|e| ConvertError::Pickle(e.to_string()))
}

/// A tensor the object pickle names: which storage, where in it, and its shape and strides.
struct LegacyTensor {
    storage: String,
    offset: usize,
    shape: Vec<usize>,
    stride: Vec<usize>,
}

/// Reads a tensor rebuilt by `torch._utils._rebuild_tensor_v2(storage, offset, size, stride, …)` whose storage is a
/// persistent id `("storage", torch.FloatStorage, key, location, size)`. Anything else is not a tensor of 32-bit floats.
fn legacy_tensor(value: Object) -> Result<LegacyTensor, ConvertError> {
    let (callable, args) = value.reduce().map_err(|_| pickle_error("a value is not a tensor"))?;
    match callable {
        Object::Class { module_name, class_name } if module_name == "torch._utils" && class_name == "_rebuild_tensor_v2" => {}
        _ => return Err(pickle_error("a value is not a plain tensor")),
    }
    let mut args = args.tuple().map_err(|_| pickle_error("a tensor's arguments are not a tuple"))?.into_iter();
    let (Some(storage), Some(offset), Some(shape), Some(stride)) = (args.next(), args.next(), args.next(), args.next()) else {
        return Err(pickle_error("a tensor has too few arguments"));
    };
    let id = storage.persistent_load().map_err(|_| pickle_error("a tensor's storage is not a saved storage"))?;
    let mut id = id.tuple().map_err(|_| pickle_error("a storage id is not a tuple"))?.into_iter();
    let (Some(kind), Some(class), Some(key)) = (id.next(), id.next(), id.next()) else {
        return Err(pickle_error("a storage id is too short"));
    };
    if kind != Object::Unicode("storage".to_owned()) {
        return Err(pickle_error("a tensor's storage is not a saved storage"));
    }
    match class {
        Object::Class { module_name, class_name } if module_name == "torch" && class_name == "FloatStorage" => {}
        _ => return Err(pickle_error("only tensors of 32-bit floats are read")),
    }
    let key = key.unicode().map_err(|_| pickle_error("a storage key is not text"))?;
    let index = |o: Object| o.int_or_long().ok().and_then(|v| usize::try_from(v).ok());
    let list = |o: Object| -> Option<Vec<usize>> { o.tuple().ok()?.into_iter().map(index).collect() };
    let offset = index(offset).ok_or_else(|| pickle_error("a tensor's offset is not a count"))?;
    let shape = list(shape).ok_or_else(|| pickle_error("a tensor's shape is not a list of counts"))?;
    let stride = list(stride).ok_or_else(|| pickle_error("a tensor's strides are not a list of counts"))?;
    Ok(LegacyTensor { storage: key, offset, shape, stride })
}

/// The tensors of an older-layout checkpoint, under `params_ema` (or `params`, or the top level).
fn read_legacy(bytes: &[u8]) -> Result<HashMap<String, Tensor>, ConvertError> {
    let mut r = Cursor::new(bytes);
    r.consume(LEGACY_MAGIC.len());
    if read_pickle(&mut r)?.int_or_long().ok() != Some(LEGACY_VERSION) {
        return Err(pickle_error("the file's format version is not one this converter reads"));
    }
    let info = read_pickle(&mut r)?.dict().map_err(|_| pickle_error("the file's system information is not a dictionary"))?;
    if !info.contains(&(Object::Unicode("little_endian".to_owned()), Object::Bool(true))) {
        return Err(pickle_error("the file was written on a big-endian computer"));
    }
    let object = read_pickle(&mut r)?.dict().map_err(|_| pickle_error("the checkpoint is not a dictionary"))?;
    let keys = match read_pickle(&mut r)? {
        Object::List(keys) => {
            keys.into_iter().map(Object::unicode).collect::<Result<Vec<String>, Object>>().map_err(|_| pickle_error("a storage key is not text"))?
        }
        _ => return Err(pickle_error("the storage keys are not a list")),
    };
    // Each storage: its element count, then its 32-bit floats.
    let mut position = usize::try_from(r.position()).map_err(|_| pickle_error("the file is too large"))?;
    let mut storages: HashMap<String, &[u8]> = HashMap::new();
    for key in keys {
        let count = bytes
            .get(position..position + 8)
            .and_then(|b| b.try_into().ok())
            .map(u64::from_le_bytes)
            .ok_or_else(|| pickle_error("the file ends inside a storage"))?;
        let len = usize::try_from(count).ok().and_then(|n| n.checked_mul(4)).ok_or_else(|| pickle_error("a storage is too large"))?;
        let start = position + 8;
        let data = start.checked_add(len).and_then(|end| bytes.get(start..end)).ok_or_else(|| pickle_error("the file ends inside a storage"))?;
        storages.insert(key, data);
        position = start + len;
    }
    // The state dictionary: under params_ema, params, or at the top.
    let entries = ["params_ema", "params"]
        .iter()
        .find_map(|name| object.iter().find(|(k, _)| *k == Object::Unicode((*name).to_owned())).map(|(_, v)| v.clone()))
        .map_or(Ok(object.clone()), |v| v.dict().map_err(|_| pickle_error("the weights are not a dictionary")))?;
    let mut map = HashMap::new();
    for (name, value) in entries {
        // Entries that are not rebuilt objects (the dictionary's own `_metadata`) are not weights.
        let (Ok(name), Object::Reduce { .. }) = (name.unicode(), &value) else { continue };
        let t = legacy_tensor(value)?;
        let storage = storages.get(&t.storage).ok_or_else(|| pickle_error("a tensor names a storage the file does not have"))?;
        let count = t.shape.iter().try_fold(1usize, |n, d| n.checked_mul(*d)).ok_or_else(|| pickle_error("a tensor is too large"))?;
        // Only plain row-major tensors: each stride is the product of the sizes after it.
        let mut expected = 1usize;
        for (size, stride) in t.shape.iter().zip(&t.stride).rev() {
            if *size > 1 && *stride != expected {
                return Err(pickle_error("a tensor is not stored in plain row-major order"));
            }
            expected = expected.checked_mul(*size).ok_or_else(|| pickle_error("a tensor is too large"))?;
        }
        if t.stride.len() != t.shape.len() {
            return Err(pickle_error("a tensor's strides do not match its shape"));
        }
        let start = t.offset.checked_mul(4).ok_or_else(|| pickle_error("a tensor's offset is too large"))?;
        let raw = count
            .checked_mul(4)
            .and_then(|n| start.checked_add(n))
            .and_then(|end| storage.get(start..end))
            .ok_or_else(|| pickle_error("a tensor runs past its storage"))?;
        let values: Vec<f32> = raw.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        let tensor = Tensor::from_vec(values, t.shape.as_slice(), &Device::Cpu).map_err(|e| ConvertError::Pickle(e.to_string()))?;
        map.insert(name, tensor);
    }
    Ok(map)
}
