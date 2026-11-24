//! How the viewport shows the source against the result.

use serde::{Deserialize, Serialize};

/// The viewport's comparison mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonMode {
    /// The source only.
    Original,
    /// The result only (or a "pending" notice while there is none).
    Enhanced,
    /// One view, source left of a movable divider, result right of it.
    #[default]
    Split,
    /// Two views side by side with one shared zoom and pan.
    SideBySide,
}

impl ComparisonMode {
    /// Every mode, in menu order.
    pub const ALL: [ComparisonMode; 4] = [ComparisonMode::Original, ComparisonMode::Enhanced, ComparisonMode::Split, ComparisonMode::SideBySide];
}
