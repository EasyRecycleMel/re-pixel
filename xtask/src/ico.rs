//! `cargo xtask ico`: the Windows icon, `assets/app-icon/repixel.ico`, made from the app icon
//! (`assets/app-icon/repixel-1024.png`). `cargo xtask icon` writes it too, after the app icon.
//!
//! The app icon is drawn for macOS: a rounded tile 824 px across, centred on a 1024 px canvas with a clear margin.
//! Windows icons fill their square, so the tile alone is cut out and shrunk to the sizes Windows asks for, each the
//! area-weighted average of the pixels it covers (colours weighted by their alpha). Each size is stored as a PNG,
//! which an `.ico` file may hold since Windows Vista.

use crate::icon::Picture;
use std::path::Path;

/// The sizes Windows asks for: the taskbar, Explorer's views, the Start menu and Alt-Tab at the usual scales.
const SIZES: [usize; 7] = [16, 24, 32, 48, 64, 128, 256];
/// The tile's place on the 1024 px canvas.
const TILE_START: usize = 100;
const TILE_SIDE: usize = 824;

/// The `.ico` file's bytes for the app icon `icon` (1024 px square).
pub fn windows_icon(icon: &Picture) -> Result<Vec<u8>, String> {
    let (width, height) = icon.size();
    if (width, height) != (1024, 1024) {
        return Err(format!("the app icon is {width} × {height}, not 1024 × 1024"));
    }
    let images = SIZES.iter().map(|&side| png(&shrink(icon, side), side)).collect::<Result<Vec<_>, _>>()?;
    let count = u16::try_from(images.len()).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    out.extend(0u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(count.to_le_bytes());
    let mut offset = 6 + 16 * images.len();
    for (side, image) in SIZES.iter().zip(&images) {
        // A side of 256 is written as 0.
        let side = u8::try_from(*side % 256).map_err(|e| e.to_string())?;
        out.extend([side, side, 0, 0]);
        out.extend(1u16.to_le_bytes());
        out.extend(32u16.to_le_bytes());
        out.extend(u32::try_from(image.len()).map_err(|e| e.to_string())?.to_le_bytes());
        out.extend(u32::try_from(offset).map_err(|e| e.to_string())?.to_le_bytes());
        offset += image.len();
    }
    for image in images {
        out.extend(image);
    }
    Ok(out)
}

/// Writes the `.ico` for the app icon at `icon` to `out`.
pub fn write(icon: &Path, out: &Path) -> Result<(), String> {
    let bytes = windows_icon(&crate::icon::read(icon)?)?;
    std::fs::write(out, bytes).map_err(|e| format!("{}: {e}", out.display()))
}

/// The tile shrunk to `side` pixels square, as straight-alpha RGBA.
fn shrink(icon: &Picture, side: usize) -> Vec<u8> {
    let step = TILE_SIDE as f32 / side as f32;
    let mut rgba = Vec::with_capacity(side * side * 4);
    for dy in 0..side {
        for dx in 0..side {
            let (x0, y0) = (TILE_START as f32 + dx as f32 * step, TILE_START as f32 + dy as f32 * step);
            let mut sum = [0.0f32; 4];
            for (y, wy) in span(y0, y0 + step) {
                for (x, wx) in span(x0, x0 + step) {
                    let [r, g, b, a] = icon.rgba_at(x, y);
                    let w = wx * wy * f32::from(a);
                    sum[0] += f32::from(r) * w;
                    sum[1] += f32::from(g) * w;
                    sum[2] += f32::from(b) * w;
                    sum[3] += w;
                }
            }
            let coverage = sum[3];
            let colour = |c: f32| if coverage > 0.0 { (c / coverage).round().clamp(0.0, 255.0) as u8 } else { 0 };
            rgba.extend([colour(sum[0]), colour(sum[1]), colour(sum[2]), (coverage / (step * step)).round().clamp(0.0, 255.0) as u8]);
        }
    }
    rgba
}

/// The whole pixels that `from..to` covers, each with how much of it is covered.
fn span(from: f32, to: f32) -> impl Iterator<Item = (usize, f32)> {
    let first = from.floor() as usize;
    let last = to.ceil() as usize;
    (first..last).map(move |p| (p, (to.min(p as f32 + 1.0) - from.max(p as f32)).max(0.0)))
}

/// `rgba` (`side` pixels square) as a PNG.
fn png(rgba: &[u8], side: usize) -> Result<Vec<u8>, String> {
    let side = u32::try_from(side).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, side, side);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(rgba).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The icon Windows shows is the current app icon: the committed `.ico` is what `cargo xtask ico` makes from the
    /// committed app icon, so changing one without the other fails here.
    #[test]
    fn the_windows_icon_is_made_from_the_app_icon() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/app-icon");
        let icon = crate::icon::read(&dir.join("repixel-1024.png"));
        assert!(icon.is_ok(), "{:?}", icon.as_ref().err());
        let Ok(icon) = icon else { return };
        let made = windows_icon(&icon);
        assert!(made.is_ok(), "{:?}", made.as_ref().err());
        let committed = std::fs::read(dir.join("repixel.ico")).unwrap_or_default();
        assert!(made.is_ok_and(|m| m == committed), "assets/app-icon/repixel.ico is out of date: run `cargo xtask ico`");
    }
}
