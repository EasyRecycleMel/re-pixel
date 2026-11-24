//! The adapter end to end with the real model, when its checkpoint is in `models/cache/` (or `REPIXEL_MODELS_DIR`):
//! installing it through the shared tool desk makes the role ready, and a tile run as a job of the shared client
//! gives what the runner gives directly. Skips with a reason when the file is missing; `REPIXEL_MODELS_REQUIRED=1`
//! makes that a failure.

use repixel_inference::{Inference, TilePoll, UpscaleStatus};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn checkpoint() -> Option<PathBuf> {
    let dir = std::env::var_os("REPIXEL_MODELS_DIR").map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models/cache"), PathBuf::from);
    let path = dir.join("realesr-general-x4v3-pth/realesr-general-x4v3.pth");
    if path.is_file() {
        return Some(path);
    }
    assert_ne!(std::env::var("REPIXEL_MODELS_REQUIRED").as_deref(), Ok("1"), "{} is required but missing", path.display());
    eprintln!("skipped: {} is not there (see docs/model-integration.md)", path.display());
    None
}

fn wait(mut job: repixel_inference::TileJob) -> TilePoll {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        match job.poll() {
            TilePoll::Running(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            other => return other,
        }
    }
}

#[test]
fn an_installed_checkpoint_makes_the_role_ready_and_runs_tiles() {
    let Some(pth) = checkpoint() else { return };
    let dir = tempfile::tempdir().unwrap();
    let inference = Inference::with_store(dir.path().join("connections.json")).unwrap();
    let installed = inference.install_upscaler(&pth).unwrap();
    assert!(installed.bound, "an empty store binds the role to the new model");
    assert!(installed.weights.starts_with(dir.path()), "weights go beside the store given");
    let UpscaleStatus::Ready { model, .. } = inference.upscale_status() else { panic!("{:?}", inference.upscale_status()) };
    assert!(model.contains("Real-ESRGAN"), "{model}");

    let (w, h) = (24u32, 16u32);
    let rgb: Vec<u8> = (0..w * h * 3).map(|i| (i * 37 % 251) as u8).collect();
    let TilePoll::Done { rgb: out, width, height } = wait(inference.start_tile(rgb.clone(), w, h).unwrap()) else { panic!("the tile did not finish") };
    assert_eq!((width, height), (w * 4, h * 4));
    let direct = repixel_upscale_candle::LoadedSrvgg::load(&installed.weights, repixel_upscale_candle::device()).unwrap().upscale_rgb(&rgb, w, h).unwrap();
    let worst = out.iter().zip(&direct).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(worst <= 1, "the client's job and a direct run agree (largest difference {worst})");

    // Installing again keeps the binding and the file.
    let again = inference.install_upscaler(&pth).unwrap();
    assert!(!again.bound, "a role already bound is left as it is");
}

#[test]
fn a_cancelled_tile_reports_cancelled_or_finishes_first() {
    let Some(pth) = checkpoint() else { return };
    let dir = tempfile::tempdir().unwrap();
    let inference = Inference::with_store(dir.path().join("connections.json")).unwrap();
    inference.install_upscaler(&pth).unwrap();
    let job = inference.start_tile(vec![128; 512 * 512 * 3], 512, 512).unwrap();
    job.cancel();
    assert!(matches!(wait(job), TilePoll::Cancelled | TilePoll::Done { .. }));
}

#[test]
fn tiles_over_the_limit_are_refused_before_they_start() {
    let dir = tempfile::tempdir().unwrap();
    let inference = Inference::with_store(dir.path().join("connections.json")).unwrap();
    assert!(inference.start_tile(vec![0; 3], 2048, 2048).is_err());
}
