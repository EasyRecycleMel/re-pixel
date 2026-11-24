//! The whole window, headless: the framework's fixture runs `RePixelApp::show` with the runtime installed and
//! records what is painted. Decoding runs on real background threads, as in the app.

use craft::ui::testing::Fixture;
use repixel_core::{ComparisonMode, Dimensions, ExportFormat, ExportSpec};
use repixel_engine::{Command, Engine, Services};
use repixel_image_io::{DisplayImage, write_export};
use repixel_ui_egui::{RePixelApp, Tr};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

/// A real `w × h` PNG named `photo-t.png` in `dir`, written through the shared encoder.
fn real_png(dir: &Path, w: u32, h: u32) -> PathBuf {
    let pixels = DisplayImage::from_rgba(Dimensions::new(w, h).unwrap(), [30, 160, 90, 255].repeat((w * h) as usize)).unwrap();
    let spec = ExportSpec { format: ExportFormat::Png, suffix: "-t".into() };
    write_export(&pixels, &spec, &dir.join("photo.png"), dir).unwrap().path
}

type Shared = Rc<RefCell<Option<RePixelApp>>>;

/// A fixture showing the app, with the host (dialogs service, job threads) installed on the fixture's context.
fn window() -> (Fixture, Shared) {
    let app: Shared = Rc::new(RefCell::new(None));
    let shown = app.clone();
    let mut fixture = Fixture::new(move |ui| {
        if let Some(app) = shown.borrow_mut().as_mut() {
            app.show(ui);
        }
    });
    fixture.room(craft::egui::Vec2::new(1440.0, 900.0));
    let ctx = fixture.ctx().clone();
    *app.borrow_mut() = Some(RePixelApp::new(Engine::new(Services::standard(None)), Tr::english()).with_host(&ctx));
    (fixture, app)
}

fn texts(fixture: &Fixture) -> Vec<String> {
    fixture.texts().iter().map(|t| t.text.clone()).collect()
}

/// Settles until `done` holds for the painted texts, giving the decode threads time between frames.
fn settle_until(fixture: &mut Fixture, done: impl Fn(&[String]) -> bool) -> Vec<String> {
    for _ in 0..300 {
        fixture.settle();
        let now = texts(fixture);
        if done(&now) {
            return now;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    texts(fixture)
}

fn dispatch(app: &Shared, command: Command) {
    if let Some(app) = app.borrow_mut().as_mut() {
        app.dispatch(command);
    }
}

#[test]
fn an_empty_window_invites_opening_an_image() {
    let (mut fixture, _app) = window();
    fixture.settle();
    let shown = texts(&fixture);
    assert!(shown.iter().any(|t| t == "Open an image to begin"), "{shown:?}");
    assert!(shown.iter().any(|t| t == "No image open"), "{shown:?}");
}

#[test]
fn an_opened_image_is_decoded_in_the_background_and_shown_with_its_zoom() {
    let dir = tempfile::tempdir().unwrap();
    let path = real_png(dir.path(), 64, 48);
    let (mut fixture, app) = window();
    fixture.settle();
    dispatch(&app, Command::FileOpen { paths: vec![path] });
    // The status bar's readout (zoom and document size) appears only once the canvas has the decoded pixels, so it
    // proves the background decode reached the canvas. The "100%" button also ends in '%', so the zoom alone would not.
    let shown = settle_until(&mut fixture, |t| t.iter().any(|s| s == "64 px x 48 px"));
    assert!(shown.iter().any(|t| t == "64 px x 48 px"), "the canvas shows the image and its readout: {shown:?}");
    assert!(shown.iter().filter(|t| t.ends_with('%')).count() >= 2, "a zoom readout beside the 100% button: {shown:?}");
    assert!(shown.iter().any(|t| t == "photo-t.png \u{b7} 1 / 1"), "the status bar names the image: {shown:?}");
    assert!(shown.iter().any(|t| t.starts_with("64 \u{d7} 48")), "Image Info shows the dimensions: {shown:?}");
    assert!(shown.iter().any(|t| t == "sRGB"), "decoded colour handling is reported: {shown:?}");
    assert!(!shown.iter().any(|t| t == "Open an image to begin"));
}

#[test]
fn the_enhanced_side_says_there_is_no_result_instead_of_showing_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = real_png(dir.path(), 16, 16);
    let (mut fixture, app) = window();
    dispatch(&app, Command::FileOpen { paths: vec![path] });
    dispatch(&app, Command::ViewSetComparison { mode: ComparisonMode::Enhanced });
    let shown = settle_until(&mut fixture, |t| t.iter().any(|s| s == "No enhanced result"));
    assert!(shown.iter().any(|t| t == "No enhanced result"), "{shown:?}");
}

#[test]
fn an_undecodable_file_reports_its_error_in_the_viewport() {
    let dir = tempfile::tempdir().unwrap();
    let good = real_png(dir.path(), 8, 8);
    // Same valid header, pixel data cut off: the header probe opens it, the decode fails.
    let bytes = std::fs::read(&good).unwrap();
    let cut = dir.path().join("cut.png");
    std::fs::write(&cut, &bytes[..bytes.len() - 20]).unwrap();
    let (mut fixture, app) = window();
    dispatch(&app, Command::FileOpen { paths: vec![cut] });
    let shown = settle_until(&mut fixture, |t| t.iter().any(|s| s.starts_with("This image could not be shown")));
    assert!(shown.iter().any(|t| t.starts_with("This image could not be shown")), "{shown:?}");
}
