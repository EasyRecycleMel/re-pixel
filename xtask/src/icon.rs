//! `cargo xtask icon [--frame] PICTURE [FILE]`: fits PICTURE (a PNG) into the macOS app-icon shape and writes it,
//! 1024 × 1024, to `assets/app-icon/repixel-1024.png` (or FILE).
//!
//! The shape is 824 px of the 1024 px canvas, a square with continuous corners, and nothing is drawn outside it:
//! macOS 26 and later shrink an icon that reaches outside that shape onto a grey tile. The picture's opaque part is
//! scaled to cover the shape with a little to spare, so a rounded tile of its own and its soft edges fall outside; a
//! picture whose opaque part does not cover the shape is refused. With `--frame`, the picture's border is a frame of
//! one colour around its tile: that colour, wherever it reaches from the border, counts as transparent.

use std::path::Path;

/// The side of the icon, and of the canvas the shape is measured on.
const CANVAS: usize = 1024;
/// Samples per pixel along each axis, for the shape's edge.
const SUPER: usize = 4;
const CENTRE: f32 = 512.0;
/// Half the tile's side: 824 px across, 100 px margins.
const HALF: f32 = 412.0;
/// How far each corner's curve reaches along the edges, and the exponent of that curve: straight edges that run
/// into the corners without a jump in curvature, close to the continuous corners of the macOS icon shape.
const CORNER: f32 = 283.0;
const EXPONENT: f32 = 3.3;
/// How far, in canvas pixels, the picture's opaque part reaches past the shape on every side.
const BLEED: f32 = 8.0;
/// The alpha from which a pixel of the picture counts as opaque.
const OPAQUE: u8 = 200;
/// How far each channel of a pixel may be from the frame's colour for the pixel to count as frame.
const FRAME_TOLERANCE: u8 = 12;

/// A picture as straight-alpha sRGB RGBA, row by row.
pub struct Picture {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

/// Fits the picture at `picture` into the icon shape, its frame cleared first if `frame`, and writes the icon to
/// `out` as an RGBA PNG.
pub fn write(picture: &Path, out: &Path, frame: bool) -> Result<(), String> {
    let mut picture = read(picture)?;
    if frame {
        picture.clear_frame()?;
    }
    let rgba = fit(&picture)?;
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let file = std::fs::File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let side = u32::try_from(CANVAS).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), side, side);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&rgba).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())
}

/// Reads an 8-bit PNG (any colour type) as RGBA.
pub fn read(path: &Path) -> Result<Picture, String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = std::fs::File::open(path).map_err(|e| fail(&e))?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|e| fail(&e))?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or_else(|| fail(&"too large"))?];
    let info = reader.next_frame(&mut buf).map_err(|e| fail(&e))?;
    buf.truncate(info.buffer_size());
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return Err(fail(&"palette colours were not expanded")),
    };
    let rgba = buf
        .chunks_exact(channels)
        .flat_map(|p| match *p {
            [g] => [g, g, g, 255],
            [g, a] => [g, g, g, a],
            [r, g, b] => [r, g, b, 255],
            [r, g, b, a] => [r, g, b, a],
            _ => [0; 4],
        })
        .collect();
    Ok(Picture { width: info.width as usize, height: info.height as usize, rgba })
}

/// The icon as straight-alpha sRGB RGBA, CANVAS pixels square: the picture's opaque part, scaled to cover the shape
/// and centred on it, shown fully opaque inside the shape.
pub fn fit(picture: &Picture) -> Result<Vec<u8>, String> {
    let (x0, y0, x1, y1) = picture.opaque_bounds().ok_or("the picture has no opaque part")?;
    // Picture pixels per canvas pixel, and the point of the picture that lands on the canvas's centre.
    let scale = (x1 - x0).min(y1 - y0) as f32 / (2.0 * (HALF + BLEED));
    let centre = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
    let mut rgba = Vec::with_capacity(CANVAS * CANVAS * 4);
    for py in 0..CANVAS {
        for px in 0..CANVAS {
            let covered = coverage(px, py);
            if covered == 0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let x = centre.0 + (px as f32 + 0.5 - CENTRE) * scale;
            let y = centre.1 + (py as f32 + 0.5 - CENTRE) * scale;
            if !picture.opaque_at(x, y) {
                return Err(format!("the picture's opaque part does not cover the icon shape at ({px}, {py})"));
            }
            rgba.extend(picture.sample(x, y));
            rgba.push((covered as f32 / (SUPER * SUPER) as f32 * 255.0).round() as u8);
        }
    }
    Ok(rgba)
}

/// How many of the SUPER × SUPER samples of canvas pixel (px, py) lie on the tile.
fn coverage(px: usize, py: usize) -> usize {
    let at = |p: usize, s: usize| p as f32 + (s as f32 + 0.5) / SUPER as f32;
    (0..SUPER * SUPER).filter(|i| on_tile(at(px, i % SUPER), at(py, i / SUPER))).count()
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

impl Picture {
    /// The picture's width and height in pixels.
    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// The pixel at (x, y) as RGBA; clear outside the picture.
    pub fn rgba_at(&self, x: usize, y: usize) -> [u8; 4] {
        if x < self.width && y < self.height { self.pixel(x, y) } else { [0; 4] }
    }

    /// Makes the frame transparent: the border's colour, which must be one colour, wherever it reaches from the
    /// border through pixels of that colour.
    pub fn clear_frame(&mut self) -> Result<(), String> {
        let border = self.border();
        let frame = self.pixel(0, 0);
        let is_frame = |p: [u8; 4]| p.iter().zip(frame).all(|(a, b)| a.abs_diff(b) <= FRAME_TOLERANCE);
        if border.is_empty() || !border.iter().all(|&i| is_frame(self.at(i))) {
            return Err("the picture's border is not one colour, so it has no frame to clear".to_owned());
        }
        let mut reached = vec![false; self.width * self.height];
        let mut stack = border;
        while let Some(i) = stack.pop() {
            if reached.get(i).is_none_or(|r| *r) || !is_frame(self.at(i)) {
                continue;
            }
            if let Some(r) = reached.get_mut(i) {
                *r = true;
            }
            let (x, y) = (i % self.width, i / self.width);
            stack.extend((x > 0).then(|| i - 1));
            stack.extend((x + 1 < self.width).then_some(i + 1));
            stack.extend((y > 0).then(|| i - self.width));
            stack.extend((y + 1 < self.height).then_some(i + self.width));
        }
        for (pixel, _) in self.rgba.as_chunks_mut::<4>().0.iter_mut().zip(&reached).filter(|(_, r)| **r) {
            *pixel = [0; 4];
        }
        Ok(())
    }

    /// The indices of the pixels along the picture's edges.
    fn border(&self) -> Vec<usize> {
        let (w, h) = (self.width, self.height);
        if w == 0 || h == 0 {
            return Vec::new();
        }
        let rows = (0..w).flat_map(|x| [x, (h - 1) * w + x]);
        rows.chain((0..h).flat_map(|y| [y * w, y * w + w - 1])).collect()
    }

    fn at(&self, i: usize) -> [u8; 4] {
        self.rgba.get(i * 4..i * 4 + 4).and_then(|p| p.try_into().ok()).unwrap_or_default()
    }

    fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        self.at(y * self.width + x)
    }

    /// The bounds, end exclusive, of the pixels at least OPAQUE.
    fn opaque_bounds(&self) -> Option<(usize, usize, usize, usize)> {
        let mut bounds: Option<(usize, usize, usize, usize)> = None;
        for y in 0..self.height {
            for x in 0..self.width {
                if self.pixel(x, y)[3] >= OPAQUE {
                    let (x0, y0, x1, y1) = bounds.unwrap_or((x, y, x + 1, y + 1));
                    bounds = Some((x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1)));
                }
            }
        }
        bounds
    }

    /// Whether the pixel under (x, y) is opaque; outside the picture it is not.
    fn opaque_at(&self, x: f32, y: f32) -> bool {
        x >= 0.0 && y >= 0.0 && (x as usize) < self.width && (y as usize) < self.height && self.pixel(x as usize, y as usize)[3] >= OPAQUE
    }

    /// The colour at (x, y), from the 4 × 4 pixels around it (Catmull-Rom); pixel centres lie at half-integers.
    fn sample(&self, x: f32, y: f32) -> [u8; 3] {
        let (u, v) = (x - 0.5, y - 0.5);
        let (i, j) = (u.floor(), v.floor());
        let (wx, wy) = (catmull_rom(u - i), catmull_rom(v - j));
        let clamp = |p: f32, n: usize| (p.max(0.0) as usize).min(n - 1);
        let mut sum = [0.0f32; 3];
        for (dy, wy) in wy.iter().enumerate() {
            for (dx, wx) in wx.iter().enumerate() {
                let p = self.pixel(clamp(i + dx as f32 - 1.0, self.width), clamp(j + dy as f32 - 1.0, self.height));
                for (s, c) in sum.iter_mut().zip(p) {
                    *s += f32::from(c) * wx * wy;
                }
            }
        }
        sum.map(|s| s.round().clamp(0.0, 255.0) as u8)
    }
}

/// The weights of the four pixels around a point `t` of the way from the second to the third.
fn catmull_rom(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [(-t3 + 2.0 * t2 - t) / 2.0, (3.0 * t3 - 5.0 * t2 + 2.0) / 2.0, (-3.0 * t3 + 4.0 * t2 + t) / 2.0, (t3 - t2) / 2.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// macOS 26 and later put an icon that reaches outside the app-icon shape on a grey tile: the icon the app ships
    /// has nothing outside the shape and is opaque all over it.
    #[test]
    fn the_app_icon_stays_inside_the_shape_and_fills_it() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/app-icon/repixel-1024.png");
        let icon = read(&path);
        assert!(icon.is_ok(), "{icon:?}", icon = icon.as_ref().err());
        let Ok(icon) = icon else { return };
        assert_eq!((icon.width, icon.height), (CANVAS, CANVAS));
        for py in 0..CANVAS {
            for px in 0..CANVAS {
                let (alpha, covered) = (icon.pixel(px, py)[3], coverage(px, py));
                if covered == 0 {
                    assert_eq!(alpha, 0, "drawn outside the shape at ({px}, {py})");
                } else if covered == SUPER * SUPER {
                    assert_eq!(alpha, 255, "not opaque inside the shape at ({px}, {py})");
                }
            }
        }
    }

    /// The frame is cleared only where it reaches from the border: ink of the frame's colour inside the tile stays.
    #[test]
    fn clearing_the_frame_keeps_ink_of_its_colour_inside_the_tile() {
        let (width, height) = (8, 8);
        let ink = (4, 4);
        let mut rgba = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let tile = (2..6).contains(&x) && (2..6).contains(&y) && (x, y) != ink;
                rgba.extend(if tile { [90, 140, 190, 255] } else { [0, 0, 0, 255] });
            }
        }
        let mut picture = Picture { width, height, rgba };
        assert!(picture.clear_frame().is_ok());
        assert_eq!(picture.pixel(0, 0)[3], 0, "the frame was not cleared");
        assert_eq!(picture.pixel(1, 4)[3], 0, "the frame was not cleared next to the tile");
        assert_eq!(picture.pixel(ink.0, ink.1)[3], 255, "ink inside the tile was cleared");
        assert_eq!(picture.pixel(3, 3)[3], 255, "the tile was cleared");
    }
}
