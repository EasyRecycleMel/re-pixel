//! The Burn runner against the shared engine contract (synthetic weights) and against the Candle runner — itself
//! checked against an independent ONNX runtime — with the real model when its checkpoint is in `models/cache/`.
//! Tests that need a graphics card say so and pass on a computer without one; `REPIXEL_MODELS_REQUIRED=1` makes a
//! missing model file a failure.

use candle_core::{Device, Tensor};
use craft::image_codecs::{ChannelLayout, EncodeOptions, Format, Image, encode};
use craft_ai_core::{CapabilityId, ErrorKind, InputRole, Payload, Request};
use craft_ai_engine::testing::check_runner_paced;
use repixel_upscale_burn::{LoadedBurn, SrvggBurnRunner, graphics_card_answers};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn gpu() -> bool {
    let answers = graphics_card_answers();
    if !answers {
        eprintln!("skipped: no graphics card answers on this computer");
    }
    answers
}

/// A small network of the right shape: 4 features, 1 hidden convolution, scale 4.
fn synthetic_weights(dir: &Path) -> PathBuf {
    let d = Device::Cpu;
    let mut map: HashMap<String, Tensor> = HashMap::new();
    let conv = |map: &mut HashMap<String, Tensor>, i: usize, out: usize, input: usize| {
        map.insert(format!("body.{i}.weight"), Tensor::full(0.05f32, (out, input, 3, 3), &d).unwrap());
        map.insert(format!("body.{i}.bias"), Tensor::full(0.01f32, out, &d).unwrap());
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
    (0..w * h * 3).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8 / 2 + ((i / 3) % w) as u8).collect()
}

fn png(rgb: Vec<u8>, w: u32, h: u32) -> Vec<u8> {
    encode(&Image::from_u8(w, h, ChannelLayout::Rgb, rgb).unwrap(), Format::Png, &EncodeOptions::default()).unwrap()
}

fn max_diff(a: &[u8], b: &[u8]) -> u8 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0)
}

#[test]
fn the_runner_passes_the_shared_engine_conformance_suite() {
    if !gpu() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let weights = synthetic_weights(dir.path());
    let capability = CapabilityId::parse("image.upscale").unwrap();
    let good = Request::new(capability.clone()).with_input(InputRole::Source, Payload::inline("image/png", png(picture(8, 6), 8, 6)).unwrap());
    let bad = Request::new(capability);
    // The first run measures kernels (autotune) and compiles shaders: 50 ms between the suite's polls allows 50 s.
    check_runner_paced(Arc::new(SrvggBurnRunner::new().unwrap()), &weights, &good, &bad, ErrorKind::InvalidRequest, std::time::Duration::from_millis(50))
        .unwrap();
}

#[test]
fn synthetic_weights_give_what_candle_gives() {
    if !gpu() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let weights = synthetic_weights(dir.path());
    let (w, h) = (20, 14);
    let rgb = picture(w, h);
    let ours = LoadedBurn::load(&weights).unwrap().upscale_rgb(&rgb, w, h).unwrap();
    let candle = repixel_upscale_candle::LoadedSrvgg::load(&weights, Device::Cpu).unwrap().upscale_rgb(&rgb, w, h).unwrap();
    assert!(max_diff(&ours, &candle) <= 1, "the same network on two engines");
}

#[test]
fn files_that_are_not_this_network_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let junk = dir.path().join("junk.safetensors");
    std::fs::write(&junk, b"not safetensors").unwrap();
    assert!(LoadedBurn::load(&junk).is_err());
    if !gpu() {
        return;
    }
    let mut map: HashMap<String, Tensor> = HashMap::new();
    map.insert("body.0.weight".into(), Tensor::zeros((4, 1, 3, 3), candle_core::DType::F32, &Device::Cpu).unwrap());
    map.insert("body.0.bias".into(), Tensor::zeros(4, candle_core::DType::F32, &Device::Cpu).unwrap());
    let wrong = dir.path().join("wrong.safetensors");
    candle_core::safetensors::save(&map, &wrong).unwrap();
    let error = LoadedBurn::load(&wrong).err().expect("a network of another shape is refused");
    assert!(error.to_string().contains("not Real-ESRGAN"), "{error}");
}

/// The real model's safetensors, converted from the checkpoint in `models/cache/` by the Candle crate's converter.
fn real_weights() -> Option<(tempfile::TempDir, PathBuf)> {
    let dir = std::env::var_os("REPIXEL_MODELS_DIR").map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models/cache"), PathBuf::from);
    let pth = dir.join("realesr-general-x4v3-pth/realesr-general-x4v3.pth");
    if !pth.is_file() {
        assert_ne!(std::env::var("REPIXEL_MODELS_REQUIRED").as_deref(), Ok("1"), "{} is required but missing", pth.display());
        eprintln!("skipped: {} is not there", pth.display());
        return None;
    }
    let out = tempfile::tempdir().unwrap();
    let weights = out.path().join("realesr-general-x4v3.safetensors");
    repixel_upscale_candle::pth_to_safetensors(&pth, &weights).unwrap();
    Some((out, weights))
}

#[test]
fn the_real_model_matches_the_candle_runner() {
    let Some((_dir, weights)) = real_weights() else { return };
    if !gpu() {
        return;
    }
    let (w, h) = (64, 48);
    let rgb = picture(w, h);
    let ours = LoadedBurn::load(&weights).unwrap().upscale_rgb(&rgb, w, h).unwrap();
    let candle = repixel_upscale_candle::LoadedSrvgg::load(&weights, Device::Cpu).unwrap().upscale_rgb(&rgb, w, h).unwrap();
    let diff = max_diff(&ours, &candle);
    eprintln!("largest difference Burn (GPU) vs Candle (CPU): {diff}/255");
    assert!(diff <= 1);
}

#[test]
fn real_tiles_reproduce_the_whole_picture() {
    let Some((_dir, weights)) = real_weights() else { return };
    if !gpu() {
        return;
    }
    let model = LoadedBurn::load(&weights).unwrap();
    let (w, h) = (100, 70);
    let rgb = picture(w, h);
    let whole = model.upscale_rgb(&rgb, w, h).unwrap();
    let mut tiled = vec![0u8; whole.len()];
    for tile in repixel_tiling::plan(w, h, 40, 34).unwrap() {
        let input = repixel_tiling::extract(&rgb, w, h, 3, tile.input).unwrap();
        let output = model.upscale_rgb(&input, tile.input.w, tile.input.h).unwrap();
        repixel_tiling::place(&mut tiled, w, h, 3, 4, &tile, &output).unwrap();
    }
    let diff = max_diff(&whole, &tiled);
    eprintln!("largest difference tiled vs whole: {diff}/255");
    assert!(diff <= 1, "seams: {diff}/255");
}
