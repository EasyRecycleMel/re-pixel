//! The window's regions: options bar, enhancement panel, status bar and the viewport body.
//!
//! Each region reads the engine's state and dispatches commands; none writes state itself. Sizes, colours and
//! type come from the framework's components and theme tokens.

use crate::app::RePixelApp;
use craft::egui::Ui;
use craft::theme::TypeRole;
use craft::ui::buttons::Button;
use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, clicked};
use craft::ui::display::{Shade, Text};
use repixel_core::{ComparisonMode, ScaleRequest};
use repixel_engine::{Availability, Command, Outcome};

/// The scale factors the panel offers as segments. Other sizes are set with a width or height (CLI or a later
/// custom-size field).
const FACTORS: [u32; 5] = [1, 2, 4, 6, 8];

/// The top bar: open, and the comparison mode.
pub(crate) fn options_bar(ui: &mut Ui, app: &mut RePixelApp) {
    ui.horizontal(|ui| {
        open_button(ui, app);
        let tr = app.tr().clone();
        let entries: Vec<Entry<ComparisonMode>> = ComparisonMode::ALL.iter().map(|&m| Entry::new(m, tr.t(comparison_label(m)))).collect();
        let current = app.engine().state().comparison;
        let out = Segmented::new(tr.t("Compare"), Bind::given(current), &entries).show(ui);
        if let Some(&mode) = out.events.committed() {
            app.dispatch(Command::ViewSetComparison { mode });
        }
    });
}

/// The Open button. Disabled, with the engine's reason as its tooltip, while `file.open` cannot run.
fn open_button(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let probe = Command::FileOpen { paths: Vec::new() };
    let mut button = Button::new(tr.t("Open Image…"));
    if let Some(reason) = app.unavailable(&probe) {
        button = button.enabled(false).tooltip(reason);
    }
    // The native file dialog is wired with image decoding (Phase 2): until then the button cannot be enabled.
    let _ = clicked(&button.show(ui));
}

fn comparison_label(mode: ComparisonMode) -> &'static str {
    match mode {
        ComparisonMode::Original => "Original",
        ComparisonMode::Enhanced => "Enhanced",
        ComparisonMode::Split => "Split",
        ComparisonMode::SideBySide => "Side by Side",
    }
}

/// The end panel: model, scale and output size.
pub(crate) fn enhancement(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    ui.vertical(|ui| {
        let _ = Text::new(tr.t("Enhancement")).role(TypeRole::Heading).show(ui);
        ui.add_space(ui.spacing().item_spacing.y);

        let _ = Text::new(tr.t("AI Model")).role(TypeRole::BodyStrong).show(ui);
        // The shared AI client's own answer; no picker is offered over nothing (docs/model-support.md).
        let line = match app.upscale() {
            Availability::Ready { connection, model } => format!("{model} \u{b7} {connection}"),
            Availability::Unavailable { reason } => format!("{} {reason}", tr.t("AI upscaling is not available:")),
        };
        let _ = Text::new(line).shade(Shade::Muted).show(ui);
        ui.add_space(ui.spacing().item_spacing.y);

        let _ = Text::new(tr.t("Scale")).role(TypeRole::BodyStrong).show(ui);
        let entries: Vec<Entry<u32>> = FACTORS.iter().map(|&f| Entry::new(f, format!("{f}\u{d7}"))).collect();
        let current = match app.engine().state().scale {
            ScaleRequest::Factor { factor } => FACTORS.iter().copied().find(|&f| f64::from(f) == factor).unwrap_or(0),
            _ => 0,
        };
        let out = Segmented::new(tr.t("Scale"), Bind::given(current), &entries).show(ui);
        if let Some(&factor) = out.events.committed() {
            app.dispatch(Command::EnhanceSetScale { request: ScaleRequest::Factor { factor: f64::from(factor) } });
        }
        ui.add_space(ui.spacing().item_spacing.y);

        let _ = Text::new(tr.t("Output")).role(TypeRole::BodyStrong).show(ui);
        let line = output_line(app);
        let _ = Text::new(line).shade(Shade::Muted).show(ui);
    });
}

/// The output size of the selected image, or why there is none. Asked of the engine, as the CLI asks it.
fn output_line(app: &mut RePixelApp) -> String {
    let tr = app.tr().clone();
    if app.unavailable(&Command::EnhanceOutputSize).is_some() {
        return tr.t("Open an image to see its output size.");
    }
    // A query: it changes nothing, so it runs directly rather than through `dispatch`.
    match app.engine_query(Command::EnhanceOutputSize) {
        Ok(Outcome::OutputSize { source, target }) => format!("{source} \u{2192} {target} ({:.1} MP)", target.megapixels()),
        Ok(_) => String::new(),
        Err(e) => e,
    }
}

/// The bottom bar.
pub(crate) fn status(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let state = app.engine().state();
    let images = match state.selected_image() {
        Some(image) => format!("{} \u{b7} {}", image.file_name(), image.dimensions),
        None => tr.t("No image open"),
    };
    let error = app.last_error().map(str::to_owned);
    ui.horizontal(|ui| {
        let _ = Text::new(images).shade(Shade::Muted).show(ui);
        ui.separator();
        // Never claim acceleration that is not running (docs/hardware-support.md).
        let inference = match app.upscale() {
            Availability::Ready { model, .. } => format!("{} {model}", tr.t("Model:")),
            Availability::Unavailable { .. } => tr.t("AI upscaling unavailable"),
        };
        let _ = Text::new(inference).shade(Shade::Muted).show(ui);
        if let Some(error) = error {
            ui.separator();
            let _ = Text::new(error).show(ui);
        }
    });
}

/// The body: the comparison viewport, or the empty state while no image is open.
pub(crate) fn viewport(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    if app.engine().state().images.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() / 3.0);
            let _ = Text::new(tr.t("Open an image to begin")).role(TypeRole::Title).show(ui);
            open_button(ui, app);
        });
    }
}
