//! How a picture is turned and mirrored before it is cropped and enhanced: one of the eight ways a rectangle can lie,
//! as quarter turns clockwise after an optional left-right mirror.

use crate::dimensions::Dimensions;
use crate::error::CoreError;
use crate::region::Region;
use serde::{Deserialize, Serialize};
use std::fmt;

/// A left-right mirror (when `mirrored`), then `turns` quarter turns clockwise. The default leaves a picture as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(try_from = "RawOrientation", into = "RawOrientation")]
pub struct Orientation {
    turns: u8,
    mirrored: bool,
}

#[derive(Serialize, Deserialize)]
struct RawOrientation {
    #[serde(default)]
    turns: u8,
    #[serde(default)]
    mirrored: bool,
}

impl TryFrom<RawOrientation> for Orientation {
    type Error = CoreError;
    fn try_from(raw: RawOrientation) -> Result<Self, CoreError> {
        Orientation::new(raw.turns, raw.mirrored)
    }
}

impl From<Orientation> for RawOrientation {
    fn from(o: Orientation) -> Self {
        RawOrientation { turns: o.turns, mirrored: o.mirrored }
    }
}

impl Orientation {
    /// A quarter turn clockwise.
    pub const RIGHT: Orientation = Orientation { turns: 1, mirrored: false };
    /// A quarter turn anticlockwise.
    pub const LEFT: Orientation = Orientation { turns: 3, mirrored: false };
    /// A half turn.
    pub const HALF: Orientation = Orientation { turns: 2, mirrored: false };
    /// Left and right swapped.
    pub const FLIP_HORIZONTAL: Orientation = Orientation { turns: 0, mirrored: true };
    /// Top and bottom swapped: a mirror, then a half turn.
    pub const FLIP_VERTICAL: Orientation = Orientation { turns: 2, mirrored: true };

    /// A left-right mirror (when `mirrored`), then `turns` quarter turns clockwise, 0 to 3.
    pub fn new(turns: u8, mirrored: bool) -> Result<Self, CoreError> {
        if turns > 3 {
            return Err(CoreError::InvalidTurns(turns));
        }
        Ok(Orientation { turns, mirrored })
    }

    /// The quarter turns clockwise, 0 to 3, after the mirror.
    pub fn turns(self) -> u8 {
        self.turns
    }

    /// Whether left and right are swapped before the turns.
    pub fn mirrored(self) -> bool {
        self.mirrored
    }

    /// Whether it leaves a picture as it is.
    pub fn is_identity(&self) -> bool {
        *self == Orientation::default()
    }

    /// This, then `next`: one orientation that does both.
    #[must_use]
    pub fn then(self, next: Orientation) -> Self {
        // A mirror before a turn is the opposite turn before the mirror.
        let carried = if next.mirrored { (4 - self.turns) % 4 } else { self.turns };
        Orientation { turns: (carried + next.turns) % 4, mirrored: self.mirrored != next.mirrored }
    }

    /// The orientation that undoes this one.
    #[must_use]
    pub fn inverse(self) -> Self {
        // A mirror and a turn undo themselves together; a turn alone is undone by the opposite one.
        if self.mirrored { self } else { Orientation { turns: (4 - self.turns) % 4, mirrored: false } }
    }

    /// The size a `size` picture takes once oriented: width and height swap on an odd number of turns.
    pub fn size(self, size: Dimensions) -> Dimensions {
        if self.turns % 2 == 1 { size.transposed() } else { size }
    }

    /// Where `region` of a `picture` picture lies once the picture is oriented, so the same pixels stay inside it.
    pub fn region(self, region: Region, picture: Dimensions) -> Result<Region, CoreError> {
        region.check_within(picture)?;
        let (mut x, mut y, mut w, mut h) = (region.x(), region.y(), region.size().width(), region.size().height());
        let (mut pw, mut ph) = (picture.width(), picture.height());
        if self.mirrored {
            x = pw - x - w;
        }
        for _ in 0..self.turns {
            // A quarter turn clockwise: the left edge becomes the top, the bottom edge the left.
            (x, y, w, h) = (ph - y - h, x, h, w);
            (pw, ph) = (ph, pw);
        }
        Region::new(x, y, w, h)
    }
}

impl fmt::Display for Orientation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let degrees = u32::from(self.turns) * 90;
        match (self.mirrored, self.turns) {
            (false, 0) => write!(f, "as it is"),
            (false, _) => write!(f, "turned {degrees}\u{b0} clockwise"),
            (true, 0) => write!(f, "mirrored"),
            (true, _) => write!(f, "mirrored, then turned {degrees}\u{b0} clockwise"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Orientation> {
        (0..4).flat_map(|t| [false, true].map(|m| Orientation::new(t, m).unwrap())).collect()
    }

    #[test]
    fn orientations_compose_and_undo() {
        for a in all() {
            assert!(a.then(a.inverse()).is_identity() && a.inverse().then(a).is_identity(), "{a:?}");
            for b in all() {
                for c in all() {
                    assert_eq!(a.then(b).then(c), a.then(b.then(c)), "{a:?} {b:?} {c:?}");
                }
            }
        }
        let four_rights = (0..4).fold(Orientation::default(), |o, _| o.then(Orientation::RIGHT));
        assert!(four_rights.is_identity());
        assert!(Orientation::FLIP_VERTICAL.then(Orientation::FLIP_HORIZONTAL) == Orientation::HALF);
        assert!(Orientation::new(4, false).is_err());
    }

    #[test]
    fn a_region_follows_its_pixels_and_stays_inside() {
        let picture = Dimensions::new(40, 30).unwrap();
        let region = Region::new(2, 3, 10, 5).unwrap();
        for o in all() {
            let moved = o.region(region, picture).unwrap();
            assert!(moved.check_within(o.size(picture)).is_ok() && moved.size() == o.size(region.size()), "{o:?}: {moved:?}");
            // Undone, it comes back where it was.
            assert_eq!(o.inverse().region(moved, o.size(picture)).unwrap(), region, "{o:?}");
        }
        // A quarter turn right puts the top-left corner at the top right.
        assert_eq!(Orientation::RIGHT.region(Region::new(0, 0, 1, 1).unwrap(), picture).unwrap(), Region::new(29, 0, 1, 1).unwrap());
    }
}
