//! RePixel's settings, stored by `craft-settings` in `config.toml` (atomic saves, a backup, damaged files moved
//! aside, migrations), and the Preferences window's model over them.
//!
//! The file goes where `craft-settings` puts it: `~/Library/Application Support/repixel/` on macOS,
//! `%APPDATA%\repixel\` on Windows, `~/.config/repixel/` on Linux. `REPIXEL_CONFIG_DIR` overrides the folder; set
//! and empty, it keeps settings in memory only (tests, agents).

use craft::settings::{DocumentMut, MigrateError, Settings};
use craft::theme::ModeChoice;
use craft::ui::patterns::preferences::{PageInfo, SettingRule, SettingsDocument, StandardPage};
use serde::{Deserialize, Serialize};

/// Every setting. Each top-level table is a page of the Preferences window.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    /// The Interface page.
    pub interface: Interface,
    /// The Enhancement page.
    pub enhancement: EnhancementPrefs,
}

/// How the window looks and is laid out.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Interface {
    /// `"dark"`, `"light"` or `"system"`.
    pub appearance: String,
    /// The dock's layout as the dock last left it (JSON). Empty: the default layout. Not shown in Preferences.
    pub dock_layout: String,
}

impl Default for Interface {
    fn default() -> Self {
        Interface { appearance: "dark".to_owned(), dock_layout: String::new() }
    }
}

/// What a new session starts with.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct EnhancementPrefs {
    /// The scale factor a session starts at: `"1"`, `"2"`, `"4"`, `"6"` or `"8"`.
    pub default_scale: String,
}

impl Default for EnhancementPrefs {
    fn default() -> Self {
        EnhancementPrefs { default_scale: "4".to_owned() }
    }
}

impl Settings for Prefs {
    const APP_ID: &'static str = "repixel";
    const SCHEMA_VERSION: u32 = 1;

    fn migrate(_from: u32, _doc: &mut DocumentMut) -> Result<(), MigrateError> {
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
        SettingRule::new("interface.dockLayout").hidden(),
        SettingRule::new("enhancement.defaultScale").label("Default scale").help("The scale factor a new session starts at: 1, 2, 4, 6 or 8.").choices(&[
            ("1", "1\u{d7}"),
            ("2", "2\u{d7}"),
            ("4", "4\u{d7}"),
            ("6", "6\u{d7}"),
            ("8", "8\u{d7}"),
        ]),
    ];
    let pages = vec![StandardPage::Interface.info(), PageInfo::new("enhancement", "Enhancement")];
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
    }
}
