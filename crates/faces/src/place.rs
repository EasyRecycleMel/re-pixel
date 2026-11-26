//! Where a face's square sits in a picture, and moving pixels between the picture and the square.
//!
//! Positions are continuous picture coordinates: pixel `(i, j)` covers `[i, i + 1) × [j, j + 1)`, its centre at
//! `(i + 0.5, j + 0.5)`, the same coordinates the detector's landmarks are in.

use crate::Face;

/// The largest side of a square or a picture handled, in pixels.
const MAX_SIDE: u32 = 65_536;
/// Sub-samples per side when one output pixel covers several input pixels (shrinking): up to 4 × 4.
const MAX_SUBSAMPLES: usize = 4;
/// Where a pasted face starts fading, as a fraction of the way from its centre to its edge, and where it is gone.
const FADE_START: f32 = 0.75;
const FADE_END: f32 = 0.95;

/// A face's square in a picture: its centre and the vectors from the centre to the middle of its right edge (`x`)
/// and of its bottom edge (`y`). For a square cut by the crop rule they are perpendicular and of equal length; after
/// [`Placement::scaled`] with different scales per axis they need not be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub centre: (f32, f32),
    pub x: (f32, f32),
    pub y: (f32, f32),
}

/// `v` turned a quarter turn clockwise on screen (x right, y down): right becomes down.
fn quarter_turn((x, y): (f32, f32)) -> (f32, f32) {
    (-y, x)
}

impl Placement {
    /// The square the crop rule gives for `face`; `None` when its landmarks cannot define one.
    pub fn for_face(face: &Face) -> Option<Placement> {
        let [e0, e1, _, m0, m1] = face.landmarks;
        let eyes = ((e0.0 + e1.0) / 2.0, (e0.1 + e1.1) / 2.0);
        let eye_to_eye = (e1.0 - e0.0, e1.1 - e0.1);
        let mouth = ((m0.0 + m1.0) / 2.0, (m0.1 + m1.1) / 2.0);
        let eye_to_mouth = (mouth.0 - eyes.0, mouth.1 - eyes.1);
        // Across: the eye line, corrected by the eye-to-mouth line turned to lie across the face.
        let turned = quarter_turn(eye_to_mouth);
        let across = (eye_to_eye.0 - turned.0, eye_to_eye.1 - turned.1);
        let length = across.0.hypot(across.1);
        let half = (2.0 * eye_to_eye.0.hypot(eye_to_eye.1)).max(1.8 * eye_to_mouth.0.hypot(eye_to_mouth.1));
        if !(length.is_finite() && length > 1e-6 && half.is_finite() && half > 0.5) {
            return None;
        }
        let x = (across.0 / length * half, across.1 / length * half);
        let centre = (eyes.0 + 0.1 * eye_to_mouth.0, eyes.1 + 0.1 * eye_to_mouth.1);
        let placement = Placement { centre, x, y: quarter_turn(x) };
        placement.is_finite().then_some(placement)
    }

    fn is_finite(&self) -> bool {
        [self.centre.0, self.centre.1, self.x.0, self.x.1, self.y.0, self.y.1].iter().all(|v| v.is_finite())
    }

    /// The same square in a picture scaled by `kx` across and `ky` down (the enlarged picture).
    pub fn scaled(&self, kx: f32, ky: f32) -> Placement {
        Placement { centre: (self.centre.0 * kx, self.centre.1 * ky), x: (self.x.0 * kx, self.x.1 * ky), y: (self.y.0 * kx, self.y.1 * ky) }
    }

    /// The square's width in picture pixels.
    pub fn width(&self) -> f32 {
        2.0 * self.x.0.hypot(self.x.1)
    }

    /// The picture position of square position `(a, b)`, each -1 (left, top) to 1 (right, bottom).
    fn at(&self, a: f32, b: f32) -> (f32, f32) {
        (self.centre.0 + a * self.x.0 + b * self.y.0, self.centre.1 + a * self.x.1 + b * self.y.1)
    }

    /// The square position of picture position `p`, or `None` when the square is degenerate.
    fn local(&self, p: (f32, f32)) -> Option<(f32, f32)> {
        let det = self.x.0 * self.y.1 - self.y.0 * self.x.1;
        if !(det.is_finite() && det.abs() > 1e-9) {
            return None;
        }
        let (dx, dy) = (p.0 - self.centre.0, p.1 - self.centre.1);
        Some(((dx * self.y.1 - dy * self.y.0) / det, (self.x.0 * dy - self.x.1 * dx) / det))
    }

    /// The picture's pixel rectangle the square covers, clipped to `width × height`: left, top, right, bottom
    /// (exclusive).
    fn bounds(&self, width: u32, height: u32) -> (u32, u32, u32, u32) {
        let corners = [self.at(-1.0, -1.0), self.at(1.0, -1.0), self.at(-1.0, 1.0), self.at(1.0, 1.0)];
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (x, y) in corners {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        let clip = |v: f32, max: u32| v.max(0.0).min(max as f32) as u32;
        (clip(x0.floor(), width), clip(y0.floor(), height), clip(x1.ceil(), width), clip(y1.ceil(), height))
    }
}

/// A borrowed RGB8 picture, checked.
struct Rgb<'a> {
    data: &'a [u8],
    width: usize,
    height: usize,
}

impl<'a> Rgb<'a> {
    fn new(data: &'a [u8], width: u32, height: u32) -> Option<Rgb<'a>> {
        let ok = width > 0 && height > 0 && width <= MAX_SIDE && height <= MAX_SIDE;
        let (w, h) = (width as usize, height as usize);
        (ok && w.checked_mul(h).and_then(|n| n.checked_mul(3)) == Some(data.len())).then_some(Rgb { data, width: w, height: h })
    }

    /// The pixel at `(x, y)`, clamped to the picture.
    fn at(&self, x: isize, y: isize) -> [f32; 3] {
        let x = x.clamp(0, self.width as isize - 1) as usize;
        let y = y.clamp(0, self.height as isize - 1) as usize;
        let i = (y * self.width + x) * 3;
        match self.data.get(i..i + 3) {
            Some(p) => [f32::from(p[0]), f32::from(p[1]), f32::from(p[2])],
            None => [0.0; 3],
        }
    }

    /// Bilinear sample at continuous position `(x, y)` (pixel centres at `i + 0.5`).
    fn sample(&self, x: f32, y: f32) -> [f32; 3] {
        let (x, y) = (x - 0.5, y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (ix, iy) = (x0 as isize, y0 as isize);
        let (a, b, c, d) = (self.at(ix, iy), self.at(ix + 1, iy), self.at(ix, iy + 1), self.at(ix + 1, iy + 1));
        let mut out = [0.0; 3];
        for (k, o) in out.iter_mut().enumerate() {
            let top = a[k] + (b[k] - a[k]) * fx;
            let bottom = c[k] + (d[k] - c[k]) * fx;
            *o = top + (bottom - top) * fy;
        }
        out
    }
}

/// How many sub-samples per side keep a resampling whose output pixel spans `span` input pixels from aliasing.
fn subsamples(span: f32) -> usize {
    if span.is_finite() { (span.ceil() as usize).clamp(1, MAX_SUBSAMPLES) } else { 1 }
}

/// The face's square from a `width × height` RGB8 picture, upright, as a `side × side` RGB8 picture. `None` for a
/// picture whose size and pixels disagree, a degenerate square or an unreasonable side.
pub fn cut(rgb: &[u8], width: u32, height: u32, placement: &Placement, side: u32) -> Option<Vec<u8>> {
    let img = Rgb::new(rgb, width, height)?;
    if side == 0 || side > 4096 || !placement.is_finite() {
        return None;
    }
    let n = side as usize;
    let k = subsamples(placement.width() / side as f32);
    let mut out = vec![0u8; n * n * 3];
    for (i, px) in out.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        let (u, v) = ((i % n) as f32, (i / n) as f32);
        let mut acc = [0.0f32; 3];
        for sy in 0..k {
            for sx in 0..k {
                let a = 2.0 * (u + (sx as f32 + 0.5) / k as f32) / side as f32 - 1.0;
                let b = 2.0 * (v + (sy as f32 + 0.5) / k as f32) / side as f32 - 1.0;
                let (x, y) = placement.at(a, b);
                let s = img.sample(x, y);
                acc.iter_mut().zip(s).for_each(|(t, s)| *t += s);
            }
        }
        let count = (k * k) as f32;
        for (o, t) in px.iter_mut().zip(acc) {
            *o = (t / count).round().clamp(0.0, 255.0) as u8;
        }
    }
    Some(out)
}

/// How much of a pasted face shows at square position `(a, b)`: all of it in the middle, fading smoothly to nothing
/// between [`FADE_START`] and [`FADE_END`] of the way to the edge.
fn coverage(a: f32, b: f32) -> f32 {
    let edge = a.abs().max(b.abs());
    let t = ((FADE_END - edge) / (FADE_END - FADE_START)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Puts a restored `side × side` RGB8 face back into the `width × height` RGB8 picture `target` over `placement`
/// (the square in `target`'s pixels), mixed with what is there by `strength` (0 leaves the picture alone, 1 shows the
/// face fully where it is not fading). Returns how many pixels changed; nothing changes when the sizes disagree.
pub fn paste(target: &mut [u8], width: u32, height: u32, face: &[u8], side: u32, placement: &Placement, strength: f32) -> usize {
    let Some(src) = Rgb::new(face, side, side) else { return 0 };
    if Rgb::new(target, width, height).is_none() || !placement.is_finite() || !strength.is_finite() || strength <= 0.0 {
        return 0;
    }
    let strength = strength.min(1.0);
    let (x0, y0, x1, y1) = placement.bounds(width, height);
    let w = width as usize;
    let n = side as f32;
    // Shrinking the face into fewer pixels: average several samples per pixel.
    let k = subsamples(n / placement.width().max(1e-6));
    let mut changed = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            let mut acc = [0.0f32; 3];
            let mut weight = 0.0f32;
            for sy in 0..k {
                for sx in 0..k {
                    let p = (x as f32 + (sx as f32 + 0.5) / k as f32, y as f32 + (sy as f32 + 0.5) / k as f32);
                    let Some((a, b)) = placement.local(p) else { return changed };
                    let c = coverage(a, b);
                    if c <= 0.0 {
                        continue;
                    }
                    let s = src.sample((a + 1.0) / 2.0 * n, (b + 1.0) / 2.0 * n);
                    acc.iter_mut().zip(s).for_each(|(t, s)| *t += s * c);
                    weight += c;
                }
            }
            if weight <= 0.0 {
                continue;
            }
            let alpha = strength * weight / (k * k) as f32;
            let i = (y as usize * w + x as usize) * 3;
            let Some(px) = target.get_mut(i..i + 3) else { continue };
            for (o, t) in px.iter_mut().zip(acc) {
                let restored = t / weight;
                let mixed = f32::from(*o) + (restored - f32::from(*o)) * alpha;
                *o = mixed.round().clamp(0.0, 255.0) as u8;
            }
            changed += 1;
        }
    }
    changed
}
