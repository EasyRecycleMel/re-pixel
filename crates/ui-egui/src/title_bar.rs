//! The window's own title bar: RePixel's cube and its name at the start. On macOS the traffic lights sit over the
//! bar's start (the framework's inset frame); elsewhere the framework draws the desktop's caption buttons.

use craft::egui::{Color32, ColorImage, Ui};
use craft::theme::TypeRole;
use craft::ui::contract::{Show as _, ShowContainer as _};
use craft::ui::display::{Picture, PictureSize, Text};
use craft::ui::list::ThumbSize;
use craft::ui::shell::TitleBar;

/// The cube without its tile, 64 px square on a clear background (from docs/images/repixel-logo.svg).
const MARK_PNG: &[u8] = include_bytes!("../../../assets/app-icon/repixel-mark-64.png");
/// The key the cube's texture is kept under.
const MARK_KEY: u64 = 0x5245_5049_5845_4c00;

/// Shows the bar: the cube, then the app's name.
pub(crate) fn show(ui: &mut Ui) {
    let _ = TitleBar::new().show(ui, |ui, _| {
        // Decorative: the name beside it says what it is. A step above the icon side, so it reads beside the name.
        let _ = Picture::new("", MARK_KEY, &mark).extent(PictureSize::Thumb(ThumbSize::Small)).show(ui);
        let _ = Text::new("RePixel").role(TypeRole::BodyStrong).show(ui);
    });
}

/// The cube's pixels; a clear pixel if the picture cannot be read.
fn mark() -> ColorImage {
    match eframe::icon_data::from_png_bytes(MARK_PNG) {
        Ok(icon) => ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba),
        Err(_) => ColorImage::filled([1, 1], Color32::TRANSPARENT),
    }
}
