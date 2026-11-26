//! The runner against the shared engine contract (synthetic weights), and against the real model when its files are
//! in `models/cache/` (or `REPIXEL_MODELS_DIR`): conversion, CPU and Metal, tiling, and an ONNX export of the same
//! weights run by an independent runtime (rten). Real-model tests skip with a reason when the files are missing;
//! `REPIXEL_MODELS_REQUIRED=1` makes that a failure.

use candle_core::{Device, Tensor};
use craft::image_codecs::{ChannelLayout, EncodeOptions, Format, Image, encode};
use craft_ai_core::{CapabilityId, ErrorKind, InputRole, Payload, Request};
use craft_ai_engine::testing::check_runner_paced;
use repixel_upscale_candle::{LoadedSrvgg, RECEPTIVE_RADIUS, SrvggRunner, face_pth_to_safetensors, pth_to_safetensors};
use rten_tensor::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A small network of the right shape: 4 features, 1 hidden convolution, scale 4.
fn synthetic_weights(dir: &Path) -> PathBuf {
    let d = Device::Cpu;
    let mut map: HashMap<String, Tensor> = HashMap::new();
    let conv = |map: &mut HashMap<String, Tensor>, i: usize, out: usize, input: usize| {
        map.insert(format!("body.{i}.weight"), Tensor::full(0.01f32, (out, input, 3, 3), &d).unwrap());
        map.insert(format!("body.{i}.bias"), Tensor::full(0.0f32, out, &d).unwrap());
    };
    conv(&mut map, 0, 4, 3);
    map.insert("body.1.weight".into(), Tensor::full(0.25f32, 4, &d).unwrap());
    conv(&mut map, 2, 4, 4);
    map.insert("body.3.weight".into(), Tensor::full(0.25f32, 4, &d).unwrap());
    conv(&mut map, 4, 48, 4);
    let path = dir.join("synthetic.safetensors");
    candle_core::safetensors::save(&map, &path).unwrap();
    path
}

fn picture(w: u32, h: u32) -> Vec<u8> {
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let ring = (((x as f32 - w as f32 / 2.0).powi(2) + (y as f32 - h as f32 / 2.0).powi(2)).sqrt() / 3.0) as u32 % 2;
            rgb.extend_from_slice(&[(x * 255 / w.max(1)) as u8, (y * 255 / h.max(1)) as u8, if ring == 0 { 230 } else { 40 }]);
        }
    }
    rgb
}

fn png(rgb: Vec<u8>, w: u32, h: u32) -> Vec<u8> {
    encode(&Image::from_u8(w, h, ChannelLayout::Rgb, rgb).unwrap(), Format::Png, &EncodeOptions::default()).unwrap()
}

#[test]
fn the_runner_passes_the_shared_engine_conformance_suite() {
    let dir = tempfile::tempdir().unwrap();
    let weights = synthetic_weights(dir.path());
    let capability = CapabilityId::parse("image.upscale").unwrap();
    let good = Request::new(capability.clone()).with_input(InputRole::Source, Payload::inline("image/png", png(picture(8, 6), 8, 6)).unwrap());
    let bad = Request::new(capability);
    // A real device (the first Metal run compiles its kernels) can take longer than the suite's default 3 seconds:
    // 50 ms between its thousand polls allows 50.
    check_runner_paced(Arc::new(SrvggRunner::new().unwrap()), &weights, &good, &bad, ErrorKind::InvalidRequest, std::time::Duration::from_millis(50)).unwrap();
}

#[test]
fn files_that_are_not_this_network_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let junk = dir.path().join("junk.safetensors");
    std::fs::write(&junk, b"not safetensors").unwrap();
    assert!(LoadedSrvgg::load(&junk, Device::Cpu).is_err());
    let pth = dir.path().join("junk.pth");
    std::fs::write(&pth, b"PK not a checkpoint").unwrap();
    assert!(pth_to_safetensors(&pth, &dir.path().join("out.safetensors")).is_err());
    assert!(!dir.path().join("out.safetensors").exists(), "a failed conversion leaves no file");
}

/// Hostile input for the older checkpoint layout (GFPGAN's): cuts of a real checkpoint's head, and its head with bytes
/// changed, are errors (the head alone never holds every storage), never panics, and leave no file. Uses the real
/// checkpoint when it is cached; the layout's bare magic number otherwise.
#[test]
fn damaged_face_checkpoints_are_refused_without_a_panic() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.safetensors");
    let magic: &[u8] = &[0x80, 0x02, 0x8a, 0x0a, 0x6c, 0xfc, 0x9c, 0x46, 0xf9, 0x20, 0x6a, 0xa8, 0x50, 0x19, 0x2e];
    let head = match real("gfpgan-v1.4-pth/GFPGANv1.4.pth") {
        // The pickles and the first storages.
        Some(path) => std::fs::read(path).unwrap().into_iter().take(70_000).collect::<Vec<u8>>(),
        None => magic.to_vec(),
    };
    let mut cases: Vec<Vec<u8>> = (0..head.len()).step_by(997).map(|n| head[..n].to_vec()).collect();
    for at in (magic.len()..head.len()).step_by(1009) {
        let mut changed = head.clone();
        changed[at] ^= 0x5a;
        cases.push(changed);
    }
    cases.push([magic, b"garbage".as_slice()].concat());
    for (i, bytes) in cases.iter().enumerate() {
        let pth = dir.path().join(format!("case-{i}.pth"));
        std::fs::write(&pth, bytes).unwrap();
        assert!(face_pth_to_safetensors(&pth, &out).is_err(), "case {i} of {} bytes", bytes.len());
        assert!(!out.exists(), "a failed conversion leaves no file");
    }
}

#[test]
fn a_tile_shared_between_devices_is_one_run() {
    // Two lanes on the processor give the same numbers as one, so any difference is the split's: a part without
    // its context rows, or a part stitched in the wrong place. The second run uses the measured shares.
    let dir = tempfile::tempdir().unwrap();
    let weights = synthetic_weights(dir.path());
    let (w, h) = (24, 70);
    let rgb = picture(w, h);
    let one = LoadedSrvgg::load(&weights, Device::Cpu).unwrap().upscale_rgb(&rgb, w, h).unwrap();
    let shared = LoadedSrvgg::load_on(&weights, &[Device::Cpu, Device::Cpu]).unwrap();
    for _ in 0..2 {
        assert_eq!(shared.upscale_rgb(&rgb, w, h).unwrap(), one);
    }
    // Too few rows to share: run whole on one device, still the same picture.
    assert_eq!(
        shared.upscale_rgb(&rgb[..(w * 10 * 3) as usize], w, 10).unwrap(),
        LoadedSrvgg::load(&weights, Device::Cpu).unwrap().upscale_rgb(&rgb[..(w * 10 * 3) as usize], w, 10).unwrap()
    );
}

/// The real model's files, or `None` (with a printed reason) when they are not there.
fn real(name: &str) -> Option<PathBuf> {
    let dir = std::env::var_os("REPIXEL_MODELS_DIR").map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models/cache"), PathBuf::from);
    let path = dir.join(name);
    if path.is_file() {
        return Some(path);
    }
    assert_ne!(std::env::var("REPIXEL_MODELS_REQUIRED").as_deref(), Ok("1"), "{} is required but missing", path.display());
    eprintln!("skipped: {} is not there (see docs/model-support.md)", path.display());
    None
}

/// The publisher's checkpoint converted once per test binary run.
fn converted() -> Option<(tempfile::TempDir, PathBuf)> {
    let pth = real("realesr-general-x4v3-pth/realesr-general-x4v3.pth")?;
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("realesr-general-x4v3.safetensors");
    let report = pth_to_safetensors(&pth, &out).unwrap();
    assert_eq!(report.scale, 4);
    assert_eq!(report.tensors, 101, "34 convolutions with bias and 33 PReLUs");
    Some((dir, out))
}

fn max_diff(a: &[u8], b: &[u8]) -> u8 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0)
}

#[test]
fn the_real_model_matches_an_independent_onnx_runtime() {
    let Some((_dir, weights)) = converted() else { return };
    let Some(onnx) = real("realesr-general-x4v3-onnx/realesr-general-x4v3.onnx") else { return };
    let (w, h) = (40, 32);
    let rgb = picture(w, h);
    let ours = LoadedSrvgg::load(&weights, Device::Cpu).unwrap().upscale_rgb(&rgb, w, h).unwrap();

    let model = rten::Model::load_file(&onnx).unwrap();
    let planar: Vec<f32> = (0..3).flat_map(|c| rgb.iter().skip(c).step_by(3).map(|v| f32::from(*v) / 255.0).collect::<Vec<_>>()).collect();
    let input = rten_tensor::NdTensor::from_data([1, 3, h as usize, w as usize], planar);
    let output: rten_tensor::NdTensor<f32, 4> = model.run_one(input.view().into(), None).unwrap().try_into().unwrap();
    assert_eq!(output.shape(), [1, 3, h as usize * 4, w as usize * 4]);
    let (ow, oh) = (w as usize * 4, h as usize * 4);
    let mut theirs = vec![0u8; ow * oh * 3];
    for c in 0..3 {
        for y in 0..oh {
            for x in 0..ow {
                let v = output[[0, c, y, x]].clamp(0.0, 1.0) * 255.0 + 0.5;
                theirs[(y * ow + x) * 3 + c] = v as u8;
            }
        }
    }
    let diff = max_diff(&ours, &theirs);
    eprintln!("largest difference from rten on the ONNX export: {diff}/255");
    assert!(diff <= 1, "our network differs from the ONNX export by {diff}/255");
}

#[test]
fn the_real_model_agrees_on_metal_and_the_processor() {
    let Some((_dir, weights)) = converted() else { return };
    let device = repixel_upscale_candle::device();
    if !device.is_metal() {
        eprintln!("skipped: no Metal device on this computer");
        return;
    }
    let (w, h) = (64, 48);
    let rgb = picture(w, h);
    let cpu = LoadedSrvgg::load(&weights, Device::Cpu).unwrap().upscale_rgb(&rgb, w, h).unwrap();
    let gpu = LoadedSrvgg::load(&weights, device).unwrap().upscale_rgb(&rgb, w, h).unwrap();
    let diff = max_diff(&cpu, &gpu);
    eprintln!("largest difference Metal vs processor: {diff}/255");
    assert!(diff <= 1);
}

#[test]
fn the_real_model_shared_by_metal_and_the_processor_matches_one_device() {
    let Some((_dir, weights)) = converted() else { return };
    let device = repixel_upscale_candle::device();
    if !device.is_metal() {
        eprintln!("skipped: no Metal device on this computer");
        return;
    }
    let (w, h) = (48, 120);
    let rgb = picture(w, h);
    let cpu = LoadedSrvgg::load(&weights, Device::Cpu).unwrap().upscale_rgb(&rgb, w, h).unwrap();
    let both = LoadedSrvgg::load_on(&weights, &[device, Device::Cpu]).unwrap().upscale_rgb(&rgb, w, h).unwrap();
    let diff = max_diff(&cpu, &both);
    eprintln!("largest difference Metal and processor together vs processor alone: {diff}/255");
    assert!(diff <= 1);
}

#[test]
fn tiles_with_the_receptive_radius_reproduce_the_whole_picture() {
    let Some((_dir, weights)) = converted() else { return };
    let model = LoadedSrvgg::load(&weights, Device::Cpu).unwrap();
    let (w, h) = (100, 70);
    let rgb = picture(w, h);
    let whole = model.upscale_rgb(&rgb, w, h).unwrap();
    let mut tiled = vec![0u8; whole.len()];
    for tile in repixel_tiling::plan(w, h, 40, RECEPTIVE_RADIUS).unwrap() {
        let input = repixel_tiling::extract(&rgb, w, h, 3, tile.input).unwrap();
        let output = model.upscale_rgb(&input, tile.input.w, tile.input.h).unwrap();
        repixel_tiling::place(&mut tiled, w, h, 3, 4, &tile, &output).unwrap();
    }
    let diff = max_diff(&whole, &tiled);
    eprintln!("largest difference tiled vs whole: {diff}/255");
    assert!(diff <= 1, "seams: {diff}/255");
}
