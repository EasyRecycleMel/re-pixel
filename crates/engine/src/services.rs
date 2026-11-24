//! Services the engine uses from lower layers, as traits. The image I/O layer implements [`ImageProbe`] over
//! the shared Craft codecs; tests implement it with fixtures.

use repixel_core::Dimensions;
use std::path::Path;
use thiserror::Error;

/// What reading an image's header tells the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbedImage {
    /// The image's size, after its orientation is applied.
    pub dimensions: Dimensions,
    /// The detected format, lower case (`"png"`, `"jpeg"`), from the file's signature, not its extension.
    pub format: String,
}

/// Why an image could not be probed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0}")]
pub struct ProbeError(pub String);

/// Reads an image's header without decoding its pixels.
pub trait ImageProbe: Send + Sync {
    /// Identifies the file at `path` by its signature and reads its size. Must not panic on malformed files.
    fn probe(&self, path: &Path) -> Result<ProbedImage, ProbeError>;
}

/// The services installed in an engine. Each is optional: a command whose service is missing reports
/// [`crate::EngineError::Unavailable`].
#[derive(Default)]
pub struct Services {
    /// Reads image headers for `file.open`.
    pub probe: Option<Box<dyn ImageProbe>>,
    /// The shared Craft AI client, for `models.status` and, later, enhancement.
    pub inference: Option<repixel_inference::Inference>,
}

impl Services {
    /// No services: the commands that only change settings work, the rest report themselves unavailable.
    pub fn none() -> Self {
        Services::default()
    }

    /// With the shared AI client.
    pub fn with_inference(mut self, inference: repixel_inference::Inference) -> Self {
        self.inference = Some(inference);
        self
    }

    /// With `probe` for `file.open`.
    pub fn with_probe(mut self, probe: impl ImageProbe + 'static) -> Self {
        self.probe = Some(Box::new(probe));
        self
    }
}
