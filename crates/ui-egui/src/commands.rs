//! The window's own commands, so a key, a menu row or the command palette reaches them as the buttons do.
//! Zoom, Fit on Screen and 100% are the canvas's `ViewCommands`, with their standard keys.

use craft::ui::contract::CommandSet;

/// App-scope commands: they arrive in `FrameOutput::fired`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, CommandSet)]
#[command(prefix = "file")]
pub enum AppCommands {
    /// Open image files.
    #[command(label = "Open Images…", default = "Cmd+O")]
    OpenImages,
    /// Open every image in a folder.
    #[command(label = "Open Folder…", default = "Cmd+Shift+O")]
    OpenFolder,
}
