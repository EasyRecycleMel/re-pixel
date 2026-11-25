//! What changed. The interface redraws from these; automation can stream them.

use repixel_core::{ImageId, JobId};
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
    /// A job was queued, advanced, finished, failed or stopped.
    JobChanged { job: JobId },
    /// An image's enhanced result is ready to show and export.
    ResultReady { image: ImageId },
    /// An image's saved result was released from memory to keep the session within its budget.
    ResultReleased { image: ImageId },
    /// A model was installed, so whether upscaling can run may have changed.
    ModelsChanged,
}
