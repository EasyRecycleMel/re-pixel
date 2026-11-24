//! Import limits, checked from the header before any pixel buffer is allocated.

use repixel_core::{MAX_EDGE, MAX_PIXELS};

/// How large a source RePixel opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportLimits {
    /// The largest file read, in bytes.
    pub max_file_bytes: u64,
    /// The most pixels in a source image.
    pub max_pixels: u64,
    /// The longest edge of a source image.
    pub max_edge: u32,
    /// The largest decoded buffer the codec may allocate, in bytes.
    pub max_alloc: u64,
}

impl Default for ImportLimits {
    /// 1 GiB files; 250 megapixels (a 16-bit RGBA source of that size decodes to 2 GB); edges within
    /// [`MAX_EDGE`].
    fn default() -> Self {
        let max_pixels = 250_000_000u64.min(MAX_PIXELS);
        ImportLimits { max_file_bytes: 1 << 30, max_pixels, max_edge: MAX_EDGE, max_alloc: max_pixels * 8 }
    }
}

impl ImportLimits {
    /// The codec's limits for these.
    pub(crate) fn codec(&self) -> craft::image_codecs::Limits {
        craft::image_codecs::Limits { max_width: self.max_edge, max_height: self.max_edge, max_pixels: self.max_pixels, max_alloc: self.max_alloc }
    }

    /// Whether `width × height` is within the limits.
    pub(crate) fn admits(&self, width: u32, height: u32) -> bool {
        width >= 1 && height >= 1 && width <= self.max_edge && height <= self.max_edge && u64::from(width) * u64::from(height) <= self.max_pixels
    }
}
