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
    /// WebP: lossy through the system libwebp when built with `libwebp` (D-072), lossless on request
    /// or without it.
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

    /// Whether `--quality` / `--max-size` mean anything for this format: JPEG and AVIF always, WebP when
    /// it is written lossy (asked for, and compiled in).
    pub fn has_quality(self, webp_lossless: bool) -> bool {
        match self {
            Format::Jpeg | Format::Avif => true,
            Format::Webp => !webp_lossless && crate::webp::LOSSY,
            Format::Png => false,
        }
    }
}

/// A line of the GUI convert chooser (alt+x, D-070, D-427): its key as shown (`W` = shift+w), the format,
/// whether WebP is lossless, its name, and what it is good for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub key: char,
    pub format: Format,
    pub lossless: bool,
    pub name: &'static str,
    pub words: &'static str,
}

const fn choice(
    key: char,
    (format, lossless): (Format, bool),
    name: &'static str,
    words: &'static str,
) -> Choice {
    Choice {
        key,
        format,
        lossless,
        name,
        words,
    }
}

pub const CHOICES: [Choice; 5] = [
    choice(
        'j',
        (Format::Jpeg, false),
        "JPEG",
        "photos, opens everywhere",
    ),
    choice('p', (Format::Png, false), "PNG", "every pixel kept, large"),
    choice('w', (Format::Webp, false), "WebP", "smaller than JPEG"),
    choice(
        'W',
        (Format::Webp, true),
        "WebP lossless",
        "every pixel kept",
    ),
    choice(
        'a',
        (Format::Avif, false),
        "AVIF",
        "smallest, slow to write",
    ),
];

/// The line of [`CHOICES`] a key picks; `None` for any other key.
pub fn chooser_pick(key: char, shift: bool) -> Option<usize> {
    let key = if shift { key.to_ascii_uppercase() } else { key };
    CHOICES.iter().position(|c| c.key == key)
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
    /// The XMP packet (T-044): PNG gets it as an iTXt chunk, WebP as an `XMP ` chunk.
    pub xmp: Option<Vec<u8>>,
    /// A JPEG source's APPn / COM segments verbatim - a JPEG target takes them all (XMP, IPTC, ...).
    pub jpeg_segments: Option<Vec<u8>>,
    /// Metadata beyond EXIF, ICC and XMP that only a JPEG target can carry (IPTC, comments, vendor
    /// blocks).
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
                xmp: jpeg_meta::xmp(bytes),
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
                            // a TIFF's from its tag (`decode::tiff_icc`, the image crate misses it)
                            icc: d
                                .icc_profile()
                                .ok()
                                .flatten()
                                .or_else(|| crate::decode::tiff_icc(bytes)),
                            xmp: d.xmp_metadata().ok().flatten(),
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
    /// 1-100, JPEG, AVIF and lossy WebP.
    pub quality: u8,
    /// 1 (slowest, smallest) - 10 (fastest), AVIF only.
    pub avif_speed: u8,
    /// Write WebP lossless (screenshots, graphics) instead of lossy.
    pub webp_lossless: bool,
}

/// What a build without the `libwebp` feature does with a lossy WebP request.
pub const NOTE_WEBP_LOSSLESS: &str = "lossy WebP not compiled in - written lossless";

/// An encoded file, the metadata kinds it could not carry ("ICC", "XMP/IPTC/comments", ...) and
/// notes on what was written differently from what was asked ([`NOTE_WEBP_LOSSLESS`]).
#[derive(Debug)]
pub struct Encoded {
    pub bytes: Vec<u8>,
    pub lost: Vec<&'static str>,
    pub notes: Vec<&'static str>,
}

/// Encode `img` (upright, straight RGBA) as `format`, with `meta` when given. The EXIF Orientation of
/// the carried metadata is reset to 1: the pixels are already upright. The small pictures in it are left out
/// (`previews.rs`): they show what the picture was before.
pub fn encode(
    img: &DecodedImage,
    format: Format,
    settings: Settings,
    meta: Option<&Meta>,
) -> Result<Encoded, String> {
    let quality = settings.quality.clamp(1, 100);
    let mut lost = Vec::new();
    let mut notes = Vec::new();
    // EXIF for the non-JPEG targets, orientation reset (a TIFF without the tag is carried as is).
    let exif = meta.and_then(|m| m.exif.clone()).map(|mut t| {
        #[expect(
            let_underscore_drop,
            reason = "a TIFF without the tag (its Err) is carried as is"
        )]
        let _ = jpeg_meta::patch_tiff_orientation(&mut t, 1);
        crate::previews::drop_from_tiff(&mut t);
        t
    });
    let icc = meta.and_then(|m| m.icc.clone());
    let xmp = meta.and_then(|m| m.xmp.clone()).map(|mut x| {
        jpeg_meta::patch_xmp_orientation(&mut x);
        crate::previews::blank_in_xmp(&mut x);
        x
    });
    if format != Format::Jpeg && meta.is_some_and(|m| m.other) {
        lost.push(LOST_OTHER);
    }
    let opaque = img.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
    let mut bytes = Vec::new();
    match format {
        Format::Jpeg => {
            let rgb = flatten_on_white(img);
            bytes = jpeg_rgb(&rgb, img.width, img.height, quality)?;
            if let Some(m) = meta {
                let carried = match &m.jpeg_segments {
                    Some(segs) => crate::previews::drop_from_segments(segs),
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
                let mut carried = carried;
                jpeg_meta::patch_xmp_orientation(&mut carried);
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
            if let Some(x) = &xmp {
                png_add_xmp(&mut bytes, x);
            }
        }
        #[cfg(feature = "libwebp")]
        Format::Webp if !settings.webp_lossless => {
            let lossy = crate::webp::encode_lossy(&img.rgba, img.width, img.height, quality)?;
            bytes = crate::webp::with_all_metadata(
                &lossy,
                img.width,
                img.height,
                icc.as_deref(),
                exif.as_deref(),
                xmp.as_deref(),
            )?;
        }
        Format::Webp => {
            if !settings.webp_lossless && !crate::webp::LOSSY {
                notes.push(NOTE_WEBP_LOSSLESS);
            }
            // the bare lossless image, then blik's own container with ICC / EXIF / XMP
            let enc = image::codecs::webp::WebPEncoder::new_lossless(&mut bytes);
            write_pixels(enc, img, opaque).map_err(|e| format!("encode WebP: {e}"))?;
            bytes = crate::webp::with_all_metadata(
                &bytes,
                img.width,
                img.height,
                icc.as_deref(),
                exif.as_deref(),
                xmp.as_deref(),
            )?;
        }
        #[cfg(not(feature = "avif-out"))]
        Format::Avif => return Err(NOTE_NO_AVIF.into()),
        #[cfg(feature = "avif-out")]
        Format::Avif => {
            let mut enc = image::codecs::avif::AvifEncoder::new_with_speed_quality(
                &mut bytes,
                settings.avif_speed.clamp(1, 10),
                quality,
            );
            if icc.is_some() {
                lost.push("ICC");
            }
            if xmp.is_some() {
                lost.push("XMP");
            }
            if let Some(t) = exif {
                enc.set_exif_metadata(t)
                    .map_err(|e| format!("AVIF EXIF: {e}"))?;
            }
            write_pixels(enc, img, opaque).map_err(|e| format!("encode AVIF: {e}"))?;
        }
    }
    Ok(Encoded { bytes, lost, notes })
}

/// Whether this build can write AVIF (the `avif-out` feature, D-087).
pub const AVIF_OUT: bool = cfg!(feature = "avif-out");
/// The refusal when it cannot.
pub const NOTE_NO_AVIF: &str =
    "AVIF output not compiled in (blik built without the `avif-out` feature)";

/// The loss label for metadata only a JPEG target carries.
pub const LOST_OTHER: &str = "IPTC/comments/vendor blocks";

/// Put an XMP packet into an encoded PNG as the iTXt chunk `XML:com.adobe.xmp` (uncompressed, the
/// form exiftool and Adobe write), right after IHDR - before the image data, where readers look.
fn png_add_xmp(png: &mut Vec<u8>, xmp: &[u8]) {
    let mut data = b"XML:com.adobe.xmp\0\0\0\0\0".to_vec();
    data.extend_from_slice(xmp);
    // signature (8) + IHDR (4 length + 4 type + 13 data + 4 CRC)
    let at = 8 + 25;
    let chunk = crate::strip::png_chunk(b"iTXt", &data);
    png.splice(at..at, chunk);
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
            webp_lossless: false,
        }
    }

    fn decode(bytes: &[u8]) -> image::DynamicImage {
        image::load_from_memory(bytes).expect("encoded output decodes")
    }

    #[test]
    fn every_format_decodes_back_at_its_size() {
        let img = gradient(64, 48, false);
        for f in [Format::Jpeg, Format::Png, Format::Webp, Format::Avif] {
            if f == Format::Avif && !AVIF_OUT {
                assert_eq!(encode(&img, f, settings(), None).unwrap_err(), NOTE_NO_AVIF);
                continue;
            }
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
    fn webp_is_lossy_when_compiled_in_and_carries_metadata_both_ways() {
        let img = gradient(64, 48, false);
        let tiff = b"II\x2a\x00\x08\x00\x00\x00\x01\x00\x12\x01\x03\x00\x01\x00\x00\x00\x06\x00\x00\x00\x00\x00\x00\x00".to_vec();
        let meta = Meta {
            exif: Some(tiff),
            icc: Some(vec![7u8; 33]),
            ..Meta::default()
        };
        for lossless in [false, true] {
            let s = Settings {
                webp_lossless: lossless,
                ..settings()
            };
            let out = encode(&img, Format::Webp, s, Some(&meta)).unwrap();
            let lossy_written = !lossless && crate::webp::LOSSY;
            // VP8 = lossy bitstream, VP8L = lossless
            let has = |id: &[u8]| out.bytes.windows(4).any(|w| w == id);
            assert_eq!(has(b"VP8 "), lossy_written, "lossless={lossless}");
            assert_eq!(has(b"VP8L"), !lossy_written, "lossless={lossless}");
            let expect_note = !lossless && !crate::webp::LOSSY;
            assert_eq!(
                out.notes,
                if expect_note {
                    vec![NOTE_WEBP_LOSSLESS]
                } else {
                    vec![]
                }
            );
            let back = Meta::read(&out.bytes);
            assert_eq!(back.icc, Some(vec![7u8; 33]), "lossless={lossless}");
            let exif = back.exif.expect("EXIF carried");
            assert_eq!(&exif[..4], b"II\x2a\x00");
            assert_eq!(decode(&out.bytes).width(), 64);
        }
        assert_eq!(Format::Webp.has_quality(false), crate::webp::LOSSY);
        assert!(!Format::Webp.has_quality(true));
        assert!(Format::Jpeg.has_quality(true) && !Format::Png.has_quality(false));
    }

    #[test]
    fn png_and_webp_are_pixel_exact_with_alpha() {
        let img = gradient(33, 17, true);
        let lossless = Settings {
            webp_lossless: true,
            ..settings()
        };
        for f in [Format::Png, Format::Webp] {
            let out = encode(&img, f, lossless, None).unwrap();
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
            xmp: Some(b"<x:xmpmeta tiff:Orientation=\"6\">kw</x:xmpmeta>".to_vec()),
            jpeg_segments: None,
            other: true,
        };
        let img = gradient(16, 16, false);
        let jpeg = encode(&img, Format::Jpeg, settings(), Some(&meta)).unwrap();
        assert!(jpeg.lost.is_empty(), "{:?}", jpeg.lost);
        assert_eq!(crate::exif::read_orientation_bytes(&jpeg.bytes), Some(1));
        assert_eq!(jpeg_meta::icc(&jpeg.bytes), Some(icc.clone()));
        let png = encode(&img, Format::Png, settings(), Some(&meta)).unwrap();
        assert_eq!(png.lost, [LOST_OTHER]);
        let back = Meta::read(&png.bytes);
        assert_eq!(back.icc, Some(icc.clone()));
        assert!(back.exif.is_some());
        let up = b"<x:xmpmeta tiff:Orientation=\"1\">kw</x:xmpmeta>".to_vec();
        assert_eq!(back.xmp, Some(up.clone()), "XMP in PNG, orientation reset");
        for lossless in [true, false] {
            let s = Settings {
                webp_lossless: lossless,
                ..settings()
            };
            let webp = encode(&img, Format::Webp, s, Some(&meta)).unwrap();
            let back = Meta::read(&webp.bytes);
            assert_eq!(
                back.xmp,
                Some(up.clone()),
                "XMP in WebP (lossless {lossless})"
            );
            assert_eq!(back.icc, Some(icc.clone()));
            assert!(back.exif.is_some());
        }
        if AVIF_OUT {
            let avif = encode(&img, Format::Avif, settings(), Some(&meta)).unwrap();
            assert_eq!(avif.lost, [LOST_OTHER, "ICC", "XMP"]);
        }
    }

    #[test]
    fn chooser_keys_pick_the_four_formats_and_nothing_else() {
        let pick = |key, shift| {
            let c = CHOICES[chooser_pick(key, shift)?];
            Some((c.format, c.lossless))
        };
        assert_eq!(pick('j', false), Some((Format::Jpeg, false)));
        assert_eq!(pick('p', false), Some((Format::Png, false)));
        assert_eq!(pick('w', false), Some((Format::Webp, false)));
        assert_eq!(pick('w', true), Some((Format::Webp, true)));
        assert_eq!(pick('a', false), Some((Format::Avif, false)));
        for c in ['q', 'x', 's', 'J', '1'] {
            assert_eq!(chooser_pick(c, false), None, "{c}");
        }
        assert_eq!(
            chooser_pick('j', true),
            None,
            "only W has a shifted meaning"
        );
    }

    #[test]
    fn format_names_parse() {
        assert_eq!("JPG".parse::<Format>(), Ok(Format::Jpeg));
        assert!("gif".parse::<Format>().unwrap_err().contains("jpeg | png"));
    }
}
