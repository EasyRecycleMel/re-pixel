//! The image viewport on the framework's canvas.
//!
//! The framework's `Canvas` owns zoom, pan (wheel, trackpad, middle button, and a primary drag through the hand
//! tool), Fit on Screen and 100% with their standard keys. `RasterDisplay` owns the textures: a base texture
//! reduced to the GPU's limit and a detail texture of the part in view when zoomed in, so images larger than
//! one texture still show their own pixels at 100%. RePixel supplies the pixels through [`ImageSource`].

use craft::behavior::canvas::zoom;
use craft::behavior::kurbo::{Point, Size};
use craft::behavior::{CanvasView, PixelSize};
use craft::egui::{Color32, ColorImage, Rect, Ui};
use craft::ui::canvas::{
    Canvas, HandTool, NavigationOptions, PixelRect, RasterDisplay, RasterSource, ToolHost, ViewCommands, ViewRequest, ViewTarget, tool_pass,
};
use craft::ui::contract::{Show as _, ShowContainer as _};
use craft::ui::primitives::{Checker, Revision};
use repixel_core::ImageId;
use repixel_image_io::DisplayImage;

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

/// The viewport's presentation state: where the view is, the hand tool, and requests from buttons.
pub(crate) struct Viewport {
    view: CanvasView,
    hand: HandTool,
    requests: Vec<ViewRequest>,
    shown: Option<ImageId>,
    zoom_percent: Option<f64>,
}

impl Viewport {
    pub(crate) fn new() -> Self {
        Viewport { view: fresh_view(), hand: HandTool::new(NavigationOptions::default()), requests: Vec::new(), shown: None, zoom_percent: None }
    }

    /// Queues a view command (Fit on Screen, 100%, zoom in or out) for the next pass.
    pub(crate) fn request(&mut self, command: ViewCommands) {
        self.requests.push(ViewRequest::Command(command));
    }

    /// The zoom of the last pass, in percent of device pixels per image pixel.
    pub(crate) fn zoom_percent(&self) -> Option<f64> {
        self.zoom_percent
    }

    /// Shows `image` filling the room `ui` offers. A different image than last time opens fitted.
    pub(crate) fn show(&mut self, ui: &mut Ui, label: &str, id: ImageId, image: &DisplayImage, revision: u64) {
        if self.shown != Some(id) {
            self.view = fresh_view();
            self.shown = Some(id);
        }
        let source = ImageSource { image, revision };
        let document = Size::new(f64::from(image.dimensions.width()), f64::from(image.dimensions.height()));
        let requests = std::mem::take(&mut self.requests);
        let hand = &mut self.hand;
        let mut hosted = None;
        let shown = Canvas::new(label.to_owned()).view(self.view).document(ViewTarget::new(document)).queued(&requests).show(ui, |ui, body| {
            if let Some(pass) = tool_pass(&body.env) {
                hosted = Some(ToolHost::new().run(ui, &pass, &mut *hand));
            }
            let _ = RasterDisplay::new(label.to_owned(), &source).checkerboard(Checker::new()).picture().show_at(ui, body.rect);
        });
        if let Some(next) = hosted.and_then(|h| h.view).or(shown.output.view) {
            self.view = next;
        }
        self.zoom_percent = Some(zoom::device(&self.view, ui.ctx().pixels_per_point()) * 100.0);
    }

    /// Forgets the shown image (none is selected).
    pub(crate) fn clear(&mut self) {
        self.shown = None;
        self.zoom_percent = None;
    }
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
