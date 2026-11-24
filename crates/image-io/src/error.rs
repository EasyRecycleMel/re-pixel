//! Import and export errors. Messages name the file, never its full path.

use thiserror::Error;

/// Why an image could not be opened.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ImportError {
    /// The file could not be read.
    #[error("the file could not be read: {0}")]
    Read(String),
    /// The file is larger than the import limit allows.
    #[error("the file is {bytes} bytes; RePixel opens files up to {max} bytes")]
    FileTooLarge { bytes: u64, max: u64 },
    /// The bytes are not an image format the codecs recognise.
    #[error("not a recognised image file")]
    UnknownFormat,
    /// A format the codecs read but RePixel has not validated yet.
    #[error("{0} files are not supported yet")]
    UnsupportedFormat(String),
    /// The image is larger than the import limit allows.
    #[error("the image is {width} \u{d7} {height}; RePixel opens images up to {max_pixels} pixels and {max_edge} pixels per edge")]
    TooLarge { width: u32, height: u32, max_pixels: u64, max_edge: u32 },
    /// The codec's own header check refused the size before allocating.
    #[error("the image is too large to open: {0}")]
    OverLimit(String),
    /// The codec refused the data (malformed, truncated, unsupported variant).
    #[error("the image could not be decoded: {0}")]
    Decode(String),
}

impl ImportError {
    /// Whether the image was refused for its size (by RePixel's limits or the codec's), not for its content.
    pub fn is_too_large(&self) -> bool {
        matches!(self, ImportError::TooLarge { .. } | ImportError::OverLimit(_) | ImportError::FileTooLarge { .. })
    }

    pub(crate) fn from_codec(e: craft::image_codecs::CodecError) -> Self {
        match e {
            craft::image_codecs::CodecError::LimitExceeded(m) => ImportError::OverLimit(m),
            craft::image_codecs::CodecError::UnknownFormat => ImportError::UnknownFormat,
            other => ImportError::Decode(other.to_string()),
        }
    }
}

/// Why an export did not write.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ExportError {
    /// The encoder refused the image.
    #[error("the image could not be encoded: {0}")]
    Encode(String),
    /// The destination folder does not exist or is not a folder.
    #[error("the destination is not a folder")]
    NotAFolder,
    /// Every candidate name was taken.
    #[error("no free file name was found for the export")]
    NoFreeName,
    /// Writing failed; nothing was left at the destination.
    #[error("the export could not be written: {0}")]
    Write(String),
}
