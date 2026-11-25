//! Why a command did not run.

use repixel_core::{CoreError, ImageId, JobId};
use thiserror::Error;

/// A command that was refused or failed. The engine's state is unchanged when a command returns one.
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum EngineError {
    /// No image with this id is open.
    #[error("no open image has the id {0}")]
    UnknownImage(ImageId),
    /// The command works on the selected image and none is selected.
    #[error("no image is selected")]
    NoSelection,
    /// The command needs a service this build or session does not have.
    #[error("{command} is not available: {reason}")]
    Unavailable { command: &'static str, reason: &'static str },
    /// A value broke one of the contracts' rules.
    #[error(transparent)]
    Invalid(#[from] CoreError),
    /// A file could not be opened as an image. Holds the file name only, never the full path.
    #[error("{file} could not be opened: {reason}")]
    Open { file: String, reason: String },
    /// The service is there but cannot do this now (no model installed, say); the reason is safe to show.
    #[error("{0}")]
    NotReady(String),
    /// No job has this id.
    #[error("no job has the id {0}")]
    UnknownJob(JobId),
    /// The image has no enhanced result yet.
    #[error("{0} has no enhanced result yet")]
    NoResult(ImageId),
    /// The image's result was saved and then released from memory to make room; enhance it again to see it.
    #[error("{0}'s result was saved and released from memory; enhance it again to compare or export it")]
    Released(ImageId),
    /// The image already has a job of this kind running or waiting.
    #[error("{0} is already being worked on")]
    Busy(ImageId),
    /// A model could not be installed.
    #[error("{0}")]
    Install(String),
    /// A command that was not valid JSON for any registered command.
    #[error("not a RePixel command: {0}")]
    Parse(String),
}
