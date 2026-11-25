//! Overlapped tiles for image-to-image models, and their exact reassembly.
//!
//! A convolutional network's output pixel depends on the input pixels within its receptive radius. Run a picture
//! in tiles that each carry at least that radius of real context around the part they keep, and the kept parts
//! are the same pixels a whole-picture run gives: interior tile edges see real neighbours, and tiles at the
//! picture's border see the border exactly as the whole picture does. No blending is needed, so blending cannot
//! hide a coordinate or padding mistake (the tests compare against a whole-picture run).
//!
//! The crate knows nothing about models or pixel formats beyond interleaved 8-bit channels: a runner supplies the
//! tile size, the context and the scale, and runs each tile.

#![forbid(unsafe_code)]
// No panic path in production code: malformed input reports an error (Craft house rules).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

/// A rectangle in pixels: `x`, `y` of its top-left corner, `w` × `h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    /// The pixel count.
    pub fn area(self) -> u64 {
        u64::from(self.w) * u64::from(self.h)
    }
}

/// One tile: the part of the source it keeps (`core`), and the part a model is run on (`input`: the core with up
/// to `context` pixels around it, clipped to the source).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    /// The source pixels this tile's result keeps.
    pub core: Rect,
    /// The source pixels the model is run on.
    pub input: Rect,
}

impl Tile {
    /// Where the core sits inside the model's output for `input`, at `scale`.
    pub fn core_in_output(&self, scale: u32) -> Rect {
        Rect { x: (self.core.x - self.input.x) * scale, y: (self.core.y - self.input.y) * scale, w: self.core.w * scale, h: self.core.h * scale }
    }

    /// Where the core goes in the whole result, at `scale`.
    pub fn core_in_result(&self, scale: u32) -> Rect {
        Rect { x: self.core.x * scale, y: self.core.y * scale, w: self.core.w * scale, h: self.core.h * scale }
    }
}

/// Why a plan or a placement was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TileError {
    /// A size of zero (picture, tile or scale).
    Empty,
    /// The result would not fit in memory addresses.
    TooLarge,
    /// A buffer is not the size its dimensions say.
    BufferSize { expected: usize, got: usize },
}

impl std::fmt::Display for TileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TileError::Empty => write!(f, "a picture, tile or scale of zero"),
            TileError::TooLarge => write!(f, "the result is too large"),
            TileError::BufferSize { expected, got } => write!(f, "a buffer of {got} bytes where {expected} were expected"),
        }
    }
}

impl std::error::Error for TileError {}

/// The tiles covering a `width` × `height` picture: cores of at most `tile` × `tile` in reading order, each with up
/// to `context` pixels of the picture around it.
pub fn plan(width: u32, height: u32, tile: u32, context: u32) -> Result<Vec<Tile>, TileError> {
    if width == 0 || height == 0 || tile == 0 {
        return Err(TileError::Empty);
    }
    let mut tiles = Vec::new();
    let mut y = 0;
    while y < height {
        let h = tile.min(height - y);
        let mut x = 0;
        while x < width {
            let w = tile.min(width - x);
            let core = Rect { x, y, w, h };
            let x0 = x.saturating_sub(context);
            let y0 = y.saturating_sub(context);
            let x1 = x.saturating_add(w).saturating_add(context).min(width);
            let y1 = y.saturating_add(h).saturating_add(context).min(height);
            tiles.push(Tile { core, input: Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 } });
            x += w;
        }
        y += h;
    }
    Ok(tiles)
}

/// Tiles whose inputs all have one size: at most `window` × `window`, cores balanced so the picture splits evenly,
/// each core with at least `context` pixels of real picture around it. A window near an edge is shifted inward
/// instead of cut short, so it carries more context there, never less. A model that prepares its work per input size
/// (a GPU kernel tuned by measurement) then meets one size per picture instead of one per edge. A picture no larger
/// than the window in one direction is one tile across that way.
pub fn plan_uniform(width: u32, height: u32, window: u32, context: u32) -> Result<Vec<Tile>, TileError> {
    if width == 0 || height == 0 || window <= context.saturating_mul(2) {
        return Err(TileError::Empty);
    }
    let (xs, ys) = (axis(width, window, context), axis(height, window, context));
    let mut tiles = Vec::with_capacity(xs.len() * ys.len());
    for &((y, h), (iy, ih)) in &ys {
        for &((x, w), (ix, iw)) in &xs {
            tiles.push(Tile { core: Rect { x, y, w, h }, input: Rect { x: ix, y: iy, w: iw, h: ih } });
        }
    }
    Ok(tiles)
}

/// One direction of [`plan_uniform`]: each core's start and length, and its window's start and length.
fn axis(len: u32, window: u32, context: u32) -> Vec<((u32, u32), (u32, u32))> {
    if len <= window {
        return vec![((0, len), (0, len))];
    }
    let most = window - 2 * context;
    let core = len.div_ceil(len.div_ceil(most));
    let span = (core + 2 * context).min(len);
    let mut out = Vec::new();
    let mut start = 0;
    while start < len {
        let length = core.min(len - start);
        out.push(((start, length), (start.saturating_sub(context).min(len - span), span)));
        start += length;
    }
    out
}

/// The pixels of `rect` from an interleaved `width`-wide picture with `channels` bytes per pixel.
pub fn extract(src: &[u8], width: u32, height: u32, channels: usize, rect: Rect) -> Result<Vec<u8>, TileError> {
    let expected = buffer_len(width, height, channels)?;
    if src.len() != expected {
        return Err(TileError::BufferSize { expected, got: src.len() });
    }
    let row = rect.w as usize * channels;
    let mut out = Vec::with_capacity(row * rect.h as usize);
    for y in rect.y..rect.y + rect.h {
        let start = (y as usize * width as usize + rect.x as usize) * channels;
        out.extend_from_slice(src.get(start..start + row).ok_or(TileError::TooLarge)?);
    }
    Ok(out)
}

/// Copies the core of a tile's model output (`output`, the `input` rect at `scale`) into its place in `result`, a
/// `width × scale`-wide picture.
pub fn place(result: &mut [u8], width: u32, height: u32, channels: usize, scale: u32, tile: &Tile, output: &[u8]) -> Result<(), TileError> {
    if scale == 0 {
        return Err(TileError::Empty);
    }
    let (rw, rh) = (width.checked_mul(scale).ok_or(TileError::TooLarge)?, height.checked_mul(scale).ok_or(TileError::TooLarge)?);
    let expected = buffer_len(rw, rh, channels)?;
    if result.len() != expected {
        return Err(TileError::BufferSize { expected, got: result.len() });
    }
    let (ow, oh) = (tile.input.w * scale, tile.input.h * scale);
    let expected_out = buffer_len(ow, oh, channels)?;
    if output.len() != expected_out {
        return Err(TileError::BufferSize { expected: expected_out, got: output.len() });
    }
    let from = tile.core_in_output(scale);
    let to = tile.core_in_result(scale);
    let row = from.w as usize * channels;
    for dy in 0..from.h as usize {
        let s = ((from.y as usize + dy) * ow as usize + from.x as usize) * channels;
        let d = ((to.y as usize + dy) * rw as usize + to.x as usize) * channels;
        let (Some(src), Some(dst)) = (output.get(s..s + row), result.get_mut(d..d + row)) else { return Err(TileError::TooLarge) };
        dst.copy_from_slice(src);
    }
    Ok(())
}

/// `width × height × channels`, checked.
pub fn buffer_len(width: u32, height: u32, channels: usize) -> Result<usize, TileError> {
    (width as usize).checked_mul(height as usize).and_then(|n| n.checked_mul(channels)).ok_or(TileError::TooLarge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// A stand-in model with a receptive radius of `radius`: each output pixel (at `scale`) is the sum, wrapped to a
    /// byte, of the input pixels within `radius` that lie inside the picture it is given. Run on a tile, it sees the
    /// tile's edges as the picture's edges: exactly what makes too little context visible.
    fn box_model(src: &[u8], w: u32, h: u32, radius: i64, scale: u32) -> Vec<u8> {
        let mut out = vec![0u8; (w * scale * h * scale) as usize];
        for oy in 0..h * scale {
            for ox in 0..w * scale {
                let (cx, cy) = (i64::from(ox / scale), i64::from(oy / scale));
                let mut sum = 0u32;
                for y in (cy - radius).max(0)..=(cy + radius).min(i64::from(h) - 1) {
                    for x in (cx - radius).max(0)..=(cx + radius).min(i64::from(w) - 1) {
                        sum += u32::from(src[(y * i64::from(w) + x) as usize]);
                    }
                }
                out[(oy * w * scale + ox) as usize] = (sum % 251) as u8;
            }
        }
        out
    }

    fn picture(w: u32, h: u32) -> Vec<u8> {
        (0..w * h).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect()
    }

    fn tiled(src: &[u8], w: u32, h: u32, tile: u32, context: u32, radius: i64, scale: u32) -> Vec<u8> {
        let mut result = vec![0u8; (w * scale * h * scale) as usize];
        for t in plan(w, h, tile, context).unwrap() {
            let input = extract(src, w, h, 1, t.input).unwrap();
            let output = box_model(&input, t.input.w, t.input.h, radius, scale);
            place(&mut result, w, h, 1, scale, &t, &output).unwrap();
        }
        result
    }

    #[test]
    fn enough_context_reproduces_the_whole_picture_run_exactly() {
        let (w, h) = (37, 23);
        let src = picture(w, h);
        let whole = box_model(&src, w, h, 3, 4);
        assert_eq!(tiled(&src, w, h, 8, 3, 3, 4), whole);
    }

    #[test]
    fn too_little_context_shows_at_the_seams() {
        // Guards the test above: if context did not matter, it would prove nothing.
        let (w, h) = (37, 23);
        let src = picture(w, h);
        assert_ne!(tiled(&src, w, h, 8, 1, 3, 4), box_model(&src, w, h, 3, 4));
    }

    #[test]
    fn cores_cover_every_pixel_once() {
        let tiles = plan(1000, 7, 256, 40).unwrap();
        assert_eq!(tiles.iter().map(|t| t.core.area()).sum::<u64>(), 7000);
        assert!(tiles.iter().all(|t| t.input.x <= t.core.x && t.input.x + t.input.w >= t.core.x + t.core.w));
    }

    #[test]
    fn wrong_buffers_are_errors() {
        assert_eq!(plan(0, 5, 8, 2), Err(TileError::Empty));
        assert!(matches!(extract(&[0; 3], 2, 2, 1, Rect { x: 0, y: 0, w: 1, h: 1 }), Err(TileError::BufferSize { .. })));
        let t = plan(4, 4, 4, 0).unwrap()[0];
        let mut result = vec![0u8; 16 * 4];
        assert!(matches!(place(&mut result, 4, 4, 1, 2, &t, &[0; 5]), Err(TileError::BufferSize { .. })));
    }

    fn tiled_uniform(src: &[u8], w: u32, h: u32, window: u32, context: u32, radius: i64, scale: u32) -> Vec<u8> {
        let mut result = vec![0u8; (w * scale * h * scale) as usize];
        for t in plan_uniform(w, h, window, context).unwrap() {
            let input = extract(src, w, h, 1, t.input).unwrap();
            let output = box_model(&input, t.input.w, t.input.h, radius, scale);
            place(&mut result, w, h, 1, scale, &t, &output).unwrap();
        }
        result
    }

    #[test]
    fn uniform_tiles_share_one_input_size_and_cover_every_pixel_once() {
        let tiles = plan_uniform(1000, 700, 580, 34).unwrap();
        let first = tiles[0].input;
        assert!(tiles.iter().all(|t| (t.input.w, t.input.h) == (first.w, first.h)), "one input size for the picture");
        assert!(first.w <= 580 && first.h <= 580);
        assert_eq!(tiles.iter().map(|t| t.core.area()).sum::<u64>(), 700_000);
        assert_eq!(plan_uniform(10, 10, 4, 2), Err(TileError::Empty), "a window with no room for a core");
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

        #[test]
        fn uniform_tiling_with_enough_context_is_exact(w in 1u32..60, h in 1u32..60, core in 1u32..16, radius in 0i64..4, scale in 1u32..4) {
            let src = picture(w, h);
            let window = core + 2 * radius as u32;
            prop_assert_eq!(tiled_uniform(&src, w, h, window, radius as u32, radius, scale), box_model(&src, w, h, radius, scale));
        }

        #[test]
        fn tiling_with_enough_context_is_exact(w in 1u32..40, h in 1u32..40, tile in 1u32..16, radius in 0i64..4, scale in 1u32..4) {
            let src = picture(w, h);
            prop_assert_eq!(tiled(&src, w, h, tile, radius as u32, radius, scale), box_model(&src, w, h, radius, scale));
        }
    }
}
