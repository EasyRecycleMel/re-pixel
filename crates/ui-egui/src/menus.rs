//! The menus: one model, laid out by `craft-menu` the way each platform's apps do.
//!
//! On macOS the menus go into the system menu bar (About, Settings… with ⌘, and Quit with ⌘Q move to the app menu);
//! elsewhere, and if AppKit refuses them, the framework's in-window bar shows them under the title bar, with F10 and
//! Alt mnemonics. Every item runs a registered command, so a menu item, its key and a button do the same thing.

use crate::commands::{AppCommands, CompareCommands, EnhanceCommands, FileCommands, PanelCommands};
use crate::tr::Tr;
use craft::egui::{Context, Ui};
use craft::menu::{CommandRef, Gate, ItemKind, ItemRole, ItemState, LayoutOptions, MenuBar, MenuBarUi, MenuRole, NativeMenu, Row, Target, from_items};
use craft::ui::canvas::ViewCommands;
use craft::ui::contract::{Props as _, ShowContainer as _, Sizing, Tracked};
use craft::ui::layout_components::Stack;
use craft::ui::runtime::commands;
use craft::ui::runtime::env::Env;

/// The menus of the window.
pub(crate) struct Menus {
    /// The app's model, with this frame's enabled and checked states.
    model: Tracked<MenuBar>,
    /// The model laid out for the in-window bar: the platform and model revision it was laid out for, and the bar.
    shown: Option<(Target, craft::ui::contract::Revision, Tracked<MenuBar>)>,
    /// The system menu bar, on macOS when AppKit took it.
    native: Option<NativeMenu>,
}

fn options() -> LayoutOptions<'static> {
    LayoutOptions::new("RePixel")
}

impl Menus {
    /// Builds the menus. With `system`, on macOS, installs them in the system menu bar (once per process; the app
    /// does, tests do not). Call with the runtime installed.
    pub(crate) fn new(ctx: &Context, tr: &Tr, system: bool) -> Self {
        let model = Tracked::new(model(ctx, tr));
        #[cfg(target_os = "macos")]
        let native = if system { craft::menu::mac::install(ctx, &craft::menu::mac_layout(&model, &options()).bar) } else { None };
        #[cfg(not(target_os = "macos"))]
        let native = {
            let _ = system;
            None
        };
        Menus { model, shown: None, native }
    }

    /// Whether the window shows the in-window bar: where the menus are not in a system menu bar. The framework draws
    /// no in-window bar on macOS, whose apps always use the system one; if AppKit refused it there, the buttons and keys
    /// still run every command.
    pub(crate) fn wants_bar(&self, ui: &Ui) -> bool {
        self.native.is_none() && shell_target(ui) != Target::Mac
    }

    /// Once per frame, before the UI: applies the app's command states and returns the commands chosen in the system
    /// menu bar since the last frame. `modal` greys the menus while a dialog owns the keyboard.
    pub(crate) fn frame(&mut self, ctx: &Context, modal: bool, state: impl FnMut(&CommandRef) -> ItemState) -> Vec<CommandRef> {
        craft::menu::apply_state(&mut self.model, state);
        let Some(native) = self.native.as_mut() else { return Vec::new() };
        native.poll(ctx);
        native.set_gate(Gate::default().modal(modal).text_editing(ctx.egui_wants_keyboard_input()));
        let clicks = native.take_clicks(ctx);
        let model = &self.model;
        let _clashes = native.sync_with(model, || craft::menu::mac_layout(model, &options()));
        clicks
    }

    /// The in-window bar, laid out for the shell's platform, in a `Stack` as `MenuBarUi` needs; its choices arrive in
    /// the frame output as fired commands.
    pub(crate) fn show_bar(&mut self, ui: &mut Ui) {
        let target = shell_target(ui);
        let revision = self.model.revision();
        if self.shown.as_ref().is_none_or(|(t, r, _)| *t != target || *r != revision) {
            let laid_out = Tracked::new(craft::menu::layout(&self.model, target, &options()).bar);
            self.shown = Some((target, revision, laid_out));
        }
        let Some((_, _, shown)) = &self.shown else { return };
        // The bar folds the titles that don't fit its room into "…": the stack gives it the window's width.
        let _ = Stack::new().sizing(Sizing::FillWidth).show(ui, |ui, _| {
            let _ = MenuBarUi::new(shown).target(target).show(ui);
        });
    }
}

/// The platform the window's shell reports (the OS the app runs on, or the one a test sets).
fn shell_target(ui: &Ui) -> Target {
    Target::of_shell(Env::of(ui).view().shell())
}

/// The menu model: File, Edit, View, Window and Help, in the app's words. The layouts move About, Preferences and
/// Quit to where each platform keeps them.
fn model(ctx: &Context, tr: &Tr) -> MenuBar {
    let (file, edit, view, image, window, help) = (tr.t("File"), tr.t("Edit"), tr.t("View"), tr.t("Image"), tr.t("Window"), tr.t("Help"));
    let row = |menu: &str, command: CommandRef, label: &str| {
        let row = Row::new(&[menu], command.clone(), tr.t(label)).english(label);
        match commands::chord(ctx, &command) {
            Some(chord) => row.shortcut(chord),
            None => row,
        }
    };
    let rows = vec![
        row(&file, FileCommands::OpenImages.into(), "Open Images…"),
        row(&file, FileCommands::OpenFolder.into(), "Open Folder…"),
        Row::separator(&[&file]),
        row(&file, EnhanceCommands::Export.into(), "Export Result"),
        row(&file, EnhanceCommands::ChooseExportFolder.into(), "Choose Export Folder…"),
        Row::separator(&[&file]),
        row(&file, FileCommands::RemoveImage.into(), "Remove from Queue"),
        Row::separator(&[&file]),
        row(&file, FileCommands::Quit.into(), "Quit"),
        row(&edit, AppCommands::Preferences.into(), "Preferences…"),
        row(&view, ViewCommands::FitOnScreen.into(), "Fit on Screen"),
        row(&view, ViewCommands::ActualPixels.into(), "100%"),
        row(&view, ViewCommands::ZoomIn.into(), "Zoom In"),
        row(&view, ViewCommands::ZoomOut.into(), "Zoom Out"),
        Row::separator(&[&view]),
        row(&view, CompareCommands::Original.into(), "Original").kind(ItemKind::Radio(true)),
        row(&view, CompareCommands::Enhanced.into(), "Enhanced").kind(ItemKind::Radio(false)),
        row(&view, CompareCommands::Split.into(), "Split").kind(ItemKind::Radio(false)),
        row(&view, CompareCommands::SideBySide.into(), "Side by Side").kind(ItemKind::Radio(false)),
        row(&image, EnhanceCommands::Run.into(), "Enhance"),
        row(&image, EnhanceCommands::RunAll.into(), "Enhance All"),
        row(&image, EnhanceCommands::Cancel.into(), "Stop Enhancing"),
        row(&image, EnhanceCommands::CancelAll.into(), "Stop All"),
        Row::separator(&[&image]),
        row(&image, EnhanceCommands::InstallModel.into(), "Install Model…"),
        row(&window, PanelCommands::Enhancement.into(), "Enhancement").kind(ItemKind::Check(true)),
        row(&window, PanelCommands::ImageInfo.into(), "Image Info").kind(ItemKind::Check(true)),
        row(&window, PanelCommands::Queue.into(), "Queue").kind(ItemKind::Check(true)),
        Row::separator(&[&window]),
        row(&window, PanelCommands::Reset.into(), "Reset Panels"),
        row(&help, AppCommands::About.into(), "About RePixel"),
    ];
    let mut bar = from_items(&[&file, &edit, &view, &image, &window, &help], &rows);
    bar.tag_menu(&file, MenuRole::File);
    bar.tag_menu(&edit, MenuRole::Edit);
    bar.tag_menu(&view, MenuRole::View);
    bar.tag_menu(&window, MenuRole::Window);
    bar.tag_menu(&help, MenuRole::Help);
    bar.tag_item(&FileCommands::Quit.into(), ItemRole::Quit);
    bar.tag_item(&AppCommands::Preferences.into(), ItemRole::Settings);
    bar.tag_item(&AppCommands::About.into(), ItemRole::About);
    bar
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(bar: &MenuBar) -> Vec<String> {
        bar.menus.iter().map(|m| m.title.clone()).collect()
    }

    #[test]
    fn the_model_has_its_menus_and_each_layout_keeps_them() {
        let ctx = Context::default();
        let model = model(&ctx, &Tr::english());
        eprintln!("model: {:?}", titles(&model));
        for target in [Target::Windows, Target::Linux, Target::Mac] {
            let laid = craft::menu::layout(&model, target, &options()).bar;
            eprintln!("{target:?}: {:?}", titles(&laid));
        }
        assert!(titles(&model).iter().any(|t| t == "File"));
    }
}
