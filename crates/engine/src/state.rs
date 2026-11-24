//! The session state the engine owns.

use repixel_core::{ComparisonMode, Dimensions, ImageId, ScaleRequest};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One image in the queue.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageEntry {
    /// Its id in this session.
    pub id: ImageId,
    /// Where it was opened from. Never reported to automation (see [`ImageSummary`]).
    pub path: PathBuf,
    /// Its size.
    pub dimensions: Dimensions,
    /// Its detected format.
    pub format: String,
}

impl ImageEntry {
    /// The file name, for display and reports.
    pub fn file_name(&self) -> String {
        self.path.file_name().map_or_else(|| self.id.to_string(), |n| n.to_string_lossy().into_owned())
    }

    /// What reports about this image say.
    pub fn summary(&self) -> ImageSummary {
        ImageSummary { id: self.id, name: self.file_name(), width: self.dimensions.width(), height: self.dimensions.height(), format: self.format.clone() }
    }
}

/// An image as reports describe it: the file name, not the path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageSummary {
    /// Its id.
    pub id: ImageId,
    /// The file name.
    pub name: String,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Detected format.
    pub format: String,
}

/// The engine's state. Read it through [`crate::Engine::state`]; change it only with commands.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct State {
    /// The queue, in the order images were opened.
    pub images: Vec<ImageEntry>,
    /// The selected image, if any.
    pub selected: Option<ImageId>,
    /// The output size asked for.
    pub scale: ScaleRequest,
    /// How the viewport compares the source with the result.
    pub comparison: ComparisonMode,
}

impl State {
    /// The image with this id.
    pub fn image(&self, id: ImageId) -> Option<&ImageEntry> {
        self.images.iter().find(|i| i.id == id)
    }

    /// The selected image.
    pub fn selected_image(&self) -> Option<&ImageEntry> {
        self.selected.and_then(|id| self.image(id))
    }
}
