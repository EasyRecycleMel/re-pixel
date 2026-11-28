//! RePixel's settings, stored by `craft-settings` in `config.toml` (atomic saves, a backup, damaged files moved
//! aside, migrations), and the Preferences window's model over them.
//!
//! The file goes where `craft-settings` puts it: `~/Library/Application Support/repixel/` on macOS,
//! `%APPDATA%\repixel\` on Windows, `~/.config/repixel/` on Linux. `REPIXEL_CONFIG_DIR` overrides the folder; set
//! and empty, it keeps settings in memory only (tests, agents).

use craft::settings::{DocumentMut, MigrateError, Settings};
use craft::theme::ModeChoice;
use craft::ui::patterns::preferences::{PageInfo, SettingRule, SettingsDocument, StandardPage};
use repixel_core::{ExportFormat, ExportSpec, JpegQuality};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Every setting. Each top-level table is a page of the Preferences window.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    /// The Interface page.
    pub interface: Interface,
    /// The Enhancement page.
    pub enhancement: EnhancementPrefs,
    /// The Export page.
    pub export: ExportPrefs,
}

/// How results are saved.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ExportPrefs {
    /// `"png"` or `"jpeg"`.
    pub format: String,
    /// JPEG quality, 1 to 100.
    pub quality: i64,
    /// Added to the original's name (`photo` → `photo-repixel.png`).
    pub suffix: String,
    /// The folder results are saved in; empty: beside each original.
    pub folder: String,
    /// Save each result as soon as it is made (Enhance and Enhance All).
    pub save_automatically: bool,
}

impl Default for ExportPrefs {
    fn default() -> Self {
        ExportPrefs { format: "png".to_owned(), quality: 92, suffix: "-repixel".to_owned(), folder: String::new(), save_automatically: false }
    }
}

/// How the window looks and is laid out.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Interface {
    /// `"dark"`, `"light"` or `"system"`.
    pub appearance: String,
    /// Whether the settings column at the end edge shows. Not shown in Preferences (Window menu).
    pub side_panel: bool,
    /// Whether the image list under the viewport shows. Not shown in Preferences (Window menu, the view bar's arrow).
    pub queue: bool,
    /// The image list's height in points, as its divider was dragged; 0 for the default. Not shown in Preferences.
    pub queue_height: f32,
}

impl Default for Interface {
    fn default() -> Self {
        Interface { appearance: "dark".to_owned(), side_panel: true, queue: true, queue_height: 0.0 }
    }
}

/// What a new session starts with.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct EnhancementPrefs {
    /// The scale factor a session starts at: `"1"`, `"2"`, `"4"`, `"6"` or `"8"`.
    pub default_scale: String,
    /// Which model "Photo" runs: `"detailed"` (recommended) or `"faster"`.
    pub photo_model: String,
}

impl Default for EnhancementPrefs {
    fn default() -> Self {
        EnhancementPrefs { default_scale: "4".to_owned(), photo_model: "detailed".to_owned() }
    }
}

impl Settings for Prefs {
    const APP_ID: &'static str = "repixel";
    const SCHEMA_VERSION: u32 = 2;

    /// Version 1 kept the dock's layout as JSON; the window has fixed regions since, shown or hidden.
    fn migrate(from: u32, doc: &mut DocumentMut) -> Result<(), MigrateError> {
        if from < 2
            && let Some(interface) = doc.get_mut("interface").and_then(|i| i.as_table_like_mut())
        {
            let _ = interface.remove("dockLayout");
        }
        Ok(())
    }
}

impl Prefs {
    /// The appearance as the framework's mode; an unknown value is dark.
    pub fn mode(&self) -> ModeChoice {
        match self.interface.appearance.as_str() {
            "light" => ModeChoice::Light,
            "system" => ModeChoice::System,
            _ => ModeChoice::Dark,
        }
    }

    /// What an export writes: the format, the quality and the name suffix, with safe fallbacks.
    pub fn export_spec(&self) -> ExportSpec {
        let quality = u8::try_from(self.export.quality).ok().and_then(|q| JpegQuality::new(q).ok()).unwrap_or(JpegQuality::DEFAULT);
        let format = if self.export.format == "jpeg" { ExportFormat::Jpeg { quality } } else { ExportFormat::Png };
        let suffix = if self.export.suffix.trim().is_empty() { ExportSpec::default().suffix } else { self.export.suffix.trim().to_owned() };
        ExportSpec { format, suffix }
    }

    /// The folder results go to, or `None` for beside each original.
    pub fn export_folder(&self) -> Option<PathBuf> {
        let folder = self.export.folder.trim();
        (!folder.is_empty()).then(|| PathBuf::from(folder))
    }

    /// Which model "Photo" runs; anything unknown is the detailed one.
    pub fn photo_version(&self) -> repixel_core::PhotoVersion {
        if self.enhancement.photo_model == "faster" { repixel_core::PhotoVersion::Faster } else { repixel_core::PhotoVersion::Detailed }
    }

    /// The scale a session starts at, within the factors the panel offers.
    pub fn default_scale(&self) -> f64 {
        match self.enhancement.default_scale.as_str() {
            "1" => 1.0,
            "2" => 2.0,
            "6" => 6.0,
            "8" => 8.0,
            _ => 4.0,
        }
    }
}

/// The Preferences window's model over `saved`.
pub(crate) fn document(saved: Prefs) -> Option<SettingsDocument<Prefs>> {
    let rules = vec![
        SettingRule::new("interface.appearance").label("Appearance").choices(&[("dark", "Dark"), ("light", "Light"), ("system", "Match System")]),
        SettingRule::new("interface.sidePanel").hidden(),
        SettingRule::new("interface.queue").hidden(),
        SettingRule::new("interface.queueHeight").hidden(),
        SettingRule::new("enhancement.defaultScale").label("Default scale").help("The scale factor a new session starts at: 1, 2, 4, 6 or 8.").choices(&[
            ("1", "1\u{d7}"),
            ("2", "2\u{d7}"),
            ("4", "4\u{d7}"),
            ("6", "6\u{d7}"),
            ("8", "8\u{d7}"),
        ]),
        SettingRule::new("enhancement.photoModel")
            .label("Photo model")
            .help("Which model Photo runs: Detailed has the most detail; Faster (Real-ESRGAN x4plus) is about twice as fast and softer.")
            .choices(&[("detailed", "Detailed (recommended)"), ("faster", "Faster")]),
        SettingRule::new("export.format").label("Format").choices(&[("png", "PNG"), ("jpeg", "JPEG")]),
        SettingRule::new("export.quality").label("JPEG quality").int(1..=100).shown_when("export.format", "jpeg"),
        SettingRule::new("export.suffix").label("Name suffix").help("Added to the original's name, so a result never takes it."),
        SettingRule::new("export.folder").label("Folder").help("Where results are saved. Empty: beside each original."),
        SettingRule::new("export.saveAutomatically").label("Save each result when it is done"),
    ];
    let pages = vec![StandardPage::Interface.info(), PageInfo::new("enhancement", "Enhancement"), PageInfo::new("export", "Export")];
    SettingsDocument::new(saved).ok().map(|d| d.pages(pages).rules(rules))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_values_fall_back_safely() {
        let mut p = Prefs::default();
        p.interface.appearance = "sepia".into();
        p.enhancement.default_scale = "3".into();
        assert_eq!(p.mode(), ModeChoice::Dark);
        assert_eq!(p.default_scale(), 4.0);
        p.export.quality = 400;
        p.export.format = "jpeg".into();
        p.export.suffix = "  ".into();
        let spec = p.export_spec();
        assert_eq!(spec.format, ExportFormat::Jpeg { quality: JpegQuality::DEFAULT });
        assert_eq!(spec.suffix, "-repixel", "an empty suffix would let a result take the original's name");
    }
}
