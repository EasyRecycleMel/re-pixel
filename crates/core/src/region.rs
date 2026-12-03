//! A crop: the part of a picture that is enhanced, in the upright picture's pixels.

use crate::dimensions::Dimensions;
use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use std::fmt;

/// A rectangle of whole pixels: its top-left corner and its size, which obeys the [`Dimensions`] limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "RawRegion", into = "RawRegion")]
pub struct Region {
    x: u32,
    y: u32,
    size: Dimensions,
}

#[derive(Serialize, Deserialize)]
struct RawRegion {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl TryFrom<RawRegion> for Region {
    type Error = CoreError;
    fn try_from(raw: RawRegion) -> Result<Self, CoreError> {
        Region::new(raw.x, raw.y, raw.width, raw.height)
    }
}

impl From<Region> for RawRegion {
    fn from(r: Region) -> Self {
        RawRegion { x: r.x, y: r.y, width: r.size.width(), height: r.size.height() }
    }
}

impl Region {
    /// The `width × height` rectangle whose top-left pixel is (`x`, `y`).
    pub fn new(x: u32, y: u32, width: u32, height: u32) -> Result<Self, CoreError> {
        Ok(Region { x, y, size: Dimensions::new(width, height)? })
    }

    /// The left edge, in pixels from the picture's left.
    pub fn x(self) -> u32 {
        self.x
    }

    /// The top edge, in pixels from the picture's top.
    pub fn y(self) -> u32 {
        self.y
    }

    /// Its width and height.
    pub fn size(self) -> Dimensions {
        self.size
    }

    /// Checks that it lies inside a picture of `picture`.
    pub fn check_within(self, picture: Dimensions) -> Result<(), CoreError> {
        let right = u64::from(self.x) + u64::from(self.size.width());
        let bottom = u64::from(self.y) + u64::from(self.size.height());
        if right > u64::from(picture.width()) || bottom > u64::from(picture.height()) {
            return Err(CoreError::CropOutside { crop: self.to_string(), picture: picture.to_string() });
        }
        Ok(())
    }

    /// Whether it is the whole of a picture of `picture`, so cropping to it changes nothing.
    pub fn is_whole(self, picture: Dimensions) -> bool {
        self.x == 0 && self.y == 0 && self.size == picture
    }
}

impl fmt::Display for Region {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at {}, {}", self.size, self.x, self.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: u32, h: u32) -> Dimensions {
        Dimensions::new(w, h).unwrap()
    }

    #[test]
    fn a_crop_must_lie_inside_the_picture() {
        assert!(Region::new(10, 10, 90, 40).unwrap().check_within(picture(100, 50)).is_ok());
        assert!(matches!(Region::new(11, 0, 90, 50).unwrap().check_within(picture(100, 50)), Err(CoreError::CropOutside { .. })));
        assert!(Region::new(u32::MAX, u32::MAX, 1, 1).unwrap().check_within(picture(100, 50)).is_err());
    }

    #[test]
    fn serde_refuses_an_empty_crop() {
        let ok: Region = serde_json::from_str(r#"{"x":1,"y":2,"width":3,"height":4}"#).unwrap();
        assert_eq!(ok.size().pixels(), 12);
        assert!(serde_json::from_str::<Region>(r#"{"x":1,"y":2,"width":0,"height":4}"#).is_err());
    }
}
