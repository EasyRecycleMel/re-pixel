//! Finding faces: LightCraft's YuNet detector, its answers turned into pixels.

use lightcraft_faces::yunet::{Detector, Options};
use thiserror::Error;

/// Faces whose eyes are closer than this, in pixels of the searched picture, are left alone: too few pixels for a
/// restorer to read anything from.
pub const MIN_EYE_DISTANCE: f32 = 5.0;
/// The lowest detection score kept.
const MIN_SCORE: f32 = 0.6;
/// The most faces one picture gives.
const MAX_FACES: usize = 200;

/// Why faces could not be looked for.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FaceError {
    /// The detector file is not a usable YuNet model.
    #[error("the face detector could not be used: {0}")]
    Detector(String),
    /// The picture's size and its pixels do not agree, or it is too large to search.
    #[error("{0}")]
    Picture(String),
}

/// A face, in pixels of the picture it was found in (x right, y down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    /// Its box: left, top, right, bottom.
    pub bounds: [f32; 4],
    /// How sure the detector is, 0 to 1.
    pub score: f32,
    /// The eye on the picture's left, the eye on its right, the nose tip, the mouth corner on the picture's left, the
    /// one on its right.
    pub landmarks: [(f32, f32); 5],
}

impl Face {
    /// The distance between the eyes, in pixels.
    pub fn eye_distance(&self) -> f32 {
        let [(ax, ay), (bx, by), ..] = self.landmarks;
        (bx - ax).hypot(by - ay)
    }
}

/// The face detector, loaded once.
pub struct FaceFinder {
    detector: Detector,
}

impl FaceFinder {
    /// The detector from YuNet's ONNX file (`face_detection_yunet_2023mar.onnx`, or a retrained model of the same
    /// shape).
    pub fn new(onnx: &[u8]) -> Result<Self, FaceError> {
        Detector::new(onnx).map(|detector| FaceFinder { detector }).map_err(|e| FaceError::Detector(e.to_string()))
    }

    /// The faces in a `width × height` RGB8 picture, largest first, leaving out those too small to restore.
    pub fn find(&self, rgb: &[u8], width: u32, height: u32) -> Result<Vec<Face>, FaceError> {
        let (w, h) = (width as usize, height as usize);
        let options = Options { score: MIN_SCORE, max_faces: MAX_FACES, ..Options::default() };
        let found = self.detector.detect(rgb, w, h, &options).map_err(|e| FaceError::Picture(e.to_string()))?;
        let (fw, fh) = (width as f32, height as f32);
        let mut faces: Vec<Face> = found
            .into_iter()
            .map(|f| Face { bounds: [f.x0 * fw, f.y0 * fh, f.x1 * fw, f.y1 * fh], score: f.score, landmarks: f.landmarks.map(|(x, y)| (x * fw, y * fh)) })
            .filter(|f| f.landmarks.iter().all(|(x, y)| x.is_finite() && y.is_finite()) && f.eye_distance() >= MIN_EYE_DISTANCE)
            .collect();
        faces.sort_by(|a, b| b.eye_distance().total_cmp(&a.eye_distance()));
        Ok(faces)
    }
}
