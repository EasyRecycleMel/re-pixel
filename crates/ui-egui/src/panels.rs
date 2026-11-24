//! The window's regions: options bar, viewport body, queue, enhancement panel and status bar.
//!
//! Each region reads the engine's state and dispatches commands; none writes state itself. Sizes, colours and
//! type come from the framework's components and theme tokens.

use crate::app::RePixelApp;
use crate::commands::AppCommands;
use craft::behavior::{DisplayOrder, ItemSource, Selection};
use craft::egui::{Rect, Ui, pos2};
use craft::theme::TypeRole;
use craft::ui::buttons::Button;
use craft::ui::canvas::ViewCommands;
use craft::ui::choice::Segmented;
use craft::ui::contract::{ActivateOn, Bind, CollectionEvent, Entry, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _};
use craft::ui::display::{Shade, Spinner, Text};
use craft::ui::list::{ThumbAspect, ThumbSize};
use craft::ui::popover::DropVeil;
use craft::ui::tile_grid::{Tile, TileGrid};
use repixel_core::{ComparisonMode, ImageId, ScaleRequest};
use repixel_engine::{Availability, Command, ImageEntry, Outcome};
use repixel_image_io::ColorHandling;
use std::borrow::Cow;

/// The scale factors the panel offers as segments. Other sizes are set with a width or height (CLI or a later
/// custom-size field).
const FACTORS: [u32; 5] = [1, 2, 4, 6, 8];

/// The top bar: open, view, and the comparison mode.
pub(crate) fn options_bar(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    ui.horizontal(|ui| {
        open_buttons(ui, app);
        ui.separator();
        let has_image = app.engine().state().selected.is_some();
        if Button::command(ViewCommands::FitOnScreen).enabled(has_image).show(ui).clicked() {
            app.viewport.request(ViewCommands::FitOnScreen);
        }
        if Button::command(ViewCommands::ActualPixels).enabled(has_image).show(ui).clicked() {
            app.viewport.request(ViewCommands::ActualPixels);
        }
        ui.separator();
        let entries: Vec<Entry<ComparisonMode>> = ComparisonMode::ALL.iter().map(|&m| Entry::new(m, tr.t(comparison_label(m)))).collect();
        let current = app.engine().state().comparison;
        let out = Segmented::new(tr.t("Compare"), Bind::given(current), &entries).show(ui);
        if let Some(&mode) = out.events.committed() {
            app.dispatch(Command::ViewSetComparison { mode });
        }
    });
}

/// Open Images… and Open Folder…, through the app commands so their keys and the buttons do the same.
fn open_buttons(ui: &mut Ui, app: &mut RePixelApp) {
    let enabled = app.can_pick();
    if Button::command(AppCommands::OpenImages).enabled(enabled).show(ui).clicked() {
        app.pick(false);
    }
    if Button::command(AppCommands::OpenFolder).enabled(enabled).show(ui).clicked() {
        app.pick(true);
    }
}

fn comparison_label(mode: ComparisonMode) -> &'static str {
    match mode {
        ComparisonMode::Original => "Original",
        ComparisonMode::Enhanced => "Enhanced",
        ComparisonMode::Split => "Split",
        ComparisonMode::SideBySide => "Side by Side",
    }
}

/// The body: a drop target over the viewport, or the empty state while no image is open.
pub(crate) fn body(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let out = DropVeil::new(tr.t("Drop images or folders to open them")).show(ui, |ui, _| {
        if app.engine().state().images.is_empty() {
            empty_state(ui, app);
        } else {
            viewport(ui, app);
        }
    });
    if let Some(files) = out.dropped.clone() {
        let paths = files.files.into_iter().filter_map(|f| f.path).collect();
        app.open_dropped(paths);
    }
}

fn empty_state(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() / 3.0);
        let _ = Text::new(tr.t("Open an image to begin")).role(TypeRole::Title).show(ui);
        let _ = Text::new(tr.t("Drop images or a folder here, or open them.")).shade(Shade::Muted).show(ui);
        ui.horizontal(|ui| open_buttons(ui, app));
    });
}

/// The selected image in the comparison mode. The enhanced side shows what exists: today, no result.
fn viewport(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let state = app.engine().state();
    let Some(id) = state.selected else {
        app.viewport.clear();
        return;
    };
    let comparison = state.comparison;
    if comparison == ComparisonMode::Enhanced {
        no_result(ui, &tr);
        return;
    }
    if comparison == ComparisonMode::SideBySide {
        ui.columns(2, |cols| {
            if let [left, right] = cols {
                original(left, app, id);
                no_result(right, &tr);
            }
        });
        return;
    }
    if comparison == ComparisonMode::Split {
        let _ = Text::new(tr.t("Split view: the enhanced side appears once there is a result to compare.")).shade(Shade::Muted).show(ui);
    }
    original(ui, app, id);
}

/// The source image on the canvas, or its loading or error state.
fn original(ui: &mut Ui, app: &mut RePixelApp, id: ImageId) {
    let tr = app.tr().clone();
    let Some(loader) = app.loader.as_ref() else {
        let _ = Text::new(tr.t("Images cannot be shown in this session.")).shade(Shade::Muted).show(ui);
        return;
    };
    if let Some(error) = loader.error(id) {
        let _ = Text::new(format!("{} {error}", tr.t("This image could not be shown:"))).show(ui);
        return;
    }
    match loader.shown(id) {
        Some(shown) => {
            let image = shown.image.clone();
            let revision = shown.revision;
            app.viewport.show(ui, &tr.t("Original"), id, &image, revision);
        }
        None => {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() / 3.0);
                let _ = Spinner::new().label(tr.t("Loading image")).show(ui);
            });
        }
    }
}

fn no_result(ui: &mut Ui, tr: &crate::Tr) {
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() / 3.0);
        let _ = Text::new(tr.t("No enhanced result")).role(TypeRole::BodyStrong).show(ui);
        let _ = Text::new(tr.t("AI upscaling is not available in this build, so there is nothing to compare yet.")).shade(Shade::Muted).show(ui);
    });
}

/// The queue: one tile per open image, its thumbnail once decoded. Picking a tile selects the image.
pub(crate) fn queue(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let state = app.engine().state();
    let items: Vec<QueueItem> = state
        .images
        .iter()
        .map(|image| QueueItem {
            id: image.id,
            name: image.file_name(),
            texture: app.loader.as_ref().and_then(|l| l.thumb(image.id)).map(|t| (t.id(), t.size())),
            failed: app.loader.as_ref().is_some_and(|l| l.error(image.id).is_some()),
        })
        .collect();
    let at = state.selected.and_then(|id| items.iter().position(|i| i.id == id)).unwrap_or(0);
    let mut selection = Selection::single(at);
    let grid = TileGrid::<usize>::new(tr.t("Queue"))
        .thumb_size(ThumbSize::Small)
        .select(SelectMode::Single)
        .activate(ActivateOn::Click)
        .natural_height(true)
        .selection(Bind::bound(&mut selection))
        .show_items(ui, &Order(&items), &mut |key, _| {
            let Some(item) = items.get(*key) else { return Tile::new(String::new()) };
            let mut tile = Tile::new(item.name.clone());
            if let Some((texture, [w, h])) = item.texture {
                let aspect = ThumbAspect::new(w.clamp(1, usize::from(u16::MAX)) as u16, h.clamp(1, usize::from(u16::MAX)) as u16);
                tile = tile.thumb(aspect, move |cx, rect| {
                    cx.picture(texture, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), 0.0);
                });
            }
            if item.failed {
                tile = tile.tooltip(tr.t("This image could not be decoded"));
            }
            tile
        });
    for event in grid.response.events {
        if let CollectionEvent::Activate(key) = event
            && let Some(item) = items.get(key)
        {
            app.dispatch(Command::ImageSelect { id: item.id });
        }
    }
}

struct QueueItem {
    id: ImageId,
    name: String,
    texture: Option<(craft::egui::TextureId, [usize; 2])>,
    failed: bool,
}

struct Order<'a>(&'a [QueueItem]);

impl DisplayOrder<usize> for Order<'_> {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn key(&self, at: usize) -> usize {
        at
    }

    fn index_of(&self, key: &usize) -> Option<usize> {
        (*key < self.0.len()).then_some(*key)
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.0.get(at).map(|item| Cow::Borrowed(item.name.as_str()))
    }
}

impl ItemSource<usize> for Order<'_> {}

/// The end panel: the image, the model, the scale and the output size.
pub(crate) fn enhancement(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    ui.vertical(|ui| {
        image_info(ui, app);
        ui.add_space(ui.spacing().item_spacing.y);

        let _ = Text::new(tr.t("Enhancement")).role(TypeRole::Heading).show(ui);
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

/// The selected image's facts: from its header (engine) and, once decoded, how its colours were handled.
fn image_info(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let _ = Text::new(tr.t("Image")).role(TypeRole::Heading).show(ui);
    let Some(image) = app.engine().state().selected_image().cloned() else {
        let _ = Text::new(tr.t("No image selected")).shade(Shade::Muted).show(ui);
        return;
    };
    for line in info_lines(&image, &tr) {
        let _ = Text::new(line).shade(Shade::Muted).show(ui);
    }
    let decoded = app.loader.as_ref().and_then(|l| l.shown(image.id)).map(|s| (s.image.color.clone(), s.image.warnings.clone()));
    if let Some((color, warnings)) = decoded {
        let color = match color {
            ColorHandling::AssumedSrgb => tr.t("Colour: no profile, shown as sRGB"),
            ColorHandling::AlreadySrgb => tr.t("Colour: sRGB profile"),
            ColorHandling::Converted => tr.t("Colour: embedded profile converted to sRGB for display"),
            ColorHandling::NotApplied(why) => format!("{} {why}", tr.t("Colour: profile not applied:")),
        };
        let _ = Text::new(color).shade(Shade::Muted).show(ui);
        for warning in warnings {
            let _ = Text::new(format!("{} {warning}", tr.t("Note:"))).shade(Shade::Muted).show(ui);
        }
    }
}

fn info_lines(image: &ImageEntry, tr: &crate::Tr) -> Vec<String> {
    let mut lines = vec![image.file_name(), format!("{} \u{b7} {:.1} MP", image.dimensions, image.dimensions.megapixels())];
    let mut format = image.format.to_uppercase();
    if let Some(bits) = image.bits_per_sample {
        format.push_str(&format!(" \u{b7} {bits}-bit"));
    }
    if let Some(model) = &image.color_model {
        format.push_str(&format!(" \u{b7} {model}"));
    }
    if image.has_alpha == Some(true) {
        format.push_str(&format!(" \u{b7} {}", tr.t("alpha")));
    }
    lines.push(format);
    lines.push(human_bytes(image.file_bytes));
    lines
}

fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 { format!("{bytes} B") } else { format!("{value:.1} {}", UNITS[unit]) }
}

/// The output size of the selected image, or why there is none. Asked of the engine, as the CLI asks it.
fn output_line(app: &mut RePixelApp) -> String {
    let tr = app.tr().clone();
    if app.unavailable(&Command::EnhanceOutputSize).is_some() {
        return tr.t("Open an image to see its output size.");
    }
    match app.engine_query(Command::EnhanceOutputSize) {
        Ok(Outcome::OutputSize { source, target }) => format!("{source} \u{2192} {target} ({:.1} MP)", target.megapixels()),
        Ok(_) => String::new(),
        Err(e) => e,
    }
}

/// The bottom bar: the selection, the zoom, AI availability and the last error.
pub(crate) fn status(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let state = app.engine().state();
    let images = match state.selected_image() {
        Some(image) => format!("{} \u{b7} {} \u{b7} {} / {}", image.file_name(), image.dimensions, position(state, image.id), state.images.len()),
        None => tr.t("No image open"),
    };
    let zoom = app.viewport.zoom_percent().map(|z| format!("{z:.0}%"));
    let error = app.last_error().map(str::to_owned);
    ui.horizontal(|ui| {
        let _ = Text::new(images).shade(Shade::Muted).show(ui);
        if let Some(zoom) = zoom {
            ui.separator();
            let _ = Text::new(zoom).shade(Shade::Muted).show(ui);
        }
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

fn position(state: &repixel_engine::State, id: ImageId) -> usize {
    state.images.iter().position(|i| i.id == id).map_or(0, |i| i + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_sizes_read_naturally() {
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(1_500_000), "1.5 MB");
        assert_eq!(human_bytes(3_200_000_000), "3.2 GB");
    }
}
