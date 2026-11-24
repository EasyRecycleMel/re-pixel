# 2026-11-24 — Menus, settings and Preferences

## Done

- **Menus** (craft-menu): File (Open Images…, Open Folder…, Remove from Queue, Quit), Edit (Preferences…),
  View (Fit on Screen, 100%, Zoom In, Zoom Out, the comparison modes), Window (show or hide Enhancement, Image Info
  and Queue; Reset Panels) and Help (About RePixel). On macOS they are in the system menu bar, with About,
  Settings… (⌘,) and Quit (⌘Q) in the app menu. On Windows and Linux they are the framework's in-window bar, with F10
  and Alt mnemonics. Items show their keys and follow the app's state: Remove from Queue needs a selection, the
  comparison modes that need a result are disabled, and the panel items are checked while the panel shows.
- **Commands**: every menu item, button and key runs a registered command through `RePixelApp::run_command`
  (`FileCommands`, `AppCommands`, `CompareCommands`, `PanelCommands`, and the canvas's `ViewCommands`).
- **Settings** (craft-settings, `config.toml`): appearance (dark, light or match system), the scale a session starts
  at, and the dock layout (moves, resizes and hidden panels survive a restart). Window size and position are kept in
  `windows.toml` beside them. Saves are debounced while running and flushed on quit. `REPIXEL_CONFIG_DIR` overrides
  the folder; set and empty, nothing is written.
- **Preferences** window: the framework's `PreferencesWindow` over a `SettingsDocument` of the settings (Interface
  and Enhancement pages, search, OK, Cancel and Apply). Applying a new appearance takes effect immediately.
- **About**: the framework's About dialog with the version and a one-line description.

## Verified

`cargo xtask ci` passes. Headless window tests:
- the in-window menu bar shows File, View, Window and Help on Linux and is absent on macOS;
- Preferences opens with its pages;
- About shows the version;
- after a restart, a hidden Queue stays hidden and the stored appearance and starting scale are read back.

The real app ran with the system menu bar installed. The native macOS menu's contents were not inspected (that
needs accessibility access, which was not requested). Found and fixed on the way: the framework draws no in-window
bar for the macOS platform, so the bar is now laid out for the platform the shell reports.

## Not done

- "Match System" uses the framework's System mode. Whether it follows a live OS appearance change without the
  facade's `platform-appearance` feature was not checked.
- Keyboard Shortcuts editing (craft-menu's dialog) and a recent-files list.
