//! Thumbnails: an exact area-average reduction on 8-bit pixels.
//!
//! The shared resampler (`craft-develop`'s `raster::resample`) works on whole `f32` images; for a 250 MP
//! source that is a 4 GB intermediate for a 256-pixel thumbnail. This reduction streams over the 8-bit source
//! instead and allocates only the result. It averages premultiplied colour, so transparent pixels do not bleed
//! their hidden colour into visible ones.

use crate::import::DisplayImage;
use repixel_core::Dimensions;

/// `image` reduced to fit within `max_edge × max_edge`, keeping its aspect ratio. An image that already fits
/// is returned unchanged (never enlarged).
pub fn thumbnail(image: &DisplayImage, max_edge: u32) -> DisplayImage {
    let (w, h) = (image.dimensions.width(), image.dimensions.height());
    let max_edge = max_edge.max(1);
    if w <= max_edge && h <= max_edge {
        return image.clone();
    }
    let scale = f64::from(max_edge) / f64::from(w.max(h));
    let tw = ((f64::from(w) * scale).round() as u32).clamp(1, max_edge);
    let th = ((f64::from(h) * scale).round() as u32).clamp(1, max_edge);
    let Ok(dimensions) = Dimensions::new(tw, th) else { return image.clone() };
    let rgba = area_average(&image.rgba, w as usize, h as usize, tw as usize, th as usize);
    let has_alpha = crate::import::any_translucent(&rgba);
    DisplayImage { dimensions, rgba, has_alpha, color: image.color.clone(), warnings: Vec::new() }
}

/// Each output pixel is the coverage-weighted mean of the source pixels under it (a box filter of exactly the
/// reduction's size). Weights are in units of 1/(tw·th) source pixel so the arithmetic stays integral.
fn area_average(src: &[u8], w: usize, h: usize, tw: usize, th: usize) -> Vec<u8> {
    let mut out = vec![0u8; tw * th * 4];
    // Spans in the scaled space: source x covers [x·tw, (x+1)·tw), output column c covers [c·w, (c+1)·w).
    let spans = |n: usize, t: usize| -> Vec<Vec<(usize, u64)>> {
        (0..t)
            .map(|c| {
                let (lo, hi) = (c * n, (c + 1) * n);
                (lo / t..hi.div_ceil(t).min(n))
                    .filter_map(|x| {
                        let overlap = hi.min((x + 1) * t).saturating_sub(lo.max(x * t));
                        (overlap > 0).then_some((x, overlap as u64))
                    })
                    .collect()
            })
            .collect()
    };
    let xs = spans(w, tw);
    let ys = spans(h, th);
    for (row, ytaps) in ys.iter().enumerate() {
        for (col, xtaps) in xs.iter().enumerate() {
            let mut acc = [0u64; 4];
            let mut total = 0u64;
            for &(y, wy) in ytaps {
                for &(x, wx) in xtaps {
                    let i = (y * w + x) * 4;
                    let Some(p) = src.get(i..i + 4) else { continue };
                    let wgt = wx * wy;
                    let a = u64::from(p[3]);
                    acc[0] += u64::from(p[0]) * a * wgt;
                    acc[1] += u64::from(p[1]) * a * wgt;
                    acc[2] += u64::from(p[2]) * a * wgt;
                    acc[3] += a * wgt;
                    total += wgt;
                }
            }
            let o = (row * tw + col) * 4;
            if let (Some(px), true) = (out.get_mut(o..o + 4), total > 0) {
                let alpha_sum = acc[3];
                // Fully transparent blocks keep colour 0 (there is no colour to average).
                for c in 0..3 {
                    if let Some(v) = (acc[c] + alpha_sum / 2).checked_div(alpha_sum) {
                        px[c] = v.min(255) as u8;
                    }
                }
                px[3] = ((alpha_sum + total / 2) / total).min(255) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> DisplayImage {
        let mut rgba = Vec::new();
        for y in 0..h {
            for x in 0..w {
                rgba.extend_from_slice(&f(x, y));
            }
        }
        DisplayImage::from_rgba(Dimensions::new(w, h).unwrap(), rgba).unwrap()
    }

    #[test]
    fn keeps_the_aspect_ratio_and_the_bound() {
        let t = thumbnail(&img(1000, 250, |_, _| [9, 9, 9, 255]), 100);
        assert_eq!((t.dimensions.width(), t.dimensions.height()), (100, 25));
    }

    #[test]
    fn small_images_are_not_enlarged() {
        let src = img(10, 5, |x, _| [x as u8, 0, 0, 255]);
        assert_eq!(thumbnail(&src, 64), src);
    }

    #[test]
    fn a_flat_colour_stays_exactly_that_colour() {
        let t = thumbnail(&img(97, 61, |_, _| [200, 100, 50, 255]), 10);
        assert!(t.rgba.as_chunks::<4>().0.iter().all(|p| *p == [200, 100, 50, 255]));
    }

    #[test]
    fn hidden_colour_under_transparent_pixels_does_not_bleed() {
        // Left half opaque white, right half fully transparent red: the mixed column must stay white.
        let t = thumbnail(&img(4, 1, |x, _| if x < 2 { [255, 255, 255, 255] } else { [255, 0, 0, 0] }), 1);
        assert_eq!(&t.rgba[..3], &[255, 255, 255]);
        assert!(t.rgba[3] > 100 && t.rgba[3] < 155, "half covered: {}", t.rgba[3]);
    }

    #[test]
    fn non_integer_ratios_cover_every_source_pixel_once() {
        // A one-pixel bright line must survive any reduction with roughly its share of the brightness.
        let src = img(7, 7, |x, _| if x == 6 { [255, 255, 255, 255] } else { [0, 0, 0, 255] });
        let t = thumbnail(&src, 3);
        let right = (t.dimensions.width() - 1) as usize * 4;
        assert!(t.rgba[right] > 0, "the last column contributes");
    }
}
