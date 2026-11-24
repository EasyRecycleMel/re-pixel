//! What changed. The interface redraws from these; automation can stream them.

use repixel_core::ImageId;
use serde::{Deserialize, Serialize};

/// One change to the engine's state, in the order it happened.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "event")]
pub enum Event {
    /// Images were added to or removed from the queue.
    ImagesChanged,
    /// The selected image changed.
    SelectionChanged { selected: Option<ImageId> },
    /// An enhancement setting changed.
    SettingsChanged,
    /// The comparison mode changed.
    ViewChanged,
}
