//! The upscale pipeline (L3): a whole picture in, the enlarged picture out.
//!
//! 1. The picture is cut into overlapped tiles (`repixel-tiling`), each small enough for the model and carrying the
//!    model's receptive radius of real context, so the kept parts join without seams or blending.
//! 2. Each tile runs through a [`TileRunner`] — the shared AI client in the app ([`Inference`]), a stand-in in
//!    tests — one at a time, with progress after each and a cancel check while it runs.
//! 3. The kept parts are placed at the model's scale; the model's output is then resampled to the size asked for
//!    when that differs (Lanczos, from craft-develop), and alpha, which the model does not see, is enlarged from
//!    the source and put back.

#![forbid(unsafe_code)]
// No panic path in production code: malformed input reports an error (Craft house rules).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use craft::develop::raster::Image as Plane;
use craft::develop::raster::resample::{Filter, resize};
use repixel_core::{CoreError, Dimensions, NativeScale, ScalePlan, ScaleRequest};
pub use repixel_inference::TilePoll;
use repixel_inference::{Inference, TileJob, UpscaleStatus};
use repixel_tiling::TileError;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use thiserror::Error;

/// The largest tile core, in pixels per edge. Larger cores waste less on overlapping context; this keeps one
/// tile's activations within a modest GPU budget.
pub const MAX_CORE: u32 = 512;

/// How long to wait between polls of a running tile.
const POLL: Duration = Duration::from_millis(4);

/// Runs one tile of an image-to-image model.
pub trait TileRunner: Send + Sync {
    /// The model's name when it can run, or a sentence saying why it cannot.
    fn ready(&self) -> Result<String, String>;
    /// The context, in pixels, a tile needs around the part it keeps (the model's receptive radius).
    fn context(&self) -> u32;
    /// The largest tile the model takes, in pixels, context included.
    fn max_tile_pixels(&self) -> u64;
    /// Starts `w × h` RGB8 pixels.
    fn start(&self, rgb: Vec<u8>, w: u32, h: u32) -> Result<Box<dyn RunningTile>, String>;
}

/// A started tile.
pub trait RunningTile: Send {
    /// Where it stands.
    fn poll(&mut self) -> TilePoll;
    /// Asks it to stop.
    fn cancel(&self);
}

impl RunningTile for TileJob {
    fn poll(&mut self) -> TilePoll {
        TileJob::poll(self)
    }

    fn cancel(&self) {
        TileJob::cancel(self);
    }
}

impl TileRunner for Inference {
    fn ready(&self) -> Result<String, String> {
        match self.upscale_status() {
            UpscaleStatus::Ready { model, .. } => Ok(model),
            UpscaleStatus::Unavailable { reason } => Err(reason),
        }
    }

    fn context(&self) -> u32 {
        self.tile_context()
    }

    fn max_tile_pixels(&self) -> u64 {
        repixel_inference::MAX_TILE_PIXELS
    }

    fn start(&self, rgb: Vec<u8>, w: u32, h: u32) -> Result<Box<dyn RunningTile>, String> {
        self.start_tile(rgb, w, h).map(|job| Box::new(job) as Box<dyn RunningTile>).map_err(|e| e.to_string())
    }
}

/// A picture to enlarge: interleaved RGBA8, sRGB.
#[derive(Debug, Clone, Copy)]
pub struct Picture<'a> {
    pub dimensions: Dimensions,
    pub rgba: &'a [u8],
}

/// The enlarged picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Enhanced {
    /// Its size: the plan's target.
    pub dimensions: Dimensions,
    /// Interleaved RGBA8, sRGB.
    pub rgba: Vec<u8>,
    /// How the size asked for was reached.
    pub plan: ScalePlan,
    /// The model's name.
    pub model: String,
    /// How many tiles ran.
    pub tiles: u32,
}

/// Why a picture was not enlarged.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EnhanceError {
    /// No model can run; the runner's reason.
    #[error("{0}")]
    NotReady(String),
    /// Stopped on request.
    #[error("cancelled")]
    Cancelled,
    /// The model failed or gave something unusable.
    #[error("the model failed: {0}")]
    Model(String),
    /// The picture or the request is not valid.
    #[error("{0}")]
    Invalid(String),
}

impl From<CoreError> for EnhanceError {
    fn from(e: CoreError) -> Self {
        EnhanceError::Invalid(e.to_string())
    }
}

impl From<TileError> for EnhanceError {
    fn from(e: TileError) -> Self {
        EnhanceError::Invalid(e.to_string())
    }
}

/// Enlarges `picture` to the size `request` gives it. `progress(done, total)` is called with tiles done, first
/// with none; `cancel` is read before each tile and while one runs.
pub fn upscale(
    runner: &dyn TileRunner,
    picture: Picture<'_>,
    request: ScaleRequest,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u32, u32),
) -> Result<Enhanced, EnhanceError> {
    let model = runner.ready().map_err(EnhanceError::NotReady)?;
    let (w, h) = (picture.dimensions.width(), picture.dimensions.height());
    let expected = repixel_tiling::buffer_len(w, h, 4)?;
    if picture.rgba.len() != expected {
        return Err(EnhanceError::Invalid(format!("{} bytes of pixels for a {} picture", picture.rgba.len(), picture.dimensions)));
    }
    // A request the source cannot take is refused before any model work.
    let _ = request.target_for(picture.dimensions)?;
    let context = runner.context();
    let core = tile_core(runner.max_tile_pixels(), context)?;
    let rgb: Vec<u8> = picture.rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    // One input size per picture: a GPU route tunes its kernels per size, once.
    let tiles = repixel_tiling::plan_uniform(w, h, core + 2 * context, context)?;
    let total = u32::try_from(tiles.len()).map_err(|_| EnhanceError::Invalid("too many tiles".to_owned()))?;
    progress(0, total);
    let mut scale = None;
    let mut result = Vec::new();
    for (done, tile) in (1..).zip(&tiles) {
        if cancel.load(Ordering::Acquire) {
            return Err(EnhanceError::Cancelled);
        }
        let input = repixel_tiling::extract(&rgb, w, h, 3, tile.input)?;
        let job = runner.start(input, tile.input.w, tile.input.h).map_err(EnhanceError::Model)?;
        let (out, ow, oh) = finish(job, cancel)?;
        let s = tile_scale(tile.input.w, tile.input.h, ow, oh)?;
        if *scale.get_or_insert(s) != s {
            return Err(EnhanceError::Model("tiles came back at different scales".to_owned()));
        }
        if result.is_empty() {
            let (rw, rh) = (w.checked_mul(s).ok_or(TileError::TooLarge)?, h.checked_mul(s).ok_or(TileError::TooLarge)?);
            result = vec![0u8; repixel_tiling::buffer_len(rw, rh, 3)?];
        }
        repixel_tiling::place(&mut result, w, h, 3, s, tile, &out)?;
        progress(done, total);
    }
    let native = NativeScale::new(scale.unwrap_or(1))?;
    let plan = ScalePlan::new(picture.dimensions, request, native)?;
    let (mw, mh) = (plan.model_output.width() as usize, plan.model_output.height() as usize);
    let (tw, th) = (plan.target.width() as usize, plan.target.height() as usize);
    let rgb = if (mw, mh) == (tw, th) { result } else { resample(&result, 3, (mw, mh), (tw, th), Filter::Lanczos3) };
    drop(tiles);
    let alpha = translucent(picture.rgba).then(|| {
        let source: Vec<u8> = picture.rgba.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
        resample(&source, 1, (w as usize, h as usize), (tw, th), Filter::Mitchell)
    });
    let rgba = match alpha {
        Some(alpha) => rgb.as_chunks::<3>().0.iter().zip(&alpha).flat_map(|(p, a)| [p[0], p[1], p[2], *a]).collect(),
        None => rgb.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
    };
    Ok(Enhanced { dimensions: plan.target, rgba, plan, model, tiles: total })
}

/// The tile core edge for a model taking `max_pixels` with `context` around each core.
fn tile_core(max_pixels: u64, context: u32) -> Result<u32, EnhanceError> {
    let edge = u32::try_from(max_pixels.isqrt()).unwrap_or(u32::MAX);
    let core = edge.saturating_sub(context.saturating_mul(2)).min(MAX_CORE);
    if core < 16 {
        return Err(EnhanceError::Invalid("the model's tiles are too small for its own context".to_owned()));
    }
    Ok(core)
}

/// Waits for a tile, cancelling it when asked.
fn finish(mut job: Box<dyn RunningTile>, cancel: &AtomicBool) -> Result<(Vec<u8>, u32, u32), EnhanceError> {
    loop {
        if cancel.load(Ordering::Acquire) {
            job.cancel();
            return Err(EnhanceError::Cancelled);
        }
        match job.poll() {
            TilePoll::Running(_) => std::thread::sleep(POLL),
            TilePoll::Done { rgb, width, height } => return Ok((rgb, width, height)),
            TilePoll::Failed(e) => return Err(EnhanceError::Model(e)),
            TilePoll::Cancelled => return Err(EnhanceError::Cancelled),
        }
    }
}

/// The whole-number scale between a tile and the model's output for it.
fn tile_scale(w: u32, h: u32, ow: u32, oh: u32) -> Result<u32, EnhanceError> {
    let s = ow.checked_div(w).unwrap_or(0);
    if s == 0 || s > 8 || ow != w * s || oh != h.saturating_mul(s) {
        return Err(EnhanceError::Model(format!("a {w}×{h} tile came back {ow}×{oh}")));
    }
    Ok(s)
}

/// Whether any pixel is less than opaque.
fn translucent(rgba: &[u8]) -> bool {
    rgba.as_chunks::<4>().0.iter().any(|p| p[3] != 255)
}

/// Resamples interleaved 8-bit `channels` from `from` to `to`, one channel at a time (so only one channel's floats
/// are held at once).
fn resample(src: &[u8], channels: usize, from: (usize, usize), to: (usize, usize), filter: Filter) -> Vec<u8> {
    let mut out = vec![0u8; to.0 * to.1 * channels];
    for c in 0..channels {
        let plane = Plane { width: from.0, height: from.1, data: src.iter().skip(c).step_by(channels).map(|&v| f32::from(v)).collect() };
        let resized = resize(&plane, to.0, to.1, filter);
        for (pixel, v) in out.chunks_exact_mut(channels).zip(resized.data) {
            if let Some(slot) = pixel.get_mut(c) {
                *slot = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_cores_leave_room_for_context_and_refuse_too_little() {
        let core = tile_core(1024 * 1024, 34).unwrap();
        assert!(u64::from(core + 68).pow(2) <= 1024 * 1024);
        assert!(tile_core(40 * 40, 20).is_err());
    }

    #[test]
    fn outputs_of_the_wrong_shape_are_refused() {
        assert_eq!(tile_scale(10, 5, 40, 20), Ok(4));
        assert!(tile_scale(10, 5, 40, 21).is_err());
        assert!(tile_scale(10, 5, 5, 2).is_err());
    }
}
