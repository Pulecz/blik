//! Encoders for the batch commands (v0.7, D-064, D-069): an upright RGBA raster in, file bytes out, in
//! jpeg / png / webp (lossless) / avif, carrying the source's metadata as far as the target format can.
//! What a target cannot hold is NAMED in [`Encoded::lost`] so the caller can count it - a silent drop
//! would break the "keep all metadata" default (D-067).
//!
//! JPEG goes through libjpeg-turbo when the `turbo` feature is on (4:2:0, optimized Huffman tables),
//! else through the `image` crate's pure-Rust encoder. AVIF uses the ravif encoder the `image` crate
//! already links (RESEARCH_batch-uses.md finding 2).

use std::io::Cursor;

use image::{ExtendedColorType, ImageEncoder};

use crate::{jpeg_meta, DecodedImage};

/// An output format of the batch commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
    /// Lossless WebP (lossy WebP needs libwebp - T-039).
    Webp,
    Avif,
}

impl Format {
    /// The file extension written for this format.
    pub fn ext(self) -> &'static str {
        match self {
            Format::Jpeg => "jpg",
            Format::Png => "png",
            Format::Webp => "webp",
            Format::Avif => "avif",
        }
    }

    /// Whether `--quality` / `--max-size` mean anything for this format.
    pub fn is_lossy(self) -> bool {
        matches!(self, Format::Jpeg | Format::Avif)
    }
}

/// The GUI convert chooser (alt+x, D-070): its keys and the line that explains them.
pub const CHOOSER_HINT: &str = "convert to:  j jpeg   p png   w webp   a avif   (Esc cancels)";

/// The format a chooser key picks (`j` / `p` / `w` / `a`), or `None` for any other key.
pub fn chooser_format(key: char) -> Option<Format> {
    match key {
        'j' => Some(Format::Jpeg),
        'p' => Some(Format::Png),
        'w' => Some(Format::Webp),
        'a' => Some(Format::Avif),
        _ => None,
    }
}

impl std::str::FromStr for Format {
    type Err = String;
    fn from_str(s: &str) -> Result<Format, String> {
        match s.to_ascii_lowercase().as_str() {
            "jpeg" | "jpg" => Ok(Format::Jpeg),
            "png" => Ok(Format::Png),
            "webp" => Ok(Format::Webp),
            "avif" => Ok(Format::Avif),
            other => Err(format!(
                "unknown format '{other}' (jpeg | png | webp | avif)"
            )),
        }
    }
}

/// The metadata of a source file, as the encoders take it.
#[derive(Debug, Clone, Default)]
pub struct Meta {
    /// The EXIF TIFF body (no `Exif\0\0` prefix).
    pub exif: Option<Vec<u8>>,
    /// The ICC profile.
    pub icc: Option<Vec<u8>>,
    /// A JPEG source's APPn / COM segments verbatim - a JPEG target takes them all (XMP, IPTC, ...).
    pub jpeg_segments: Option<Vec<u8>>,
    /// Metadata beyond EXIF + ICC that only a JPEG target can carry (XMP, IPTC, comments, ...).
    pub other: bool,
}

impl Meta {
    /// Read the metadata of a source file from its bytes. JPEG is walked segment by segment; PNG / WebP /
    /// TIFF go through the `image` decoders. Anything else (HEIF, GIF, BMP) yields an empty `Meta` with
    /// `other` set when the format may hold metadata blik does not read, so the loss is counted.
    pub fn read(bytes: &[u8]) -> Meta {
        if bytes.starts_with(&[0xFF, 0xD8]) {
            let segments = jpeg_meta::metadata_segments(bytes);
            return Meta {
                exif: jpeg_meta::exif_tiff(bytes),
                icc: jpeg_meta::icc(bytes),
                jpeg_segments: (!segments.is_empty()).then_some(segments),
                other: jpeg_meta::has_other_metadata(bytes),
            };
        }
        let Ok(reader) = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format() else {
            return Meta::default();
        };
        match reader.format() {
            Some(image::ImageFormat::Png | image::ImageFormat::WebP | image::ImageFormat::Tiff) => {
                match reader.into_decoder() {
                    Ok(mut d) => {
                        use image::ImageDecoder;
                        Meta {
                            exif: d.exif_metadata().ok().flatten(),
                            icc: d.icc_profile().ok().flatten(),
                            jpeg_segments: None,
                            other: false,
                        }
                    }
                    Err(_) => Meta::default(),
                }
            }
            Some(image::ImageFormat::Gif | image::ImageFormat::Bmp) => Meta::default(),
            // HEIF / AVIF and the rest: blik does not read their metadata yet.
            _ => Meta {
                other: true,
                ..Meta::default()
            },
        }
    }
}

/// Encoder settings.
#[derive(Debug, Clone, Copy)]
pub struct Settings {
    /// 1-100, JPEG and AVIF.
    pub quality: u8,
    /// 1 (slowest, smallest) - 10 (fastest), AVIF only.
    pub avif_speed: u8,
}

/// An encoded file and the metadata kinds it could not carry ("ICC", "XMP/IPTC/comments", ...).
#[derive(Debug)]
pub struct Encoded {
    pub bytes: Vec<u8>,
    pub lost: Vec<&'static str>,
}

/// Encode `img` (upright, straight RGBA) as `format`, with `meta` when given. The EXIF Orientation of
/// the carried metadata is reset to 1: the pixels are already upright.
pub fn encode(
    img: &DecodedImage,
    format: Format,
    settings: Settings,
    meta: Option<&Meta>,
) -> Result<Encoded, String> {
    let quality = settings.quality.clamp(1, 100);
    let mut lost = Vec::new();
    // EXIF for the non-JPEG targets, orientation reset (a TIFF without the tag is carried as is).
    let exif = meta.and_then(|m| m.exif.clone()).map(|mut t| {
        let _ = jpeg_meta::patch_tiff_orientation(&mut t, 1);
        t
    });
    let icc = meta.and_then(|m| m.icc.clone());
    if format != Format::Jpeg && meta.is_some_and(|m| m.other) {
        lost.push("XMP/IPTC/comments");
    }
    let opaque = img.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
    let mut bytes = Vec::new();
    match format {
        Format::Jpeg => {
            let rgb = flatten_on_white(img);
            bytes = jpeg_rgb(&rgb, img.width, img.height, quality)?;
            if let Some(m) = meta {
                let carried = match &m.jpeg_segments {
                    Some(segs) => segs.clone(),
                    None => {
                        let mut s = Vec::new();
                        if let Some(t) = &exif {
                            match jpeg_meta::exif_segment(t) {
                                Some(seg) => s.extend(seg),
                                None => lost.push("EXIF (too large for one JPEG segment)"),
                            }
                        }
                        if let Some(p) = &icc {
                            match jpeg_meta::icc_segments(p) {
                                Some(seg) => s.extend(seg),
                                None => lost.push("ICC (too large)"),
                            }
                        }
                        s
                    }
                };
                if !carried.is_empty() {
                    jpeg_meta::splice_after_app0(&mut bytes, &carried);
                    // No Exif APP1 is fine; a malformed one that cannot be patched is not.
                    if jpeg_meta::exif_tiff(&bytes).is_some() {
                        jpeg_meta::patch_exif_orientation(&mut bytes, 1).or_else(|e| {
                            if e.contains("no Orientation entry") {
                                Ok(())
                            } else {
                                Err(format!("EXIF orientation reset failed: {e}"))
                            }
                        })?;
                    }
                }
            }
        }
        Format::Png => {
            let mut enc = image::codecs::png::PngEncoder::new(&mut bytes);
            if let Some(p) = icc {
                enc.set_icc_profile(p)
                    .map_err(|e| format!("PNG ICC: {e}"))?;
            }
            if let Some(t) = exif {
                enc.set_exif_metadata(t)
                    .map_err(|e| format!("PNG EXIF: {e}"))?;
            }
            write_pixels(enc, img, opaque).map_err(|e| format!("encode PNG: {e}"))?;
        }
        Format::Webp => {
            let mut enc = image::codecs::webp::WebPEncoder::new_lossless(&mut bytes);
            if let Some(p) = icc {
                enc.set_icc_profile(p)
                    .map_err(|e| format!("WebP ICC: {e}"))?;
            }
            if let Some(t) = exif {
                enc.set_exif_metadata(t)
                    .map_err(|e| format!("WebP EXIF: {e}"))?;
            }
            write_pixels(enc, img, opaque).map_err(|e| format!("encode WebP: {e}"))?;
        }
        Format::Avif => {
            let mut enc = image::codecs::avif::AvifEncoder::new_with_speed_quality(
                &mut bytes,
                settings.avif_speed.clamp(1, 10),
                quality,
            );
            if icc.is_some() {
                lost.push("ICC");
            }
            if let Some(t) = exif {
                enc.set_exif_metadata(t)
                    .map_err(|e| format!("AVIF EXIF: {e}"))?;
            }
            write_pixels(enc, img, opaque).map_err(|e| format!("encode AVIF: {e}"))?;
        }
    }
    Ok(Encoded { bytes, lost })
}

/// Hand the pixels to an `image` encoder: RGB when every pixel is opaque (smaller files), else RGBA.
fn write_pixels(
    enc: impl ImageEncoder,
    img: &DecodedImage,
    opaque: bool,
) -> image::ImageResult<()> {
    if opaque {
        let rgb: Vec<u8> = img
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
        enc.write_image(&rgb, img.width, img.height, ExtendedColorType::Rgb8)
    } else {
        enc.write_image(&img.rgba, img.width, img.height, ExtendedColorType::Rgba8)
    }
}

/// RGB for a JPEG: transparent pixels composited over white (the usual flatten background).
fn flatten_on_white(img: &DecodedImage) -> Vec<u8> {
    img.rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let a = p[3] as u32;
            let mix = |c: u8| ((c as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
            [mix(p[0]), mix(p[1]), mix(p[2])]
        })
        .collect()
}

#[cfg(feature = "turbo")]
fn jpeg_rgb(rgb: &[u8], w: u32, h: u32, quality: u8) -> Result<Vec<u8>, String> {
    let err = |e: turbojpeg::Error| format!("libjpeg-turbo: {e}");
    let mut c = turbojpeg::Compressor::new().map_err(err)?;
    c.set_quality(quality as i32).map_err(err)?;
    c.set_subsamp(turbojpeg::Subsamp::Sub2x2).map_err(err)?;
    c.set_optimize(true).map_err(err)?;
    c.compress_to_vec(turbojpeg::Image {
        pixels: rgb,
        width: w as usize,
        pitch: w as usize * 3,
        height: h as usize,
        format: turbojpeg::PixelFormat::RGB,
    })
    .map_err(|e| format!("encode JPEG: {e}"))
}

#[cfg(not(feature = "turbo"))]
fn jpeg_rgb(rgb: &[u8], w: u32, h: u32, quality: u8) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
        .write_image(rgb, w, h, ExtendedColorType::Rgb8)
        .map_err(|e| format!("encode JPEG: {e}"))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(w: u32, h: u32, alpha: bool) -> DecodedImage {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let a = if alpha && x < w / 2 { 0 } else { 255 };
                rgba.extend_from_slice(&[(x * 255 / w) as u8, (y * 255 / h) as u8, 90, a]);
            }
        }
        DecodedImage {
            width: w,
            height: h,
            rgba,
        }
    }

    fn settings() -> Settings {
        Settings {
            quality: 85,
            avif_speed: 10,
        }
    }

    fn decode(bytes: &[u8]) -> image::DynamicImage {
        image::load_from_memory(bytes).expect("encoded output decodes")
    }

    #[test]
    fn every_format_decodes_back_at_its_size() {
        let img = gradient(64, 48, false);
        for f in [Format::Jpeg, Format::Png, Format::Webp, Format::Avif] {
            let out = encode(&img, f, settings(), None).unwrap();
            if f == Format::Avif {
                // the image crate cannot decode AVIF without dav1d; check the container brand instead
                assert_eq!(&out.bytes[4..12], b"ftypavif");
                continue;
            }
            let back = decode(&out.bytes);
            assert_eq!((back.width(), back.height()), (64, 48), "{f:?}");
            assert!(out.lost.is_empty());
        }
    }

    #[test]
    fn png_and_webp_are_pixel_exact_with_alpha() {
        let img = gradient(33, 17, true);
        for f in [Format::Png, Format::Webp] {
            let out = encode(&img, f, settings(), None).unwrap();
            assert_eq!(decode(&out.bytes).to_rgba8().into_raw(), img.rgba, "{f:?}");
        }
    }

    #[test]
    fn jpeg_flattens_transparency_on_white() {
        let img = gradient(32, 16, true);
        let out = encode(&img, Format::Jpeg, settings(), None).unwrap();
        let px = decode(&out.bytes).to_rgb8().get_pixel(2, 8).0;
        assert!(
            px.iter().all(|&c| c > 240),
            "transparent area is white: {px:?}"
        );
    }

    #[test]
    fn metadata_travels_and_losses_are_named() {
        let tiff = b"II\x2a\x00\x08\x00\x00\x00\x01\x00\x12\x01\x03\x00\x01\x00\x00\x00\x06\x00\x00\x00\x00\x00\x00\x00".to_vec();
        let icc = vec![1u8, 2, 3, 4];
        let meta = Meta {
            exif: Some(tiff),
            icc: Some(icc.clone()),
            jpeg_segments: None,
            other: true,
        };
        let img = gradient(16, 16, false);
        let jpeg = encode(&img, Format::Jpeg, settings(), Some(&meta)).unwrap();
        assert!(jpeg.lost.is_empty(), "{:?}", jpeg.lost);
        assert_eq!(crate::exif::read_orientation_bytes(&jpeg.bytes), Some(1));
        assert_eq!(jpeg_meta::icc(&jpeg.bytes), Some(icc.clone()));
        let png = encode(&img, Format::Png, settings(), Some(&meta)).unwrap();
        assert_eq!(png.lost, ["XMP/IPTC/comments"]);
        let back = Meta::read(&png.bytes);
        assert_eq!(back.icc, Some(icc));
        assert!(back.exif.is_some());
        let avif = encode(&img, Format::Avif, settings(), Some(&meta)).unwrap();
        assert_eq!(avif.lost, ["XMP/IPTC/comments", "ICC"]);
    }

    #[test]
    fn chooser_keys_pick_the_four_formats_and_nothing_else() {
        assert_eq!(chooser_format('j'), Some(Format::Jpeg));
        assert_eq!(chooser_format('p'), Some(Format::Png));
        assert_eq!(chooser_format('w'), Some(Format::Webp));
        assert_eq!(chooser_format('a'), Some(Format::Avif));
        for c in ['q', 'x', 's', 'J', '1'] {
            assert_eq!(chooser_format(c), None, "{c}");
        }
        for f in ["j jpeg", "p png", "w webp", "a avif", "Esc"] {
            assert!(CHOOSER_HINT.contains(f), "{f}");
        }
    }

    #[test]
    fn format_names_parse() {
        assert_eq!("JPG".parse::<Format>(), Ok(Format::Jpeg));
        assert!("gif".parse::<Format>().unwrap_err().contains("jpeg | png"));
    }
}
