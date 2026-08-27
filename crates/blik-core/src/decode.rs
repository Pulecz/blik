//! Decode a `Source` to pixels, upright (EXIF orientation applied).
//!
//! The `Decoder` trait is the pluggable format-backend seam (DESIGN.md D-4). v0.1 ships exactly one
//! backend, the `image` crate; resvg (SVG) and libheif (HEIF/AVIF) slot in as more `Decoder` impls with
//! S3-lite (v0.1.x), and a RAW backend (libraw) later - none of which touches callers.

use crate::{exif, source::Source, DecodedImage};

/// Why a decode failed. A front-end shows this on-canvas; the prefetch cache records it per-index so a bad
/// file is not retried every frame.
#[derive(Debug, Clone)]
pub enum DecodeError {
    /// Reading the bytes failed (missing file, permissions, ...).
    Io(String),
    /// The bytes were read but did not decode as a supported image.
    Format(String),
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecodeError::Io(m) => write!(f, "read error: {m}"),
            DecodeError::Format(m) => write!(f, "decode error: {m}"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// The pluggable format-backend seam (DESIGN.md D-4).
pub trait Decoder {
    /// Lowercase extensions this backend claims, e.g. `["jpg", "jpeg"]`.
    fn extensions(&self) -> &'static [&'static str];

    /// Decode already-read bytes into pixels. EXIF orientation is applied by [`decode`], not here.
    fn decode_bytes(&self, bytes: &[u8]) -> Result<DecodedImage, DecodeError>;
}

/// The `image`-crate backend: JPEG / PNG / GIF (frame 0) / WebP / BMP / TIFF and more.
pub struct ImageDecoder;

impl Decoder for ImageDecoder {
    fn extensions(&self) -> &'static [&'static str] {
        &["jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff"]
    }

    fn decode_bytes(&self, bytes: &[u8]) -> Result<DecodedImage, DecodeError> {
        let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| DecodeError::Io(e.to_string()))?;
        let dyn_img = reader
            .decode()
            .map_err(|e| DecodeError::Format(e.to_string()))?;
        let rgba = dyn_img.to_rgba8();
        Ok(DecodedImage {
            width: rgba.width(),
            height: rgba.height(),
            rgba: rgba.into_raw(),
        })
    }
}

/// Decode a `Source` to upright pixels: read the bytes, decode via the image backend, then apply EXIF
/// orientation (skipped for the common orientation 1) so the image displays right-side-up.
pub fn decode(src: &Source) -> Result<DecodedImage, DecodeError> {
    let bytes = src
        .read_bytes()
        .map_err(|e| DecodeError::Io(e.to_string()))?;
    let img = ImageDecoder.decode_bytes(&bytes)?;
    match exif::read_orientation_bytes(&bytes) {
        Some(o) if o != 1 => Ok(exif::apply_orientation(img, o)),
        _ => Ok(img),
    }
}
