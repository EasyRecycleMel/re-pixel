//! The RePixel desktop app. Thin: it builds the engine's services and hands over to the interface crate.

#![forbid(unsafe_code)]
// No panic path in production code: malformed input reports an error (Craft house rules).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::process::ExitCode;

fn main() -> ExitCode {
    // No image decoder is installed yet (Phase 2 adds the craft-image-codecs probe), so the engine reports
    // `file.open` unavailable and the window says so.
    let services = repixel_engine::Services::none();
    match repixel_ui_egui::run(services) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("repixel: {error}");
            ExitCode::FAILURE
        }
    }
}
