//! RePixel's application engine (L4).
//!
//! The [`Engine`] owns the authoritative session state. Every state change goes through a registered
//! [`Command`]: the desktop interface dispatches them from menus and panels, the CLI from its arguments, and
//! automation from JSON. All three get the same validation, the same [`Outcome`] and the same [`Event`]s, so
//! a behaviour the desktop app has is a behaviour a script has.
//!
//! The engine has no UI and no decoder of its own. Services it needs from lower layers (reading an image's
//! header, later inference and export) are traits in [`services`], installed when the engine is built; a
//! command whose service is missing reports itself unavailable instead of pretending to work.

#![forbid(unsafe_code)]
// No panic path in production code: malformed input reports an error (Craft house rules).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod commands;
pub mod engine;
pub mod error;
pub mod events;
pub mod services;
pub mod state;

pub use commands::{Availability, COMMANDS, Command, CommandInfo, CommandKind, Outcome, Skipped};
pub use engine::Engine;
pub use error::EngineError;
pub use events::Event;
pub use services::{CodecProbe, ImageProbe, ProbeError, ProbedImage, Services};
pub use state::{ImageEntry, ImageSummary, State};
