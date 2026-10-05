//! Decode a `Source` to pixels, upright (EXIF orientation applied for raster formats).
//!
//! The `Decoder` trait is the pluggable format-backend seam (DESIGN.md D-004). Backends: the `image` crate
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

/// The pluggable format-backend seam (DESIGN.md D-004).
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
        for px in buf.as_chunks_mut::<4>().0 {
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
        // Trust nothing about the plane's reported geometry: the row copy below indexes `plane.data`
        // by stride, so a stride shorter than a row, a buffer shorter than the last row's end, or a
        // non-32-bit plane would panic the decode worker instead of returning a decode error.
        let last_row_end = (h as usize)
            .checked_sub(1)
            .and_then(|last| last.checked_mul(stride))
            .and_then(|off| off.checked_add(row_bytes));
        let geometry_ok = w > 0
            && plane.bits_per_pixel == 32
            && stride >= row_bytes
            && last_row_end.is_some_and(|end| end <= plane.data.len());
        if !geometry_ok {
            return Err(DecodeError::Format(format!(
                "heif: bad plane geometry ({w}x{h}, stride {stride}, {} bytes, {} bpp)",
                plane.data.len(),
                plane.bits_per_pixel
            )));
        }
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
            let buf = frame.into_buffer();
            let (w, h) = (buf.width(), buf.height());
            out.push(Frame {
                image: DecodedImage {
                    width: w,
                    height: h,
                    rgba: buf.into_raw(),
                },
                delay_ms: frame_delay_ms(num, den),
            });
        }
        if out.is_empty() {
            return Err(DecodeError::Format("no frames decoded".into()));
        }
        Ok(Frames { frames: out })
    }

    /// A frame delay given as a `num/den` millisecond ratio, made safe for the `u16` clock: a zero
    /// denominator falls back to 100 ms (the browsers' convention), anything past `u16::MAX` clamps
    /// instead of wrapping (a 70 s delay used to come out as ~4.5 s), and the floor is 20 ms (the
    /// browsers' treatment of "0 delay" gifs).
    pub(super) fn frame_delay_ms(num: u32, den: u32) -> u16 {
        let ms = num.checked_div(den).unwrap_or(100);
        (ms.min(u16::MAX as u32) as u16).max(20)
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
            body.extend(std::iter::repeat_n(0u8, *sz + (*sz & 1)));
        }
        let mut d = Vec::new();
        d.extend_from_slice(b"RIFF");
        d.extend_from_slice(&((4 + body.len()) as u32).to_le_bytes());
        d.extend_from_slice(b"WEBP");
        d.extend_from_slice(&body);
        d
    }

    #[test]
    fn frame_delay_clamps_to_u16_and_floors_at_20ms() {
        assert_eq!(anim::frame_delay_ms(1000, 10), 100);
        assert_eq!(
            anim::frame_delay_ms(100, 0),
            100,
            "zero denominator -> 100 ms"
        );
        assert_eq!(anim::frame_delay_ms(5, 1), 20, "floor");
        assert_eq!(anim::frame_delay_ms(0, 1), 20, "zero delay -> floor");
        assert_eq!(
            anim::frame_delay_ms(u32::MAX, 1),
            u16::MAX,
            "clamp, not wrap"
        );
        assert_eq!(anim::frame_delay_ms(70_000, 1), u16::MAX);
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
