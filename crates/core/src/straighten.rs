//! A fine turn that levels a picture: up to 45 degrees either way, in hundredths of a degree. The picture turns about
//! its centre and is enlarged just enough to fill its own frame again, so it keeps its size and shows no empty corners.

use crate::dimensions::Dimensions;
use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use std::fmt;

/// The largest fine turn either way, in degrees.
pub const MAX_STRAIGHTEN: f64 = 45.0;

/// A fine turn, clockwise when positive, in hundredths of a degree from −45° to 45°. The default leaves a picture level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(try_from = "f64", into = "f64")]
pub struct Straighten {
    hundredths: i16,
}

impl TryFrom<f64> for Straighten {
    type Error = CoreError;
    fn try_from(degrees: f64) -> Result<Self, CoreError> {
        Straighten::new(degrees)
    }
}

impl From<Straighten> for f64 {
    fn from(s: Straighten) -> f64 {
        s.degrees()
    }
}

impl Straighten {
    /// `degrees` clockwise (anticlockwise when negative), to the nearest hundredth, from −45 to 45.
    pub fn new(degrees: f64) -> Result<Self, CoreError> {
        if !degrees.is_finite() || degrees.abs() > MAX_STRAIGHTEN {
            return Err(CoreError::InvalidStraighten(degrees.to_string()));
        }
        // Within ±4500 after the check, so the cast is exact.
        Ok(Straighten { hundredths: (degrees * 100.0).round() as i16 })
    }

    /// The turn in degrees, clockwise when positive.
    pub fn degrees(self) -> f64 {
        f64::from(self.hundredths) / 100.0
    }

    /// Whether it leaves the picture as it is.
    pub fn is_level(&self) -> bool {
        self.hundredths == 0
    }

    /// The same turn the other way: what a mirror makes of it.
    #[must_use]
    pub fn mirrored(self) -> Self {
        Straighten { hundredths: -self.hundredths }
    }

    /// How much a `size` picture is enlarged once turned so it fills its own frame: 1 when level.
    pub fn cover(self, size: Dimensions) -> f64 {
        let (w, h) = (f64::from(size.width()), f64::from(size.height()));
        let (sin, cos) = self.degrees().abs().to_radians().sin_cos();
        // The frame, turned back against the picture, must fit inside the enlarged picture on both axes.
        ((w * cos + h * sin) / w).max((w * sin + h * cos) / h)
    }
}

impl fmt::Display for Straighten {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:+.2}\u{b0}", self.degrees())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_is_kept_to_a_hundredth_and_refused_past_45_degrees() {
        assert_eq!(Straighten::new(-2.345).unwrap().degrees(), -2.35);
        assert!(Straighten::new(45.01).is_err() && Straighten::new(f64::NAN).is_err());
        assert_eq!(Straighten::new(3.0).unwrap().mirrored().degrees(), -3.0);
        let json: Straighten = serde_json::from_str("1.5").unwrap();
        assert_eq!(json.degrees(), 1.5);
    }

    #[test]
    fn a_turned_picture_is_enlarged_more_the_further_it_turns() {
        let size = Dimensions::new(400, 300).unwrap();
        let level = Straighten::default().cover(size);
        let small = Straighten::new(2.0).unwrap().cover(size);
        let large = Straighten::new(-20.0).unwrap().cover(size);
        assert!((level - 1.0).abs() < 1e-12 && small > level && large > small);
        // Either way by the same amount enlarges the same.
        assert!((Straighten::new(20.0).unwrap().cover(size) - large).abs() < 1e-12);
    }
}
