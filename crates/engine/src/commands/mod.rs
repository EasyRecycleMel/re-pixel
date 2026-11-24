//! The command set: one typed [`Command`] per operation, and the registry [`COMMANDS`] that describes each for
//! menus, `repixel-cli commands` and automation.
//!
//! Only implemented commands are registered. The enhancement, model, job, batch and export commands of the
//! roadmap are added with the code that runs them, never before.

use repixel_core::{ComparisonMode, Dimensions, ImageId, ScaleRequest};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::state::ImageSummary;

/// One operation on the engine. Its JSON form is `{"command": "<id>", "args": {…}}`; commands without
/// arguments omit `args`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", content = "args")]
pub enum Command {
    /// Opens image files and adds them to the queue.
    #[serde(rename = "file.open")]
    FileOpen { paths: Vec<PathBuf> },
    /// Opens every supported image directly inside a folder (not its subfolders); other files are skipped and
    /// reported.
    #[serde(rename = "file.open_folder")]
    FileOpenFolder { path: PathBuf },
    /// Lists the queue.
    #[serde(rename = "image.list")]
    ImageList,
    /// Reports one image's details.
    #[serde(rename = "image.inspect")]
    ImageInspect { id: ImageId },
    /// Selects an image.
    #[serde(rename = "image.select")]
    ImageSelect { id: ImageId },
    /// Removes an image from the queue (the file is untouched).
    #[serde(rename = "image.remove")]
    ImageRemove { id: ImageId },
    /// Sets the output size asked for.
    #[serde(rename = "enhance.set_scale")]
    EnhanceSetScale { request: ScaleRequest },
    /// Reports the output size the current request gives the selected image.
    #[serde(rename = "enhance.output_size")]
    EnhanceOutputSize,
    /// Reports whether AI upscaling can run, as the shared Craft AI client resolves it.
    #[serde(rename = "models.status")]
    ModelsStatus,
    /// Sets the viewport's comparison mode.
    #[serde(rename = "view.set_comparison")]
    ViewSetComparison { mode: ComparisonMode },
}

/// Whether a command reads or changes state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandKind {
    /// Reads state; never changes it.
    Query,
    /// Changes state and emits events.
    Change,
}

/// A registered command, as menus, help and automation describe it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CommandInfo {
    /// The stable id (`image.select`).
    pub id: &'static str,
    /// One line on what it does (English; the interface translates through craft-i18n).
    pub summary: &'static str,
    /// Query or change.
    pub kind: CommandKind,
    /// The JSON shape of `args`, or `None` for a command without arguments.
    pub args: Option<&'static str>,
    /// Whether it works on the selected image.
    pub needs_selection: bool,
}

/// Every registered command.
pub const COMMANDS: &[CommandInfo] = &[
    CommandInfo {
        id: "file.open",
        summary: "Open image files and add them to the queue",
        kind: CommandKind::Change,
        args: Some(r#"{"paths": ["<file>", …]}"#),
        needs_selection: false,
    },
    CommandInfo {
        id: "file.open_folder",
        summary: "Open every supported image in a folder (not its subfolders); other files are skipped and reported",
        kind: CommandKind::Change,
        args: Some(r#"{"path": "<folder>"}"#),
        needs_selection: false,
    },
    CommandInfo { id: "image.list", summary: "List the images in the queue", kind: CommandKind::Query, args: None, needs_selection: false },
    CommandInfo {
        id: "image.inspect",
        summary: "Report one image's size, format, depth, colour model and file size",
        kind: CommandKind::Query,
        args: Some(r#"{"id": <image id>}"#),
        needs_selection: false,
    },
    CommandInfo { id: "image.select", summary: "Select an image", kind: CommandKind::Change, args: Some(r#"{"id": <image id>}"#), needs_selection: false },
    CommandInfo {
        id: "image.remove",
        summary: "Remove an image from the queue; the file is not touched",
        kind: CommandKind::Change,
        args: Some(r#"{"id": <image id>}"#),
        needs_selection: false,
    },
    CommandInfo {
        id: "enhance.set_scale",
        summary: "Set the output size: a factor, a width, a height or an exact size",
        kind: CommandKind::Change,
        args: Some(
            r#"{"request": {"kind": "factor", "factor": 4} | {"kind": "width", "width": 8192} | {"kind": "height", "height": 4096} | {"kind": "exact", "width": 4000, "height": 3000}}"#,
        ),
        needs_selection: false,
    },
    CommandInfo {
        id: "enhance.output_size",
        summary: "Report the output size the current request gives the selected image",
        kind: CommandKind::Query,
        args: None,
        needs_selection: true,
    },
    CommandInfo {
        id: "models.status",
        summary: "Report whether AI upscaling can run, and why not when it cannot",
        kind: CommandKind::Query,
        args: None,
        needs_selection: false,
    },
    CommandInfo {
        id: "view.set_comparison",
        summary: "Set how the viewport compares the original with the result",
        kind: CommandKind::Change,
        args: Some(r#"{"mode": "original" | "enhanced" | "split" | "side_by_side"}"#),
        needs_selection: false,
    },
];

impl Command {
    /// The registered id.
    pub fn id(&self) -> &'static str {
        match self {
            Command::FileOpen { .. } => "file.open",
            Command::FileOpenFolder { .. } => "file.open_folder",
            Command::ImageList => "image.list",
            Command::ImageInspect { .. } => "image.inspect",
            Command::ImageSelect { .. } => "image.select",
            Command::ImageRemove { .. } => "image.remove",
            Command::EnhanceSetScale { .. } => "enhance.set_scale",
            Command::EnhanceOutputSize => "enhance.output_size",
            Command::ModelsStatus => "models.status",
            Command::ViewSetComparison { .. } => "view.set_comparison",
        }
    }

    /// The registry entry.
    pub fn info(&self) -> &'static CommandInfo {
        let id = self.id();
        // Every id `id()` returns is registered (checked by `every_command_is_registered_once`); the fallback
        // only keeps this total.
        COMMANDS.iter().find(|c| c.id == id).unwrap_or(&COMMANDS[0])
    }

    /// Parses the JSON form.
    pub fn from_json(json: &str) -> Result<Self, crate::EngineError> {
        serde_json::from_str(json).map_err(|e| crate::EngineError::Parse(e.to_string()))
    }
}

/// What a command returns.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "result")]
pub enum Outcome {
    /// The change was made.
    Done,
    /// Images were opened, with their new ids; `skipped` lists files a folder held that are not supported images.
    Opened { images: Vec<ImageSummary>, skipped: Vec<Skipped> },
    /// One image's details.
    Image { image: ImageSummary },
    /// The queue.
    Images { images: Vec<ImageSummary>, selected: Option<ImageId> },
    /// The output size for the selected image.
    OutputSize { source: Dimensions, target: Dimensions },
    /// Whether AI upscaling can run.
    ModelsStatus { upscale: Availability },
}

/// A file that was not opened, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skipped {
    /// The file name (never the full path).
    pub name: String,
    /// Why.
    pub reason: String,
}

/// Whether an AI operation can run now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum Availability {
    /// It can, with this model on this connection.
    Ready { connection: String, model: String },
    /// It cannot; `reason` is safe to show.
    Unavailable { reason: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One of each variant. A new variant fails `id()`'s exhaustive match until it has an id, and fails this
    /// test until it is listed here and registered.
    fn one_of_each() -> Vec<Command> {
        vec![
            Command::FileOpen { paths: vec![] },
            Command::FileOpenFolder { path: PathBuf::from("/photos") },
            Command::ImageList,
            Command::ImageInspect { id: ImageId::new(1) },
            Command::ImageSelect { id: ImageId::new(1) },
            Command::ImageRemove { id: ImageId::new(1) },
            Command::EnhanceSetScale { request: ScaleRequest::default() },
            Command::EnhanceOutputSize,
            Command::ModelsStatus,
            Command::ViewSetComparison { mode: ComparisonMode::Split },
        ]
    }

    #[test]
    fn every_command_is_registered_once() {
        let all = one_of_each();
        assert_eq!(all.len(), COMMANDS.len(), "every registered command has a variant and vice versa");
        for c in &all {
            assert_eq!(COMMANDS.iter().filter(|i| i.id == c.id()).count(), 1, "{} registered once", c.id());
            assert_eq!(c.info().id, c.id());
        }
    }

    #[test]
    fn json_round_trips_and_uses_the_registered_id() {
        for c in one_of_each() {
            let json = serde_json::to_string(&c).unwrap();
            assert!(json.contains(&format!("\"command\":\"{}\"", c.id())), "{json}");
            assert_eq!(Command::from_json(&json).unwrap(), c);
        }
    }

    #[test]
    fn json_forms_documented_in_the_registry_parse() {
        let parsed = Command::from_json(r#"{"command":"enhance.set_scale","args":{"request":{"kind":"width","width":8192}}}"#).unwrap();
        assert_eq!(parsed, Command::EnhanceSetScale { request: ScaleRequest::Width { width: 8192 } });
        let parsed = Command::from_json(r#"{"command":"view.set_comparison","args":{"mode":"side_by_side"}}"#).unwrap();
        assert_eq!(parsed, Command::ViewSetComparison { mode: ComparisonMode::SideBySide });
        assert_eq!(Command::from_json(r#"{"command":"image.list"}"#).unwrap(), Command::ImageList);
    }

    #[test]
    fn unknown_commands_are_parse_errors() {
        assert!(matches!(Command::from_json(r#"{"command":"enhance.run"}"#), Err(crate::EngineError::Parse(_))));
        assert!(matches!(Command::from_json("not json"), Err(crate::EngineError::Parse(_))));
    }
}
