//! Faces in a picture, for a face restorer.
//!
//! 1. [`FaceFinder`] finds faces and their five landmarks (eyes, nose tip, mouth corners) with the YuNet detector, run
//!    by LightCraft's own checked interpreter (`lightcraft-faces`).
//! 2. [`Placement::for_face`] puts a square over each face the way FFHQ-trained restorers saw faces in training: the
//!    oriented crop rule of Karras et al., "Progressive Growing of GANs" (ICLR 2018, arXiv 1710.10196, appendix C),
//!    which FFHQ was cut with. The square is turned so the eyes are level, centred a tenth of the way from the eyes
//!    towards the mouth, and as wide as the larger of four eye distances and 3.6 eye-to-mouth distances.
//! 3. [`cut`] samples that square into the restorer's input; [`paste`] puts the restored square back into the
//!    enlarged picture, fading out towards its edges and mixed with what was there by a strength.
//!
//! Pure geometry on interleaved 8-bit RGB: no image types, no panics (every access is checked), hostile sizes and
//! non-finite numbers are refused.

#![forbid(unsafe_code)]
// No panic path in production code: malformed input reports an error (Craft house rules).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod find;
mod place;

pub use find::{Face, FaceError, FaceFinder, MIN_EYE_DISTANCE};
pub use place::{Placement, cut, paste};
