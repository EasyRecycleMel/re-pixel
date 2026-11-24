//! RePixel's desktop interface (L5) on the shared Craft framework.
//!
//! The window is a framework [`AppShell`](craft::ui::shell::AppShell): an options bar, the viewport body, the
//! enhancement panel at the end edge and a status bar. Every control that changes application state dispatches
//! an engine [`Command`](repixel_engine::Command); nothing here writes the engine's state directly, decodes
//! images or runs inference.
//!
//! What the interface cannot do yet it says so, using the engine's own reason (`Engine::check`), instead of
//! showing a control that does nothing.

#![forbid(unsafe_code)]
// No panic path in production code: malformed input reports an error (Craft house rules).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod app;
mod panels;
mod tr;

pub use app::{APP_ID, RePixelApp, run};
pub use tr::Tr;
