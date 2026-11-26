//! Face restoration after enlarging: each face of the source is found, cut out square and upright, restored by the
//! face tool, enlarged again by the upscaler when the enlarged picture shows it much larger than the restorer's
//! square, and put back with a soft edge, mixed with the enlarged picture by a strength.
//!
//! Faces are cut from the source, not from its enlargement: restorers learn from degraded faces, and the source holds
//! everything the enlargement knows about a face.

use crate::{Counter, EnhanceError, Enhanced, Pass, Picture, RunningTile, TileRunner, finish, run_pass, tile_window};
use repixel_faces::{Face, FaceFinder, Placement, cut, paste};
use repixel_inference::{FACE_SIDE, Inference, UpscaleStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// A face restored at [`FACE_SIDE`] is enlarged by the upscaler before it is put back when the enlarged picture shows
/// it more than this many times wider (pasting it bigger than this would soften it).
const ENLARGE_ABOVE: f32 = 1.25;

/// Finds and restores faces.
pub trait FaceRestorer: Send + Sync {
    /// The model's name when it can run, or a sentence saying why it cannot.
    fn ready(&self) -> Result<String, String>;
    /// The faces in a `w × h` RGB8 picture, largest first.
    fn find(&self, rgb: &[u8], w: u32, h: u32) -> Result<Vec<Face>, String>;
    /// Starts restoring one aligned [`FACE_SIDE`] square RGB8 face.
    fn start(&self, rgb: Vec<u8>) -> Result<Box<dyn RunningTile>, String>;
}

/// The face tool through the shared AI client, with the face finder beside its model.
pub struct ModelFaces {
    inference: Arc<Inference>,
    /// The finder, loaded on first use.
    finder: Mutex<Option<Arc<FaceFinder>>>,
}

impl ModelFaces {
    /// Faces restored by `inference`'s face tool.
    pub fn new(inference: Arc<Inference>) -> Self {
        ModelFaces { inference, finder: Mutex::new(None) }
    }

    fn finder(&self) -> Result<Arc<FaceFinder>, String> {
        let mut slot = self.finder.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(finder) = slot.as_ref() {
            return Ok(finder.clone());
        }
        let path = self.inference.face_detector().map_err(|e| e.to_string())?;
        let bytes = std::fs::read(&path).map_err(|e| format!("the face finder could not be read: {}", e.kind()))?;
        let finder = Arc::new(FaceFinder::new(&bytes).map_err(|e| e.to_string())?);
        *slot = Some(finder.clone());
        Ok(finder)
    }
}

impl FaceRestorer for ModelFaces {
    fn ready(&self) -> Result<String, String> {
        match self.inference.face_status() {
            UpscaleStatus::Ready { model, .. } => Ok(model),
            UpscaleStatus::Unavailable { reason } => Err(reason),
        }
    }

    fn find(&self, rgb: &[u8], w: u32, h: u32) -> Result<Vec<Face>, String> {
        self.finder()?.find(rgb, w, h).map_err(|e| e.to_string())
    }

    fn start(&self, rgb: Vec<u8>) -> Result<Box<dyn RunningTile>, String> {
        self.inference.start_face(rgb).map(|job| Box::new(job) as Box<dyn RunningTile>).map_err(|e| e.to_string())
    }
}

/// Restores the faces of `source` in `enhanced`, its enlargement, mixed in by `strength` (0 to 1). `upscaler`, when
/// given, enlarges restored faces the enlargement shows much larger than the restorer's square. `progress(done, total)`
/// is called with faces done, first with none once they are found; `cancel` is read before each face and while one
/// runs. Returns how many faces were restored.
pub fn restore_faces(
    restorer: &dyn FaceRestorer,
    upscaler: Option<&dyn TileRunner>,
    source: Picture<'_>,
    enhanced: &mut Enhanced,
    strength: f32,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u32, u32),
) -> Result<u32, EnhanceError> {
    restorer.ready().map_err(EnhanceError::NotReady)?;
    let (w, h) = (source.dimensions.width(), source.dimensions.height());
    if source.rgba.len() != repixel_tiling::buffer_len(w, h, 4)? {
        return Err(EnhanceError::Invalid(format!("{} bytes of pixels for a {} picture", source.rgba.len(), source.dimensions)));
    }
    let (tw, th) = (enhanced.dimensions.width(), enhanced.dimensions.height());
    if enhanced.rgba.len() != repixel_tiling::buffer_len(tw, th, 4)? {
        return Err(EnhanceError::Invalid("the enlarged picture's pixels do not match its size".to_owned()));
    }
    let rgb: Vec<u8> = source.rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let faces = restorer.find(&rgb, w, h).map_err(EnhanceError::Model)?;
    let total = u32::try_from(faces.len()).unwrap_or(u32::MAX);
    progress(0, total);
    if faces.is_empty() {
        return Ok(0);
    }
    let (kx, ky) = (tw as f32 / w as f32, th as f32 / h as f32);
    let mut out: Vec<u8> = enhanced.rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut restored = 0u32;
    for face in &faces {
        if cancel.load(Ordering::Acquire) {
            return Err(EnhanceError::Cancelled);
        }
        let Some(placement) = Placement::for_face(face) else { continue };
        let Some(square) = cut(&rgb, w, h, &placement, FACE_SIDE) else { continue };
        let job = restorer.start(square).map_err(EnhanceError::Model)?;
        let (face_rgb, fw, fh) = finish(job, cancel)?;
        if (fw, fh) != (FACE_SIDE, FACE_SIDE) {
            return Err(EnhanceError::Model(format!("a face came back {fw}×{fh}, not {FACE_SIDE}×{FACE_SIDE}")));
        }
        let target = placement.scaled(kx, ky);
        let (face_rgb, side) = match upscaler {
            Some(upscaler) if target.width() > ENLARGE_ABOVE * FACE_SIDE as f32 => enlarge(upscaler, &face_rgb, cancel)?,
            _ => (face_rgb, FACE_SIDE),
        };
        paste(&mut out, tw, th, &face_rgb, side, &target, strength);
        restored += 1;
        progress(restored, total);
    }
    for (pixel, rgb) in enhanced.rgba.as_chunks_mut::<4>().0.iter_mut().zip(out.as_chunks::<3>().0) {
        pixel[..3].copy_from_slice(rgb);
    }
    Ok(restored)
}

/// One pass of the upscaler over a restored face; returns it and its new side.
fn enlarge(upscaler: &dyn TileRunner, face: &[u8], cancel: &AtomicBool) -> Result<(Vec<u8>, u32), EnhanceError> {
    let window = tile_window(upscaler)?;
    let tiles = repixel_tiling::plan_uniform(FACE_SIDE, FACE_SIDE, window, upscaler.context())?;
    let mut ignore = |_: u32, _: u32| {};
    let mut counter = Counter { done: 0, total: u32::try_from(tiles.len()).unwrap_or(u32::MAX), report: &mut ignore };
    let out = run_pass(upscaler, Pass { rgb: face, size: (FACE_SIDE, FACE_SIDE), tiles: &tiles }, &mut counter, cancel)?;
    Ok((out, FACE_SIDE * upscaler.scale()))
}
