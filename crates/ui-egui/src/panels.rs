//! The window's contents: the options and status bars, the dock under a drop target, and each dock panel.
//!
//! Every region is built from framework components (`Bar`, `Section`, `Field`, `StatusReadout`, `DockArea`), which
//! carry the theme's spacing, surfaces and type. Each region reads the engine's state and dispatches commands; none
//! writes state itself.

use crate::app::RePixelApp;
use crate::commands::{EnhanceCommands, FileCommands};
use crate::dock::Panels;
use crate::viewport::{Layer, Scene};
use craft::behavior::kurbo::Size;
use craft::behavior::{DisplayOrder, ItemSource, PixelSize, Selection};
use craft::egui::{Rect, Ui, pos2};
use craft::theme::TypeRole;
use craft::theme::variant::Tone;
use craft::ui::bars::{Bar, BarKind, StatusProgress, StatusReadout, StatusValues};
use craft::ui::buttons::Button;
use craft::ui::canvas::ViewCommands;
use craft::ui::choice::{Checkbox, Segmented};
use craft::ui::contract::{ActivateOn, Bind, CollectionEvent, Entry, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _};
use craft::ui::display::{Divider, Progress, Shade, Spinner, Text};
use craft::ui::docking::DockConfig;
use craft::ui::form::Field;
use craft::ui::list::{ThumbAspect, ThumbSize};
use craft::ui::patterns::dock::DockArea;
use craft::ui::popover::DropVeil;
use craft::ui::sections::Section;
use craft::ui::text::{NumberField, TextField};
use craft::ui::tile_grid::{BadgeKind, BadgeSlot, Tile, TileBadge, TileGrid};
use repixel_core::{ComparisonMode, FaceRestore, ImageId, JobState, ScaleRequest, SourceDetail, UpscaleModel};
use repixel_engine::{Availability, Command, JobEntry, JobKind, Outcome};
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
    // The canvas's document: the result when the comparison shows it, the source otherwise.
    let shows_result = state.comparison != ComparisonMode::Original;
    let selected = state.selected_image().map(|i| {
        let document = match (&i.result, shows_result) {
            (Some(r), true) => repixel_core::Dimensions::new(r.width, r.height).unwrap_or(i.dimensions),
            _ => i.dimensions,
        };
        (i.id, document, i.file_name())
    });
    let count = state.images.len();
    let selected_id = selected.as_ref().map(|(id, ..)| *id);
    let position = selected_id.and_then(|id| state.images.iter().position(|i| i.id == id)).map_or(0, |i| i + 1);
    let shown = selected_id.and_then(|id| app.loader.as_ref().and_then(|l| l.shown(id)).map(|_| id));
    let error = app.last_error().map(str::to_owned);
    let ai = match app.upscale() {
        Availability::Ready { model, devices: Some(devices), .. } => format!("{} {model} \u{b7} {devices}", tr.t("Model:")),
        Availability::Ready { model, .. } => format!("{} {model}", tr.t("Model:")),
        Availability::Unavailable { .. } => tr.t("AI upscaling unavailable"),
    };
    let notice = app.notice().map(str::to_owned);
    let unfinished: Vec<JobEntry> = app.engine().state().jobs.iter().filter(|j| !j.state.is_final()).cloned().collect();
    // The job running is the first one past waiting; with none running yet, the first waiting.
    let working = unfinished.iter().find(|j| matches!(j.state, JobState::Running { .. })).or(unfinished.first()).cloned();
    let batch = unfinished.len() > 1;
    let mut cancel = None;
    let mut cancel_all = false;
    let mut item = app.status_item;
    let _ = Bar::new(tr.t("Status"), BarKind::Status)
        .trailing(|ui, _| {
            if let Some(job) = &working {
                let label = if batch { format!("{} \u{b7} {} {}", job_label(&tr, job), unfinished.len() - 1, tr.t("more")) } else { job_label(&tr, job) };
                let output = StatusProgress::new(label, job.state.fraction().filter(|_| matches!(job.state, JobState::Running { total, .. } if total > 0)))
                    .cancel(if batch { tr.t("Stop All") } else { tr.t("Cancel") })
                    .show(ui);
                if output.cancelled {
                    if batch {
                        cancel_all = true;
                    } else {
                        cancel = Some(job.id);
                    }
                }
                Divider::vertical().show(ui);
            }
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
            } else if let Some(notice) = &notice {
                Divider::vertical().show(ui);
                let _ = Text::new(notice.clone()).shade(Shade::Muted).show(ui);
            }
        });
    app.status_item = item;
    if let Some(id) = cancel {
        app.dispatch(Command::JobCancel { id });
    }
    if cancel_all {
        app.dispatch(Command::JobCancelAll);
    }
}

/// What a running job is doing, in words: "Enhancing photo.png · tile 3 of 12".
fn job_label(tr: &crate::tr::Tr, job: &JobEntry) -> String {
    let verb = match job.kind {
        JobKind::Enhance => tr.t("Enhancing"),
        JobKind::Export => tr.t("Exporting"),
        JobKind::Download => tr.t("Downloading"),
    };
    match job.state {
        _ if job.cancel_requested => format!("{} {}", tr.t("Stopping"), job.name),
        JobState::Running { done, total } if total > 0 && job.kind == JobKind::Enhance => {
            format!("{verb} {} \u{b7} {} {} / {total}", job.name, tr.t("tile"), done.min(total))
        }
        JobState::Queued => format!("{verb} {} \u{b7} {}", job.name, tr.t("waiting")),
        _ => format!("{verb} {}", job.name),
    }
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
    // Space held shows the original in place of any comparison (the view stays where it is).
    let mode = if app.viewport.holding_original() { ComparisonMode::Original } else { state.comparison };
    let result = app.engine().result(id).zip(state.image(id).and_then(|i| i.result.as_ref()).map(|r| r.job));
    // Modes that show a result say there is none (automation can still set them).
    if mode.needs_result() && result.is_none() {
        let released = state.image(id).and_then(|i| i.result.as_ref()).and_then(|r| r.saved_as.clone().filter(|_| !r.in_memory));
        let hint = match released {
            Some(name) => {
                format!("{} {name}. {}", tr.t("The result was saved as"), tr.t("It was released from memory to make room; enhance again to compare."))
            }
            None => tr.t("Enhance this image to compare it with its original."),
        };
        centered(ui, |ui| {
            let _ = Text::new(tr.t("No enhanced result")).role(TypeRole::Title).show(ui);
            let _ = Text::new(hint).shade(Shade::Muted).show(ui);
        });
        return;
    }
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
    let Some(shown) = loader.shown(id) else {
        centered(ui, |ui| {
            let _ = Spinner::new().label(tr.t("Loading image")).show(ui);
        });
        return;
    };
    let source_image = shown.image.clone();
    let source = Layer { label: tr.t("Original"), image: &source_image, revision: shown.revision };
    let scene = match (mode, &result) {
        (ComparisonMode::Original, _) | (_, None) => Scene::Single(source),
        (ComparisonMode::Enhanced, Some((image, job))) => Scene::Single(enhanced(&tr, image, *job)),
        (ComparisonMode::Split, Some((image, job))) => Scene::Split { source, result: enhanced(&tr, image, *job) },
        (ComparisonMode::SideBySide, Some((image, job))) => Scene::SideBySide { source, result: enhanced(&tr, image, *job) },
    };
    app.viewport.show(ui, id, scene);
}

/// The result as a canvas layer. Its revision follows the job that made it, so a new result is read anew.
fn enhanced<'a>(tr: &crate::tr::Tr, image: &'a repixel_image_io::DisplayImage, job: repixel_core::JobId) -> Layer<'a> {
    Layer { label: tr.t("Enhanced"), image, revision: RESULT_REVISIONS + job.get() }
}

/// Result revisions start here, far from the loader's, so the two never meet in one texture cache.
const RESULT_REVISIONS: u64 = 1 << 40;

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
            badge: badge(&tr, image, &state.jobs),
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
            if let Some(badge) = item.badge.clone() {
                tile = tile.badge(badge);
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
    badge: Option<TileBadge>,
}

/// Where an image stands, as a badge on its queue tile: waiting, the tile count while enhancing, saving, done,
/// saved, or failed. The text says it, so colour is never the only signal; the tip says it in full.
fn badge(tr: &crate::tr::Tr, image: &repixel_engine::ImageEntry, jobs: &[JobEntry]) -> Option<TileBadge> {
    let mine: Vec<&JobEntry> = jobs.iter().filter(|j| j.image == Some(image.id)).collect();
    let text = |text: String, tone: Tone, tip: String| Some(TileBadge::new(BadgeSlot::StartBottom, BadgeKind::Text(text.into()), tone, Some(tip.into())));
    if let Some(job) = mine.iter().rev().find(|j| !j.state.is_final()) {
        return match (job.kind, &job.state) {
            (JobKind::Enhance, JobState::Running { done, total }) if *total > 0 => {
                text(format!("{}/{total}", (*done).min(*total)), Tone::Accent, format!("{} {done} / {total}", tr.t("Enhancing: tile")))
            }
            (JobKind::Enhance, JobState::Running { .. }) => text(tr.t("Working"), Tone::Accent, tr.t("Enhancing")),
            (JobKind::Enhance, _) => text(tr.t("Waiting"), Tone::Neutral, tr.t("Waiting to be enhanced")),
            (JobKind::Export, _) => text(tr.t("Saving"), Tone::Accent, tr.t("Saving the result")),
            (JobKind::Download, _) => None,
        };
    }
    let last = |kind: JobKind| mine.iter().rev().find(|j| j.kind == kind);
    if let Some(JobEntry { state: JobState::Failed { message }, .. }) = last(JobKind::Enhance).copied() {
        return text(tr.t("Failed"), Tone::Bad, format!("{} {message}", tr.t("Enhancing failed:")));
    }
    let result = image.result.as_ref()?;
    if let Some(JobEntry { state: JobState::Failed { message }, .. }) = last(JobKind::Export).copied() {
        return text(tr.t("Not saved"), Tone::Warn, format!("{} {message}", tr.t("Saving failed:")));
    }
    match &result.saved_as {
        Some(name) => text(tr.t("Saved"), Tone::Good, format!("{} {name}", tr.t("Saved as"))),
        None => text(tr.t("Done"), Tone::Good, tr.t("Enhanced; not saved yet")),
    }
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

/// The scale control's entry for a size in pixels (any request other than one of [`FACTORS`]).
const CUSTOM: u32 = 0;

/// The real-detail control's entries besides the shrinks 2, 3 and 4.
const DETAIL_AUTO: u32 = 0;
const DETAIL_FULL: u32 = 1;

/// What the Enhancement panel's fields hold between passes. A field writes its draft into its value as it is typed,
/// so each value lives here and is reset only when what it shows changes underneath (another image, a new size, a
/// setting changed in Preferences).
#[derive(Default)]
pub(crate) struct Drafts {
    width: Option<f64>,
    height: Option<f64>,
    size_of: Option<repixel_core::Dimensions>,
    quality: Option<f64>,
    quality_of: Option<i64>,
    suffix: String,
    suffix_of: Option<String>,
    face_strength: Option<f64>,
    face_strength_of: Option<u8>,
}

impl Drafts {
    fn sync(&mut self, target: Option<repixel_core::Dimensions>, quality: i64, suffix: &str, face_strength: u8) {
        if self.face_strength_of != Some(face_strength) {
            self.face_strength_of = Some(face_strength);
            self.face_strength = Some(f64::from(face_strength));
        }
        if self.size_of != target {
            self.size_of = target;
            self.width = target.map(|t| f64::from(t.width()));
            self.height = target.map(|t| f64::from(t.height()));
        }
        if self.quality_of != Some(quality) {
            self.quality_of = Some(quality);
            self.quality = Some(quality.clamp(1, 100) as f64);
        }
        if self.suffix_of.as_deref() != Some(suffix) {
            self.suffix_of = Some(suffix.to_owned());
            self.suffix = suffix.to_owned();
        }
    }
}

/// What the Enhancement panel asks of the app after it is drawn.
#[derive(Default)]
struct PanelEdits {
    model: Option<UpscaleModel>,
    detail: Option<u32>,
    factor: Option<u32>,
    width: Option<u32>,
    height: Option<u32>,
    commands: Vec<EnhanceCommands>,
    save_automatically: Option<bool>,
    format: Option<&'static str>,
    quality: Option<i64>,
    suffix: Option<String>,
    beside_originals: bool,
    faces: Option<FaceRestore>,
    download_faces: bool,
}

/// The Enhancement panel: the model, the size, enhancing one image or the whole queue, and how results are saved.
pub(crate) fn enhancement(ui: &mut Ui, app: &mut RePixelApp) {
    let tr = app.tr().clone();
    let output = output_line(app);
    let (model, devices, reason) = match app.upscale() {
        Availability::Ready { connection, model, devices } => {
            let name = if connection == model { model.clone() } else { format!("{model} \u{b7} {connection}") };
            (name, devices.clone(), None)
        }
        Availability::Unavailable { reason } => (tr.t("No model available"), None, Some(reason.clone())),
    };
    let enabled = [
        EnhanceCommands::InstallModel,
        EnhanceCommands::Run,
        EnhanceCommands::RunAll,
        EnhanceCommands::Cancel,
        EnhanceCommands::CancelAll,
        EnhanceCommands::Export,
        EnhanceCommands::ChooseExportFolder,
    ]
    .map(|c| app.command_enabled(c));
    let [can_install, can_run, can_run_all, can_cancel, can_cancel_all, can_export, can_choose] = enabled;
    let run_reason = app.run_refusal();
    let prefs = app.settings().export.clone();
    let state = app.engine().state();
    let request = state.scale;
    let selected = state.selected_image().cloned();
    let target = selected.as_ref().and_then(|i| request.target_for(i.dimensions).ok());
    let scale_key = match request {
        ScaleRequest::Factor { factor } => FACTORS.iter().copied().find(|&f| f64::from(f) == factor).unwrap_or(CUSTOM),
        _ => CUSTOM,
    };
    let jobs: Vec<JobEntry> = selected.as_ref().map(|i| state.jobs.iter().filter(|j| j.image == Some(i.id)).cloned().collect()).unwrap_or_default();
    let faces = state.faces;
    let face_model = app.faces().clone();
    let download = state.jobs.iter().rev().find(|j| j.kind == JobKind::Download).cloned();
    let active = jobs.iter().rev().find(|j| j.kind == JobKind::Enhance && !j.state.is_final()).cloned();
    let last_enhance = jobs.iter().rev().find(|j| j.kind == JobKind::Enhance).cloned();
    let last_export = jobs.iter().rev().find(|j| j.kind == JobKind::Export).cloned();
    let waiting = state.jobs.iter().filter(|j| j.kind == JobKind::Enhance && !j.state.is_final()).count();
    let current_model = state.model;
    let model_entries: Vec<Entry<UpscaleModel>> = UpscaleModel::ALL.iter().map(|&m| Entry::new(m, tr.t(m.label()))).collect();
    let detail_key = match state.detail {
        SourceDetail::Auto => DETAIL_AUTO,
        SourceDetail::Full => DETAIL_FULL,
        SourceDetail::Shrink { factor } => factor,
    };
    let mut edits = PanelEdits::default();
    let drafts = &mut app.drafts;
    drafts.sync(target, prefs.quality, &prefs.suffix, faces.strength);

    let _ = Section::new(tr.t("AI Model")).show(ui, |ui, _| {
        Field::new(tr.t("Model")).show(ui, |ui, _| {
            let out = Segmented::new(tr.t("Model"), Bind::given(current_model), &model_entries).enabled(active.is_none()).show(ui);
            edits.model = out.events.committed().copied();
        });
        let _ = Text::new(model.clone()).role(TypeRole::BodyStrong).show(ui);
        if let Some(devices) = &devices {
            let _ = Text::new(format!("{} {devices}", tr.t("Runs on"))).shade(Shade::Muted).show(ui);
        }
        if let Some(reason) = &reason {
            let _ = Text::new(reason.clone()).shade(Shade::Muted).show(ui);
            if Button::command(EnhanceCommands::InstallModel).enabled(can_install).show(ui).clicked() {
                edits.commands.push(EnhanceCommands::InstallModel);
            }
        }
    });

    let _ = Section::new(tr.t("Faces")).show(ui, |ui, _| match (&face_model, download.as_ref().filter(|j| !j.state.is_final())) {
        (Availability::Ready { model, .. }, _) => {
            let mut restore = faces.restore;
            let out = Checkbox::new(Bind::bound(&mut restore)).label(tr.t("Restore faces")).enabled(active.is_none()).show(ui);
            if out.events.committed().is_some() || restore != faces.restore {
                edits.faces = Some(FaceRestore { restore, ..faces });
            }
            if faces.restore {
                Field::new(tr.t("Strength")).show(ui, |ui, _| {
                    let out = NumberField::new(tr.t("Strength"), Bind::bound(&mut drafts.face_strength))
                        .range(0.0..=100.0)
                        .unit("%")
                        .enabled(active.is_none())
                        .show(ui);
                    if let Some(strength) = out.edit.events.committed().copied().flatten() {
                        edits.faces = Some(FaceRestore { strength: strength.round().clamp(0.0, 100.0) as u8, ..faces });
                    }
                });
            }
            let _ = Text::new(model.clone()).shade(Shade::Muted).show(ui);
        }
        (Availability::Unavailable { .. }, Some(job)) => {
            let _ = match job.state.fraction() {
                Some(f) => Progress::new(f).show(ui),
                None => Progress::indeterminate().show(ui),
            };
            let line = match job.state {
                // Downloads count KiB.
                JobState::Running { done, total } if total > 0 => format!(
                    "{} \u{b7} {} / {}",
                    tr.t("Downloading the face model"),
                    crate::app::size_text(u64::from(done) * 1024),
                    crate::app::size_text(u64::from(total) * 1024)
                ),
                _ => tr.t("Downloading the face model"),
            };
            let _ = Text::new(line).shade(Shade::Muted).show(ui);
        }
        (Availability::Unavailable { .. }, None) => {
            // Without the model there is nothing to switch on: the download, and what it is for.
            if Button::new(tr.t("Download Face Model\u{2026}")).show(ui).clicked() {
                edits.download_faces = true;
            }
            let _ = Text::new(tr.t("Restores blurry or small faces.")).shade(Shade::Muted).show(ui);
            if let Some(JobEntry { state: JobState::Failed { message }, .. }) = &download {
                let _ = Text::new(format!("{} {message}", tr.t("Download failed:"))).show(ui);
            }
        }
    });

    let _ = Section::new(tr.t("Size")).show(ui, |ui, _| {
        let mut entries: Vec<Entry<u32>> = FACTORS.iter().map(|&f| Entry::new(f, format!("{f}\u{d7}"))).collect();
        let custom = Entry::new(CUSTOM, tr.t("Custom"));
        entries.push(if target.is_some() { custom } else { custom.enabled(false).disabled_reason(tr.t("Open an image to set a size in pixels")) });
        Field::new(tr.t("Scale")).show(ui, |ui, _| {
            let out = Segmented::new(tr.t("Scale"), Bind::given(scale_key), &entries).enabled(active.is_none()).show(ui);
            edits.factor = out.events.committed().copied();
        });
        if target.is_some() && scale_key == CUSTOM {
            Field::new(tr.t("Width")).show(ui, |ui, _| {
                let out = NumberField::new(tr.t("Width"), Bind::bound(&mut drafts.width)).range(1.0..=65535.0).unit("px").enabled(active.is_none()).show(ui);
                edits.width = out.edit.events.committed().copied().flatten().map(|w| w.round() as u32);
            });
            Field::new(tr.t("Height")).show(ui, |ui, _| {
                let out = NumberField::new(tr.t("Height"), Bind::bound(&mut drafts.height)).range(1.0..=65535.0).unit("px").enabled(active.is_none()).show(ui);
                edits.height = out.edit.events.committed().copied().flatten().map(|h| h.round() as u32);
            });
        }
        let details = [
            Entry::new(DETAIL_AUTO, tr.t("Auto")),
            Entry::new(DETAIL_FULL, tr.t("As is")),
            Entry::new(2, "\u{bd}".to_owned()),
            Entry::new(3, "\u{2153}".to_owned()),
            Entry::new(4, "\u{bc}".to_owned()),
        ];
        Field::new(tr.t("Real detail")).show(ui, |ui, _| {
            let out = Segmented::new(tr.t("Real detail"), Bind::given(detail_key), &details).enabled(active.is_none()).show(ui);
            edits.detail = out.events.committed().copied();
        });
        let hint = match detail_key {
            DETAIL_AUTO => tr.t("Shrinks a picture that was enlarged before, so the model works at its real detail."),
            DETAIL_FULL => tr.t("The picture as it is."),
            _ => tr.t("Shrinks the picture first, then the model enlarges it in passes."),
        };
        let _ = Text::new(hint).shade(Shade::Muted).show(ui);
        Field::new(tr.t("Output")).show(ui, |ui, _| {
            let _ = Text::new(output.clone()).shade(Shade::Muted).show(ui);
        });
    });

    let _ = Section::new(tr.t("Enhance")).show(ui, |ui, _| {
        match &active {
            Some(job) => {
                let fraction = match job.state {
                    JobState::Running { total, .. } if total > 0 => job.state.fraction(),
                    _ => None,
                };
                let _ = match fraction {
                    Some(f) => Progress::new(f).show(ui),
                    None => Progress::indeterminate().show(ui),
                };
                let _ = Text::new(job_label(&tr, job)).shade(Shade::Muted).show(ui);
                if Button::command(EnhanceCommands::Cancel).enabled(can_cancel).show(ui).clicked() {
                    edits.commands.push(EnhanceCommands::Cancel);
                }
            }
            None => {
                if Button::command(EnhanceCommands::Run).enabled(can_run).show(ui).clicked() {
                    edits.commands.push(EnhanceCommands::Run);
                }
                if let Some(reason) = run_reason.as_ref().filter(|_| selected.is_some() && !can_run) {
                    let _ = Text::new(reason.clone()).shade(Shade::Muted).show(ui);
                }
                if let Some(JobEntry { state: JobState::Failed { message }, .. }) = &last_enhance {
                    let _ = Text::new(format!("{} {message}", tr.t("Last attempt failed:"))).show(ui);
                }
            }
        }
        if Button::command(EnhanceCommands::RunAll).enabled(can_run_all).show(ui).clicked() {
            edits.commands.push(EnhanceCommands::RunAll);
        }
        if waiting > 1 {
            let _ = Text::new(format!("{waiting} {}", tr.t("images to enhance"))).shade(Shade::Muted).show(ui);
            if Button::command(EnhanceCommands::CancelAll).enabled(can_cancel_all).show(ui).clicked() {
                edits.commands.push(EnhanceCommands::CancelAll);
            }
        }
        let mut save = prefs.save_automatically;
        let out = Checkbox::new(Bind::bound(&mut save)).label(tr.t("Save each result when it is done")).show(ui);
        if out.events.committed().is_some() || save != prefs.save_automatically {
            edits.save_automatically = Some(save);
        }
    });

    let _ = Section::new(tr.t("Export")).show(ui, |ui, _| {
        let formats = [Entry::new("png", "PNG".to_owned()), Entry::new("jpeg", "JPEG".to_owned())];
        let format = if prefs.format == "jpeg" { "jpeg" } else { "png" };
        Field::new(tr.t("Format")).show(ui, |ui, _| {
            edits.format = Segmented::new(tr.t("Format"), Bind::given(format), &formats).show(ui).events.committed().copied();
        });
        if format == "jpeg" {
            Field::new(tr.t("Quality")).show(ui, |ui, _| {
                let out = NumberField::new(tr.t("Quality"), Bind::bound(&mut drafts.quality)).range(1.0..=100.0).show(ui);
                edits.quality = out.edit.events.committed().copied().flatten().map(|q| q.round() as i64);
            });
        }
        Field::new(tr.t("Suffix")).show(ui, |ui, _| {
            let out = TextField::new(tr.t("Suffix"), Bind::bound(&mut drafts.suffix)).show(ui);
            edits.suffix = out.events.committed().cloned();
        });
        Field::new(tr.t("Folder")).show(ui, |ui, _| {
            let shown = match prefs.folder.trim() {
                "" => tr.t("Beside each original"),
                folder => std::path::Path::new(folder).file_name().map_or_else(|| folder.to_owned(), |n| n.to_string_lossy().into_owned()),
            };
            let _ = Text::new(shown).show(ui);
        });
        if Button::command(EnhanceCommands::ChooseExportFolder).enabled(can_choose).show(ui).clicked() {
            edits.commands.push(EnhanceCommands::ChooseExportFolder);
        }
        if !prefs.folder.trim().is_empty() && Button::new(tr.t("Save Beside Originals")).show(ui).clicked() {
            edits.beside_originals = true;
        }
        if let Some(result) = selected.as_ref().and_then(|i| i.result.clone()) {
            ui.add_space(ui.spacing().item_spacing.y);
            Field::new(tr.t("Result")).show(ui, |ui, _| {
                let mut line = format!("{} \u{d7} {} \u{b7} {:.1} s", result.width, result.height, result.seconds);
                if result.detail > 1 {
                    line.push_str(&format!(" \u{b7} {} {}\u{d7}, {} {}", tr.t("shrunk"), result.detail, result.passes, tr.t("passes")));
                }
                if result.faces > 0 {
                    line.push_str(&format!(" \u{b7} {} {}", result.faces, tr.t(if result.faces == 1 { "face restored" } else { "faces restored" })));
                }
                let _ = Text::new(line).shade(Shade::Muted).show(ui);
            });
            if !result.in_memory {
                let _ = Text::new(tr.t("Saved and released from memory; enhance again to compare or export it.")).shade(Shade::Muted).show(ui);
            }
        }
        if Button::command(EnhanceCommands::Export).enabled(can_export).show(ui).clicked() {
            edits.commands.push(EnhanceCommands::Export);
        }
        match &last_export {
            Some(JobEntry { state: JobState::Finished, output: Some(name), .. }) => {
                let _ = Text::new(format!("{} {name}", tr.t("Saved as"))).shade(Shade::Muted).show(ui);
            }
            Some(JobEntry { state: JobState::Failed { message }, .. }) => {
                let _ = Text::new(format!("{} {message}", tr.t("Export failed:"))).show(ui);
            }
            _ => {}
        }
    });

    apply_edits(app, edits, target);
}

/// Applies what the Enhancement panel asked for: engine changes through commands, export choices to the settings.
fn apply_edits(app: &mut RePixelApp, edits: PanelEdits, target: Option<repixel_core::Dimensions>) {
    if let Some(model) = edits.model {
        app.dispatch(Command::EnhanceSetModel { model });
    }
    let detail = match edits.detail {
        Some(DETAIL_AUTO) => Some(SourceDetail::Auto),
        Some(DETAIL_FULL) => Some(SourceDetail::Full),
        Some(k) => SourceDetail::shrink(k).ok(),
        None => None,
    };
    if let Some(detail) = detail {
        app.dispatch(Command::EnhanceSetDetail { detail });
    }
    if let Some(faces) = edits.faces {
        app.dispatch(Command::EnhanceSetFaces { faces });
    }
    if edits.download_faces {
        app.open_face_download();
    }
    match (edits.factor, target) {
        (Some(CUSTOM), Some(target)) => app.dispatch(Command::EnhanceSetScale { request: ScaleRequest::Width { width: target.width() } }),
        (Some(CUSTOM), None) => {}
        (Some(factor), _) => app.dispatch(Command::EnhanceSetScale { request: ScaleRequest::Factor { factor: f64::from(factor) } }),
        (None, _) => {}
    }
    if let Some(width) = edits.width {
        app.dispatch(Command::EnhanceSetScale { request: ScaleRequest::Width { width } });
    } else if let Some(height) = edits.height {
        app.dispatch(Command::EnhanceSetScale { request: ScaleRequest::Height { height } });
    }
    if edits.save_automatically.is_some() || edits.format.is_some() || edits.quality.is_some() || edits.suffix.is_some() || edits.beside_originals {
        app.update_settings(|p| {
            if let Some(save) = edits.save_automatically {
                p.export.save_automatically = save;
            }
            if let Some(format) = edits.format {
                p.export.format = format.to_owned();
            }
            if let Some(quality) = edits.quality {
                p.export.quality = quality.clamp(1, 100);
            }
            if let Some(suffix) = &edits.suffix {
                p.export.suffix.clone_from(suffix);
            }
            if edits.beside_originals {
                p.export.folder.clear();
            }
        });
    }
    for command in edits.commands {
        app.run_command(&command.into());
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
