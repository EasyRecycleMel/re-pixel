//! How much real detail a source holds. A picture that was enlarged before (a small photo saved larger, a
//! thumbnail) carries its detail at a coarser scale than its pixels; an AI model looks for detail at the pixel
//! scale, finds only soft gradients and leaves them soft. Working at the picture's real detail size instead — shrink
//! first, then let the model enlarge — gives the model detail it can work with.

use crate::error::CoreError;
use serde::{Deserialize, Serialize};

/// The largest shrink offered: a picture enlarged more than 4× is treated as 4×.
pub const MAX_SHRINK: u32 = 4;

/// What the enhancement treats as the picture's real detail size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "mode")]
pub enum SourceDetail {
    /// Measure it: shrink only a picture that clearly was enlarged before (a sharp picture is left whole).
    #[default]
    Auto,
    /// The picture as it is.
    Full,
    /// The picture holds the detail of one `factor` times smaller (2 to 4).
    Shrink { factor: u32 },
}

impl SourceDetail {
    /// A shrink by `factor`, 2 to [`MAX_SHRINK`].
    pub fn shrink(factor: u32) -> Result<Self, CoreError> {
        if (2..=MAX_SHRINK).contains(&factor) { Ok(SourceDetail::Shrink { factor }) } else { Err(CoreError::InvalidShrink(factor)) }
    }

    /// Checks a value that came from outside (JSON).
    pub fn validate(self) -> Result<(), CoreError> {
        match self {
            SourceDetail::Shrink { factor } => SourceDetail::shrink(factor).map(drop),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinks_outside_two_to_four_are_refused() {
        assert!(SourceDetail::shrink(1).is_err());
        assert!(SourceDetail::shrink(5).is_err());
        assert_eq!(SourceDetail::shrink(3), Ok(SourceDetail::Shrink { factor: 3 }));
        assert!(SourceDetail::Shrink { factor: 9 }.validate().is_err());
    }

    #[test]
    fn the_json_form_is_tagged_by_mode() {
        assert_eq!(serde_json::to_string(&SourceDetail::Shrink { factor: 2 }).unwrap(), r#"{"mode":"shrink","factor":2}"#);
        assert_eq!(serde_json::from_str::<SourceDetail>(r#"{"mode":"auto"}"#).unwrap(), SourceDetail::Auto);
    }
}
