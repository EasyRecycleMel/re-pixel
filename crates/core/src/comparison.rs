//! How the viewport shows the source against the result.

use serde::{Deserialize, Serialize};

/// The viewport's comparison mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonMode {
    /// The source only. The default: there is nothing to compare until a result exists.
    #[default]
    Original,
    /// The result only (or a "pending" notice while there is none).
    Enhanced,
    /// One view, source left of a movable divider, result right of it.
    Split,
    /// Two views side by side with one shared zoom and pan.
    SideBySide,
}

impl ComparisonMode {
    /// Every mode, in menu order.
    pub const ALL: [ComparisonMode; 4] = [ComparisonMode::Original, ComparisonMode::Enhanced, ComparisonMode::Split, ComparisonMode::SideBySide];

    /// Whether this mode shows a result, so it needs one to exist.
    pub fn needs_result(self) -> bool {
        self != ComparisonMode::Original
    }
}
