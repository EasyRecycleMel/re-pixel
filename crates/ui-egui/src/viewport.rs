//! The image viewport on the framework's canvas.
//!
//! The framework's `Canvas` owns zoom, pan (wheel, trackpad, middle button, and a primary drag through the hand
//! tool), Fit on Screen and 100% with their standard keys. `RasterDisplay` owns the textures: a base texture
//! reduced to the GPU's limit and a detail texture of the part in view when zoomed in, so images larger than
//! one texture still show their own pixels at 100%. RePixel supplies the pixels through [`ImageSource`].

use crate::crop::{self, Drag};
use craft::behavior::geometry::BoxPart;
use craft::behavior::geometry::quad::Homography;
use craft::behavior::kurbo::{Point, Size};
use craft::behavior::{CanvasView, PixelSize};
use craft::egui::{
    Align2, Color32, ColorImage, CursorIcon, Id, Key, Painter, Pos2, Rect, Role, Sense, Stroke, StrokeKind, TextStyle, Ui, WidgetInfo, pos2, vec2,
};
use craft::ui::canvas::{
    Canvas, HandTool, NavigationOptions, PixelRect, RasterDisplay, RasterSource, ToolHost, ViewCommands, ViewRequest, ViewTarget, tool_pass,
};
use craft::ui::contract::{Show as _, ShowContainer as _};
use craft::ui::primitives::{Checker, Revision};
use repixel_core::{Dimensions, ImageId, Region};
use repixel_image_io::DisplayImage;
use std::sync::Arc;

/// A decoded image as the raster display reads it: sRGB, premultiplied on the way out.
pub(crate) struct ImageSource<'a> {
    pub image: &'a DisplayImage,
    pub revision: u64,
}

impl RasterSource for ImageSource<'_> {
    fn size(&self) -> PixelSize {
        PixelSize::new(self.image.dimensions.width(), self.image.dimensions.height())
    }

    fn revision(&self) -> Revision {
        Revision::new(self.revision)
    }

    fn damage(&self, since: Revision) -> Option<PixelRect> {
        // The pixels never change under one revision; a new image is a new revision and is read whole.
        (since == self.revision()).then(PixelRect::default)
    }

    fn read(&self, region: PixelRect, factor: u32, out: &mut ColorImage) {
        let [ow, oh] = out.size;
        let (w, h) = (i64::from(self.image.dimensions.width()), i64::from(self.image.dimensions.height()));
        let f = i64::from(factor.max(1));
        for row in 0..oh {
            for col in 0..ow {
                let x0 = i64::from(region.x0) + col as i64 * f;
                let y0 = i64::from(region.y0) + row as i64 * f;
                let texel = average(&self.image.rgba, w, h, x0, y0, f);
                if let Some(slot) = out.pixels.get_mut(row * ow + col) {
                    *slot = texel;
                }
            }
        }
    }
}

/// The premultiplied mean of the `f × f` block at `(x0, y0)`; pixels outside the image count as transparent.
fn average(rgba: &[u8], w: i64, h: i64, x0: i64, y0: i64, f: i64) -> Color32 {
    let (mut r, mut g, mut b, mut a) = (0u64, 0u64, 0u64, 0u64);
    for y in y0.max(0)..(y0 + f).min(h) {
        for x in x0.max(0)..(x0 + f).min(w) {
            let i = ((y * w + x) * 4) as usize;
            let Some(p) = rgba.get(i..i + 4) else { continue };
            let alpha = u64::from(p[3]);
            r += u64::from(p[0]) * alpha;
            g += u64::from(p[1]) * alpha;
            b += u64::from(p[2]) * alpha;
            a += alpha;
        }
    }
    let n = (f * f) as u64;
    // Premultiplied channels: Σ(c·α)/255 per pixel, averaged over the whole block (outside pixels are 0).
    let channel = |sum: u64| ((sum / 255 + n / 2) / n).min(255) as u8;
    Color32::from_rgba_premultiplied(channel(r), channel(g), channel(b), ((a + n / 2) / n).min(255) as u8)
}

/// One picture for the canvas: its name (also its texture cache), pixels and revision.
pub(crate) struct Layer<'a> {
    pub label: String,
    pub image: &'a DisplayImage,
    pub revision: u64,
}

/// What the canvas shows.
pub(crate) enum Scene<'a> {
    /// One picture at its own pixels.
    Single(Layer<'a>),
    /// The source stretched over the result's frame, with the result over it right of a divider.
    Split { source: Layer<'a>, result: Layer<'a> },
    /// The source and the result in two panes that pan and zoom together.
    SideBySide { source: Layer<'a>, result: Layer<'a> },
}

/// One canvas: its name, where it goes, and the view it starts the pass with.
struct Pane<'a> {
    label: &'a str,
    room: Rect,
    view: CanvasView,
}

/// How far the split divider moves for one arrow key.
const SPLIT_STEP: f32 = 0.05;
/// The gap between the side-by-side panes, in points.
const PANE_GAP: f32 = 2.0;
/// How far the name tags sit from the top corners of their pane, in points (the bottom-right corner holds Enhance).
const TAG_INSET: f32 = 10.0;

/// How far from the crop frame's edges a press still takes an edge or a corner, in points.
const CROP_REACH: f32 = 10.0;
/// The side of the crop frame's handles, in points.
const CROP_HANDLE: f32 = 8.0;
/// A new crop frame drawn smaller than this, in points, is taken as a click and changes nothing.
const CROP_MIN_DRAW: f32 = 4.0;
/// Cropped originals' revisions start here, far from the loader's and the results'.
const CROP_REVISIONS: u64 = 1 << 41;

/// The highest device zoom Fit on Screen reaches: a small picture grows to fill the view, as large as it can be shown.
const FIT_CEILING: f64 = 64.0;

/// The viewport's presentation state: where the view is, the hand tool, the split, and requests from buttons.
pub(crate) struct Viewport {
    view: CanvasView,
    hand: HandTool,
    requests: Vec<ViewRequest>,
    /// The image shown and the document size it was shown at.
    shown: Option<(ImageId, Size)>,
    /// Where the split divider is, from 0 (left edge) to 1 (right edge).
    split: f32,
    /// Where the viewport was last drawn, for the pointer test of the Space comparison.
    room: Option<Rect>,
    /// Whether the original is shown in place of the comparison while Space is held.
    hold_original: bool,
    /// Whether the crop frame is shown over the original, to be dragged.
    cropping: bool,
    /// The drag on the crop frame under way, and the frame it has made so far (in the picture's pixels).
    crop_drag: Option<(Drag, craft::behavior::kurbo::Rect)>,
    /// The original cut to a result's crop, for the comparison views: which image, picture and crop it is of, and
    /// its revision.
    cropped: Option<CroppedSource>,
}

/// The original cut to the crop a result was made from.
struct CroppedSource {
    image: ImageId,
    source_revision: u64,
    region: Region,
    pixels: Arc<DisplayImage>,
    revision: u64,
}

impl Viewport {
    pub(crate) fn new() -> Self {
        Viewport {
            view: fresh_view(),
            hand: HandTool::new(NavigationOptions::default()),
            requests: Vec::new(),
            shown: None,
            split: 0.5,
            room: None,
            hold_original: false,
            cropping: false,
            crop_drag: None,
            cropped: None,
        }
    }

    /// Whether the crop frame is shown.
    pub(crate) fn cropping(&self) -> bool {
        self.cropping
    }

    /// Shows the crop frame over the original, or hides it (a drag under way is dropped).
    pub(crate) fn set_cropping(&mut self, on: bool) {
        self.cropping = on;
        self.crop_drag = None;
    }

    /// The original `source` (revision `revision` of image `id`) cut to `region`, and its revision, kept until any of
    /// them changes. `None` when the region reaches past the picture.
    pub(crate) fn cropped_source(&mut self, id: ImageId, source: &DisplayImage, revision: u64, region: Region) -> Option<(Arc<DisplayImage>, u64)> {
        let fresh = self.cropped.as_ref().is_some_and(|c| c.image == id && c.source_revision == revision && c.region == region);
        if !fresh {
            let pixels = Arc::new(source.cropped(region)?);
            let next = self.cropped.as_ref().map_or(CROP_REVISIONS, |c| c.revision + 1);
            self.cropped = Some(CroppedSource { image: id, source_revision: revision, region, pixels, revision: next });
        }
        self.cropped.as_ref().map(|c| (c.pixels.clone(), c.revision))
    }

    /// The crop frame over the picture just shown (a `Scene::Single` of the original, `picture` in size), with `crop`
    /// the crop now set and `name` the frame's accessible name. Edges and corners resize it (Option about its
    /// centre), the inside moves it, a drag outside draws a new one; once focused the arrow keys move it a pixel
    /// (Shift: ten). Returns the crop to set when a drag ends or a key moves it.
    pub(crate) fn crop_frame(&mut self, ui: &mut Ui, picture: Dimensions, crop: Option<Region>, name: &str) -> Option<Option<Region>> {
        let room = self.room?;
        let view = self.view;
        if view.rect == Rect::NOTHING {
            return None;
        }
        let set = crop::frame_of(crop, picture);
        let response = ui.interact(room, Id::unique("repixel-crop-frame"), Sense::click_and_drag());
        let doc = |p: Pos2| view.to_doc(p);
        let reach = view.doc_len(CROP_REACH);
        let mut change = None;
        if response.clicked() || response.drag_started() {
            response.request_focus();
        }
        // Where the press began, not where the pointer is once it has moved far enough to count as a drag.
        if response.drag_started()
            && let Some(press) = ui.input(|i| i.pointer.press_origin()).or_else(|| response.interact_pointer_pos()).map(doc)
        {
            let drag = Drag { part: crop::part_at(set, press, reach), press, start: set };
            self.crop_drag = Some((drag, set));
        }
        if let (true, Some((drag, _)), Some(now)) = (response.dragged(), self.crop_drag, response.interact_pointer_pos().map(doc)) {
            let centred = ui.input(|i| i.modifiers.alt);
            self.crop_drag = Some((drag, crop::dragged(&drag, now, picture, centred)));
        }
        if response.drag_stopped()
            && let Some((drag, frame)) = self.crop_drag.take()
        {
            let screen = view.extent(frame);
            let drawn_too_small = drag.part == BoxPart::Outside && (screen.x.abs() < CROP_MIN_DRAW || screen.y.abs() < CROP_MIN_DRAW);
            if !drawn_too_small {
                change = Some(crop::region_of(frame, picture));
            }
        }
        if response.has_focus() && self.crop_drag.is_none() {
            let (step, x, y) = ui.input(|i| {
                let step = if i.modifiers.shift { 10.0 } else { 1.0 };
                let axis = |less: Key, more: Key| f64::from(i.key_pressed(more) as u8) - f64::from(i.key_pressed(less) as u8);
                (step, axis(Key::ArrowLeft, Key::ArrowRight), axis(Key::ArrowUp, Key::ArrowDown))
            });
            if x != 0.0 || y != 0.0 {
                let moved = crop::moved_inside(set, craft::behavior::kurbo::Vec2::new(x * step, y * step), crop::whole(picture));
                change = Some(crop::region_of(moved, picture));
            }
        }
        let frame = self.crop_drag.map_or(set, |(_, frame)| frame);
        // The cursor says what a press does where the pointer is.
        let hovered = self.crop_drag.map(|(d, _)| d.part).or_else(|| response.hover_pos().map(|p| crop::part_at(set, doc(p), reach)));
        if let Some(part) = hovered {
            ui.ctx().set_cursor_icon(match part {
                BoxPart::Corner(0 | 2) => CursorIcon::ResizeNwSe,
                BoxPart::Corner(_) => CursorIcon::ResizeNeSw,
                BoxPart::Edge(0 | 2) => CursorIcon::ResizeVertical,
                BoxPart::Edge(_) => CursorIcon::ResizeHorizontal,
                BoxPart::Inside => CursorIcon::Move,
                _ => CursorIcon::Crosshair,
            });
        }
        let size = crop::region_of(frame, picture).map_or(picture, Region::size);
        let label = format!("{name}, {size}");
        response.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, label.clone()));
        self.paint_crop(ui, room, picture, frame, response.has_focus());
        change
    }

    /// The crop frame: the picture outside it dimmed, its outline and handles, its size while it is dragged.
    fn paint_crop(&self, ui: &Ui, room: Rect, picture: Dimensions, frame: craft::behavior::kurbo::Rect, focused: bool) {
        let view = self.view;
        let on_screen =
            |r: craft::behavior::kurbo::Rect| Rect::from_two_pos(view.to_screen(r.origin()), view.to_screen(craft::behavior::kurbo::Point::new(r.x1, r.y1)));
        let (whole, inner) = (on_screen(crop::whole(picture)), on_screen(frame));
        let painter = ui.painter_at(room);
        let visuals = ui.visuals();
        let shade = visuals.extreme_bg_color.gamma_multiply(0.65);
        for part in [
            Rect::from_min_max(whole.min, pos2(whole.max.x, inner.min.y)),
            Rect::from_min_max(pos2(whole.min.x, inner.max.y), whole.max),
            Rect::from_min_max(pos2(whole.min.x, inner.min.y), pos2(inner.min.x, inner.max.y)),
            Rect::from_min_max(pos2(inner.max.x, inner.min.y), pos2(whole.max.x, inner.max.y)),
        ] {
            if part.is_positive() {
                painter.rect_filled(part, 0.0, shade);
            }
        }
        let ink = if focused { visuals.selection.stroke.color } else { visuals.strong_text_color() };
        let edge = visuals.extreme_bg_color;
        if self.crop_drag.is_some() {
            // Thirds while it is dragged, to place what matters.
            let faint = Stroke::new(1.0, ink.gamma_multiply(0.5));
            for k in [1.0 / 3.0, 2.0 / 3.0] {
                let x = inner.min.x + inner.width() * k;
                let y = inner.min.y + inner.height() * k;
                painter.line_segment([pos2(x, inner.min.y), pos2(x, inner.max.y)], faint);
                painter.line_segment([pos2(inner.min.x, y), pos2(inner.max.x, y)], faint);
            }
        }
        painter.rect_stroke(inner, 0.0, Stroke::new(3.0, edge), StrokeKind::Middle);
        painter.rect_stroke(inner, 0.0, Stroke::new(1.5, ink), StrokeKind::Middle);
        let c = inner.center();
        for at in [
            inner.left_top(),
            inner.right_top(),
            inner.right_bottom(),
            inner.left_bottom(),
            pos2(c.x, inner.min.y),
            pos2(inner.max.x, c.y),
            pos2(c.x, inner.max.y),
            pos2(inner.min.x, c.y),
        ] {
            let handle = Rect::from_center_size(at, vec2(CROP_HANDLE, CROP_HANDLE));
            painter.rect_filled(handle, 1.0, ink);
            painter.rect_stroke(handle, 1.0, Stroke::new(1.0, edge), StrokeKind::Outside);
        }
        if self.crop_drag.is_some() {
            let size = crop::region_of(frame, picture).map_or(picture, Region::size);
            tag(&painter, ui, pos2(inner.min.x + TAG_INSET, inner.min.y + TAG_INSET), Align2::LEFT_TOP, &format!("{size} px"));
        }
    }

    /// Queues a view command (Fit on Screen, 100%, zoom in or out) for the next pass.
    pub(crate) fn request(&mut self, command: ViewCommands) {
        self.requests.push(ViewRequest::Command(command));
    }

    /// Shows `scene` for image `id`, filling the room `ui` offers. A different image than last time opens fitted;
    /// the same image at another document size (its result is shown, or no longer) keeps the part in view.
    pub(crate) fn show(&mut self, ui: &mut Ui, id: ImageId, scene: Scene<'_>) {
        self.room = Some(ui.available_rect_before_wrap());
        let document = match &scene {
            Scene::Single(layer) => size_of(layer.image),
            Scene::Split { result, .. } | Scene::SideBySide { result, .. } => size_of(result.image),
        };
        self.settle(id, document);
        let requests = std::mem::take(&mut self.requests);
        match scene {
            Scene::Single(layer) => {
                let source = ImageSource { image: layer.image, revision: layer.revision };
                let label = layer.label.clone();
                let room = ui.available_rect_before_wrap();
                self.pane(ui, Pane { label: &label, room, view: self.view }, document, &requests, |ui, rect| {
                    let _ = RasterDisplay::new(label.clone(), &source).checkerboard(Checker::new()).picture().show_at(ui, rect);
                });
                if self.hold_original {
                    // Said in words as well as shown, while Space holds the original.
                    tag(&ui.painter_at(room), ui, pos2(room.left() + TAG_INSET, room.top() + TAG_INSET), Align2::LEFT_TOP, &label);
                }
                ui.advance_cursor_after_rect(room);
            }
            Scene::Split { source, result } => self.split_view(ui, &source, &result, document, &requests),
            Scene::SideBySide { source, result } => self.side_by_side(ui, &source, &result, document, &requests),
        }
    }

    /// One canvas as `pane` says; `draw` paints the document into the canvas rect. The view the canvas or the hand
    /// tool moved to becomes the viewport's.
    fn pane(&mut self, ui: &mut Ui, pane: Pane<'_>, document: Size, requests: &[ViewRequest], mut draw: impl FnMut(&mut Ui, Rect)) {
        let Pane { label, room, view } = pane;
        let hand = &mut self.hand;
        let mut hosted = None;
        let shown = Canvas::new(label.to_owned()).view(view).document(ViewTarget::new(document).fit_ceiling(FIT_CEILING)).queued(requests).show_at(
            ui,
            room,
            |ui, body| {
                if let Some(pass) = tool_pass(&body.env) {
                    hosted = Some(ToolHost::new().run(ui, &pass, &mut *hand));
                }
                draw(ui, body.rect);
            },
        );
        if let Some(next) = hosted.and_then(|h| h.view).or(shown.output.view) {
            self.view = next;
        }
    }

    fn split_view(&mut self, ui: &mut Ui, source: &Layer<'_>, result: &Layer<'_>, document: Size, requests: &[ViewRequest]) {
        let room = ui.available_rect_before_wrap();
        let x = room.left() + self.split * room.width();
        let under = ImageSource { image: source.image, revision: source.revision };
        let over = ImageSource { image: result.image, revision: result.revision };
        let frame = whole(document);
        let (under_label, over_label) = (source.label.clone(), result.label.clone());
        let label = format!("{under_label} | {over_label}");
        self.pane(ui, Pane { label: &label, room, view: self.view }, document, requests, |ui, rect| {
            if let Some(frame) = frame {
                let _ = RasterDisplay::new(under_label.clone(), &under).checkerboard(Checker::new()).picture().mapped(frame, 1).show_at(ui, rect);
            }
            // The result paints in place, under this scope's clip: in the canvas's picture slot (`picture()`) it would
            // take the whole canvas as its clip and cover the original on both sides of the divider.
            ui.scope(|ui| {
                ui.set_clip_rect(Rect::from_min_max(pos2(x, rect.top()), rect.max).intersect(ui.clip_rect()));
                let _ = RasterDisplay::new(over_label.clone(), &over).checkerboard(Checker::new()).show_at(ui, rect);
            });
        });
        self.divider(ui, room, x, &source.label, &result.label);
        ui.advance_cursor_after_rect(room);
    }

    /// The split divider: dragged, or moved with the arrow keys once focused; it reads as a slider.
    fn divider(&mut self, ui: &mut Ui, room: Rect, x: f32, left: &str, right: &str) {
        let grip = Rect::from_center_size(pos2(x, room.center().y), vec2(12.0, room.height()));
        let response = ui.interact(grip, Id::unique("repixel-split-divider"), Sense::click_and_drag());
        if response.clicked() || response.drag_started() {
            response.request_focus();
        }
        if let Some(pointer) = response.interact_pointer_pos().filter(|_| response.dragged()) {
            self.split = ((pointer.x - room.left()) / room.width().max(1.0)).clamp(0.0, 1.0);
        }
        if response.has_focus() {
            let (l, r) = ui.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
            if l {
                self.split = (self.split - SPLIT_STEP).max(0.0);
            }
            if r {
                self.split = (self.split + SPLIT_STEP).min(1.0);
            }
        }
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        let value = f64::from(self.split);
        response.widget_info(|| WidgetInfo::slider(true, value, "Split position"));
        let visuals = ui.visuals();
        let stroke = if response.has_focus() || response.dragged() { visuals.selection.stroke } else { visuals.widgets.active.fg_stroke };
        let painter = ui.painter_at(room);
        painter.line_segment([pos2(x, room.top()), pos2(x, room.bottom())], Stroke::new(2.0, stroke.color));
        tag(&painter, ui, pos2(room.left() + TAG_INSET, room.top() + TAG_INSET), Align2::LEFT_TOP, left);
        tag(&painter, ui, pos2(room.right() - TAG_INSET, room.top() + TAG_INSET), Align2::RIGHT_TOP, right);
    }

    fn side_by_side(&mut self, ui: &mut Ui, source: &Layer<'_>, result: &Layer<'_>, document: Size, requests: &[ViewRequest]) {
        let room = ui.available_rect_before_wrap();
        let half = (room.width() - PANE_GAP).max(0.0) / 2.0;
        let left = Rect::from_min_size(room.min, vec2(half, room.height()));
        let right = Rect::from_min_size(pos2(room.right() - half, room.top()), vec2(half, room.height()));
        // Both panes show the same document point at their centres at the same zoom; whichever moves leads.
        let fresh = self.view.rect == Rect::NOTHING;
        let view_at = |rect: Rect, view: CanvasView| if fresh { fresh_view() } else { CanvasView::new(rect, view.center, view.zoom) };
        let under = ImageSource { image: source.image, revision: source.revision };
        let over = ImageSource { image: result.image, revision: result.revision };
        let frame = whole(document);
        let before = self.view;
        let source_label = source.label.clone();
        self.pane(ui, Pane { label: &source.label, room: left, view: view_at(left, before) }, document, requests, |ui, rect| {
            if let Some(frame) = frame {
                let _ = RasterDisplay::new(source_label.clone(), &under).checkerboard(Checker::new()).picture().mapped(frame, 1).show_at(ui, rect);
            }
        });
        let led = self.view;
        let result_label = result.label.clone();
        self.pane(ui, Pane { label: &result.label, room: right, view: view_at(right, led) }, document, requests, |ui, rect| {
            let _ = RasterDisplay::new(result_label.clone(), &over).checkerboard(Checker::new()).picture().show_at(ui, rect);
        });
        // Keep the left pane's rect so the status bar's zoom readout and the next pass agree.
        self.view = CanvasView::new(left, self.view.center, self.view.zoom);
        let painter = ui.painter_at(room);
        tag(&painter, ui, pos2(left.left() + TAG_INSET, left.top() + TAG_INSET), Align2::LEFT_TOP, &source.label);
        tag(&painter, ui, pos2(right.left() + TAG_INSET, right.top() + TAG_INSET), Align2::LEFT_TOP, &result.label);
        ui.advance_cursor_after_rect(room);
    }

    /// Resets the view for a new image; rescales it when the same image is shown at another document size.
    fn settle(&mut self, id: ImageId, document: Size) {
        match self.shown {
            Some((shown, size)) if shown == id => {
                if size != document && self.view.rect != Rect::NOTHING && size.width > 0.0 && size.height > 0.0 {
                    let (kx, ky) = (document.width / size.width, document.height / size.height);
                    let center = Point::new(self.view.center.x * kx, self.view.center.y * ky);
                    self.view = CanvasView::new(self.view.rect, center, self.view.zoom / kx);
                }
            }
            _ => self.view = fresh_view(),
        }
        self.shown = Some((id, document));
    }

    /// Whether `point` is over the viewport as it was last drawn.
    pub(crate) fn contains(&self, point: Pos2) -> bool {
        self.room.is_some_and(|room| room.contains(point))
    }

    /// Shows the original in place of the comparison (while Space is held), or the comparison again.
    pub(crate) fn hold_original(&mut self, on: bool) {
        self.hold_original = on;
    }

    /// Whether the original is shown in place of the comparison.
    pub(crate) fn holding_original(&self) -> bool {
        self.hold_original
    }

    /// The size of the document on the canvas (the result's when the comparison shows it), once an image is shown.
    pub(crate) fn document(&self) -> Option<Size> {
        self.shown.map(|(_, size)| size)
    }

    /// The view, for the controls that show and set it (the navigator, the zoom row, the status bar's readout).
    pub(crate) fn view_mut(&mut self) -> &mut CanvasView {
        &mut self.view
    }

    /// Forgets the shown image (none is selected).
    pub(crate) fn clear(&mut self) {
        self.shown = None;
        self.room = None;
        self.set_cropping(false);
    }
}

/// A picture's size as a document size.
fn size_of(image: &DisplayImage) -> Size {
    Size::new(f64::from(image.dimensions.width()), f64::from(image.dimensions.height()))
}

/// The map from the unit square onto the whole document, to stretch a smaller picture over it.
fn whole(document: Size) -> Option<Homography> {
    Homography::unit_to_quad([Point::ZERO, Point::new(document.width, 0.0), Point::new(document.width, document.height), Point::new(0.0, document.height)])
}

/// A small name tag over the canvas, in the theme's colours.
fn tag(painter: &Painter, ui: &Ui, at: Pos2, align: Align2, text: &str) {
    let visuals = ui.visuals();
    let galley = painter.layout_no_wrap(text.to_owned(), TextStyle::Small.resolve(ui.style()), visuals.strong_text_color());
    let rect = align.anchor_size(at, galley.size()).expand2(vec2(6.0, 3.0));
    painter.rect_filled(rect, 4.0, visuals.extreme_bg_color.gamma_multiply(0.85));
    painter.galley(rect.min + vec2(6.0, 3.0), galley, visuals.strong_text_color());
}

/// A view with no room yet: the canvas fits the document into it on its first pass.
fn fresh_view() -> CanvasView {
    CanvasView::new(Rect::NOTHING, Point::ZERO, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use repixel_core::Dimensions;

    fn image(w: u32, h: u32, px: [u8; 4]) -> DisplayImage {
        DisplayImage::from_rgba(Dimensions::new(w, h).unwrap(), px.repeat((w * h) as usize)).unwrap()
    }

    #[test]
    fn full_resolution_reads_are_premultiplied_copies() {
        let img = image(2, 2, [200, 100, 50, 128]);
        let src = ImageSource { image: &img, revision: 1 };
        let mut out = ColorImage::filled([2, 2], Color32::TRANSPARENT);
        src.read(PixelRect::new(0, 0, 2, 2), 1, &mut out);
        let p = out.pixels[0];
        assert_eq!(p.a(), 128);
        assert!(p.r() < 200 && p.r() > 90, "premultiplied: {}", p.r());
    }

    #[test]
    fn reduced_reads_average_and_outside_pixels_are_transparent() {
        let img = image(2, 2, [255, 255, 255, 255]);
        let src = ImageSource { image: &img, revision: 1 };
        let mut out = ColorImage::filled([2, 1], Color32::BLACK);
        // Two 2×2 blocks: the first covers the image, the second lies past its right edge.
        src.read(PixelRect::new(0, 0, 4, 2), 2, &mut out);
        assert_eq!(out.pixels[0], Color32::WHITE);
        assert_eq!(out.pixels[1], Color32::TRANSPARENT);
    }

    #[test]
    fn a_new_revision_is_read_whole() {
        let img = image(1, 1, [0, 0, 0, 255]);
        let src = ImageSource { image: &img, revision: 2 };
        assert_eq!(src.damage(Revision::new(2)), Some(PixelRect::default()));
        assert_eq!(src.damage(Revision::new(1)), None);
    }
}
