//! Whether faces are restored after a picture is enlarged, and how strongly.

use crate::CoreError;
use serde::{Deserialize, Serialize};

/// Face restoration: off by default (it needs a model the person downloads, and it changes faces).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FaceRestore {
    /// Whether faces are restored.
    pub restore: bool,
    /// How much of the restored face replaces the enlarged one, in percent (0 to 100).
    pub strength: u8,
}

impl Default for FaceRestore {
    fn default() -> Self {
        FaceRestore { restore: false, strength: 80 }
    }
}

impl FaceRestore {
    /// Restoration on or off at `strength` percent (0 to 100).
    pub fn new(restore: bool, strength: u8) -> Result<Self, CoreError> {
        if strength > 100 { Err(CoreError::InvalidFaceStrength(strength)) } else { Ok(FaceRestore { restore, strength }) }
    }

    /// Checks a value that came from outside (JSON).
    pub fn validate(self) -> Result<(), CoreError> {
        FaceRestore::new(self.restore, self.strength).map(drop)
    }

    /// The strength as a fraction, when restoration is on.
    pub fn fraction(self) -> Option<f32> {
        self.restore.then(|| f32::from(self.strength.min(100)) / 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strengths_above_a_hundred_percent_are_refused() {
        assert!(FaceRestore::new(true, 101).is_err());
        assert!(FaceRestore { restore: true, strength: 200 }.validate().is_err());
        assert_eq!(FaceRestore::new(true, 50).unwrap().fraction(), Some(0.5));
        assert_eq!(FaceRestore::default().fraction(), None, "off by default");
    }
}
