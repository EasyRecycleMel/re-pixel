//! `cargo xtask icon [FILE]`: draws RePixel's app icon, 1024 × 1024, into `assets/app-icon/repixel-1024.png` (or
//! FILE).
//!
//! The picture is drawn here from shapes, so it is our own work and is changed in code: a small landscape at dusk,
//! split down the middle as the app's Split view splits a picture, coarse pixels on the left and smooth on the
//! right, with the divider and its handle. The tile fills the macOS app-icon shape (824 px of the 1024 px canvas,
//! a square with continuous corners) and nothing is drawn outside it: macOS 26 and later shrink an icon that
//! reaches outside that shape onto a grey tile.

use std::path::Path;

/// The canvas the shapes below are measured on.
const CANVAS: f32 = 1024.0;
/// Samples per pixel along each axis.
const SUPER: usize = 4;
const CENTRE: f32 = 512.0;
/// Half the tile's side: 824 px across, 100 px margins.
const HALF: f32 = 412.0;
/// How far each corner's curve reaches along the edges, and the exponent of that curve: straight edges that run
/// into the corners without a jump in curvature, close to the continuous corners of the macOS icon shape.
const CORNER: f32 = 283.0;
const EXPONENT: f32 = 3.3;
/// Coarse pixels across the whole tile (the left half shows half of them).
const CELLS: usize = 12;
const DIVIDER_X: f32 = 512.0;
const DIVIDER_HALF_WIDTH: f32 = 6.0;
const HANDLE_Y: f32 = 772.0;
const HANDLE_RADIUS: f32 = 52.0;
const SUN: (f32, f32) = (512.0, 452.0);
const SUN_RADIUS: f32 = 150.0;

/// Sky colours from the top of the tile down to the horizon, as (y, sRGB).
const SKY: [(f32, [u8; 3]); 4] = [(100.0, [24, 22, 78]), (340.0, [82, 42, 138]), (520.0, [226, 92, 122]), (650.0, [255, 168, 112])];
/// The far ridge and the near one, as (x, y) corners from the left edge of the canvas to the right.
const FAR: [(f32, f32); 9] =
    [(0.0, 600.0), (180.0, 520.0), (300.0, 590.0), (430.0, 500.0), (560.0, 585.0), (690.0, 470.0), (820.0, 570.0), (930.0, 515.0), (1024.0, 560.0)];
const NEAR: [(f32, f32); 8] = [(0.0, 700.0), (190.0, 640.0), (330.0, 715.0), (480.0, 632.0), (620.0, 728.0), (760.0, 650.0), (900.0, 712.0), (1024.0, 680.0)];

/// Writes the icon, `size` pixels square, to `out` as an RGBA PNG.
pub fn write(out: &Path, size: usize) -> Result<(), String> {
    let rgba = draw(size);
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let file = std::fs::File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let side = u32::try_from(size).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), side, side);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&rgba).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())
}

/// The icon as straight-alpha sRGB RGBA, `size` pixels square, each pixel the average of SUPER × SUPER samples.
pub fn draw(size: usize) -> Vec<u8> {
    let coarse = coarse_cells();
    let unit = CANVAS / size as f32;
    let mut rgba = Vec::with_capacity(size * size * 4);
    for py in 0..size {
        for px in 0..size {
            let mut sum = [0.0f32; 3];
            let mut covered = 0usize;
            for sy in 0..SUPER {
                for sx in 0..SUPER {
                    let x = (px as f32 + (sx as f32 + 0.5) / SUPER as f32) * unit;
                    let y = (py as f32 + (sy as f32 + 0.5) / SUPER as f32) * unit;
                    if let Some(c) = shade(x, y, &coarse) {
                        for (s, v) in sum.iter_mut().zip(c) {
                            *s += v;
                        }
                        covered += 1;
                    }
                }
            }
            if covered == 0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let n = covered as f32;
                rgba.extend(sum.map(|s| to_srgb(s / n)));
                rgba.push((n / (SUPER * SUPER) as f32 * 255.0).round() as u8);
            }
        }
    }
    rgba
}

/// Whether (x, y) lies on the tile.
fn on_tile(x: f32, y: f32) -> bool {
    let (ax, ay) = ((x - CENTRE).abs(), (y - CENTRE).abs());
    if ax > HALF || ay > HALF {
        return false;
    }
    let straight = HALF - CORNER;
    let (u, v) = (((ax - straight) / CORNER).max(0.0), ((ay - straight) / CORNER).max(0.0));
    u.powf(EXPONENT) + v.powf(EXPONENT) <= 1.0
}

/// The colour at (x, y), linear RGB, or nothing off the tile.
fn shade(x: f32, y: f32, coarse: &[[f32; 3]]) -> Option<[f32; 3]> {
    if !on_tile(x, y) {
        return None;
    }
    let mut c = if x < DIVIDER_X { cell(x, y, coarse) } else { scene(x, y) };
    // The divider stands off the picture by a soft shadow on both sides.
    let off = (x - DIVIDER_X).abs();
    c = darken(c, 0.45 * (-(off / 20.0).powi(2)).exp());
    if off <= DIVIDER_HALF_WIDTH {
        c = srgb([250, 248, 255]);
    }
    let r = (x - DIVIDER_X).hypot(y - HANDLE_Y);
    c = darken(c, 0.5 * (1.0 - ((r - HANDLE_RADIUS) / 26.0).clamp(0.0, 1.0)).powi(2));
    if r <= HANDLE_RADIUS {
        c = srgb([250, 248, 255]);
        if in_arrow(x - DIVIDER_X, y - HANDLE_Y) {
            c = srgb([58, 36, 112]);
        }
    }
    Some(c)
}

/// The two arrows on the handle, pointing left and right, at (dx, dy) from the handle's centre.
fn in_arrow(dx: f32, dy: f32) -> bool {
    let (near, far, half_height) = (9.0, 31.0, 16.0);
    let along = dx.abs();
    (near..=far).contains(&along) && dy.abs() <= (far - along) * half_height / (far - near)
}

/// The smooth landscape at (x, y), linear RGB.
fn scene(x: f32, y: f32) -> [f32; 3] {
    let mut c = sky(y);
    let d = (x - SUN.0).hypot(y - SUN.1);
    if d <= SUN_RADIUS {
        let t = ((y - (SUN.1 - SUN_RADIUS)) / (2.0 * SUN_RADIUS)).clamp(0.0, 1.0);
        c = mix(srgb([255, 232, 150]), srgb([255, 138, 84]), t);
    } else {
        let glow = (1.0 - (d - SUN_RADIUS) / (0.45 * SUN_RADIUS)).clamp(0.0, 1.0).powi(2);
        c = mix(c, srgb([255, 150, 140]), 0.4 * glow);
    }
    if y >= ridge(&FAR, x) {
        let t = ((y - 470.0) / 300.0).clamp(0.0, 1.0);
        c = mix(srgb([128, 62, 140]), srgb([84, 40, 112]), t);
    }
    if y >= ridge(&NEAR, x) {
        let t = ((y - 632.0) / 292.0).clamp(0.0, 1.0);
        c = mix(srgb([50, 28, 92]), srgb([22, 14, 52]), t);
    }
    c
}

/// The sky's colour at height y.
fn sky(y: f32) -> [f32; 3] {
    let mut c = srgb(SKY[0].1);
    for pair in SKY.windows(2) {
        if let [(y0, c0), (y1, c1)] = pair
            && y >= *y0
        {
            c = mix(srgb(*c0), srgb(*c1), ((y - y0) / (y1 - y0)).clamp(0.0, 1.0));
        }
    }
    c
}

/// The height of a ridge at x, between its corners.
fn ridge(corners: &[(f32, f32)], x: f32) -> f32 {
    for pair in corners.windows(2) {
        if let [(x0, y0), (x1, y1)] = pair
            && x <= *x1
        {
            return y0 + (y1 - y0) * ((x - x0) / (x1 - x0)).clamp(0.0, 1.0);
        }
    }
    corners.last().map_or(CANVAS, |c| c.1)
}

/// The coarse pixel at (x, y): the average of the smooth landscape over its cell.
fn cell(x: f32, y: f32, coarse: &[[f32; 3]]) -> [f32; 3] {
    let side = 2.0 * HALF / CELLS as f32;
    let index = |v: f32| (((v - (CENTRE - HALF)) / side).floor().max(0.0) as usize).min(CELLS - 1);
    coarse.get(index(y) * CELLS + index(x)).copied().unwrap_or_default()
}

/// Every cell's average colour, row by row.
fn coarse_cells() -> Vec<[f32; 3]> {
    let side = 2.0 * HALF / CELLS as f32;
    let samples = 24;
    let mut cells = Vec::with_capacity(CELLS * CELLS);
    for row in 0..CELLS {
        for col in 0..CELLS {
            let mut sum = [0.0f32; 3];
            for sy in 0..samples {
                for sx in 0..samples {
                    let x = CENTRE - HALF + (col as f32 + (sx as f32 + 0.5) / samples as f32) * side;
                    let y = CENTRE - HALF + (row as f32 + (sy as f32 + 0.5) / samples as f32) * side;
                    for (s, v) in sum.iter_mut().zip(scene(x, y)) {
                        *s += v;
                    }
                }
            }
            cells.push(sum.map(|s| s / (samples * samples) as f32));
        }
    }
    cells
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn darken(c: [f32; 3], amount: f32) -> [f32; 3] {
    c.map(|v| v * (1.0 - amount))
}

/// An sRGB colour as linear RGB.
fn srgb(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    })
}

/// A linear value as an sRGB byte.
fn to_srgb(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// macOS 26 and later put an icon that reaches outside the app-icon shape on a grey tile: nothing may be
    /// drawn in the margin, and the tile itself is opaque.
    #[test]
    fn the_icon_stays_inside_the_tile_and_fills_it() {
        let size = 128;
        let rgba = draw(size);
        let alpha = |x: usize, y: usize| rgba[(y * size + x) * 4 + 3];
        let margin = size * 100 / 1024;
        for i in 0..size {
            for edge in [0, margin - 1, size - margin, size - 1] {
                assert_eq!(alpha(i, edge), 0, "drawn in the margin at ({i}, {edge})");
                assert_eq!(alpha(edge, i), 0, "drawn in the margin at ({edge}, {i})");
            }
        }
        for (x, y) in [(size / 2, size / 2), (margin + 2, size / 2), (size / 2, size - margin - 2)] {
            assert_eq!(alpha(x, y), 255, "not opaque at ({x}, {y})");
        }
    }
}
