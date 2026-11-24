//! The window's contents: the options and status bars, the dock under a drop target, and each dock panel.
//!
//! Every region is built from framework components (`Bar`, `Section`, `Field`, `StatusReadout`, `DockArea`), which
//! carry the theme's spacing, surfaces and type. Each region reads the engine's state and dispatches commands; none
//! writes state itself.

use crate::app::RePixelApp;
use crate::commands::FileCommands;
use crate::dock::Panels;
use craft::behavior::kurbo::Size;
use craft::behavior::{DisplayOrder, ItemSource, PixelSize, Selection};
use craft::egui::{Rect, Ui, pos2};
use craft::theme::TypeRole;
use craft::ui::bars::{Bar, BarKind, StatusReadout, StatusValues};
use craft::ui::buttons::Button;
use craft::ui::canvas::ViewCommands;
use craft::ui::choice::Segmented;
use craft::ui::contract::{ActivateOn, Bind, CollectionEvent, Entry, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _};
use craft::ui::display::{Divider, Shade, Spinner, Text};
use craft::ui::docking::DockConfig;
use craft::ui::form::Field;
use craft::ui::list::{ThumbAspect, ThumbSize};
use craft::ui::patterns::dock::DockArea;
use craft::ui::popover::DropVeil;
use craft::ui::sections::Section;
use craft::ui::tile_grid::{Tile, TileGrid};
use repixel_core::{ComparisonMode, ImageId, ScaleRequest};
use repixel_engine::{Availability, Command, Outcome};
use repixel_image_io::ColorHandling;
use std::borrow::Cow;

/// The scale factors the panel offers as segments. Other sizes are set with a width or height (CLI or a later
/// custom-size field).
const FACTORS: [u32; 5] = [1, 2, 4, 6, 8];

/// The options bar: opening images on the start side, view and comparison on the end side.
pub(crate) fn options_bar(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let has_image = app.engine().state().selected.is_some();
    let mut view_request = None;
    let mut comparison = None;
    let mut open = None;
    let current = app.engine().state().comparison;
    // Modes that show a result need one; until a model can run there is none, and each says why it is off.
    let has_result = app.has_result();
    let entries: Vec<Entry<ComparisonMode>> = ComparisonMode::ALL
        .iter()
        .map(|&m| {
            let entry = Entry::new(m, tr.t(comparison_label(m)));
            if m.needs_result() && !has_result { entry.enabled(false).disabled_reason(tr.t("Needs an enhanced result")) } else { entry }
        })
        .collect();
    let can_pick = app.can_pick();
    let _ = Bar::new(tr.t("Options"), BarKind::Options)
        .trailing(|ui, _| {
            if Button::command(ViewCommands::FitOnScreen).enabled(has_image).show(ui).clicked() {
                view_request = Some(ViewCommands::FitOnScreen);
            }
            if Button::command(ViewCommands::ActualPixels).enabled(has_image).show(ui).clicked() {
                view_request = Some(ViewCommands::ActualPixels);
            }
            Divider::vertical().show(ui);
            Field::new(tr.t("Compare")).show(ui, |ui, _| {
                let out = Segmented::new(tr.t("Compare"), Bind::given(current), &entries).enabled(has_image).show(ui);
                comparison = out.events.committed().copied();
            });
        })
        .show(ui, |ui, _| {
            if Button::command(FileCommands::OpenImages).enabled(can_pick).show(ui).clicked() {
                open = Some(false);
            }
            if Button::command(FileCommands::OpenFolder).enabled(can_pick).show(ui).clicked() {
                open = Some(true);
            }
        });
    if let Some(command) = view_request {
        app.viewport.request(command);
    }
    if let Some(mode) = comparison {
        app.dispatch(Command::ViewSetComparison { mode });
    }
    if let Some(folder) = open {
        app.pick(folder);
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

/// The status bar: the zoom and a document readout while an image is shown, the queue position, the last error,
/// and whether AI upscaling can run.
pub(crate) fn status(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let state = app.engine().state();
    let selected = state.selected_image().map(|i| (i.id, i.dimensions, i.file_name()));
    let count = state.images.len();
    let selected_id = selected.as_ref().map(|(id, ..)| *id);
    let position = selected_id.and_then(|id| state.images.iter().position(|i| i.id == id)).map_or(0, |i| i + 1);
    let shown = selected_id.and_then(|id| app.loader.as_ref().and_then(|l| l.shown(id)).map(|_| id));
    let error = app.last_error().map(str::to_owned);
    let ai = match app.upscale() {
        Availability::Ready { model, .. } => format!("{} {model}", tr.t("Model:")),
        Availability::Unavailable { .. } => tr.t("AI upscaling unavailable"),
    };
    let mut item = app.status_item;
    let _ = Bar::new(tr.t("Status"), BarKind::Status)
        .trailing(|ui, _| {
            // Never claim acceleration that is not running (docs/hardware-support.md).
            let _ = Text::new(ai.clone()).shade(Shade::Muted).show(ui);
        })
        .show(ui, |ui, _| {
            match (&selected, shown) {
                (Some((_, dimensions, name)), Some(_)) => {
                    let mut values = StatusValues::default();
                    values.document_dimensions = Some(PixelSize::new(dimensions.width(), dimensions.height()));
                    let size = Size::new(f64::from(dimensions.width()), f64::from(dimensions.height()));
                    if let Some(picked) = StatusReadout::new(Bind::bound(app.viewport.view_mut()), size, item, &values).show(ui).item {
                        item = picked;
                    }
                    Divider::vertical().show(ui);
                    let _ = Text::new(format!("{name} \u{b7} {position} / {count}")).shade(Shade::Muted).show(ui);
                }
                (Some((_, _, name)), None) => {
                    let _ = Text::new(format!("{name} \u{b7} {position} / {count}")).shade(Shade::Muted).show(ui);
                }
                (None, _) => {
                    let _ = Text::new(tr.t("No image open")).shade(Shade::Muted).show(ui);
                }
            }
            if let Some(error) = &error {
                Divider::vertical().show(ui);
                let _ = Text::new(error.clone()).show(ui);
            }
        });
    app.status_item = item;
}

/// The body: the dock under a drop target for files and folders.
pub(crate) fn body(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let out = DropVeil::new(tr.t("Drop images or folders to open them")).show(ui, |ui, _| {
        let mut workspace = app.workspace.clone();
        let Some(specs) = app.specs.take() else { return };
        {
            let mut panels = Panels { app: &mut *app };
            let _ = DockArea::new(tr.t("Workspace"), Bind::bound(&mut workspace), &specs, &mut panels, DockConfig::default()).show(ui);
        }
        app.specs = Some(specs);
        app.workspace = workspace;
    });
    if let Some(files) = out.dropped.clone() {
        let paths = files.files.into_iter().filter_map(|f| f.path).collect();
        app.open_dropped(paths);
    }
}

/// The canvas group: the selected image in the comparison mode, or the empty state.
pub(crate) fn canvas(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let state = app.engine().state();
    let Some(id) = state.selected else {
        app.viewport.clear();
        empty_state(ui, app);
        return;
    };
    // Modes that show a result say there is none (automation can still set them).
    if state.comparison.needs_result() {
        centered(ui, |ui| {
            let _ = Text::new(tr.t("No enhanced result")).role(TypeRole::Title).show(ui);
            let _ = Text::new(tr.t("AI upscaling is not available in this build, so there is nothing to compare yet.")).shade(Shade::Muted).show(ui);
        });
        return;
    }
    original(ui, app, id);
}

fn empty_state(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let can_pick = app.can_pick();
    let mut open = None;
    centered(ui, |ui| {
        let _ = Text::new(tr.t("Open an image to begin")).role(TypeRole::Title).show(ui);
        let _ = Text::new(tr.t("Drop images or a folder anywhere in this window, or open them.")).shade(Shade::Muted).show(ui);
        ui.add_space(ui.spacing().item_spacing.y * 2.0);
        if Button::command(FileCommands::OpenImages).enabled(can_pick).show(ui).clicked() {
            open = Some(false);
        }
        if Button::command(FileCommands::OpenFolder).enabled(can_pick).show(ui).clicked() {
            open = Some(true);
        }
    });
    if let Some(folder) = open {
        app.pick(folder);
    }
}

/// Content centred in the room offered, both ways.
fn centered(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let room = ui.available_rect_before_wrap();
    ui.scope_builder(craft::egui::UiBuilder::new().max_rect(room).layout(craft::egui::Layout::top_down(craft::egui::Align::Center)), |ui| {
        ui.add_space((room.height() * 0.38).max(0.0));
        add(ui);
    });
}

/// The source image on the canvas, or its loading or error state.
fn original(ui: &mut Ui, app: &mut RePixelApp, id: ImageId) {
    let tr = app.tr().clone();
    let Some(loader) = app.loader.as_ref() else {
        centered(ui, |ui| {
            let _ = Text::new(tr.t("Images cannot be shown in this session.")).shade(Shade::Muted).show(ui);
        });
        return;
    };
    if let Some(error) = loader.error(id) {
        let error = error.to_owned();
        centered(ui, |ui| {
            let _ = Text::new(tr.t("This image could not be shown")).role(TypeRole::BodyStrong).show(ui);
            let _ = Text::new(error).shade(Shade::Muted).show(ui);
        });
        return;
    }
    match loader.shown(id) {
        Some(shown) => {
            let image = shown.image.clone();
            let revision = shown.revision;
            app.viewport.show(ui, &tr.t("Original"), id, &image, revision);
        }
        None => centered(ui, |ui| {
            let _ = Spinner::new().label(tr.t("Loading image")).show(ui);
        }),
    }
}

/// The queue: one tile per open image, its thumbnail once decoded. Picking a tile selects the image.
pub(crate) fn queue(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let state = app.engine().state();
    if state.images.is_empty() {
        let _ = Text::new(tr.t("Opened images appear here.")).shade(Shade::Muted).show(ui);
        return;
    }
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
        .thumb_size(ThumbSize::Large)
        .select(SelectMode::Single)
        .activate(ActivateOn::Click)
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

/// The Enhancement panel: the model, the scale and the output size.
pub(crate) fn enhancement(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let model = match app.upscale() {
        Availability::Ready { connection, model } => (format!("{model} \u{b7} {connection}"), None),
        Availability::Unavailable { reason } => (tr.t("No model available"), Some(reason.clone())),
    };
    let current = match app.engine().state().scale {
        ScaleRequest::Factor { factor } => FACTORS.iter().copied().find(|&f| f64::from(f) == factor).unwrap_or(0),
        _ => 0,
    };
    let output = output_line(app);
    let mut picked = None;
    let _ = Section::new(tr.t("AI Model")).show(ui, |ui, _| {
        let _ = Text::new(model.0.clone()).role(TypeRole::BodyStrong).show(ui);
        if let Some(reason) = &model.1 {
            let _ = Text::new(reason.clone()).shade(Shade::Muted).show(ui);
        }
    });
    let _ = Section::new(tr.t("Size")).show(ui, |ui, _| {
        let entries: Vec<Entry<u32>> = FACTORS.iter().map(|&f| Entry::new(f, format!("{f}\u{d7}"))).collect();
        Field::new(tr.t("Scale")).show(ui, |ui, _| {
            picked = Segmented::new(tr.t("Scale"), Bind::given(current), &entries).show(ui).events.committed().copied();
        });
        Field::new(tr.t("Output")).show(ui, |ui, _| {
            let _ = Text::new(output.clone()).shade(Shade::Muted).show(ui);
        });
    });
    if let Some(factor) = picked {
        app.dispatch(Command::EnhanceSetScale { request: ScaleRequest::Factor { factor: f64::from(factor) } });
    }
}

/// The output size of the selected image, or why there is none. Asked of the engine, as the CLI asks it.
fn output_line(app: &mut RePixelApp) -> String {
    let tr = app.tr().clone();
    if app.unavailable(&Command::EnhanceOutputSize).is_some() {
        return tr.t("Open an image to see its output size.");
    }
    match app.engine_query(Command::EnhanceOutputSize) {
        Ok(Outcome::OutputSize { target, .. }) => format!("{target} \u{b7} {:.1} MP", target.megapixels()),
        Ok(_) => String::new(),
        Err(e) => e,
    }
}

/// The Image Info panel: the selected image's facts from its header (engine) and, once decoded, how its colours
/// were handled.
pub(crate) fn image_info(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let Some(image) = app.engine().state().selected_image().cloned() else {
        let _ = Text::new(tr.t("No image selected")).shade(Shade::Muted).show(ui);
        return;
    };
    let decoded = app.loader.as_ref().and_then(|l| l.shown(image.id)).map(|s| (s.image.color.clone(), s.image.warnings.clone()));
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
    let rows: Vec<(String, String)> = vec![
        (tr.t("Name"), image.file_name()),
        (tr.t("Dimensions"), format!("{} \u{b7} {:.1} MP", image.dimensions, image.dimensions.megapixels())),
        (tr.t("Format"), format),
        (tr.t("File size"), human_bytes(image.file_bytes)),
    ];
    let _ = Section::new(tr.t("File")).show(ui, |ui, _| {
        for (label, value) in &rows {
            Field::new(label.clone()).show(ui, |ui, _| {
                let _ = Text::new(value.clone()).show(ui);
            });
        }
    });
    if let Some((color, warnings)) = decoded {
        let color = match color {
            ColorHandling::AssumedSrgb => tr.t("No profile; shown as sRGB"),
            ColorHandling::AlreadySrgb => tr.t("sRGB"),
            ColorHandling::Converted => tr.t("Embedded profile, converted to sRGB for display"),
            ColorHandling::NotApplied(why) => format!("{} {why}", tr.t("Profile not applied:")),
        };
        let _ = Section::new(tr.t("Colour")).show(ui, |ui, _| {
            let _ = Text::new(color.clone()).show(ui);
            for warning in &warnings {
                let _ = Text::new(warning.clone()).shade(Shade::Muted).show(ui);
            }
        });
    }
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
