//! Decode a `Source` to pixels, upright (EXIF orientation applied for raster formats).
//!
//! The `Decoder` trait is the pluggable format-backend seam (DESIGN.md D-4). Backends: the `image` crate
//! (JPEG/PNG/GIF-frame0/WebP/BMP/TIFF), `resvg` for SVG (default), and libheif for HEIF/AVIF behind the
//! optional `heif` feature. `decode()` dispatches by extension then magic bytes.

use crate::{exif, source::Source, DecodedImage, Frames};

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

/// Which backend handles these bytes.
enum Backend {
    Image,
    Svg,
    Heif,
}

fn backend_for(ext: Option<&str>, bytes: &[u8]) -> Backend {
    match ext {
        Some("svg") | Some("svgz") => return Backend::Svg,
        Some("heic") | Some("heif") | Some("hif") | Some("avif") => return Backend::Heif,
        _ => {}
    }
    if looks_like_svg(bytes) {
        return Backend::Svg;
    }
    if looks_like_heif(bytes) {
        return Backend::Heif;
    }
    Backend::Image
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(512)];
    let text = String::from_utf8_lossy(head);
    let trimmed = text.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    trimmed.starts_with("<svg") || trimmed.starts_with("<?xml")
}

fn looks_like_heif(bytes: &[u8]) -> bool {
    // ISO base media file format: bytes 4..8 == "ftyp", brand at 8..12 in a HEIF/AVIF set.
    bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && matches!(
            &bytes[8..12],
            b"heic" | b"heix" | b"hevc" | b"heim" | b"heis" | b"mif1" | b"msf1" | b"avif" | b"avis"
        )
}

/// Decode a `Source` to `Frames` (one frame for a still, many for animated GIF/WebP). Reads the bytes,
/// dispatches to a backend by extension/magic, and applies EXIF orientation on the still raster (`image`)
/// path. SVG and HEIF return an already-upright single frame.
pub fn decode(src: &Source) -> Result<Frames, DecodeError> {
    let bytes = src
        .read_bytes()
        .map_err(|e| DecodeError::Io(e.to_string()))?;
    match backend_for(src.ext().as_deref(), &bytes) {
        Backend::Svg => Ok(Frames::still(svg::decode_svg(&bytes)?)),
        Backend::Heif => Ok(Frames::still(heif::decode_heif(&bytes)?)),
        Backend::Image => {
            // Animated GIF, or webp that actually has an ANIM chunk, goes through the frame decoder.
            // A STATIC webp (VP8/VP8L, even with a VP8X header) must NOT - image's into_frames expects
            // ANMF frames it lacks and fails. Static webp/png/jpeg take the plain decode below.
            if is_gif(&bytes) || (is_webp(&bytes) && webp_is_animated(&bytes)) {
                return anim::decode_animated(&bytes, is_gif(&bytes));
            }
            let img = ImageDecoder.decode_bytes(&bytes)?;
            let img = match exif::read_orientation_bytes(&bytes) {
                Some(o) if o != 1 => exif::apply_orientation(img, o),
                _ => img,
            };
            Ok(Frames::still(img))
        }
    }
}

fn is_gif(bytes: &[u8]) -> bool {
    bytes.len() >= 6 && &bytes[0..4] == b"GIF8"
}

fn is_webp(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
}

/// Whether a webp is animated (has an `ANIM` chunk). A static webp has none and must be decoded statically,
/// not through the animation decoder.
fn webp_is_animated(bytes: &[u8]) -> bool {
    let mut off = 12; // past "RIFF"<size>"WEBP"
    while off + 8 <= bytes.len() {
        let fourcc = &bytes[off..off + 4];
        let sz = u32::from_le_bytes([
            bytes[off + 4],
            bytes[off + 5],
            bytes[off + 6],
            bytes[off + 7],
        ]) as usize;
        if fourcc == b"ANIM" {
            return true;
        }
        off += 8 + sz + (sz & 1); // chunks are padded to even size
    }
    false
}

/// SVG backend (resvg, pure Rust). Renders at the SVG's intrinsic size, capped on the long side.
mod svg {
    use super::{DecodeError, DecodedImage};

    const MAX_SIDE: f32 = 4096.0;

    pub fn decode_svg(bytes: &[u8]) -> Result<DecodedImage, DecodeError> {
        let opt = resvg::usvg::Options::default();
        let tree = resvg::usvg::Tree::from_data(bytes, &opt)
            .map_err(|e| DecodeError::Format(format!("svg: {e}")))?;
        let size = tree.size();
        let long = size.width().max(size.height()).max(1.0);
        let scale = if long > MAX_SIDE {
            MAX_SIDE / long
        } else {
            1.0
        };
        let w = ((size.width() * scale).round() as u32).max(1);
        let h = ((size.height() * scale).round() as u32).max(1);
        let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)
            .ok_or_else(|| DecodeError::Format("svg: invalid pixmap size".into()))?;
        let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
        resvg::render(&tree, transform, &mut pixmap.as_mut());
        let mut rgba = pixmap.data().to_vec();
        unpremultiply(&mut rgba);
        Ok(DecodedImage {
            width: w,
            height: h,
            rgba,
        })
    }

    /// tiny_skia gives premultiplied RGBA; egui wants unmultiplied. Opaque pixels are unchanged.
    fn unpremultiply(buf: &mut [u8]) {
        for px in buf.chunks_exact_mut(4) {
            let a = px[3] as u16;
            if a > 0 && a < 255 {
                px[0] = (px[0] as u16 * 255 / a) as u8;
                px[1] = (px[1] as u16 * 255 / a) as u8;
                px[2] = (px[2] as u16 * 255 / a) as u8;
            }
        }
    }
}

/// HEIF/AVIF backend (libheif), behind the `heif` feature.
#[cfg(feature = "heif")]
mod heif {
    use super::{DecodeError, DecodedImage};
    use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};

    pub fn decode_heif(bytes: &[u8]) -> Result<DecodedImage, DecodeError> {
        let lib = LibHeif::new();
        let ctx = HeifContext::read_from_bytes(bytes)
            .map_err(|e| DecodeError::Format(format!("heif: {e}")))?;
        let handle = ctx
            .primary_image_handle()
            .map_err(|e| DecodeError::Format(format!("heif: {e}")))?;
        let image = lib
            .decode(&handle, ColorSpace::Rgb(RgbChroma::Rgba), None)
            .map_err(|e| DecodeError::Format(format!("heif: {e}")))?;
        let planes = image.planes();
        let plane = planes
            .interleaved
            .ok_or_else(|| DecodeError::Format("heif: no interleaved plane".into()))?;
        let w = plane.width;
        let h = plane.height;
        let stride = plane.stride;
        let row_bytes = w as usize * 4;
        let mut rgba = Vec::with_capacity(h as usize * row_bytes);
        for y in 0..h as usize {
            let start = y * stride;
            rgba.extend_from_slice(&plane.data[start..start + row_bytes]);
        }
        Ok(DecodedImage {
            width: w,
            height: h,
            rgba,
        })
    }
}

/// Stub when the `heif` feature is off: a clear, non-fatal error the viewer shows on canvas.
#[cfg(not(feature = "heif"))]
mod heif {
    use super::{DecodeError, DecodedImage};

    pub fn decode_heif(_bytes: &[u8]) -> Result<DecodedImage, DecodeError> {
        Err(DecodeError::Format(
            "HEIF/AVIF support not compiled in (rebuild with --features heif)".into(),
        ))
    }
}

/// Animated GIF / WebP backend (image crate): every frame to full-canvas RGBA + a per-frame delay.
mod anim {
    use super::DecodeError;
    use crate::{DecodedImage, Frame, Frames};
    use image::AnimationDecoder;

    pub fn decode_animated(bytes: &[u8], is_gif: bool) -> Result<Frames, DecodeError> {
        let cursor = std::io::Cursor::new(bytes);
        let frames_iter = if is_gif {
            image::codecs::gif::GifDecoder::new(cursor)
                .map_err(|e| DecodeError::Format(format!("gif: {e}")))?
                .into_frames()
        } else {
            image::codecs::webp::WebPDecoder::new(cursor)
                .map_err(|e| DecodeError::Format(format!("webp: {e}")))?
                .into_frames()
        };
        let mut out = Vec::new();
        for frame in frames_iter {
            let frame = frame.map_err(|e| DecodeError::Format(format!("frame: {e}")))?;
            let (num, den) = frame.delay().numer_denom_ms();
            let delay_ms = if den == 0 { 100 } else { (num / den) as u16 };
            let buf = frame.into_buffer();
            let (w, h) = (buf.width(), buf.height());
            out.push(Frame {
                image: DecodedImage {
                    width: w,
                    height: h,
                    rgba: buf.into_raw(),
                },
                delay_ms: delay_ms.max(20),
            });
        }
        if out.is_empty() {
            return Err(DecodeError::Format("no frames decoded".into()));
        }
        Ok(Frames { frames: out })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a minimal RIFF/WEBP with the given (fourcc, payload-size) chunks (zero-filled payloads).
    fn webp(chunks: &[(&[u8; 4], usize)]) -> Vec<u8> {
        let mut body = Vec::new();
        for (fourcc, sz) in chunks {
            body.extend_from_slice(*fourcc);
            body.extend_from_slice(&(*sz as u32).to_le_bytes());
            body.extend(std::iter::repeat(0u8).take(*sz + (*sz & 1)));
        }
        let mut d = Vec::new();
        d.extend_from_slice(b"RIFF");
        d.extend_from_slice(&((4 + body.len()) as u32).to_le_bytes());
        d.extend_from_slice(b"WEBP");
        d.extend_from_slice(&body);
        d
    }

    #[test]
    fn webp_animation_detection() {
        let still = webp(&[(b"VP8X", 10), (b"VP8 ", 8)]);
        let animated = webp(&[(b"VP8X", 10), (b"ANIM", 6), (b"ANMF", 8)]);
        assert!(!webp_is_animated(&still));
        assert!(webp_is_animated(&animated));
        assert!(is_webp(&still));
    }
}
