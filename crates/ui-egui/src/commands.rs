//! The window's own commands, so a key, a menu item or the command palette reaches them as the buttons do. Zoom,
//! Fit on Screen and 100% are the canvas's `ViewCommands`, with their standard keys.

use craft::ui::contract::CommandSet;

/// The File menu's commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, CommandSet)]
#[command(prefix = "file")]
pub enum FileCommands {
    /// Open image files.
    #[command(label = "Open Images…", default = "Cmd+O")]
    OpenImages,
    /// Open every image in a folder.
    #[command(label = "Open Folder…", default = "Cmd+Shift+O")]
    OpenFolder,
    /// Remove the selected image from the queue; the file is not touched.
    #[command(label = "Remove from Queue", default = "Cmd+Backspace")]
    RemoveImage,
    /// Quit (the layouts put it where each platform does and give it the platform's key).
    #[command(label = "Quit")]
    Quit,
}

/// Preferences and About.
#[derive(Clone, Copy, Debug, PartialEq, Eq, CommandSet)]
#[command(prefix = "app")]
pub enum AppCommands {
    /// The Preferences window (the layouts give it ⌘, on macOS).
    #[command(label = "Preferences…")]
    Preferences,
    /// The About window.
    #[command(label = "About RePixel")]
    About,
}

/// The comparison modes, as menu items.
#[derive(Clone, Copy, Debug, PartialEq, Eq, CommandSet)]
#[command(prefix = "compare")]
pub enum CompareCommands {
    /// The source only.
    #[command(label = "Original")]
    Original,
    /// The result only.
    #[command(label = "Enhanced")]
    Enhanced,
    /// Source and result either side of a divider.
    #[command(label = "Split")]
    Split,
    /// Source and result side by side.
    #[command(label = "Side by Side")]
    SideBySide,
}

/// Showing and hiding the window's regions around the viewport.
#[derive(Clone, Copy, Debug, PartialEq, Eq, CommandSet)]
#[command(prefix = "panels")]
pub enum PanelCommands {
    /// The settings column at the end edge: model, size, faces, export, image facts, Enhance and Export. Hidden while
    /// no image is open.
    #[command(label = "Enhancement")]
    Enhancement,
    /// The image list under the viewport.
    #[command(label = "Queue")]
    Queue,
    /// Every region shown again.
    #[command(label = "Reset Panels")]
    Reset,
}

/// Enhancing the selected image and saving the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, CommandSet)]
#[command(prefix = "enhance")]
pub enum EnhanceCommands {
    /// Enlarge the selected image with the AI model at the chosen size.
    #[command(label = "Enhance", default = "Cmd+R")]
    Run,
    /// Enlarge every image in the queue that has no result yet.
    #[command(label = "Enhance All", default = "Cmd+Shift+R")]
    RunAll,
    /// Stop enhancing the selected image.
    #[command(label = "Stop Enhancing", default = "Cmd+Period")]
    Cancel,
    /// Stop every job: the one running and every one waiting.
    #[command(label = "Stop All", default = "Cmd+Shift+Period")]
    CancelAll,
    /// Choose the folder results are saved in.
    #[command(label = "Choose Export Folder…")]
    ChooseExportFolder,
    /// Open the export window for the selected images' results: format, name and folder, then Export. A result is
    /// never written over an existing file.
    #[command(label = "Export…", default = "Cmd+E")]
    Export,
    /// Choose the model's weights file and install it through the shared AI layer.
    #[command(label = "Install Model…")]
    InstallModel,
}
