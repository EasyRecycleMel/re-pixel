//! The windowed tiling against the publisher's own: Kandinsky ImageSR's pipeline (kandinsky-image-sr, MIT) blended
//! tiles drawn with integer arithmetic, different in every window, into the files in `reference/`; this crate blends
//! the same tiles here. Where windows go, how they are weighted, how a small picture is padded and what is cropped all
//! show in the result (`reference/README.md` says how the files were made).

use repixel_tiling::{Blend, Rect, Windows, extract, pad_edges, plan_windows};

/// The model's output tile side in the reference (a baked latent of 8).
const TILE: u32 = 64;

/// Tile `k` in reading order, interleaved RGB8: `(67k + 5x + 3y + 41c) mod 256` at output pixel (x, y), channel c.
fn synthetic(k: u32) -> Vec<u8> {
    (0..TILE).flat_map(|y| (0..TILE).flat_map(move |x| (0..3).map(move |c| ((67 * k + 5 * x + 3 * y + 41 * c) % 256) as u8))).collect()
}

/// A `w × h` picture at `scale` in windows of the tile's source side: padded, blended with the Hann window, cropped.
fn windowed(w: u32, h: u32, scale: u32) -> Vec<u8> {
    let side = TILE / scale;
    let (_, pw, ph) = pad_edges(&vec![128u8; (w * h * 3) as usize], w, h, 3, side, side).unwrap();
    let mut blend = Blend::new(pw * scale, ph * scale, 3).unwrap();
    for (k, tile) in plan_windows(pw, ph, Windows::quarter_overlap(side)).unwrap().iter().enumerate() {
        blend.add_hann(tile, scale, (pw, ph), &synthetic(k as u32)).unwrap();
    }
    extract(&blend.finish(), pw * scale, ph * scale, 3, Rect { x: 0, y: 0, w: w * scale, h: h * scale }).unwrap()
}

#[test]
fn windows_blend_as_the_publishers_pipeline_blends_them() {
    let cases: [(&str, u32, u32, u32, &[u8]); 3] = [
        ("twelve windows at 4×", 50, 38, 4, include_bytes!("reference/x4-50x38.rgb")),
        ("a picture smaller than one window", 10, 7, 4, include_bytes!("reference/x4-10x7.rgb")),
        ("padded one way, two windows the other, at 2×", 45, 30, 2, include_bytes!("reference/x2-45x30.rgb")),
    ];
    for (why, w, h, scale, theirs) in cases {
        let ours = windowed(w, h, scale);
        assert_eq!(ours.len(), theirs.len(), "{why}: the size");
        // Their blend ends by truncating floats to 8 bits, this one by rounding: a level apart at most.
        let worst = ours.iter().zip(theirs).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
        assert!(worst <= 1, "{why}: off by {worst} levels");
    }
}
