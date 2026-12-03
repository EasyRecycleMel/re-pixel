//! Validated image dimensions.
//!
//! A [`Dimensions`] value always has both edges at least one pixel, no edge above [`MAX_EDGE`] and no more than
//! [`MAX_PIXELS`] pixels, so code that receives one never multiplies its way into an overflow or an allocation
//! the machine cannot make.

use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use std::fmt;

/// The longest edge RePixel accepts, in pixels, for a source or a result.
pub const MAX_EDGE: u32 = 65_535;

/// The most pixels RePixel accepts for one image (source or result): 1 gigapixel. At 4 bytes per pixel that is
/// 4 GiB of 8-bit RGBA, and the tiler never holds a whole result of this size in memory at once.
pub const MAX_PIXELS: u64 = 1_000_000_000;

/// A width and a height that obey the limits above.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "RawDimensions", into = "RawDimensions")]
pub struct Dimensions {
    width: u32,
    height: u32,
}

#[derive(Serialize, Deserialize)]
struct RawDimensions {
    width: u32,
    height: u32,
}

impl TryFrom<RawDimensions> for Dimensions {
    type Error = CoreError;
    fn try_from(raw: RawDimensions) -> Result<Self, CoreError> {
        Dimensions::new(raw.width, raw.height)
    }
}

impl From<Dimensions> for RawDimensions {
    fn from(d: Dimensions) -> Self {
        RawDimensions { width: d.width, height: d.height }
    }
}

impl Dimensions {
    /// Checks `width` and `height` against the limits.
    pub fn new(width: u32, height: u32) -> Result<Self, CoreError> {
        if width == 0 || height == 0 {
            return Err(CoreError::EmptyDimensions { width, height });
        }
        if width > MAX_EDGE || height > MAX_EDGE {
            return Err(CoreError::EdgeTooLong { width, height, max: MAX_EDGE });
        }
        let pixels = u64::from(width) * u64::from(height);
        if pixels > MAX_PIXELS {
            return Err(CoreError::TooManyPixels { pixels, max: MAX_PIXELS });
        }
        Ok(Dimensions { width, height })
    }

    /// The width in pixels.
    pub fn width(self) -> u32 {
        self.width
    }

    /// The height in pixels.
    pub fn height(self) -> u32 {
        self.height
    }

    /// The number of pixels. Never above [`MAX_PIXELS`].
    pub fn pixels(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    /// The number of megapixels (millions of pixels).
    pub fn megapixels(self) -> f64 {
        self.pixels() as f64 / 1_000_000.0
    }

    /// Both edges multiplied by a whole factor, checked against the limits.
    pub fn scaled_by(self, factor: u32) -> Result<Self, CoreError> {
        let width = u64::from(self.width) * u64::from(factor);
        let height = u64::from(self.height) * u64::from(factor);
        Self::from_u64(width, height)
    }

    /// Like [`Dimensions::new`] for edges that may not fit a `u32`.
    pub(crate) fn from_u64(width: u64, height: u64) -> Result<Self, CoreError> {
        let max = u64::from(MAX_EDGE);
        if width > max || height > max {
            let clamp = |v: u64| u32::try_from(v).unwrap_or(u32::MAX);
            return Err(CoreError::EdgeTooLong { width: clamp(width), height: clamp(height), max: MAX_EDGE });
        }
        // Both fit in u32 now (MAX_EDGE < u32::MAX).
        Self::new(width as u32, height as u32)
    }

    /// Width and height swapped: the size of the picture turned a quarter.
    #[must_use]
    pub fn transposed(self) -> Self {
        Dimensions { width: self.height, height: self.width }
    }

    /// Whether neither edge is smaller than `other`'s.
    pub fn covers(self, other: Dimensions) -> bool {
        self.width >= other.width && self.height >= other.height
    }
}

impl fmt::Display for Dimensions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} \u{d7} {}", self.width, self.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn zero_edges_are_refused() {
        assert_eq!(Dimensions::new(0, 10), Err(CoreError::EmptyDimensions { width: 0, height: 10 }));
        assert_eq!(Dimensions::new(10, 0), Err(CoreError::EmptyDimensions { width: 10, height: 0 }));
    }

    #[test]
    fn long_edges_are_refused() {
        assert!(matches!(Dimensions::new(MAX_EDGE + 1, 1), Err(CoreError::EdgeTooLong { .. })));
        assert!(Dimensions::new(MAX_EDGE, 1).is_ok());
    }

    #[test]
    fn pixel_budget_is_enforced() {
        // 40000 x 40000 = 1.6 Gpx: each edge is allowed, the product is not.
        assert!(matches!(Dimensions::new(40_000, 40_000), Err(CoreError::TooManyPixels { pixels: 1_600_000_000, .. })));
        assert!(Dimensions::new(31_622, 31_622).is_ok());
    }

    #[test]
    fn scaling_overflows_are_errors_not_panics() {
        let d = Dimensions::new(60_000, 2).unwrap();
        assert!(matches!(d.scaled_by(u32::MAX), Err(CoreError::EdgeTooLong { .. })));
        assert_eq!(Dimensions::new(100, 50).unwrap().scaled_by(4).unwrap(), Dimensions::new(400, 200).unwrap());
    }

    #[test]
    fn serde_validates_on_the_way_in() {
        let ok: Dimensions = serde_json::from_str(r#"{"width":3,"height":2}"#).unwrap();
        assert_eq!(ok.pixels(), 6);
        assert!(serde_json::from_str::<Dimensions>(r#"{"width":0,"height":2}"#).is_err());
    }

    #[test]
    fn displays_with_a_multiplication_sign() {
        assert_eq!(Dimensions::new(1920, 1080).unwrap().to_string(), "1920 \u{d7} 1080");
    }

    proptest! {
        #[test]
        fn new_never_panics_and_accepts_only_valid_values(w in any::<u32>(), h in any::<u32>()) {
            match Dimensions::new(w, h) {
                Ok(d) => {
                    prop_assert!(d.width() >= 1 && d.height() >= 1);
                    prop_assert!(d.width() <= MAX_EDGE && d.height() <= MAX_EDGE);
                    prop_assert!(d.pixels() <= MAX_PIXELS);
                }
                Err(_) => prop_assert!(w == 0 || h == 0 || w > MAX_EDGE || h > MAX_EDGE || u64::from(w) * u64::from(h) > MAX_PIXELS),
            }
        }

        #[test]
        fn scaled_by_never_panics(w in 1u32..=MAX_EDGE, h in 1u32..=4, f in any::<u32>()) {
            if let Ok(d) = Dimensions::new(w, h) {
                let _ = d.scaled_by(f);
            }
        }
    }
}
