//! A crop: the part of a picture that is enhanced, in the upright picture's pixels.

use crate::dimensions::Dimensions;
use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// The largest side a crop ratio may name.
pub const MAX_RATIO_SIDE: u32 = 1000;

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

    /// The largest crop of `ratio` inside a picture of `picture`, centred on `around` (or on the picture) as far as
    /// the picture's edges allow.
    pub fn with_ratio(picture: Dimensions, ratio: CropRatio, around: Option<Region>) -> Result<Self, CoreError> {
        let (pw, ph) = (u64::from(picture.width()), u64::from(picture.height()));
        let (rw, rh) = (u64::from(ratio.width), u64::from(ratio.height));
        // As wide as the picture, unless that is too tall for it: then as tall as the picture.
        let (w, h) = if pw * rh <= ph * rw { (pw, (pw * rh + rw / 2) / rw) } else { ((ph * rw + rh / 2) / rh, ph) };
        let (w, h) = (w.clamp(1, pw), h.clamp(1, ph));
        // The centre, doubled so it stays a whole number.
        let (cx, cy) = around.map_or((pw, ph), |r| (2 * u64::from(r.x) + u64::from(r.size.width()), 2 * u64::from(r.y) + u64::from(r.size.height())));
        let x = (cx.saturating_sub(w) / 2).min(pw - w);
        let y = (cy.saturating_sub(h) / 2).min(ph - h);
        // Every value is at most the picture's own sides, which are u32.
        let side = |v: u64| u32::try_from(v).unwrap_or(u32::MAX);
        Region::new(side(x), side(y), side(w), side(h))
    }
}

/// A crop's proportions, width to height, as two whole numbers ("16:9").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "RawRatio", into = "RawRatio")]
pub struct CropRatio {
    width: u32,
    height: u32,
}

#[derive(Serialize, Deserialize)]
struct RawRatio {
    width: u32,
    height: u32,
}

impl TryFrom<RawRatio> for CropRatio {
    type Error = CoreError;
    fn try_from(raw: RawRatio) -> Result<Self, CoreError> {
        CropRatio::new(raw.width, raw.height)
    }
}

impl From<CropRatio> for RawRatio {
    fn from(r: CropRatio) -> Self {
        RawRatio { width: r.width, height: r.height }
    }
}

impl CropRatio {
    /// `width` to `height`, each from 1 to [`MAX_RATIO_SIDE`].
    pub fn new(width: u32, height: u32) -> Result<Self, CoreError> {
        let side = 1..=MAX_RATIO_SIDE;
        if !side.contains(&width) || !side.contains(&height) {
            return Err(CoreError::InvalidRatio { width, height, max: MAX_RATIO_SIDE });
        }
        Ok(CropRatio { width, height })
    }

    /// A picture's own proportions, in their lowest terms (4032 × 3024 is 4:3); `None` when those terms are larger
    /// than a ratio may name.
    pub fn of(picture: Dimensions) -> Option<Self> {
        let (w, h) = (picture.width(), picture.height());
        let mut gcd = (w, h);
        while gcd.1 != 0 {
            gcd = (gcd.1, gcd.0 % gcd.1);
        }
        CropRatio::new(w / gcd.0, h / gcd.0).ok()
    }

    /// The width side.
    pub fn width(self) -> u32 {
        self.width
    }

    /// The height side.
    pub fn height(self) -> u32 {
        self.height
    }

    /// Width over height.
    pub fn value(self) -> f64 {
        f64::from(self.width) / f64::from(self.height)
    }

    /// The same ratio turned a quarter: 16:9 becomes 9:16.
    #[must_use]
    pub fn swapped(self) -> Self {
        CropRatio { width: self.height, height: self.width }
    }
}

impl fmt::Display for CropRatio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.width, self.height)
    }
}

impl FromStr for CropRatio {
    type Err = CoreError;
    /// "16:9" (or "16x9", "16/9").
    fn from_str(text: &str) -> Result<Self, CoreError> {
        let mut sides = text.split([':', 'x', '/']).map(|n| n.trim().parse::<u32>());
        match (sides.next(), sides.next(), sides.next()) {
            (Some(Ok(width)), Some(Ok(height)), None) => CropRatio::new(width, height),
            _ => Err(CoreError::InvalidRatio { width: 0, height: 0, max: MAX_RATIO_SIDE }),
        }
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
    fn a_ratio_crop_is_the_largest_of_its_proportions_and_stays_inside() {
        let p = picture(4000, 3000);
        let wide = Region::with_ratio(p, CropRatio::new(16, 9).unwrap(), None).unwrap();
        // As wide as the picture, centred top to bottom.
        assert!(wide.size().width() == p.width() && wide.size().height() < p.height() && wide.y() > 0);
        let tall = Region::with_ratio(p, CropRatio::new(1, 3).unwrap(), None).unwrap();
        assert!(tall.size().height() == p.height() && tall.size().width() * 3 == tall.size().height());
        // Centred on a crop at the very edge, it is pushed back inside.
        let corner = Region::new(3900, 2900, 100, 100).unwrap();
        let square = Region::with_ratio(p, CropRatio::new(1, 1).unwrap(), Some(corner)).unwrap();
        assert!(square.check_within(p).is_ok() && square.x() > 0);
        // The picture's own proportions give the whole picture.
        assert!(Region::with_ratio(p, CropRatio::of(p).unwrap(), None).unwrap().is_whole(p));
    }

    #[test]
    fn a_ratio_reads_from_text_and_refuses_a_zero_side() {
        assert_eq!("16:9".parse::<CropRatio>().unwrap().swapped(), CropRatio::new(9, 16).unwrap());
        assert!("0:9".parse::<CropRatio>().is_err() && "16".parse::<CropRatio>().is_err() && "1:2:3".parse::<CropRatio>().is_err());
    }

    #[test]
    fn serde_refuses_an_empty_crop() {
        let ok: Region = serde_json::from_str(r#"{"x":1,"y":2,"width":3,"height":4}"#).unwrap();
        assert_eq!(ok.size().pixels(), 12);
        assert!(serde_json::from_str::<Region>(r#"{"x":1,"y":2,"width":0,"height":4}"#).is_err());
    }
}
