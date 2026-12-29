//! Decode a `Source` to pixels, upright (EXIF orientation applied for raster formats).
//!
//! The `Decoder` trait is the pluggable format-backend seam (DESIGN.md D-004). Backends: the `image` crate
//! (JPEG/PNG/GIF-frame0/WebP/BMP/TIFF), `resvg` for SVG (default), and libheif for HEIF/AVIF behind the
//! optional `heif` feature. `decode()` dispatches by extension then magic bytes.

use crate::{exif, source::Source, DecodedImage, Frames};
use std::sync::atomic::{AtomicUsize, Ordering};

/// blik's own ceiling on one picture's decoded pixels, in MiB (`[perf] decode_max_mb`, D-202). One value
/// for the process: [`crate::config::load`] sets it, every decode reads it. Before D-202 blik had none of
/// its own and inherited the image crate's 512 MiB default, which refused a 216 MP PNG.
static DECODE_MAX_MB: AtomicUsize = AtomicUsize::new(crate::config::DEFAULT_DECODE_MAX_MB);

/// Set the decode ceiling (`[perf] decode_max_mb`); the config loader calls it.
pub fn set_max_mb(mb: usize) {
    DECODE_MAX_MB.store(mb, Ordering::Relaxed);
}

/// The decode ceiling in MiB.
pub fn max_mb() -> usize {
    DECODE_MAX_MB.load(Ordering::Relaxed)
}

/// The image crate's limits at blik's ceiling, for every place that decodes through it.
pub fn image_limits() -> image::Limits {
    limits_for(max_mb())
}

pub(crate) fn limits_for(max_mb: usize) -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(most_bytes(max_mb));
    limits
}

/// `image::open` under blik's ceiling instead of the image crate's default, for an edit: the picture, the changed one and a
/// part cut out of it are counted in beside the other decodes under way, in the caller's `share::Scope`.
pub fn open_image(path: &std::path::Path) -> image::ImageResult<image::DynamicImage> {
    use image::ImageDecoder;
    let file = std::io::BufReader::new(crate::os::open_file(path)?);
    let mut reader = image::ImageReader::new(file).with_guessed_format()?;
    reader.limits(image_limits());
    let mut decoder = reader.into_decoder()?;
    let need = decoder.total_bytes();
    let mut limits = image_limits();
    limits.reserve(need)?;
    decoder.set_limits(limits)?;
    crate::share::hold(
        need.saturating_mul(3).min(most_bytes(max_mb())),
        most_bytes(max_mb()),
    );
    image::DynamicImage::from_decoder(decoder)
}

pub(crate) fn most_bytes(max_mb: usize) -> u64 {
    max_mb as u64 * 1024 * 1024
}

/// The bytes of a picture's RGBA pixels. A header can claim sides whose product passes 64 bits (2^31 x 2^31 x 4
/// came out as 0, under every limit): then it is the most there is (T-561).
pub(crate) fn rgba_bytes(width: u32, height: u32) -> u64 {
    (u64::from(width) * u64::from(height)).saturating_mul(4)
}

/// Refuse a picture whose RGBA pixels alone pass the ceiling, before a decoder allocates them; the
/// message names the size, the need, the limit and the key that moves it.
pub(crate) fn check_size(width: u32, height: u32, max_mb: usize) -> Result<(), DecodeError> {
    check_need((width, height), rgba_bytes(width, height), max_mb)
}

/// [`check_size`] for a decoder that takes more than the pixels: `need` bytes in all. What passes is counted in beside
/// the other decodes under way (`share.rs`), which may mean waiting for them.
pub(crate) fn check_need(size: (u32, u32), need: u64, max_mb: usize) -> Result<(), DecodeError> {
    check_and_hold(size, need, need, max_mb)
}

/// [`check_need`] where the decoder's own share, unknown beforehand, is no reason to refuse: `held` bytes are counted in,
/// the whole ceiling at most.
pub(crate) fn check_and_hold(
    (width, height): (u32, u32),
    need: u64,
    held: u64,
    max_mb: usize,
) -> Result<(), DecodeError> {
    let most = most_bytes(max_mb);
    if need > most {
        return Err(DecodeError::Unable(format!(
            "{width} x {height} needs {} MB decoded, over the {max_mb} MB limit ([perf] decode_max_mb)",
            need.div_ceil(1024 * 1024)
        )));
    }
    crate::share::hold(held.min(most), most);
    Ok(())
}

/// Why a decode failed. A front-end shows this on-canvas; the prefetch cache records it per-index so a bad
/// file is not retried every frame.
#[derive(Debug, Clone)]
pub enum DecodeError {
    /// Reading the bytes failed (missing file, permissions, ...).
    Io(String),
    /// The bytes were read but did not decode as a supported image.
    Format(String),
    /// blik did not try: the picture is over the limit, or what decodes it is not there. Nothing is said about the file.
    Unable(String),
}

impl DecodeError {
    /// The reason alone.
    pub fn why(self) -> String {
        match self {
            DecodeError::Io(why) | DecodeError::Format(why) | DecodeError::Unable(why) => why,
        }
    }
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecodeError::Io(m) => write!(f, "read error: {m}"),
            DecodeError::Format(m) | DecodeError::Unable(m) => write!(f, "decode error: {m}"),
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
        decode_image_crate(bytes, max_mb())
    }
}

/// The image crate's decode at a given ceiling, into one RGBA buffer (D-205): an RGB picture is read
/// into the buffer's first three quarters and widened in place, so its peak is its RGBA size, not RGB
/// plus an RGBA copy (a 216 MP PNG: 864 MB, not 1.5 GB). RGBA reads straight in; other colour types
/// (grey, 16-bit, float) convert through `into_rgba8` as before.
pub(crate) fn decode_image_crate(bytes: &[u8], max_mb: usize) -> Result<DecodedImage, DecodeError> {
    use image::ImageDecoder;
    let format_err = |e: image::ImageError| DecodeError::Format(e.to_string());
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| DecodeError::Io(e.to_string()))?;
    reader.limits(limits_for(max_mb));
    use image::ImageFormat as F;
    let format = reader.format();
    let mut decoder = reader.into_decoder().map_err(format_err)?;
    let (width, height) = decoder.dimensions();
    let color = decoder.color_type();
    let pixels = width as usize * height as usize;
    let rgb_or_rgba = matches!(color, image::ColorType::Rgb8 | image::ColorType::Rgba8);
    // As `ImageReader::decode` does: the picture's buffer (here the one actually allocated) is
    // reserved first, and the decoder's own buffers get what is left of the ceiling.
    let need = if rgb_or_rgba {
        pixels as u64 * 4
    } else {
        decoder.total_bytes()
    };
    let mut limits = limits_for(max_mb);
    limits.reserve(need).map_err(format_err)?;
    // auditer 9a599bb4 (T-587): the picture as the decoder gives it, up to 16 bytes a pixel, stands beside its RGBA copy;
    // the TIFF reader makes it in memory of its own first, and so may any other but these five, of which JPEG (a CMYK one,
    // which libjpeg-turbo leaves to this) keeps a quarter
    let copy = if rgb_or_rgba {
        0
    } else {
        rgba_bytes(width, height)
    };
    let own = match format {
        Some(F::Png | F::Bmp | F::Gif | F::WebP) => 0,
        Some(F::Jpeg) => rgba_bytes(width, height) / 4,
        _ => decoder.total_bytes(),
    };
    let all = need.saturating_add(copy.max(own));
    check_and_hold((width, height), need, all, max_mb)?;
    decoder.set_limits(limits).map_err(format_err)?;
    let rgba = if rgb_or_rgba {
        let mut buf = vec![0u8; pixels * 4];
        if color == image::ColorType::Rgb8 {
            decoder
                .read_image(&mut buf[..pixels * 3])
                .map_err(format_err)?;
            widen_rgb_in_place(&mut buf);
        } else {
            decoder.read_image(&mut buf).map_err(format_err)?;
        }
        buf
    } else {
        image::DynamicImage::from_decoder(decoder)
            .map_err(format_err)?
            .into_rgba8()
            .into_raw()
    };
    Ok(DecodedImage {
        width,
        height,
        rgba,
    })
}

/// Widen the RGB pixels packed at the front of `buf` into opaque RGBA filling all of it, in place. Back
/// to front, a quarter at a time: pixels `start..end` move to bytes `4 * start..4 * end`, which begin at
/// or past `3 * end`, the end of every RGB byte not moved yet, so the two ranges never overlap. Only
/// the first three pixels are too close to the front for that and move one by one.
fn widen_rgb_in_place(buf: &mut [u8]) {
    let mut end = buf.len() / 4;
    while end > 0 {
        let start = (3 * end).div_ceil(4);
        if start >= end {
            let i = end - 1;
            let (r, g, b) = (buf[3 * i], buf[3 * i + 1], buf[3 * i + 2]);
            buf[4 * i..4 * i + 4].copy_from_slice(&[r, g, b, 255]);
            end = i;
            continue;
        }
        let (rgb, rgba) = buf.split_at_mut(4 * start);
        let (dst, _) = rgba[..4 * (end - start)].as_chunks_mut::<4>();
        let (src, _) = rgb[3 * start..3 * end].as_chunks::<3>();
        for (d, s) in dst.iter_mut().zip(src) {
            *d = [s[0], s[1], s[2], 255];
        }
        end = start;
    }
}

/// A raster file's width and height from its header alone, when the image crate can read it.
pub(crate) fn header_size(bytes: &[u8]) -> Option<(u32, u32)> {
    image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}

/// A raster file's width and height from its first bytes, by the decoder that would take them (T-512).
pub(crate) fn file_size(head: &[u8]) -> Option<(u32, u32)> {
    native_size(head).or_else(|| header_size(head))
}

/// The size the C decoder that takes these bytes reads from them (T-299): libwebp for a WebP,
/// libjpeg-turbo for a JPEG; `None` for anything else or a header it refuses.
fn native_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if is_webp(bytes) {
        crate::webp::still_size(bytes)
    } else {
        crate::jpeg_thumb::turbo_size(bytes)
    }
}

/// Which backend handles these bytes.
enum Backend {
    Image,
    Svg,
    Heif,
    Jxl,
}

/// The bytes decide (T-014: a PNG named `.jpg`, a JPEG named `.heic` still open); the extension only
/// breaks the tie for content without a clear signature (`.svgz` is gzip, an unusual HEIF brand).
fn backend_for(ext: Option<&str>, bytes: &[u8]) -> Backend {
    if looks_like_heif(bytes) {
        return Backend::Heif;
    }
    if looks_like_jxl(bytes) {
        return Backend::Jxl;
    }
    if looks_like_raster(bytes) {
        return Backend::Image;
    }
    if looks_like_svg(bytes) {
        return Backend::Svg;
    }
    match ext {
        Some("svg") | Some("svgz") => Backend::Svg,
        Some("heic") | Some("heif") | Some("hif") | Some("avif") => Backend::Heif,
        Some("jxl") => Backend::Jxl,
        _ => Backend::Image,
    }
}

/// The signatures of the formats the `image` backend reads.
fn looks_like_raster(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a")
        || (bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
        || bytes.starts_with(b"BM")
        || bytes.starts_with(b"II*\0")
        || bytes.starts_with(b"MM\0*")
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

/// A JPEG XL file: the bare codestream (`FF 0A`) or the ISO BMFF container (its `JXL ` box).
pub fn looks_like_jxl(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0x0A])
        || bytes.starts_with(&[
            0, 0, 0, 0x0C, b'J', b'X', b'L', b' ', 0x0D, 0x0A, 0x87, 0x0A,
        ])
}

/// Decode a `Source` to `Frames` (one frame for a still, many for animated GIF/WebP). Reads the bytes,
/// dispatches to a backend by extension/magic, and applies EXIF orientation on the still raster (`image`)
/// path. SVG and HEIF return an already-upright single frame.
pub fn decode(src: &Source) -> Result<Frames, DecodeError> {
    let bytes = src
        .read_bytes()
        .map_err(|e| DecodeError::Io(e.to_string()))?;
    decode_bytes(src.ext().as_deref(), &bytes)
}

/// [`decode`] for bytes already in memory (`ext` lowercase, without the dot) - the batch commands read
/// a file once and need its bytes again for metadata and the byte-for-byte copy.
pub fn decode_bytes(ext: Option<&str>, bytes: &[u8]) -> Result<Frames, DecodeError> {
    decode_up_to(ext, bytes, usize::MAX)
}

/// [`decode_bytes`] for a use that takes one picture: an animation's first frame alone.
pub(crate) fn decode_first(ext: Option<&str>, bytes: &[u8]) -> Result<DecodedImage, DecodeError> {
    decode_up_to(ext, bytes, 1)?
        .frames
        .into_iter()
        .next()
        .map(|f| f.image)
        .ok_or_else(|| DecodeError::Format("decoded image had no frames".into()))
}

/// [`decode_bytes`] for at most `frames` pictures of an animation.
pub(crate) fn decode_up_to(
    ext: Option<&str>,
    bytes: &[u8],
    frames: usize,
) -> Result<Frames, DecodeError> {
    guarded(|| decode_dispatch(ext, bytes, max_mb(), frames)).map_err(|e| match (e, ext) {
        (DecodeError::Format(_), Some(ext)) if crate::scan::VIDEO_EXTS.contains(&ext) => {
            DecodeError::Unable(NOTE_VIDEO.into())
        }
        (e, _) => e,
    })
}

/// What a video says that comes here as a picture: a build without videos has nothing else to open it with.
pub const NOTE_VIDEO: &str = "a video, no picture (videos need the cargo feature `video`)";

/// The colour profile `bytes` carry, for the viewer's colour management (T-052, D-285): ICC from a
/// JPEG's APP2, a PNG / WebP / TIFF through the image crate, a HEIF / AVIF's ICC or colour tag
/// through libheif, a JPEG XL's (the pixel data's) through libjxl; `None` without one. Reads headers
/// only; a file the decoders cannot read has none.
pub fn profile_of(ext: Option<&str>, bytes: &[u8]) -> Option<crate::colour::Profile> {
    use crate::colour::Profile;
    // a RAW's picture is its preview JPEG (T-053): that JPEG's profile, if it has one; the walk to it
    // reads the file's own offsets, so it is guarded like the decoders below (T-468)
    if crate::raw::is_raw(ext, bytes) {
        let (jpeg, _) = guarded(|| Ok(crate::raw::preview_jpeg(ext, bytes)))
            .ok()
            .flatten()?;
        return profile_of(Some("jpg"), &jpeg);
    }
    guarded(|| {
        Ok(match backend_for(ext, bytes) {
            Backend::Svg => None,
            Backend::Heif => heif::profile(bytes),
            Backend::Jxl => jxl::profile(bytes),
            Backend::Image if bytes.starts_with(&[0xFF, 0xD8]) => {
                crate::jpeg_meta::icc(bytes).map(Profile::Icc)
            }
            // TIFF's tag 34675 through kamadak-exif (see `tiff_icc`)
            Backend::Image if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") => {
                tiff_icc(bytes).map(Profile::Icc)
            }
            Backend::Image => {
                use image::ImageDecoder;
                let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
                    .with_guessed_format()
                    .ok();
                match reader.as_ref().and_then(|r| r.format()) {
                    Some(image::ImageFormat::Png | image::ImageFormat::WebP) => reader
                        .and_then(|r| r.into_decoder().ok())
                        .and_then(|mut d| d.icc_profile().ok().flatten())
                        .map(Profile::Icc),
                    _ => None,
                }
            }
        })
    })
    .ok()
    .flatten()
}

/// A TIFF's ICC profile: tag 34675 (InterColorProfile) of its first image; `None` for any other
/// file. The image crate 0.25.10's TIFF decoder answers None for this tag where exiftool reads it
/// (T-052's fixture), so the viewer and `Meta::read` take it from here.
pub(crate) fn tiff_icc(bytes: &[u8]) -> Option<Vec<u8>> {
    if !(bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*")) {
        return None;
    }
    let tag = ::exif::Tag(::exif::Context::Tiff, 34675);
    let raw = ::exif::Reader::new().read_raw(bytes.to_vec()).ok()?;
    match &raw.get_field(tag, ::exif::In::PRIMARY)?.value {
        ::exif::Value::Undefined(v, _) | ::exif::Value::Byte(v) => Some(v.clone()),
        _ => None,
    }
}

/// Run a decoder so that a panic inside it (a third-party decoder meeting a hostile or broken file)
/// becomes this file's error instead of killing the thread that called it: the viewer's prefetch
/// worker, a thumbnail worker, a batch worker (T-030 audit F1; `check` had its own guard since S12).
/// The panic message still reaches stderr through the default hook. What the picture holds of the decode memory is given
/// back at the end of the outermost one (`share.rs`).
pub(crate) fn guarded<T>(f: impl FnOnce() -> Result<T, DecodeError>) -> Result<T, DecodeError> {
    let _picture = crate::share::Scope::enter();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|p| {
        let why = p
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| p.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "no message".into());
        Err(DecodeError::Format(format!(
            "the decoder crashed on it ({why})"
        )))
    })
}

/// Test builds only: bytes starting with this panic at the start of a worker's per-item decode
/// (`prefetch::decode_read`, `thumbs::decode_bytes_thumb`), so a test shows `guarded` around it
/// turns the panic into that file's error and the worker goes on (T-468).
#[cfg(test)]
pub(crate) const PLANTED_PANIC: &[u8] = b"blik-test: a planted decoder panic";

#[cfg(test)]
pub(crate) fn planted(bytes: &[u8]) {
    if bytes.starts_with(PLANTED_PANIC) {
        panic!("the planted decoder panic");
    }
}

fn decode_dispatch(
    ext: Option<&str>,
    bytes: &[u8],
    max_mb: usize,
    frames: usize,
) -> Result<Frames, DecodeError> {
    // A camera RAW opens by its largest embedded JPEG, the RAW's orientation written into it
    // (T-053, D-288); one without any JPEG is refused here, never handed to the TIFF decoder.
    if crate::raw::is_raw(ext, bytes) {
        return match crate::raw::preview_jpeg(ext, bytes) {
            Some((jpeg, _)) => decode_dispatch(Some("jpg"), &jpeg, max_mb, frames),
            None => Err(DecodeError::Format(
                "a RAW file without an embedded JPEG preview (blik shows RAWs by their preview)"
                    .into(),
            )),
        };
    }
    match backend_for(ext, bytes) {
        Backend::Svg => Ok(Frames::still(crate::svg_helper::draw(bytes, max_mb)?)),
        Backend::Heif => Ok(Frames::still(heif::decode_heif(bytes, max_mb)?)),
        Backend::Jxl => Ok(Frames::still(jxl::decode_jxl(bytes, max_mb)?)),
        Backend::Image => {
            // The ceiling first (D-202), from the header: libjpeg-turbo and libwebp have no limit of
            // their own, and the image crate's would fail later with a vaguer message.
            // T-299: the image crate's header parser and the C decoder that takes the file (libwebp,
            // libjpeg-turbo) can read different sizes from crafted bytes (the fuzzer's VP8L stream:
            // 16142 x 0 against 16142 x 16384), so both sizes are held to the ceiling here, and the
            // refusal names the limit; each wrapper also holds it at its own allocation
            for (w, h) in [header_size(bytes), native_size(bytes)]
                .into_iter()
                .flatten()
            {
                check_size(w, h, max_mb)?;
            }
            // and what a JPEG in passes costs beside its pixels (T-566)
            if let Some((size, kept)) = crate::jpeg_thumb::kept_whole(bytes) {
                check_need(
                    size,
                    rgba_bytes(size.0, size.1).saturating_add(kept),
                    max_mb,
                )?;
            }
            // Animated GIF, or webp that actually has an ANIM chunk, goes through the frame decoder.
            // A STATIC webp (VP8/VP8L, even with a VP8X header) must NOT - image's into_frames expects
            // ANMF frames it lacks and fails. Static webp/png/jpeg take the plain decode below.
            if is_gif(bytes) || (is_webp(bytes) && webp_is_animated(bytes)) {
                return anim::decode_animated(bytes, is_gif(bytes), max_mb, frames);
            }
            // A big JPEG turned a quarter by its EXIF decodes in strips straight into the turned
            // picture (T-154): one picture at the peak, not two.
            let orient = exif::read_orientation_bytes(bytes).filter(|&o| o != 1);
            let turned = orient.and_then(|o| {
                crate::jpeg_turn::decode_within(bytes, o, crate::jpeg_turn::MIN_PX, max_mb)
            });
            let img = match turned {
                Some(img) => img,
                None => {
                    // T-587: turned a quarter here, the picture as it was stands beside the turned one
                    if let (Some(5..=8), Some((w, h))) = (orient, file_size(bytes)) {
                        let one = rgba_bytes(w, h);
                        check_and_hold((w, h), one, one.saturating_mul(2), max_mb)?;
                    }
                    // A JPEG goes through libjpeg-turbo when it is built in (T-081, DESIGN 19), a
                    // still WebP through libwebp (T-083); otherwise - and whenever either refuses
                    // the file - through the image crate (zune-jpeg, image-webp) as before.
                    let fast = if is_webp(bytes) {
                        crate::webp::decode_still_within(bytes, max_mb)
                    } else {
                        crate::jpeg_thumb::full_within(bytes, max_mb)
                    };
                    let img = match fast {
                        Some(img) => img,
                        None => decode_image_crate(bytes, max_mb)?,
                    };
                    match orient {
                        Some(o) => exif::apply_orientation(img, o),
                        None => img,
                    }
                }
            };
            Ok(Frames {
                damage: crate::check::jpeg_damage(bytes),
                ..Frames::still(img)
            })
        }
    }
}

/// Whether these bytes decode through the SVG backend (a vector image: no pixel size of its own).
pub fn is_vector(ext: Option<&str>, bytes: &[u8]) -> bool {
    matches!(backend_for(ext, bytes), Backend::Svg)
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
    use crate::svg_cost::{self, Limits};
    use resvg::usvg::{ImageHrefResolver, ImageKind, Options};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;

    const MAX_SIDE: f32 = 4096.0;

    /// usvg's options for a picture blik shows (T-300): an SVG reads no outside file, as a browser
    /// shows an SVG in an `<img>`, and an embedded picture is held to blik's decode ceiling (D-202).
    /// usvg's defaults read any path an `<image>` names, whole. An embedded raster picture is
    /// decoded by blik itself and handed to resvg as a PNG blik wrote (T-377, D-365): resvg's own
    /// older parsers (zune-jpeg 0.4, png 0.17, gif 0.13, image-webp 0.1 under resvg 0.44) never read
    /// the original's header, so the size blik checked is the size resvg decodes.
    pub(super) fn options(max_mb: usize) -> Options<'static> {
        let embedded = ImageHrefResolver::default_data_resolver();
        // T-420 (auditer 93fe081abbe22237): the tree holds every embedded picture as blik's PNG for
        // the whole render, so their pixels share one ceiling, as one picture's do; a picture past
        // what is left draws nothing, as one over the ceiling did alone
        let used = Arc::new(AtomicU64::new(0));
        let ceiling = max_mb as u64 * 1024 * 1024;
        // the SVGs inside share one limit too, by the same rule (D-447)
        let drawn = Arc::new(AtomicU64::new(0));
        Options {
            image_href_resolver: ImageHrefResolver {
                resolve_data: Box::new(move |mime, data, opts| {
                    // an SVG inside draws at its element's size and holds no images (usvg's rule)
                    if super::is_vector(None, &data) {
                        let limits = Limits::new(max_mb);
                        let inside = text(&data, limits.text).ok()?;
                        let (_, cost) = svg_cost::parse(&inside, &limits).ok()?;
                        if !charge(&drawn, cost, limits.drawn) {
                            return None;
                        }
                        return embedded(mime, data, opts);
                    }
                    let (w, h) = super::header_size(&data)?;
                    if !charge(&used, super::rgba_bytes(w, h), ceiling) {
                        return None;
                    }
                    Some(ImageKind::PNG(Arc::new(as_png(&data, max_mb)?)))
                }),
                resolve_string: Box::new(|_, _| None),
            },
            ..Options::default()
        }
    }

    /// Adds `need` bytes to `used` when the sum stays within `ceiling` (T-420); false leaves it.
    fn charge(used: &AtomicU64, need: u64, ceiling: u64) -> bool {
        used.try_update(Ordering::AcqRel, Ordering::Acquire, |u| {
            u.checked_add(need).filter(|sum| *sum <= ceiling)
        })
        .is_ok()
    }

    /// An SVG's embedded raster picture decoded by blik under the ceiling `max_mb` (its header size
    /// first, then the image crate's limits) and written as a PNG for resvg (T-377, D-365); `None`
    /// draws nothing in its place, as before for a picture over the ceiling.
    pub(super) fn as_png(data: &[u8], max_mb: usize) -> Option<Vec<u8>> {
        use image::ImageEncoder;
        let (w, h) = super::header_size(data)?;
        super::check_size(w, h, max_mb).ok()?;
        let mut reader = image::ImageReader::new(std::io::Cursor::new(data))
            .with_guessed_format()
            .ok()?;
        reader.limits(super::limits_for(max_mb));
        let rgba = reader.decode().ok()?.to_rgba8();
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new_with_quality(
            &mut png,
            image::codecs::png::CompressionType::Fast,
            image::codecs::png::FilterType::NoFilter,
        )
        .write_image(
            rgba.as_raw(),
            rgba.width(),
            rgba.height(),
            image::ExtendedColorType::Rgba8,
        )
        .ok()?;
        Some(png)
    }

    /// An SVG file's text, an `.svgz` unpacked up to `limit` bytes. usvg gets it as text, so a gzip
    /// inside the gzip is no SVG instead of a second unpacking.
    pub(super) fn text(bytes: &[u8], limit: usize) -> Result<String, DecodeError> {
        use std::io::Read;
        let bad = |what: String| DecodeError::Format(format!("svg: {what}"));
        let plain = if bytes.starts_with(&[0x1F, 0x8B]) {
            let mut out = Vec::new();
            flate2::read::GzDecoder::new(bytes)
                .take(limit as u64 + 1)
                .read_to_end(&mut out)
                .map_err(|e| bad(format!("the gzip is damaged ({e})")))?;
            if out.len() > limit {
                let mb = limit / (1024 * 1024);
                return Err(bad(format!("it unpacks to more than {mb} MB")));
            }
            out
        } else {
            bytes.to_vec()
        };
        String::from_utf8(plain).map_err(|_| bad("the text is not UTF-8".into()))
    }

    pub fn decode_svg(bytes: &[u8], max_mb: usize) -> Result<DecodedImage, DecodeError> {
        let opt = options(max_mb);
        let limits = Limits::new(max_mb);
        let text = text(bytes, limits.text)?;
        let (doc, _) = svg_cost::parse(&text, &limits)?;
        let tree = resvg::usvg::Tree::from_xmltree(&doc, &opt)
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
        svg_cost::check_layers(&tree, (w, h), scale, max_mb)?;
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

pub(crate) use svg::decode_svg as draw_svg;

/// What a decoder library says about one interleaved 8-bit RGBA plane.
#[cfg_attr(not(feature = "heif"), allow(dead_code))]
pub(crate) struct PlaneGeometry {
    pub width: u32,
    pub height: u32,
    /// Bytes from one row start to the next.
    pub stride: usize,
    /// Bits one pixel occupies in memory (32 for RGBA8).
    pub storage_bits: u8,
    /// Bits per channel value (8 for RGBA8). libheif-rs calls this `bits_per_pixel`, which is
    /// how v0.4.2-v0.6.0 came to demand 32 here and refuse every HEIF/AVIF (journal 0038).
    pub range_bits: u8,
}

/// Copy an interleaved RGBA8 plane into a tight `width * 4` buffer. Trust nothing about the
/// reported geometry: the row copy indexes `data` by stride, so a stride shorter than a row, a
/// buffer shorter than the last row's end, or a non-RGBA8 plane would panic the decode worker
/// instead of returning a decode error.
#[cfg_attr(not(feature = "heif"), allow(dead_code))]
pub(crate) fn copy_rgba8_plane(
    what: &str,
    g: PlaneGeometry,
    data: &[u8],
) -> Result<DecodedImage, DecodeError> {
    let (w, h, stride) = (g.width, g.height, g.stride);
    let row_bytes = w as usize * 4;
    let last_row_end = (h as usize)
        .checked_sub(1)
        .and_then(|last| last.checked_mul(stride))
        .and_then(|off| off.checked_add(row_bytes));
    let geometry_ok = w > 0
        && g.storage_bits == 32
        && g.range_bits == 8
        && stride >= row_bytes
        && last_row_end.is_some_and(|end| end <= data.len());
    if !geometry_ok {
        return Err(DecodeError::Format(format!(
            "{what}: bad plane geometry ({w}x{h}, stride {stride}, {} bytes, {} bits stored / {} per channel)",
            data.len(),
            g.storage_bits,
            g.range_bits
        )));
    }
    let mut rgba = Vec::with_capacity(h as usize * row_bytes);
    for y in 0..h as usize {
        let start = y * stride;
        rgba.extend_from_slice(&data[start..start + row_bytes]);
    }
    Ok(DecodedImage {
        width: w,
        height: h,
        rgba,
    })
}

/// HEIF/AVIF backend (libheif), behind the `heif` feature.
#[cfg(feature = "heif")]
mod heif {
    use super::{DecodeError, DecodedImage};
    use libheif_rs::HeifContext;

    /// A grid picture (several tiles, untransformed) tile by tile into one buffer (T-148, D-216),
    /// anything else through libheif's whole-picture decode.
    pub fn decode_heif(bytes: &[u8], max_mb: usize) -> Result<DecodedImage, DecodeError> {
        match crate::heif_tiles::decode(bytes, max_mb)? {
            Some(image) => Ok(image),
            None => decode_heif_whole(bytes, max_mb),
        }
    }

    /// The primary picture's ICC profile, else its colour tag (T-052); `None` without either.
    pub fn profile(bytes: &[u8]) -> Option<crate::colour::Profile> {
        use crate::colour::Profile;
        use libheif_rs::{ColorPrimaries, TransferCharacteristics};
        let ctx = HeifContext::read_from_bytes(bytes).ok()?;
        let handle = ctx.primary_image_handle().ok()?;
        if let Some(raw) = handle.color_profile_raw().filter(|r| !r.data.is_empty()) {
            return Some(Profile::Icc(raw.data));
        }
        let nclx = handle.color_profile_nclx()?;
        // libheif's Unknown is not a code: as unspecified (2)
        let primaries = match nclx.color_primaries() {
            ColorPrimaries::Unknown => 2,
            p => p as u8,
        };
        let transfer = match nclx.transfer_characteristics() {
            TransferCharacteristics::Unknown => 2,
            t => t as u8,
        };
        Some(Profile::Cicp {
            primaries,
            transfer,
        })
    }

    /// libheif's own RGBA picture, copied into blik's buffer: both are held at once (2x the RGBA). Under a
    /// memory budget of its own, as a grid's tiles are.
    pub(super) fn decode_heif_whole(
        bytes: &[u8],
        max_mb: usize,
    ) -> Result<DecodedImage, DecodeError> {
        crate::heif_tiles::decode_whole(bytes, max_mb)
    }
}

/// Stub when the `heif` feature is off: a clear, non-fatal error the viewer shows on canvas.
#[cfg(not(feature = "heif"))]
mod heif {
    use super::{DecodeError, DecodedImage};

    pub fn decode_heif(_bytes: &[u8], _max_mb: usize) -> Result<DecodedImage, DecodeError> {
        Err(DecodeError::Unable(
            "HEIF/AVIF support not compiled in (rebuild with --features heif)".into(),
        ))
    }

    pub fn profile(_bytes: &[u8]) -> Option<crate::colour::Profile> {
        None
    }
}

/// JPEG XL backend (T-105, D-168; T-040 had jxl-oxide), behind the `jxl` feature: the system libjxl
/// inside the module libblik_jxl.so, opened at the first JPEG XL (T-347, D-338, `crate::jxl`). The last
/// frame of the file, upright (libjxl applies the header's orientation), RGBA at 8 bits per channel,
/// in the file's own colour space (the viewer brings it to sRGB from `profile`, T-052). blik's ceiling
/// is checked when the size is known, before any pixel buffer exists, and libjxl writes into the buffer
/// blik keeps, so a picture costs its RGBA size once (T-149, D-206).
#[cfg(feature = "jxl")]
mod jxl {
    use super::{DecodeError, DecodedImage};

    /// The ICC profile of the pixel data libjxl returns (T-052): sRGB for most files, the original
    /// profile for one encoded in another space.
    pub fn profile(bytes: &[u8]) -> Option<crate::colour::Profile> {
        crate::jxl::profile(bytes).map(crate::colour::Profile::Icc)
    }

    pub fn decode_jxl(bytes: &[u8], max_mb: usize) -> Result<DecodedImage, DecodeError> {
        crate::jxl::decode(bytes, max_mb)
    }
}

/// Stub when the `jxl` feature is off.
#[cfg(not(feature = "jxl"))]
mod jxl {
    use super::{DecodeError, DecodedImage};

    pub fn decode_jxl(_bytes: &[u8], _max_mb: usize) -> Result<DecodedImage, DecodeError> {
        Err(DecodeError::Unable(
            "JPEG XL support not compiled in (rebuild with --features jxl)".into(),
        ))
    }

    pub fn profile(_bytes: &[u8]) -> Option<crate::colour::Profile> {
        None
    }
}

/// Animated GIF / WebP backend (image crate): every frame to full-canvas RGBA + a per-frame delay.
mod anim {
    use super::DecodeError;
    use crate::{DecodedImage, Frame, Frames};
    use image::AnimationDecoder;

    /// T-298: a decoder made with `new` has no limits (image 0.25), so blik's ceiling is set on it:
    /// a GIF frame placed far off its 1 x 0 screen asked 2.2 GB for a 72-byte file. Every frame is
    /// kept, so their sum is held to the ceiling too.
    pub fn decode_animated(
        bytes: &[u8],
        is_gif: bool,
        max_mb: usize,
        most: usize,
    ) -> Result<Frames, DecodeError> {
        let ceiling = max_mb as u64 * 1024 * 1024;
        if let Some(frames) = frames_beside_others(bytes, is_gif, max_mb, most)? {
            return Ok(frames);
        }
        // T-579: how many frames there are is known at the end alone. With the others in the way it starts again when
        // the whole ceiling is free
        crate::share::hold(ceiling, ceiling);
        let again = frames_beside_others(bytes, is_gif, max_mb, most)?;
        again.ok_or_else(|| DecodeError::Unable("no memory left beside the others".into()))
    }

    /// The frames, or `None` once they do not fit beside the other decodes under way.
    pub(super) fn frames_beside_others(
        bytes: &[u8],
        is_gif: bool,
        max_mb: usize,
        most: usize,
    ) -> Result<Option<Frames>, DecodeError> {
        use image::ImageDecoder;
        let one = |(w, h)| super::rgba_bytes(w, h);
        let canvas;
        let cursor = std::io::Cursor::new(bytes);
        let limits = super::limits_for(max_mb);
        let frames_iter = if is_gif {
            let mut d = image::codecs::gif::GifDecoder::new(cursor)
                .map_err(|e| DecodeError::Format(format!("gif: {e}")))?;
            d.set_limits(limits)
                .map_err(|e| DecodeError::Format(format!("gif: {e}")))?;
            canvas = one(d.dimensions());
            d.into_frames()
        } else {
            let mut d = image::codecs::webp::WebPDecoder::new(cursor)
                .map_err(|e| DecodeError::Format(format!("webp: {e}")))?;
            d.set_limits(limits)
                .map_err(|e| DecodeError::Format(format!("webp: {e}")))?;
            canvas = one(d.dimensions());
            d.into_frames()
        };
        let ceiling = max_mb as u64 * 1024 * 1024;
        let mut kept: u64 = 0;
        let mut out = Vec::new();
        let mut frames_iter = frames_iter.take(most);
        loop {
            // the next frame, and the decoder's own canvas
            let need = kept.saturating_add(canvas.saturating_mul(2)).min(ceiling);
            if !crate::share::grow(need, ceiling) {
                return Ok(None);
            }
            let Some(frame) = frames_iter.next() else {
                break;
            };
            let frame = frame.map_err(|e| DecodeError::Format(format!("frame: {e}")))?;
            let (num, den) = frame.delay().numer_denom_ms();
            let buf = frame.into_buffer();
            let (w, h) = (buf.width(), buf.height());
            kept += super::rgba_bytes(w, h);
            if kept > ceiling {
                return Err(DecodeError::Format(format!(
                    "{} frames of {w} x {h} need more than {max_mb} MB decoded, over the limit \
                     ([perf] decode_max_mb)",
                    out.len() + 1
                )));
            }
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
        Ok(Some(Frames {
            frames: out,
            damage: None,
            colour: None,
        }))
    }

    /// A frame delay given as a `num/den` millisecond ratio, made safe for the `u16` clock: a zero
    /// denominator falls back to 100 ms (the browsers' convention), anything past `u16::MAX` clamps
    /// instead of wrapping (a 70 s delay used to come out as ~4.5 s). 10 ms and less are 100 ms, as in every
    /// browser: such files say "as fast as it goes" and were made to look right there (T-624).
    pub(super) fn frame_delay_ms(num: u32, den: u32) -> u16 {
        match num.checked_div(den) {
            None | Some(0..=10) => 100,
            Some(ms) => ms.min(u16::MAX as u32) as u16,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file a child of the test below decodes, alone in its process.
    #[cfg(target_os = "linux")]
    const MEASURED: &str = "BLIK_TEST_MEASURED";
    #[cfg(target_os = "linux")]
    const SMALL: &str = "small-";

    /// Prints what the decode of [`MEASURED`] had counted in and what it really took, in bytes. With no file, nothing.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_child_measures_one_decode() {
        let Some(path) = std::env::var_os(MEASURED) else {
            return;
        };
        let bytes = std::fs::read(&path).unwrap();
        let ext = std::path::Path::new(&path).extension().unwrap().to_str();
        let at = |field: &str| -> u64 {
            let all = std::fs::read_to_string("/proc/self/status").unwrap();
            let line = all.lines().find_map(|l| l.strip_prefix(field)).unwrap();
            line.trim_start_matches(':')
                .trim()
                .trim_end_matches(" kB")
                .parse::<u64>()
                .unwrap()
                << 10
        };
        // a small one of its kind first: the code and the tables a decoder brings along are no part of a picture
        let path = std::path::Path::new(&path);
        let name = path.file_name().unwrap().to_str().unwrap();
        if let Ok(small) = std::fs::read(path.with_file_name(format!("{SMALL}{name}"))) {
            guarded(|| decode_dispatch(ext, &small, 2048, 1)).unwrap();
        }
        let _picture = crate::share::Scope::enter();
        std::fs::write("/proc/self/clear_refs", "5").unwrap(); // the peak begins anew
        let before = at("VmHWM");
        let img = guarded(|| decode_dispatch(ext, &bytes, 2048, 1)).unwrap();
        let took = at("VmHWM") - before;
        println!(
            "MEASURED {} {took} {}",
            crate::share::held(),
            img.frames.len()
        );
    }

    /// What each file in `files` had counted in and took, each in a process of its own.
    #[cfg(target_os = "linux")]
    fn measured(files: &[std::path::PathBuf]) -> Vec<(u64, u64)> {
        let start = |f: &std::path::PathBuf| {
            std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "decode::tests::a_child_measures_one_decode",
                    "--nocapture",
                ])
                .env(MEASURED, f)
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        };
        let children: Vec<_> = files.iter().map(start).collect();
        let read = |(c, f): (std::process::Child, &std::path::PathBuf)| {
            let out = String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap();
            let line = out.lines().find_map(|l| Some(l.split_once("MEASURED ")?.1));
            let line = line.unwrap_or_else(|| panic!("{}: {out}", f.display()));
            let mut n = line.split(' ').map(|n| n.parse().unwrap());
            (n.next().unwrap(), n.next().unwrap())
        };
        children.into_iter().zip(files).map(read).collect()
    }

    /// auditer 9a599bb4 (T-587): pictures with more than 8 bits a colour took three to five times what was counted in. The
    /// real memory of every kind blik makes by itself is held against it here.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_decode_takes_no_more_than_was_counted_in() {
        use image::DynamicImage as D;
        let d = crate::testutil::Scratch::new("decode", "measured");
        type Kind = (&'static str, fn(&D) -> D);
        let kinds: [Kind; 11] = [
            ("rgba8.png", |i| i.clone()),
            ("rgb8.png", |i| D::ImageRgb8(i.to_rgb8())),
            ("grey8.png", |i| D::ImageLuma8(i.to_luma8())),
            ("rgb16.png", |i| D::ImageRgb16(i.to_rgb16())),
            ("rgba16.png", |i| D::ImageRgba16(i.to_rgba16())),
            ("rgb16.tiff", |i| D::ImageRgb16(i.to_rgb16())),
            ("rgb8.tiff", |i| D::ImageRgb8(i.to_rgb8())),
            ("rgb8.bmp", |i| D::ImageRgb8(i.to_rgb8())),
            ("lossless.webp", |i| i.clone()),
            ("still.gif", |i| D::ImageRgb8(i.to_rgb8())),
            ("plain.jpg", |i| D::ImageRgb8(i.to_rgb8())),
        ];
        for (before, w, h) in [("", 1500, 1000), (SMALL, 60, 40)] {
            let img = &D::ImageRgba8(image::RgbaImage::from_fn(w, h, |x, y| {
                image::Rgba([
                    (x / 10) as u8,
                    (y / 7) as u8,
                    (x ^ y) as u8,
                    255 - (y / 9) as u8,
                ])
            }));
            // side by side: the package builds its tests without optimizing
            std::thread::scope(|s| {
                for (name, of) in kinds {
                    let to = d.join(format!("{before}{name}"));
                    s.spawn(move || of(img).save(to).unwrap());
                }
            });
            let jpeg = std::fs::read(d.join(format!("{before}plain.jpg"))).unwrap();
            let app1 = crate::raw::orientation_app1(6);
            std::fs::write(
                d.join(format!("{before}turned.jpg")),
                [&jpeg[..2], &app1, &jpeg[2..]].concat(),
            )
            .unwrap();
        }
        let names = kinds.iter().map(|k| k.0).chain(["turned.jpg"]);
        let files: Vec<_> = names.map(|n| d.join(n)).collect();
        // built without optimizing (the packages' tests), a decode takes 2 to 3 MB more, whatever the picture's size
        let small = 4 << 20;
        let mut wrong = Vec::new();
        for ((held, took), f) in measured(&files).into_iter().zip(&files) {
            let name = f.file_name().unwrap().to_str().unwrap();
            println!("{name}: counted {} MB, took {} MB", held >> 20, took >> 20);
            if took > held + held / 10 + small {
                wrong.push((name, held, took));
            }
        }
        assert!(wrong.is_empty(), "counted, took: {wrong:?}");
    }

    /// T-298: the fuzzer's 72-byte GIF (a 1 x 0 screen, one frame placed far off it) asked 2.2 GB
    /// of the allocator; under blik's ceiling it is refused before the frame's buffer exists.
    /// T-561: sides whose product passes 64 bits are over every limit, not 0 bytes.
    #[test]
    fn a_size_past_64_bits_is_over_every_limit() {
        for (w, h) in [(1 << 31, 1 << 31), (u32::MAX, u32::MAX)] {
            assert_eq!(rgba_bytes(w, h), u64::MAX);
            let said = check_size(w, h, 1 << 20).unwrap_err().to_string();
            assert!(said.contains("[perf] decode_max_mb"), "{said}");
        }
        assert_eq!(rgba_bytes(3, 2), 24);
        assert!(check_size(512, 512, 1).is_ok());
        assert!(check_size(513, 512, 1).is_err());
    }

    #[test]
    fn a_gif_frame_far_off_its_screen_is_refused_by_the_ceiling() {
        const GIF: [u8; 72] = [
            0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x01, 0x00, 0x00, 0x00, 0x2c, 0x2c, 0xd2, 0x2c,
            0x2c, 0x2c, 0x2c, 0x42, 0x42, 0x36, 0x9a, 0x9a, 0x9a, 0x9a, 0x9a, 0x9a, 0x9a, 0x9a,
            0x9a, 0x9a, 0x9a, 0x9a, 0x9a, 0x9a, 0x9a, 0x9a, 0x9a, 0x3c, 0x73, 0x76, 0x66, 0xff,
            0xd8, 0xff, 0xc4, 0xff, 0xf1, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x3e, 0x42, 0x42, 0x42, 0x2c, 0x2c, 0x2c, 0x2c, 0x2c, 0x00,
            0x00, 0x00,
        ];
        let e = anim::decode_animated(&GIF, true, 256, usize::MAX)
            .map(|f| f.frames.len())
            .unwrap_err();
        assert!(e.to_string().contains("limit"), "{e}");
    }

    /// T-298: every frame is kept, so an animation whose frames fit one by one but not together is
    /// refused at the frame that passes the ceiling.
    #[test]
    fn an_animation_whose_frames_sum_past_the_ceiling_is_refused() {
        use image::codecs::gif::GifEncoder;
        let mut bytes = Vec::new();
        {
            let mut enc = GifEncoder::new(&mut bytes);
            for v in [0u8, 120, 240] {
                let img = image::RgbaImage::from_pixel(512, 512, image::Rgba([v, v, v, 255]));
                enc.encode_frame(image::Frame::new(img)).unwrap();
            }
        }
        // one frame is 1 MB of RGBA: 3 fit under 16 MB, not under 2
        assert_eq!(
            anim::decode_animated(&bytes, true, 16, usize::MAX)
                .unwrap()
                .frames
                .len(),
            3
        );
        let e = anim::decode_animated(&bytes, true, 2, usize::MAX)
            .map(|f| f.frames.len())
            .unwrap_err();
        assert!(
            e.to_string()
                .contains("3 frames of 512 x 512 need more than 2 MB"),
            "{e}"
        );
    }

    /// auditer e619fc5b (T-579): each frame of an animation fitted beside the others alone, not all of them.
    #[test]
    fn an_animation_that_does_not_fit_beside_the_others_waits_for_them() {
        use image::codecs::gif::GifEncoder;
        let mut bytes = Vec::new();
        {
            let mut enc = GifEncoder::new(&mut bytes);
            for v in [0u8, 120, 240] {
                let img = image::RgbaImage::from_pixel(512, 512, image::Rgba([v, v, v, 255]));
                enc.encode_frame(image::Frame::new(img)).unwrap();
            }
        }
        let (held, is_held) = std::sync::mpsc::channel();
        let (done, is_done) = std::sync::mpsc::channel();
        std::thread::scope(|s| {
            s.spawn(move || {
                let _other = crate::share::Scope::enter();
                crate::share::hold(3 << 20, u64::MAX);
                held.send(()).unwrap();
                is_done.recv().unwrap();
            });
            is_held.recv().unwrap();
            let picture = crate::share::Scope::enter();
            // the first frame takes the room there is, as a thumbnail's worker would have before
            crate::share::hold(1 << 20, u64::MAX);
            let beside = anim::frames_beside_others(&bytes, true, 4, usize::MAX).unwrap();
            assert!(beside.is_none());
            drop(picture);
            done.send(()).unwrap();
            let _picture = crate::share::Scope::enter();
            let all = anim::decode_animated(&bytes, true, 4, usize::MAX).unwrap();
            assert_eq!(all.frames.len(), 3);
        });
    }

    /// A red PNG of `w` x `h` and its `data:` form.
    fn red_png(w: u32, h: u32) -> (Vec<u8>, String) {
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 0, 0, 255]));
        let mut png = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let url = format!("data:image/png;base64,{}", base64(&png));
        (png, url)
    }

    fn base64(b: &[u8]) -> String {
        const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for c in b.chunks(3) {
            let n = u32::from(c[0]) << 16
                | u32::from(*c.get(1).unwrap_or(&0)) << 8
                | u32::from(*c.get(2).unwrap_or(&0));
            for i in 0..4 {
                out.push(if i <= c.len() {
                    A[(n >> (18 - 6 * i) & 63) as usize] as char
                } else {
                    '='
                });
            }
        }
        out
    }

    fn svg_with_image(href: &str) -> Vec<u8> {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="32" height="32"><image width="32" height="32" xlink:href="{href}"/></svg>"#
        )
        .into_bytes()
    }

    fn has_red(img: &DecodedImage) -> bool {
        img.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[0] > 200 && p[1] < 50 && p[3] > 200)
    }

    #[test]
    fn an_svg_reads_no_outside_file() {
        let dir = std::env::temp_dir().join(format!("blik-svg-href-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("red.png");
        std::fs::write(&png, red_png(32, 32).0).unwrap();
        let img = svg::decode_svg(&svg_with_image(png.to_str().unwrap()), 256).unwrap();
        crate::testutil::remove_tree(&dir);
        assert_eq!((img.width, img.height), (32, 32));
        assert!(!has_red(&img), "the SVG drew a file from outside");
    }

    #[test]
    fn an_svgs_embedded_picture_is_held_to_the_ceiling() {
        // 640 x 480 x 4 = 1.17 MB: over a 1 MB ceiling, under 2 MB
        let (_, url) = red_png(640, 480);
        let svg = svg_with_image(&url);
        assert!(!has_red(&svg::decode_svg(&svg, 1).unwrap()));
        assert!(has_red(&svg::decode_svg(&svg, 2).unwrap()));
    }

    /// T-377 (D-365): an embedded picture reaches resvg only as a PNG blik decoded and wrote, at the
    /// size blik read; a JPEG goes the same way; a stream blik cannot decode is drawn as nothing,
    /// whatever resvg's own parser would make of it (T-299's VP8L stream, which the image crate reads
    /// as 16142 x 0 and libwebp as 16142 x 16384).
    #[test]
    fn an_svgs_embedded_picture_reaches_resvg_as_blik_s_own_png() {
        let (png, url) = red_png(40, 30);
        let back = svg::as_png(&png, 64).expect("a red PNG");
        assert_eq!(header_size(&back), Some((40, 30)));
        assert_ne!(back, png, "blik's own PNG, not the original bytes");
        assert!(has_red(
            &svg::decode_svg(&svg_with_image(&url), 64).unwrap()
        ));
        let img = image::RgbImage::from_pixel(40, 30, image::Rgb([255, 0, 0]));
        let mut jpeg = Vec::new();
        img.write_to(
            &mut std::io::Cursor::new(&mut jpeg),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
        let back = svg::as_png(&jpeg, 64).expect("a JPEG");
        assert_eq!(&back[1..4], b"PNG");
        // what resvg is handed for an embedded JPEG: blik's PNG, never the JPEG for its own parser
        let opts = svg::options(64);
        let handed = (opts.image_href_resolver.resolve_data)(
            "image/jpeg",
            std::sync::Arc::new(jpeg.clone()),
            &resvg::usvg::Options::default(),
        );
        assert!(
            matches!(handed, Some(resvg::usvg::ImageKind::PNG(_))),
            "resvg got the original bytes"
        );
        let jpeg_url = format!("data:image/jpeg;base64,{}", base64(&jpeg));
        assert!(has_red(
            &svg::decode_svg(&svg_with_image(&jpeg_url), 64).unwrap()
        ));
        let mut webp = b"RIFF\x19\0\0\0WEBPVP8L\x0d\0\0\0".to_vec();
        webp.extend_from_slice(&[
            0x2f, 0x0d, 0xff, 0xff, 0x0f, 0x88, 0x88, 0x08, 0xff, 0xff, 0x0f, 0x3a, 0x19, 0x00,
        ]);
        assert!(svg::as_png(&webp, 64).is_none());
        let webp_url = format!("data:image/webp;base64,{}", base64(&webp));
        let drawn = svg::decode_svg(&svg_with_image(&webp_url), 64).unwrap();
        assert_eq!((drawn.width, drawn.height), (32, 32));
    }

    /// T-519: an `.svgz` draws as its SVG does; one that unpacks past the ceiling is refused at the
    /// ceiling, a gzip in a gzip is no SVG, and a gzip embedded in an SVG draws nothing.
    #[test]
    fn an_svgz_unpacks_up_to_a_limit() {
        use std::io::Write;
        let gz = |data: &[u8]| {
            let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            e.write_all(data).unwrap();
            e.finish().unwrap()
        };
        let red = br##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><rect width="32" height="32" fill="#ff0000"/></svg>"##;
        let drawn = svg::decode_svg(&gz(red), 64).unwrap();
        assert_eq!((drawn.width, drawn.height), (32, 32));
        assert!(has_red(&drawn));
        // 2 MB of spaces in a few KB, under a ceiling of 1 MB
        let mut long = red.to_vec();
        long.resize(2 * 1024 * 1024, b' ');
        let packed = gz(&long);
        assert!(packed.len() < 64 * 1024);
        let said = svg::decode_svg(&packed, 1).unwrap_err().to_string();
        assert!(said.contains("more than 1 MB"), "{said}");
        assert!(svg::decode_svg(&packed, 64).is_ok());
        assert_eq!(svg::text(&packed, long.len()).unwrap().len(), long.len());
        assert!(svg::text(&packed, long.len() - 1).is_err());
        assert!(svg::decode_svg(&gz(&gz(red)), 64).is_err());
        let inner = format!("data:image/svg+xml;base64,{}", base64(&gz(red)));
        let outer = svg::decode_svg(&svg_with_image(&inner), 64).unwrap();
        assert!(!has_red(&outer));
    }

    /// D-447: a pattern that asks for 160 GB is an error, not the end of the program; an SVG inside an
    /// SVG is held to the same limits and draws nothing past them.
    #[test]
    fn an_svg_that_costs_too_much_is_refused() {
        let svg = |inside: &str| {
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32">{inside}</svg>"##
            )
        };
        let wall = |side: u32| {
            svg(&format!(
                r##"<pattern id="p" width="{side}" height="{side}" patternUnits="userSpaceOnUse"><rect width="{side}" height="{side}" fill="#ff0000"/></pattern><rect width="32" height="32" fill="url(#p)"/>"##
            ))
        };
        assert!(has_red(&svg::decode_svg(wall(100).as_bytes(), 64).unwrap()));
        let said = svg::decode_svg(wall(200_000).as_bytes(), 2048).unwrap_err();
        assert!(said.to_string().contains("patterns and layers"), "{said}");
        let line = "h1v1".repeat(3000);
        let arrows = format!(
            r##"<marker id="m"><path d="{line}"/></marker><path marker-mid="url(#m)" d="M0 0{line}"/>"##
        );
        let red = r##"<rect width="32" height="32" fill="#ff0000"/>"##;
        assert!(svg::decode_svg(svg(&arrows).as_bytes(), 64).is_err());
        for (inside, drawn) in [(svg(red), true), (svg(&format!("{arrows}{red}")), false)] {
            let url = format!("data:image/svg+xml;base64,{}", base64(inside.as_bytes()));
            let outer = svg::decode_svg(&svg_with_image(&url), 64).unwrap();
            assert_eq!(has_red(&outer), drawn);
        }
    }

    /// T-420 (auditer 93fe081abbe22237): an SVG's embedded pictures share one ceiling. Two
    /// 400 x 400 pictures (625 KiB of RGBA each) under a 1 MiB ceiling: the first is handed to
    /// resvg, the second draws nothing; a fresh tree starts its own sum.
    #[test]
    fn an_svgs_embedded_pictures_share_one_ceiling() {
        let (png, _) = red_png(400, 400);
        let resolve = |opts: &resvg::usvg::Options| {
            (opts.image_href_resolver.resolve_data)(
                "image/png",
                std::sync::Arc::new(png.clone()),
                &resvg::usvg::Options::default(),
            )
        };
        let opts = svg::options(1);
        assert!(matches!(
            resolve(&opts),
            Some(resvg::usvg::ImageKind::PNG(_))
        ));
        assert!(
            resolve(&opts).is_none(),
            "the second picture passed the sum"
        );
        let fresh = svg::options(1);
        assert!(matches!(
            resolve(&fresh),
            Some(resvg::usvg::ImageKind::PNG(_))
        ));
    }

    /// T-299: the fuzzer's 13-byte VP8L stream in a RIFF container. The image crate's parser reads
    /// 16142 x 0 (no pixels, so its size passed the check), libwebp 16142 x 16384 (1008 MB of
    /// RGBA): the decode is refused by the ceiling with the limit named, before anything is
    /// allocated (0.6.101 allocated it).
    #[cfg(feature = "libwebp")]
    #[test]
    fn a_webp_the_two_parsers_size_apart_is_held_to_the_ceiling_by_the_larger() {
        let mut b = b"RIFF\x19\0\0\0WEBPVP8L\x0d\0\0\0".to_vec();
        b.extend_from_slice(&[
            0x2f, 0x0d, 0xff, 0xff, 0x0f, 0x88, 0x88, 0x08, 0xff, 0xff, 0x0f, 0x3a, 0x19, 0x00,
        ]);
        assert_eq!(
            header_size(&b),
            Some((16142, 0)),
            "the image crate's reading"
        );
        assert_eq!(crate::webp::still_size(&b), Some((16142, 16384)));
        let e = decode_dispatch(Some("webp"), &b, 256, usize::MAX)
            .map(|f| f.frames.len())
            .unwrap_err();
        assert!(e.to_string().contains("over the 256 MB limit"), "{e}");
    }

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

    /// A 1100 x 1000 RGB picture in `format`: 4.2 MiB as RGBA, over a 4 MiB ceiling and under 8.
    fn encoded(format: image::ImageFormat) -> Vec<u8> {
        let img = image::RgbImage::from_fn(1100, 1000, |x, y| image::Rgb([x as u8, y as u8, 7]));
        let mut out = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut out), format)
            .unwrap();
        out
    }

    #[test]
    fn decode_ceiling_refuses_from_the_header_and_names_the_key() {
        for (format, ext) in [
            (image::ImageFormat::Png, "png"),
            (image::ImageFormat::Jpeg, "jpg"),
        ] {
            let bytes = encoded(format);
            let err = decode_dispatch(Some(ext), &bytes, 4, usize::MAX)
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "decode error: 1100 x 1000 needs 5 MB decoded, over the 4 MB limit ([perf] decode_max_mb)",
                "{ext}"
            );
            let ok = decode_dispatch(Some(ext), &bytes, 8, usize::MAX).unwrap();
            let img = &ok.frames[0].image;
            assert_eq!((img.width, img.height), (1100, 1000), "{ext}");
        }
    }

    #[test]
    fn image_crate_allocates_up_to_the_ceiling_not_its_own_default() {
        let bytes = encoded(image::ImageFormat::Png);
        // 1 MiB: the image crate's own limit trips (3.1 MiB of RGB), proving it follows blik's value.
        let err = decode_image_crate(&bytes, 1).unwrap_err().to_string();
        assert!(err.contains("Memory limit exceeded"), "{err}");
        assert_eq!(
            decode_image_crate(&bytes, 8).unwrap().rgba.len(),
            1100 * 1000 * 4
        );
        assert_eq!(
            limits_for(crate::config::DEFAULT_DECODE_MAX_MB).max_alloc,
            Some(2048 * 1024 * 1024)
        );
    }

    #[test]
    fn widen_rgb_in_place_matches_a_plain_copy() {
        // 0..=4 cover the one-by-one front; 21 = 3 x 7; 4099 runs many quarters
        for n in [0usize, 1, 2, 3, 4, 5, 21, 1000, 4099] {
            let rgb: Vec<u8> = (0..n * 3).map(|i| (i * 7 % 251) as u8).collect();
            let want: Vec<u8> = rgb
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect();
            // the tail holds a pattern no pixel has, so a byte left unwritten shows
            let mut buf = rgb.clone();
            buf.resize(n * 4, 0xAA);
            widen_rgb_in_place(&mut buf);
            assert_eq!(buf, want, "{n} pixels");
        }
    }

    #[test]
    fn decode_into_one_buffer_equals_the_image_crates_rgba_for_every_png_kind() {
        use image::{DynamicImage, ImageBuffer};
        let (w, h) = (13u32, 7u32);
        let v8 = |x: u32, y: u32, c: u32| ((x * 31 + y * 17 + c * 89) % 256) as u8;
        let v16 = |x: u32, y: u32, c: u32| ((x * 4099 + y * 257 + c * 7919) % 65536) as u16;
        let kinds = [
            (
                "rgb8",
                DynamicImage::ImageRgb8(ImageBuffer::from_fn(w, h, |x, y| {
                    image::Rgb([v8(x, y, 0), v8(x, y, 1), v8(x, y, 2)])
                })),
            ),
            (
                "rgba8",
                DynamicImage::ImageRgba8(ImageBuffer::from_fn(w, h, |x, y| {
                    image::Rgba([v8(x, y, 0), v8(x, y, 1), v8(x, y, 2), v8(x, y, 3)])
                })),
            ),
            (
                "l8",
                DynamicImage::ImageLuma8(ImageBuffer::from_fn(w, h, |x, y| {
                    image::Luma([v8(x, y, 0)])
                })),
            ),
            (
                "la8",
                DynamicImage::ImageLumaA8(ImageBuffer::from_fn(w, h, |x, y| {
                    image::LumaA([v8(x, y, 0), v8(x, y, 3)])
                })),
            ),
            (
                "rgb16",
                DynamicImage::ImageRgb16(ImageBuffer::from_fn(w, h, |x, y| {
                    image::Rgb([v16(x, y, 0), v16(x, y, 1), v16(x, y, 2)])
                })),
            ),
            (
                "rgba16",
                DynamicImage::ImageRgba16(ImageBuffer::from_fn(w, h, |x, y| {
                    image::Rgba([v16(x, y, 0), v16(x, y, 1), v16(x, y, 2), v16(x, y, 3)])
                })),
            ),
        ];
        for (name, img) in kinds {
            let mut png = std::io::Cursor::new(Vec::new());
            img.write_to(&mut png, image::ImageFormat::Png).unwrap();
            let png = png.into_inner();
            let got = decode_image_crate(&png, 64).unwrap();
            let want = image::load_from_memory(&png).unwrap().to_rgba8();
            assert_eq!((got.width, got.height), (w, h), "{name}");
            assert_eq!(got.rgba, want.into_raw(), "{name}");
        }
    }

    #[test]
    fn frame_delay_clamps_to_u16_and_is_as_in_a_browser() {
        assert_eq!(anim::frame_delay_ms(1000, 10), 100);
        assert_eq!(
            anim::frame_delay_ms(100, 0),
            100,
            "zero denominator -> 100 ms"
        );
        assert_eq!(anim::frame_delay_ms(0, 1), 100, "no delay");
        assert_eq!(anim::frame_delay_ms(10, 1), 100, "the least a GIF can say");
        assert_eq!(anim::frame_delay_ms(20, 1), 20);
        assert_eq!(anim::frame_delay_ms(16, 1), 16, "a WebP at 60 a second");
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

    fn rgba8(width: u32, height: u32, stride: usize) -> PlaneGeometry {
        PlaneGeometry {
            width,
            height,
            stride,
            storage_bits: 32,
            range_bits: 8,
        }
    }

    #[test]
    fn rgba8_plane_copy_drops_row_padding() {
        // 2x2 pixels, stride 12 (4 padding bytes per row).
        let mut data = vec![0u8; 24];
        data[..8].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        data[12..20].copy_from_slice(&[9, 10, 11, 12, 13, 14, 15, 16]);
        let img = copy_rgba8_plane("t", rgba8(2, 2, 12), &data).unwrap();
        assert_eq!((img.width, img.height), (2, 2));
        assert_eq!(img.rgba, (1..=16).collect::<Vec<u8>>());
    }

    #[test]
    fn rgba8_plane_accepts_what_libheif_reports() {
        // libheif-rs 1.1 on libheif 1.23 reports storage 32 + 8 bits per channel for an RGBA8
        // plane; v0.4.2-v0.6.0 compared the per-channel 8 against 32 and refused every file.
        let data = vec![0u8; 16 * 12 * 4];
        assert!(copy_rgba8_plane("t", rgba8(16, 12, 64), &data).is_ok());
    }

    #[test]
    fn rgba8_plane_refuses_bad_geometry() {
        let data = vec![0u8; 16 * 12 * 4];
        let bad = [
            rgba8(16, 12, 60), // stride shorter than a row
            rgba8(16, 13, 64), // buffer shorter than the last row's end
            rgba8(0, 12, 64),  // empty width
            PlaneGeometry {
                storage_bits: 64,
                range_bits: 16,
                ..rgba8(16, 12, 64)
            }, // HDR plane
            PlaneGeometry {
                storage_bits: 24,
                ..rgba8(16, 12, 64)
            }, // RGB, no alpha
        ];
        for g in bad {
            let what = format!("{}x{} stride {}", g.width, g.height, g.stride);
            assert!(copy_rgba8_plane("t", g, &data).is_err(), "{what}");
        }
    }

    /// Synthetic fixtures (testdata/), 16x12: left half red, right half opaque blue. Made with
    /// `magick -size 16x12 xc:'rgba(200,40,40,0.5)' -fill 'rgba(40,40,200,1)' -draw
    /// 'rectangle 8,0 15,11' a.png` + `avifenc -s 10 -y 444 -r full -q 100 a.png
    /// yuv444-alpha.avif`; the opaque PNG + `-y 420 -r full -q 90` for yuv420.avif. They
    /// mirror the two groups of the owner's T-001 report (YUV444 + alpha, YUV420).
    #[cfg(any(feature = "heif", feature = "jxl"))]
    fn decode_fixture(name: &str) -> DecodedImage {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("testdata")
            .join(name);
        let src = Source::File(path);
        let frames = decode(&src).unwrap_or_else(|e| panic!("{name}: {e}"));
        frames.frames.into_iter().next().unwrap().image
    }

    #[cfg(feature = "heif")]
    fn pixel(img: &DecodedImage, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * img.width + x) * 4) as usize;
        img.rgba[i..i + 4].try_into().unwrap()
    }

    #[cfg(feature = "heif")]
    fn near(got: [u8; 4], want: [u8; 4]) -> bool {
        got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 12)
    }

    /// `grid-64.heic`: 200 x 130, a gradient under an 8 px checker, cut into a 4 x 3 grid of 64 px
    /// tiles that overhang the right and bottom edges (`heif-enc --cut-tiles 64 -q 90`). The tile
    /// path must give the whole-picture path's bytes exactly (D-051, T-148).
    /// `grid-alpha-64.heic`: the same picture with a top-to-bottom alpha ramp (255 to 30), an alpha
    /// grid beside the colour grid.
    #[cfg(feature = "heif")]
    #[test]
    fn grid_heic_tile_by_tile_equals_the_whole_picture() {
        for (name, corner_alpha) in [("grid-64.heic", 255), ("grid-alpha-64.heic", 30)] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("testdata")
                .join(name);
            let bytes = std::fs::read(path).unwrap();
            let tiled = crate::heif_tiles::decode(&bytes, 64)
                .unwrap()
                .unwrap_or_else(|| panic!("{name}: a 4 x 3 grid takes the tile path"));
            let whole = heif::decode_heif_whole(&bytes, 64).unwrap();
            assert_eq!((tiled.width, tiled.height), (200, 130), "{name}");
            assert_eq!((whole.width, whole.height), (200, 130), "{name}");
            assert!(
                tiled.rgba == whole.rgba,
                "{name}: tile path differs from the whole picture"
            );
            // the edges past the last full tile are written, not left zero
            let a = pixel(&tiled, 199, 129)[3];
            assert!(a.abs_diff(corner_alpha) <= 12, "{name}: corner alpha {a}");
        }
        // a one-tile AVIF is left to the whole-picture path
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/yuv420.avif");
        assert!(crate::heif_tiles::decode(&std::fs::read(path).unwrap(), 64)
            .unwrap()
            .is_none());
        // the ceiling is checked before the buffer: 200 x 130 x 4 = 104000 bytes > 0 MB
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/grid-64.heic");
        assert!(crate::heif_tiles::decode(&std::fs::read(path).unwrap(), 0).is_err());
    }

    /// T-316: T-295's fuzzer made a grid whose own output size is 0 wide (its picture item still
    /// says 200 x 130); the tile path cut the empty buffer into bands of 0 bytes and panicked. It is
    /// left to the whole-picture path, and the open's error is libheif's, not "the decoder crashed".
    #[cfg(feature = "heif")]
    #[test]
    fn a_grid_zero_wide_is_not_tiled() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("testdata/fuzz-grid-zero-width.heic");
        let bytes = std::fs::read(path).unwrap();
        assert!(crate::heif_tiles::decode(&bytes, 64).unwrap().is_none());
        if let Err(e) = decode_bytes(Some("heic"), &bytes) {
            assert!(!e.to_string().contains("crashed"), "{e}");
        }
    }

    #[cfg(feature = "heif")]
    #[test]
    fn avif_yuv444_alpha_decodes() {
        let img = decode_fixture("yuv444-alpha.avif");
        assert_eq!((img.width, img.height), (16, 12));
        let (left, right) = (pixel(&img, 2, 6), pixel(&img, 13, 6));
        assert!(near(left, [200, 40, 40, 128]), "left {left:?}");
        assert!(near(right, [40, 40, 200, 255]), "right {right:?}");
    }

    #[cfg(feature = "heif")]
    #[test]
    fn avif_yuv420_decodes() {
        let img = decode_fixture("yuv420.avif");
        assert_eq!((img.width, img.height), (16, 12));
        let (left, right) = (pixel(&img, 2, 6), pixel(&img, 13, 6));
        assert!(near(left, [200, 40, 40, 255]), "left {left:?}");
        assert!(near(right, [40, 40, 200, 255]), "right {right:?}");
    }

    #[test]
    fn a_cut_off_jpeg_decodes_with_a_damage_note() {
        // big enough that zune-jpeg pads a cut instead of erroring (as on the 6 MP files of S12)
        let (w, h) = (1024u32, 768u32);
        let img = DecodedImage {
            width: w,
            height: h,
            rgba: (0..w * h)
                .flat_map(|i| [(i % w) as u8, (i / w) as u8, ((i % w) ^ (i / w)) as u8, 255])
                .collect(),
        };
        let s = crate::encode::Settings {
            quality: 85,
            avif_speed: 10,
            webp_lossless: false,
        };
        let jpeg = crate::encode::encode(&img, crate::encode::Format::Jpeg, s, None)
            .unwrap()
            .bytes;
        assert_eq!(decode_bytes(Some("jpg"), &jpeg).unwrap().damage, None);
        // the view decoder pads the missing half; the note says so
        let cut = decode_bytes(Some("jpg"), &jpeg[..jpeg.len() * 9 / 10]).unwrap();
        assert_eq!(cut.frames[0].image.width, w);
        assert!(cut.damage.unwrap().contains("cut off"));
    }

    /// T-081 (DESIGN 19): the viewer's JPEG decode through libjpeg-turbo gives what zune-jpeg gave -
    /// the same size and nearly the same pixels (the two decoders' IDCT and chroma upsampling differ
    /// by a few levels at colour edges), and the EXIF orientation is still applied.
    #[cfg(feature = "turbo")]
    #[test]
    fn the_turbo_jpeg_decode_matches_zune_jpeg() {
        let (w, h) = (96u32, 64u32);
        let img = DecodedImage {
            width: w,
            height: h,
            rgba: (0..w * h)
                .flat_map(|i| {
                    let (x, y) = (i % w, i / w);
                    [(x * 2) as u8, (y * 3) as u8, ((x ^ y) * 4) as u8, 255]
                })
                .collect(),
        };
        let s = crate::encode::Settings {
            quality: 90,
            avif_speed: 10,
            webp_lossless: false,
        };
        let jpeg = crate::encode::encode(&img, crate::encode::Format::Jpeg, s, None)
            .unwrap()
            .bytes;
        let turbo = crate::jpeg_thumb::full(&jpeg).expect("libjpeg-turbo reads its own JPEG");
        let zune = ImageDecoder.decode_bytes(&jpeg).unwrap();
        assert_eq!((turbo.width, turbo.height), (zune.width, zune.height));
        let diffs: Vec<u8> = turbo
            .rgba
            .iter()
            .zip(&zune.rgba)
            .map(|(a, b)| a.abs_diff(*b))
            .collect();
        let mean = diffs.iter().map(|&d| f64::from(d)).sum::<f64>() / diffs.len() as f64;
        let max = diffs.iter().copied().max().unwrap_or(0);
        eprintln!("turbo vs zune-jpeg: mean {mean:.3}, max {max} levels");
        // measured 2026-10-13: mean 0.32, max 3 levels (DESIGN 19 had hoped for 2)
        assert!(mean < 1.0 && max <= 4, "mean {mean:.2}, max {max}");
        // the viewer's path (decode_bytes) is the turbo one, orientation and all
        let viewed = decode_bytes(Some("jpg"), &jpeg).unwrap();
        assert_eq!(viewed.frames[0].image.rgba, turbo.rgba);
        // not a JPEG: no turbo decode, the caller takes the image crate's path
        assert!(crate::jpeg_thumb::full(b"\x89PNG\r\n\x1a\n").is_none());
    }

    #[cfg(all(feature = "turbo", feature = "jxl"))]
    #[test]
    fn the_turbo_jpeg_decode_keeps_the_exif_orientation() {
        // jxl-rot6.jpg: 32x24 stored, EXIF orientation 6 -> shown 24x32
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/jxl-rot6.jpg");
        let bytes = std::fs::read(path).unwrap();
        let stored = crate::jpeg_thumb::full(&bytes).unwrap();
        assert_eq!((stored.width, stored.height), (32, 24));
        let shown = &decode_bytes(Some("jpg"), &bytes).unwrap().frames[0].image;
        assert_eq!((shown.width, shown.height), (24, 32));
    }

    #[test]
    fn the_bytes_decide_not_the_name() {
        let img = DecodedImage {
            width: 4,
            height: 3,
            rgba: vec![200; 4 * 3 * 4],
        };
        let s = crate::encode::Settings {
            quality: 90,
            avif_speed: 10,
            webp_lossless: false,
        };
        let jpeg = crate::encode::encode(&img, crate::encode::Format::Jpeg, s, None)
            .unwrap()
            .bytes;
        let png = crate::encode::encode(&img, crate::encode::Format::Png, s, None)
            .unwrap()
            .bytes;
        for (ext, bytes) in [
            ("heic", &jpeg),
            ("svg", &jpeg),
            ("jpg", &png),
            ("avif", &png),
        ] {
            let f = decode_bytes(Some(ext), bytes).unwrap_or_else(|e| panic!(".{ext}: {e}"));
            assert_eq!(
                (f.frames[0].image.width, f.frames[0].image.height),
                (4, 3),
                ".{ext}"
            );
        }
        assert!(
            !is_vector(Some("svg"), &jpeg),
            "a JPEG named .svg is not a vector"
        );
    }

    #[test]
    fn svg_renders_without_the_text_stack() {
        // resvg is built without `text` (D-087): shapes render, a <text> element is dropped -
        // as before, when no fonts were ever loaded into it.
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="30">
            <rect width="40" height="30" fill="red"/><text x="2" y="20">hi</text></svg>"#;
        let f = decode_bytes(Some("svg"), svg).unwrap();
        let img = &f.frames[0].image;
        assert_eq!((img.width, img.height), (40, 30));
        let mid = ((15 * 40 + 20) * 4) as usize;
        assert_eq!(&img.rgba[mid..mid + 4], &[255, 0, 0, 255]);
        assert!(is_vector(Some("svg"), svg));
    }

    /// JPEG XL fixtures (testdata/jxl-*), 32x24, made with libjxl 0.12's cjxl from ImageMagick
    /// PNGs: `jxl-src.png` = a 4-corner colour blend (`-sparse-color bilinear '0,0 red 31,0 blue
    /// 0,23 lime 31,23 white'`); `-d 0` -> jxl-lossless.jxl, `-d 0 --container=1` ->
    /// jxl-container.jxl, `-d 1` -> jxl-lossy.jxl; the same blend with alpha i/w -> jxl-rgba.*;
    /// a 16-bit grey gradient -> jxl-deep.*; jxl-rot6.jpg (EXIF Orientation 6) through
    /// `--lossless_jpeg=1` -> jxl-rot6.jxl (header orientation 6).
    #[cfg(feature = "jxl")]
    fn max_diff(a: &DecodedImage, b: &DecodedImage) -> u8 {
        assert_eq!((a.width, a.height), (b.width, b.height));
        a.rgba
            .iter()
            .zip(&b.rgba)
            .map(|(x, y)| x.abs_diff(*y))
            .max()
            .unwrap_or(0)
    }

    #[cfg(feature = "jxl")]
    #[test]
    fn lossless_jxl_decodes_to_the_pngs_pixels() {
        let png = decode_fixture("jxl-src.png");
        for name in ["jxl-lossless.jxl", "jxl-container.jxl"] {
            assert_eq!(max_diff(&decode_fixture(name), &png), 0, "{name}");
        }
        let rgba = decode_fixture("jxl-rgba.png");
        assert_eq!(
            max_diff(&decode_fixture("jxl-rgba.jxl"), &rgba),
            0,
            "alpha kept"
        );
        // 16 bits per channel reach blik as 8. The PNG path rounds v / 257; libjxl (T-105) rounds
        // its own way, 1 level off at most (jxl-oxide, until T-105, matched exactly).
        let deep = decode_fixture("jxl-deep.png");
        let d = max_diff(&decode_fixture("jxl-deep.jxl"), &deep);
        assert!(d <= 1, "16-bit: {d}");
    }

    #[cfg(feature = "jxl")]
    #[test]
    fn lossy_and_oriented_jxl_decode_upright() {
        let png = decode_fixture("jxl-src.png");
        let lossy = decode_fixture("jxl-lossy.jxl");
        assert!(max_diff(&lossy, &png) <= 24, "{}", max_diff(&lossy, &png));
        // header orientation 6: stored 32x24, shown 24x32 like the oriented JPEG it came from
        let jxl = decode_fixture("jxl-rot6.jxl");
        let jpeg = decode_fixture("jxl-rot6.jpg");
        assert_eq!((jxl.width, jxl.height), (24, 32));
        assert!(max_diff(&jxl, &jpeg) <= 8, "{}", max_diff(&jxl, &jpeg));
    }

    /// testdata/jxl-big-solid.jxl: 4096 x 4096 of one grey (7 KB), made with libjxl 0.12's cjxl from a
    /// vips picture: `vips black s.v 4096 4096 --bands 3; vips linear s.v s.png 1 96 --uchar;
    /// cjxl s.png jxl-big-solid.jxl -d 0 -e 7`.
    #[cfg(feature = "jxl")]
    #[test]
    fn jxl_over_the_ceiling_is_refused_from_its_basic_info() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
        let bytes = std::fs::read(dir.join("jxl-big-solid.jxl")).unwrap();
        // 64 MiB of RGBA against a 16 MB ceiling: refused at the header, the ceiling's own line (T-149)
        let err = decode_dispatch(Some("jxl"), &bytes, 16, usize::MAX)
            .unwrap_err()
            .to_string();
        assert_eq!(
            err,
            "decode error: 4096 x 4096 needs 64 MB decoded, over the 16 MB limit ([perf] decode_max_mb)"
        );
        // it has room for its pixels there, and libjxl none for its own copy: three times as much without loss (T-566)
        let err = decode_dispatch(Some("jxl"), &bytes, 64, usize::MAX)
            .unwrap_err()
            .to_string();
        assert_eq!(
            err,
            "decode error: jxl: libjxl needs more than the 64 MB limit ([perf] decode_max_mb)"
        );
        let ok = decode_dispatch(Some("jxl"), &bytes, 256, usize::MAX).unwrap();
        let img = &ok.frames[0].image;
        assert_eq!((img.width, img.height), (4096, 4096));
        assert_eq!(img.rgba.len(), 4096 * 4096 * 4);
        assert_eq!(&img.rgba[..4], &[96, 96, 96, 255]);
        assert_eq!(&img.rgba[img.rgba.len() - 4..], &[96, 96, 96, 255]);
    }

    #[cfg(feature = "jxl")]
    #[test]
    fn jxl_is_found_by_its_bytes() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
        for name in ["jxl-lossless.jxl", "jxl-container.jxl"] {
            let bytes = std::fs::read(dir.join(name)).unwrap();
            assert!(looks_like_jxl(&bytes), "{name}");
            let f = decode_bytes(Some("png"), &bytes).expect("a .jxl named .png still opens");
            assert_eq!(f.frames[0].image.width, 32);
            assert_eq!(
                crate::check::check_bytes(Some("jxl"), &bytes).1,
                crate::check::Verdict::Ok
            );
            let cut = &bytes[..bytes.len() / 2];
            assert!(
                matches!(
                    crate::check::check_bytes(Some("jxl"), cut).1,
                    crate::check::Verdict::Damaged(_)
                ),
                "{name} cut in half"
            );
        }
        assert_eq!(crate::clipboard::mime_of(&[0xFF, 0x0A, 0]), "image/jxl");
    }

    #[test]
    fn a_video_opened_as_a_picture_is_called_one() {
        let of = |ext| {
            decode_bytes(Some(ext), b"no film at all")
                .unwrap_err()
                .to_string()
        };
        assert!(of("mp4").contains(NOTE_VIDEO));
        assert!(!of("png").contains(NOTE_VIDEO));
    }

    #[cfg(not(feature = "jxl"))]
    #[test]
    fn jxl_without_the_feature_says_so() {
        let e = decode_bytes(Some("jxl"), &[0xFF, 0x0A, 0, 0]).unwrap_err();
        assert!(e.to_string().contains("not compiled in"), "{e}");
    }

    #[test]
    fn a_panicking_decoder_becomes_an_error() {
        let r: Result<(), DecodeError> = guarded(|| panic!("index out of bounds"));
        match r {
            Err(DecodeError::Format(m)) => assert!(
                m.contains("crashed") && m.contains("index out of bounds"),
                "{m}"
            ),
            other => panic!("{other:?}"),
        }
        let ok: Result<u8, DecodeError> = guarded(|| Ok(7));
        assert_eq!(ok.unwrap(), 7);
    }

    #[test]
    fn a_thumbnail_decodes_an_animations_first_frame_alone() {
        use image::codecs::gif::GifEncoder;
        let mut gif = Vec::new();
        {
            let mut enc = GifEncoder::new(&mut gif);
            for shade in [10u8, 200] {
                let px =
                    image::RgbaImage::from_pixel(16, 16, image::Rgba([shade, shade, shade, 255]));
                enc.encode_frame(image::Frame::new(px)).unwrap();
            }
        }
        assert_eq!(decode_bytes(Some("gif"), &gif).unwrap().frames.len(), 2);
        assert_eq!(decode_up_to(Some("gif"), &gif, 1).unwrap().frames.len(), 1);
        assert_eq!(decode_first(Some("gif"), &gif).unwrap().rgba[0], 10);
    }
}
