//! Face squares: the crop rule's geometry, cutting and pasting back, and hostile input. The detector itself is
//! LightCraft's and tested there; here only that a bad file or picture is an error and a picture without faces gives
//! none (with the real detector file when it is in `models/cache/`). No photos of people are used.

use proptest::prelude::*;
use repixel_faces::{Face, FaceFinder, Placement, cut, paste};
use std::path::{Path, PathBuf};

/// An upright face: eyes level and `eye` apart, the mouth corners `mouth` below them.
fn face_at(cx: f32, cy: f32, eye: f32, mouth: f32) -> Face {
    let half = eye / 2.0;
    Face {
        bounds: [cx - eye, cy - eye, cx + eye, cy + mouth + eye],
        score: 0.9,
        landmarks: [(cx - half, cy), (cx + half, cy), (cx, cy + mouth / 2.0), (cx - half * 0.8, cy + mouth), (cx + half * 0.8, cy + mouth)],
    }
}

/// The same face turned by `angle` radians about `(cx, cy)`.
fn turned(face: &Face, cx: f32, cy: f32, angle: f32) -> Face {
    let (s, c) = angle.sin_cos();
    let turn = |(x, y): (f32, f32)| (cx + (x - cx) * c - (y - cy) * s, cy + (x - cx) * s + (y - cy) * c);
    Face { landmarks: face.landmarks.map(turn), ..*face }
}

/// A smooth picture: three ramps (resampling it twice gives it back, which a hard edge would not).
fn picture(w: u32, h: u32) -> Vec<u8> {
    (0..h)
        .flat_map(|y| (0..w).flat_map(move |x| [(x * 255 / w.max(1)) as u8, (y * 255 / h.max(1)) as u8, ((x + 2 * y) * 255 / (w + 2 * h).max(1)) as u8]))
        .collect()
}

#[test]
fn the_square_is_upright_centred_below_the_eyes_and_sized_by_the_rule() {
    let face = face_at(200.0, 150.0, 40.0, 50.0);
    let p = Placement::for_face(&face).unwrap();
    // Level eyes: the square's across-vector is horizontal, its down-vector points down.
    assert!(p.x.0 > 0.0 && p.x.1.abs() < 1e-3, "{p:?}");
    assert!(p.y.1 > 0.0 && p.y.0.abs() < 1e-3, "{p:?}");
    // Below the eyes, above the mouth.
    assert!(p.centre.1 > 150.0 && p.centre.1 < 200.0, "{p:?}");
    assert!((p.centre.0 - 200.0).abs() < 1e-3);
    // As wide as the larger of four eye distances and 3.6 eye-to-mouth distances.
    assert!((p.width() - (4.0f32 * 40.0).max(3.6 * 50.0)).abs() < 1e-2, "{}", p.width());
}

#[test]
fn a_turned_face_gives_a_turned_square() {
    let upright = face_at(300.0, 300.0, 50.0, 55.0);
    let angle = 0.4f32;
    let p = Placement::for_face(&turned(&upright, 300.0, 300.0, angle)).unwrap();
    let square = p.x.1.atan2(p.x.0);
    assert!((square - angle).abs() < 1e-3, "square at {square}, face at {angle}");
}

#[test]
fn cutting_and_pasting_back_leaves_the_middle_of_the_picture_as_it_was() {
    let (w, h) = (400u32, 300u32);
    let rgb = picture(w, h);
    let p = Placement::for_face(&face_at(200.0, 130.0, 30.0, 35.0)).unwrap();
    let side = 256;
    let square = cut(&rgb, w, h, &p, side).unwrap();
    let mut out = rgb.clone();
    assert!(paste(&mut out, w, h, &square, side, &p, 1.0) > 0);
    // Where the face shows fully, putting back what was cut out changes next to nothing.
    let (cx, cy) = (p.centre.0 as usize, p.centre.1 as usize);
    for y in cy - 10..cy + 10 {
        for x in cx - 10..cx + 10 {
            for c in 0..3 {
                let i = (y * w as usize + x) * 3 + c;
                assert!(out[i].abs_diff(rgb[i]) <= 3, "pixel {x},{y}: {} vs {}", out[i], rgb[i]);
            }
        }
    }
}

#[test]
fn pasting_changes_only_the_square_and_nothing_at_strength_zero() {
    let (w, h) = (320u32, 240u32);
    let rgb = picture(w, h);
    let p = Placement::for_face(&face_at(160.0, 100.0, 20.0, 25.0)).unwrap();
    let white = vec![255u8; 64 * 64 * 3];
    let mut untouched = rgb.clone();
    assert_eq!(paste(&mut untouched, w, h, &white, 64, &p, 0.0), 0);
    assert_eq!(untouched, rgb);
    let mut out = rgb.clone();
    paste(&mut out, w, h, &white, 64, &p, 1.0);
    // The middle turned white; a corner of the picture, far outside the square, did not change.
    let centre = ((p.centre.1 as usize) * w as usize + p.centre.0 as usize) * 3;
    assert_eq!(&out[centre..centre + 3], &[255, 255, 255]);
    assert_eq!(&out[..30], &rgb[..30]);
    // Half strength lands between the two.
    let mut half = rgb.clone();
    paste(&mut half, w, h, &white, 64, &p, 0.5);
    assert!(half[centre] > rgb[centre] && half[centre] < 255);
}

#[test]
fn the_square_follows_the_picture_when_it_is_enlarged() {
    let p = Placement::for_face(&face_at(50.0, 40.0, 10.0, 12.0)).unwrap();
    let q = p.scaled(4.0, 4.0);
    assert!((q.width() - 4.0 * p.width()).abs() < 1e-3);
    assert!((q.centre.0 - 4.0 * p.centre.0).abs() < 1e-3 && (q.centre.1 - 4.0 * p.centre.1).abs() < 1e-3);
}

#[test]
fn bad_sizes_and_numbers_are_refused() {
    let rgb = picture(10, 10);
    let p = Placement::for_face(&face_at(5.0, 4.0, 3.0, 3.0)).unwrap();
    assert!(cut(&rgb, 11, 10, &p, 32).is_none(), "size and pixels disagree");
    assert!(cut(&rgb, 10, 10, &p, 0).is_none());
    let mut out = rgb.clone();
    assert_eq!(paste(&mut out, 10, 10, &[0u8; 5], 32, &p, 1.0), 0, "face size and pixels disagree");
    let mut nan = face_at(5.0, 4.0, 3.0, 3.0);
    nan.landmarks[0] = (f32::NAN, 0.0);
    assert!(Placement::for_face(&nan).is_none());
    let collapsed = Face { landmarks: [(1.0, 1.0); 5], ..face_at(5.0, 4.0, 3.0, 3.0) };
    assert!(Placement::for_face(&collapsed).is_none());
    assert!(FaceFinder::new(b"not a model").is_err());
}

proptest! {
    /// Any landmarks and any square give an answer or a refusal, never a panic.
    #[test]
    fn cutting_and_pasting_never_panic(
        points in proptest::array::uniform5((-1e6f32..1e6, -1e6f32..1e6)),
        side in 1u32..64,
        strength in -2.0f32..2.0,
    ) {
        let face = Face { bounds: [0.0; 4], score: 1.0, landmarks: points };
        let rgb = picture(16, 12);
        if let Some(p) = Placement::for_face(&face) {
            let square = cut(&rgb, 16, 12, &p, side);
            let mut out = rgb.clone();
            if let Some(square) = square {
                paste(&mut out, 16, 12, &square, side, &p, strength);
            }
        }
    }
}

/// A file from `models/cache/`, or `None` (with a reason) when it is not there.
fn cached(name: &str) -> Option<PathBuf> {
    let dir = std::env::var_os("REPIXEL_MODELS_DIR").map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models/cache"), PathBuf::from);
    let path = dir.join(name);
    if path.is_file() {
        return Some(path);
    }
    assert_ne!(std::env::var("REPIXEL_MODELS_REQUIRED").as_deref(), Ok("1"), "{} is required but missing", path.display());
    eprintln!("skipped: {} is not there", path.display());
    None
}

#[test]
fn the_detector_finds_no_face_in_a_picture_without_one_and_refuses_a_bad_picture() {
    let Some(file) = cached("yunet-2023mar/face_detection_yunet_2023mar.onnx") else { return };
    let finder = FaceFinder::new(&std::fs::read(file).unwrap()).unwrap();
    assert!(finder.find(&picture(320, 240), 320, 240).unwrap().is_empty());
    assert!(finder.find(&picture(32, 24), 33, 24).is_err());
}
