//! Grid thumbnails for JPEG without the full-size decode (T-050, D-109).
//!
//! A 16 MP photo decodes to 63 MiB of pixels, and the grid then throws all but a 256 px thumbnail
//! away. Two cheaper sources, tried in order:
//! 1. **The camera's own preview.** Cameras store a small copy of the photo inside the file: the
//!    EXIF thumbnail (IFD1, usually 160x120) and, on many cameras, a bigger one listed in the MPF
//!    index (Panasonic: 1920 px). The smallest one that still covers the thumbnail size and has the
//!    photo's shape is decoded instead of the photo. It is the camera's rendering of the picture, not
//!    the file's own pixels - fine at thumbnail size (owner, 2026-10-08).
//! 2. **A scaled decode.** libjpeg-turbo can decode at 1/2, 1/4 or 1/8 of the size straight from the
//!    compressed blocks; the smallest scale whose long side still covers the thumbnail size is used.
//!
//! Either returns `None` when it cannot help (no preview, a damaged file, a JPEG libjpeg-turbo refuses);
//! the caller then decodes in full as before. The EXIF orientation of the photo is applied to both.

use std::borrow::Cow;

use crate::{downscale_to_fit, exif, DecodedImage};

/// Which source made a thumbnail (the pool counts them for `--selftest-thumbs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Served {
    Preview,
    Scaled,
}

/// A thumbnail at most `px` on its long side, upright, or `None` (decode in full instead).
pub fn thumb(bytes: &[u8], px: u32) -> Option<(DecodedImage, Served)> {
    preview_thumb(bytes, px)
        .map(|t| (t, Served::Preview))
        .or_else(|| scaled_thumb(bytes, px).map(|t| (t, Served::Scaled)))
}

/// The thumbnail from the camera's preview alone (`--selftest-thumbs` times each source).
pub fn preview_thumb(bytes: &[u8], px: u32) -> Option<DecodedImage> {
    let size = sof_size(bytes)?;
    Some(finish(bytes, embedded(bytes, size, px)?, px))
}

/// The thumbnail from the scaled decode alone.
/// libjpeg-turbo reads its own header: no frame-header gate here (a walk that stops early must not
/// cost the file its scaled decode - 29 of 100 on the owner's folder, H-32).
pub fn scaled_thumb(bytes: &[u8], px: u32) -> Option<DecodedImage> {
    Some(finish(bytes, scaled(bytes, px)?, px))
}

/// A JPEG at the smallest of libjpeg-turbo's 1/8, 1/4 and 1/2 scales whose long side is still at
/// least `px`, turned upright and not shrunk further (T-164's sharpness pass: the measure makes its
/// own area copy, D-252). `None` when no scale saves anything (a small picture), the bytes are not a
/// JPEG, or libjpeg-turbo refuses them: the caller decodes in full.
pub fn scaled_upright(bytes: &[u8], px: u32) -> Option<DecodedImage> {
    if !bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return None;
    }
    let img = scaled(bytes, px)?;
    Some(match exif::read_orientation_bytes(bytes) {
        Some(o) if o != 1 => exif::apply_orientation(img, o),
        _ => img,
    })
}

/// The photo's EXIF orientation, then the fit to `px`.
fn finish(bytes: &[u8], img: DecodedImage, px: u32) -> DecodedImage {
    let img = match exif::read_orientation_bytes(bytes) {
        Some(o) if o != 1 => exif::apply_orientation(img, o),
        _ => img,
    };
    downscale_to_fit(&img, px)
}

/// How far apart two thumbnails of one photo look: the mean brightness difference (0-255) over a
/// 16x16 grid of samples; `None` when their shapes differ by more than 2 %. A preview turned the wrong
/// way or of another picture scores high; the same picture rendered twice scores a few counts.
pub fn difference(a: &DecodedImage, b: &DecodedImage) -> Option<f64> {
    let ratio = |i: &DecodedImage| i.width as f64 / i.height.max(1) as f64;
    if (ratio(a) / ratio(b) - 1.0).abs() > 0.02 || a.width == 0 || b.width == 0 {
        return None;
    }
    let luma = |i: &DecodedImage, gx: u32, gy: u32| {
        let x = (gx * 2 + 1) * i.width / 32;
        let y = (gy * 2 + 1) * i.height / 32;
        let o = ((y * i.width + x) * 4) as usize;
        let p = &i.rgba[o..o + 3];
        (p[0] as f64 * 299.0 + p[1] as f64 * 587.0 + p[2] as f64 * 114.0) / 1000.0
    };
    let mut sum = 0.0;
    for gy in 0..16 {
        for gx in 0..16 {
            sum += (luma(a, gx, gy) - luma(b, gx, gy)).abs();
        }
    }
    Some(sum / 256.0)
}

/// The image size from the first frame header (SOF0..SOF15, not DHT / JPG / DAC), walking the
/// segments before the scan.
pub fn sof_size(b: &[u8]) -> Option<(u32, u32)> {
    header_walk(b).ok().map(|(size, _)| size)
}

/// Why [`header_walk`] found no frame header (`--selftest-thumbs` counts them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoHeader {
    /// The file does not start with the JPEG start marker: another format under a .jpg name.
    NotJpeg,
    /// The segments ran past the end of the file (cut short).
    Truncated,
    /// The scan started before any frame header (a broken file).
    ScanFirst,
}

/// The frame header's size, and whether the walk had to skip bytes that were not a marker. libjpeg
/// does the same ("extraneous bytes before marker"), so such a file still decodes in full; the walk
/// skips 0xFF fill bytes (the spec allows any number before a marker) and resyncs on stray bytes.
pub fn header_walk(b: &[u8]) -> Result<((u32, u32), bool), NoHeader> {
    if b.get(..2) != Some(&[0xFF, 0xD8][..]) {
        return Err(NoHeader::NotJpeg);
    }
    let mut pos = 2usize;
    let mut resynced = false;
    loop {
        // to the next marker: 0xFF, then a byte that is neither fill (0xFF) nor a stuffed 0x00
        while pos < b.len() && b[pos] != 0xFF {
            pos += 1;
            resynced = true;
        }
        while pos + 1 < b.len() && b[pos + 1] == 0xFF {
            pos += 1;
        }
        if pos + 4 > b.len() {
            return Err(NoHeader::Truncated);
        }
        let m = b[pos + 1];
        if m == 0x00 || (0xD0..=0xD7).contains(&m) || m == 0x01 {
            // not a segment marker here (stuffed byte, restart marker, TEM): keep looking
            pos += 2;
            resynced = true;
            continue;
        }
        if m == 0xDA {
            return Err(NoHeader::ScanFirst);
        }
        let len = u16::from_be_bytes([b[pos + 2], b[pos + 3]]) as usize;
        if (0xC0..=0xCF).contains(&m) && ![0xC4, 0xC8, 0xCC].contains(&m) {
            let s = b.get(pos + 5..pos + 9).ok_or(NoHeader::Truncated)?;
            let h = u16::from_be_bytes([s[0], s[1]]) as u32;
            let w = u16::from_be_bytes([s[2], s[3]]) as u32;
            return if w > 0 && h > 0 {
                Ok(((w, h), resynced))
            } else {
                Err(NoHeader::Truncated)
            };
        }
        pos += 2 + len.max(2);
    }
}

/// The JPEG's segments up to its first scan, each with its marker; stray bytes are skipped as [`header_walk`] does.
fn segments(b: &[u8]) -> impl Iterator<Item = (u8, &[u8])> {
    let mut pos = if b.starts_with(&[0xFF, 0xD8]) {
        2
    } else {
        b.len()
    };
    let mut scan = false;
    std::iter::from_fn(move || {
        while !scan {
            pos += b.get(pos..)?.iter().position(|x| *x == 0xFF)?;
            pos += b.get(pos..)?.iter().position(|x| *x != 0xFF)? - 1;
            let marker = *b.get(pos + 1)?;
            if matches!(marker, 0x00 | 0x01 | 0xD0..=0xD7) {
                pos += 2;
                continue;
            }
            let size = b.get(pos + 2..pos + 4)?;
            let end = pos + 2 + usize::from(u16::from_be_bytes([size[0], size[1]])).max(2);
            let body = b.get(pos + 4..end.min(b.len()))?;
            pos = end;
            scan = marker == 0xDA;
            return Some((marker, body));
        }
        None
    })
}

/// The frame header's marker and body, and the number of colours in the first scan.
fn frame_and_scan(b: &[u8]) -> Option<(u8, &[u8], u8)> {
    let mut frame = None;
    for (marker, body) in segments(b) {
        match marker {
            0xDA => return frame.map(|(m, f)| (m, f, body.first().copied().unwrap_or(0))),
            0xC0..=0xCF if ![0xC4, 0xC8, 0xCC].contains(&marker) => {
                frame = frame.or(Some((marker, body)));
            }
            _ => {}
        }
    }
    None
}

/// The colours come in scans of their own: a decoder keeps the whole picture until the last one, though the file is no
/// progressive JPEG (T-566).
#[cfg(any(feature = "turbo", test))]
pub(crate) fn scans_apart(b: &[u8]) -> bool {
    frame_and_scan(b).is_some_and(|(_, f, first)| f.get(5).is_some_and(|all| first < *all))
}

/// The size of a JPEG that a decoder keeps whole at full size, whatever the size asked for, and the bytes that takes:
/// a progressive one, one without loss, one with its colours apart. `None` for one read row by row.
pub(crate) fn kept_whole(b: &[u8]) -> Option<((u32, u32), u64)> {
    let (marker, f, first) = frame_and_scan(b)?;
    let (head, colours) = f.split_at_checked(6)?;
    let baseline = matches!(marker, 0xC0 | 0xC1 | 0xC5 | 0xC9 | 0xCD);
    if baseline && first >= head[5] {
        return None;
    }
    let side = |at: usize| u32::from(u16::from_be_bytes([head[at], head[at + 1]]));
    let (w, h) = (side(3), side(1));
    // each colour in two bytes a sample, at its share of the picture
    let parts = colours.as_chunks::<3>().0.iter().take(usize::from(head[5]));
    let factors: Vec<(u64, u64)> = parts
        .map(|c| (u64::from(c[1] >> 4).max(1), u64::from(c[1] & 15).max(1)))
        .collect();
    let most = factors.iter().map(|f| f.0).max()? * factors.iter().map(|f| f.1).max()?;
    let sum: u64 = factors.iter().map(|f| f.0 * f.1).sum();
    let samples = u64::from(w) * u64::from(h) * sum;
    Some(((w, h), samples.div_ceil(most).saturating_mul(2)))
}

/// The most previews taken from a photo's camera index (a camera writes one to three; T-518).
const MAX_PREVIEWS: usize = 16;

/// How far into a preview its frame header is looked for: a real one follows a few segments of at
/// most 64 KB each (T-518).
const HEADER_REACH: usize = 1 << 20;

/// The embedded previews: the EXIF IFD1 thumbnail (copied: the EXIF reader owns its buffer) and the
/// MPF images after the first (the photo) that are smaller copies of it, each place once and at most [`MAX_PREVIEWS`].
fn previews(b: &[u8]) -> Vec<Cow<'_, [u8]>> {
    let mut out = Vec::new();
    let mut cursor = std::io::Cursor::new(b);
    if let Ok(e) = ::exif::Reader::new().read_from_container(&mut cursor) {
        let field = |t| {
            e.get_field(t, ::exif::In::THUMBNAIL)
                .and_then(|f| f.value.get_uint(0))
                .map(|v| v as usize)
        };
        if let (Some(off), Some(len)) = (
            field(::exif::Tag::JPEGInterchangeFormat),
            field(::exif::Tag::JPEGInterchangeFormatLength),
        ) {
            if let Some(t) = e.buf().get(off..off.saturating_add(len)) {
                out.push(Cow::Owned(t.to_vec()));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    let listed = crate::check::mpf_images(b).unwrap_or_default();
    out.extend(
        listed
            .into_iter()
            .skip(1)
            .filter(|i| i.preview && seen.insert((i.at, i.size)))
            .filter_map(|i| b.get(i.at..i.at.saturating_add(i.size)))
            .take(MAX_PREVIEWS)
            .map(Cow::Borrowed),
    );
    out
}

/// The smallest preview that covers `px` on its long side and has the photo's shape (within 2 %:
/// a 16:9 preview of a 4:3 photo would show a different crop), decoded.
fn embedded(b: &[u8], (w, h): (u32, u32), px: u32) -> Option<DecodedImage> {
    let photo = w as f64 / h as f64;
    let mut fits: Vec<(u64, Cow<[u8]>)> = previews(b)
        .into_iter()
        .filter_map(|p| {
            let (pw, ph) = sof_size(p.get(..HEADER_REACH).unwrap_or(&p))?;
            let same_shape = ((pw as f64 / ph as f64) / photo - 1.0).abs() <= 0.02;
            (pw.max(ph) >= px && same_shape).then_some((pw as u64 * ph as u64, p))
        })
        .collect();
    fits.sort_by_key(|(area, _)| *area);
    fits.into_iter().find_map(|(_, p)| raw_decode(&p))
}

/// Decode a preview's pixels as stored (no orientation: the photo's tag is applied by the caller).
fn raw_decode(p: &[u8]) -> Option<DecodedImage> {
    raw_decode_under(p, crate::decode::max_mb())
}

/// [`raw_decode`] under the ceiling `max_mb` (T-376): the preview's header size is checked before
/// its pixels exist, and the decode runs under the image crate's limits at that ceiling, not the
/// crate's own 512 MiB default.
fn raw_decode_under(p: &[u8], max_mb: usize) -> Option<DecodedImage> {
    use crate::decode::DecodeError;
    crate::decode::guarded(|| {
        let (w, h) = crate::decode::header_size(p).ok_or_else(|| {
            DecodeError::Format("RAW preview: no picture size in its header".into())
        })?;
        crate::decode::check_size(w, h, max_mb)?;
        if let Some((size, kept)) = kept_whole(p) {
            let need = crate::decode::rgba_bytes(size.0, size.1).saturating_add(kept);
            crate::decode::check_need(size, need, max_mb)?;
        }
        crate::decode::decode_image_crate(p, max_mb)
    })
    .ok()
}

/// The smallest of libjpeg-turbo's 1/8, 1/4 and 1/2 scales whose long side still covers `px`;
/// `None` when even 1/2 is too small (decode in full: there is nothing to save).
#[cfg(any(feature = "turbo", test))]
fn scale_for(long: usize, px: u32) -> Option<(usize, usize)> {
    [(1, 8), (1, 4), (1, 2)]
        .into_iter()
        .find(|(n, d)| (long * n).div_ceil(*d) >= px as usize)
}

#[cfg(feature = "turbo")]
fn scaled(bytes: &[u8], px: u32) -> Option<DecodedImage> {
    let jpeg = crate::turbo::Jpeg::open(bytes).ok()?;
    let scale = scale_for(jpeg.width.max(jpeg.height), px)?;
    picture(&jpeg, scale, crate::decode::max_mb())
}

/// The whole JPEG at full size through libjpeg-turbo, as stored (no orientation applied): the
/// viewer's full decode (T-081, DESIGN 19; the decode_crates spike measured it 30 % faster than
/// zune-jpeg). `None` when the bytes are not a JPEG or libjpeg-turbo refuses them (CMYK, an
/// unsupported variant): the caller decodes with zune-jpeg as before.
#[cfg(feature = "turbo")]
pub fn full(bytes: &[u8]) -> Option<DecodedImage> {
    full_within(bytes, crate::decode::max_mb())
}

/// `full` under the ceiling `max_mb` (T-299): `None` as well when the picture's RGBA would pass it.
#[cfg(feature = "turbo")]
pub(crate) fn full_within(bytes: &[u8], max_mb: usize) -> Option<DecodedImage> {
    if !bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return None;
    }
    picture(&crate::turbo::Jpeg::open(bytes).ok()?, (1, 1), max_mb)
}

/// Without libjpeg-turbo the caller decodes with zune-jpeg.
#[cfg(not(feature = "turbo"))]
pub fn full(_: &[u8]) -> Option<DecodedImage> {
    None
}

/// Without libjpeg-turbo the caller decodes with zune-jpeg.
#[cfg(not(feature = "turbo"))]
pub(crate) fn full_within(_: &[u8], _: usize) -> Option<DecodedImage> {
    None
}

/// libjpeg-turbo's own reading of a JPEG's stored size (T-299): blik's ceiling check asks it when
/// the image crate's header parser refuses a file libjpeg-turbo would still decode.
#[cfg(feature = "turbo")]
pub fn turbo_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if !bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return None;
    }
    let jpeg = crate::turbo::Jpeg::open(bytes).ok()?;
    Some((
        u32::try_from(jpeg.width).ok()?,
        u32::try_from(jpeg.height).ok()?,
    ))
}

/// Without libjpeg-turbo there is no second reader.
#[cfg(not(feature = "turbo"))]
pub fn turbo_size(_: &[u8]) -> Option<(u32, u32)> {
    None
}

/// The picture at `scale`. T-299: the size libjpeg-turbo itself read, and since T-566 all that it keeps, held to blik's
/// ceiling at the allocation; a caller's own check reads the header with another parser (the image crate's), which a
/// crafted file can make disagree or fail (the fuzzer's 23 KB JPEG asked 13 GB).
#[cfg(feature = "turbo")]
fn picture(
    jpeg: &crate::turbo::Jpeg<'_>,
    scale: (usize, usize),
    max_mb: usize,
) -> Option<DecodedImage> {
    let (rgba, width, height) = jpeg
        .decode(scale, crate::turbo::Pixels::Rgba, max_mb)
        .ok()?;
    Some(DecodedImage {
        width,
        height,
        rgba,
    })
}

/// Without libjpeg-turbo there is no scaled decode; the caller decodes in full.
#[cfg(not(feature = "turbo"))]
fn scaled(_: &[u8], _: u32) -> Option<DecodedImage> {
    None
}

/// A JPEG for a view that shows it no larger than `fit` (the collage's cells, T-065): decoded at the
/// smallest of libjpeg-turbo's 1/8, 1/4 and 1/2 scales that still covers its fit copy, turned upright,
/// with its upright full size. `None` when no scale saves anything, or the bytes are not a JPEG
/// libjpeg-turbo reads (the caller decodes in full).
pub fn scaled_cover(bytes: &[u8], fit: (u32, u32)) -> Option<(DecodedImage, (u32, u32))> {
    if !bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return None;
    }
    let orient = exif::read_orientation_bytes(bytes).unwrap_or(1);
    let swaps = (5..=8).contains(&orient);
    let (img, full) = cover(bytes, fit, swaps)?;
    let img = if orient != 1 {
        exif::apply_orientation(img, orient)
    } else {
        img
    };
    Some((img, full))
}

/// The scale whose stored size still covers `need` (stored-orientation pixels) on both sides.
#[cfg(any(feature = "turbo", test))]
fn scale_covering((w, h): (usize, usize), (nw, nh): (usize, usize)) -> Option<(usize, usize)> {
    [(1, 8), (1, 4), (1, 2)]
        .into_iter()
        .find(|(n, d)| (w * n).div_ceil(*d) >= nw && (h * n).div_ceil(*d) >= nh)
}

#[cfg(feature = "turbo")]
fn cover(bytes: &[u8], fit: (u32, u32), swaps: bool) -> Option<(DecodedImage, (u32, u32))> {
    let jpeg = crate::turbo::Jpeg::open(bytes).ok()?;
    let (w, h) = (jpeg.width as u32, jpeg.height as u32);
    let upright = if swaps { (h, w) } else { (w, h) };
    let (uw, uh) = crate::fit_dims(upright.0, upright.1, fit.0, fit.1);
    let need = if swaps { (uh, uw) } else { (uw, uh) };
    let scale = scale_covering(
        (jpeg.width, jpeg.height),
        (need.0 as usize, need.1 as usize),
    )?;
    Some((picture(&jpeg, scale, crate::decode::max_mb())?, upright))
}

#[cfg(not(feature = "turbo"))]
fn cover(_: &[u8], _: (u32, u32), _: bool) -> Option<(DecodedImage, (u32, u32))> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_cover_scale_is_the_smallest_that_still_covers_both_sides() {
        use super::scale_covering;
        assert_eq!(scale_covering((6000, 4000), (1059, 706)), Some((1, 4)));
        assert_eq!(scale_covering((6000, 4000), (700, 400)), Some((1, 8)));
        assert_eq!(scale_covering((6000, 4000), (2124, 1416)), Some((1, 2)));
        assert_eq!(scale_covering((6000, 4000), (3440, 2293)), None);
        // a portrait's height decides
        assert_eq!(scale_covering((4000, 6000), (471, 706)), Some((1, 8)));
    }

    use super::*;
    use crate::encode::{encode, Format, Settings};

    /// T-376: a RAW's embedded preview is held to blik's decode ceiling before it decodes; the same
    /// preview decodes under the default ceiling.
    #[test]
    fn a_raw_preview_over_the_ceiling_is_refused_before_its_decode() {
        let preview = jpeg(&picture(1024, 1024, 200));
        assert!(
            raw_decode_under(&preview, 1).is_none(),
            "4 MB of pixels at a 1 MB ceiling"
        );
        let shown = raw_decode_under(&preview, 64).expect("the same preview under 64 MB");
        assert_eq!((shown.width, shown.height), (1024, 1024));
    }

    fn picture(w: u32, h: u32, shade: u8) -> DecodedImage {
        let rgba = (0..w * h)
            .flat_map(|i| {
                let (x, y) = (i % w, i / w);
                // left half dark, right half light: an orientation check can tell the sides apart
                let v = if x < w / 2 { shade / 4 } else { shade };
                [v, (y * 255 / h) as u8, 90, 255]
            })
            .collect();
        DecodedImage {
            width: w,
            height: h,
            rgba,
        }
    }

    fn jpeg(img: &DecodedImage) -> Vec<u8> {
        let s = Settings {
            quality: 90,
            avif_speed: 10,
            webp_lossless: false,
        };
        encode(img, Format::Jpeg, s, None).unwrap().bytes
    }

    /// `jpeg` with a little-endian Exif APP1: IFD0 Orientation = `orient`, and with `thumb` an IFD1
    /// that points at it (JPEGInterchangeFormat / Length), the bytes stored after the IFDs.
    fn with_exif(jpeg: &[u8], orient: u16, thumb: Option<&[u8]>) -> Vec<u8> {
        let mut t: Vec<u8> = Vec::new();
        t.extend(b"II");
        t.extend(42u16.to_le_bytes());
        t.extend(8u32.to_le_bytes());
        t.extend(1u16.to_le_bytes());
        t.extend(0x0112u16.to_le_bytes());
        t.extend(3u16.to_le_bytes());
        t.extend(1u32.to_le_bytes());
        t.extend(orient.to_le_bytes());
        t.extend(0u16.to_le_bytes());
        t.extend((if thumb.is_some() { 26u32 } else { 0 }).to_le_bytes());
        if let Some(th) = thumb {
            t.extend(2u16.to_le_bytes());
            for (tag, v) in [(0x0201u16, 56u32), (0x0202, th.len() as u32)] {
                t.extend(tag.to_le_bytes());
                t.extend(4u16.to_le_bytes());
                t.extend(1u32.to_le_bytes());
                t.extend(v.to_le_bytes());
            }
            t.extend(0u32.to_le_bytes());
            t.extend(th);
        }
        let mut out = vec![0xFF, 0xD8, 0xFF, 0xE1];
        out.extend(((2 + 6 + t.len()) as u16).to_be_bytes());
        out.extend(b"Exif\0\0");
        out.extend(t);
        out.extend(&jpeg[2..]);
        out
    }

    #[test]
    fn an_exif_thumbnail_that_covers_the_size_is_used() {
        let photo = jpeg(&picture(1200, 800, 120));
        let small = jpeg(&picture(300, 200, 250));
        let f = with_exif(&photo, 1, Some(&small));
        let t = embedded(&f, (1200, 800), 256).expect("the EXIF thumbnail fits");
        assert_eq!((t.width, t.height), (300, 200));
        // the usual 160x120 camera thumbnail is too small for 256 px: not used
        let f = with_exif(&photo, 1, Some(&jpeg(&picture(150, 100, 250))));
        assert!(embedded(&f, (1200, 800), 256).is_none());
    }

    #[test]
    fn the_scale_is_the_smallest_that_still_covers_the_thumbnail() {
        assert_eq!(scale_for(4592, 256), Some((1, 8)), "574 px");
        assert_eq!(
            scale_for(1600, 256),
            Some((1, 4)),
            "1/8 = 200 px is too small"
        );
        assert_eq!(scale_for(600, 256), Some((1, 2)));
        assert_eq!(scale_for(400, 256), None, "1/2 = 200 px: decode in full");
        assert_eq!(scale_for(2048, 256), Some((1, 8)), "exactly 256");
    }

    #[test]
    fn difference_is_small_for_the_same_picture_and_large_when_turned() {
        let a = picture(400, 400, 220);
        let b = downscale_to_fit(&picture(800, 800, 220), 400);
        assert!(difference(&a, &b).unwrap() < 5.0);
        let turned = exif::apply_orientation(picture(400, 400, 220), 6);
        assert!(difference(&a, &turned).unwrap() > 30.0);
        assert_eq!(
            difference(&a, &picture(400, 200, 220)),
            None,
            "another shape"
        );
    }

    #[test]
    fn the_frame_header_gives_the_size() {
        let b = jpeg(&picture(300, 120, 200));
        assert_eq!(sof_size(&b), Some((300, 120)));
        assert_eq!(header_walk(&b), Ok(((300, 120), false)));
        assert_eq!(header_walk(b"not a jpeg"), Err(NoHeader::NotJpeg));
        assert_eq!(
            header_walk(&b[..20]),
            Err(NoHeader::Truncated),
            "cut before the frame header"
        );
    }

    /// `b` with `extra` inserted just before its frame header marker.
    fn before_sof(b: &[u8], extra: &[u8]) -> Vec<u8> {
        let at = (2..b.len() - 1)
            .find(|&i| b[i] == 0xFF && b[i + 1] == 0xC0)
            .expect("a baseline frame header");
        [&b[..at], extra, &b[at..]].concat()
    }

    #[test]
    fn fill_bytes_and_stray_bytes_before_a_marker_still_give_the_size() {
        let b = jpeg(&picture(300, 120, 200));
        let filled = before_sof(&b, &[0xFF, 0xFF, 0xFF]);
        assert_eq!(header_walk(&filled), Ok(((300, 120), false)), "fill bytes");
        let stray = before_sof(&b, &[0x00, 0x12, 0x34]);
        assert_eq!(header_walk(&stray), Ok(((300, 120), true)), "resynced");
    }

    #[cfg(feature = "turbo")]
    #[test]
    fn a_file_with_fill_bytes_still_scales() {
        let b = before_sof(&jpeg(&picture(1200, 800, 200)), &[0xFF, 0xFF]);
        let t = scaled_thumb(&b, 256).expect("libjpeg-turbo skips fill bytes");
        assert_eq!((t.width, t.height), (256, 171));
    }

    /// The camera layout (`check::with_mpf`): an MPF preview after the photo is used, and its
    /// pixels (shade 250) show, not the photo's (shade 120).
    #[test]
    fn a_big_enough_mpf_preview_is_used() {
        let photo = jpeg(&picture(1200, 800, 120));
        let preview = jpeg(&picture(600, 400, 250));
        let f = crate::check::with_mpf(photo, &preview, true);
        let t = embedded(&f, (1200, 800), 256).expect("the preview fits");
        assert_eq!((t.width, t.height), (600, 400));
        assert!(t.rgba[(600 - 1) * 4] > 200, "the preview's light side");
        let (thumb, served) = thumb(&f, 256).unwrap();
        assert_eq!((thumb.width, thumb.height), (256, 171));
        assert_eq!(served, Served::Preview);
    }

    /// T-624: an Ultra HDR photo lists its gain map where others list a preview: the photo's shape, a picture of its
    /// brightness, and the thumbnail was that.
    #[test]
    fn a_gain_map_is_no_preview() {
        let photo = jpeg(&picture(1200, 800, 120));
        let map = jpeg(&picture(600, 400, 250));
        for little in [true, false] {
            let mut f = crate::check::with_mpf(photo.clone(), &map, little);
            let base = f.windows(4).position(|w| w == b"MPF\0").unwrap() + 4;
            f[base + 26 + 16..][..4].fill(0); // its kind: undefined
            assert!(embedded(&f, (1200, 800), 256).is_none());
            let (_, verdict) = crate::check::check_bytes(Some("jpg"), &f);
            assert_eq!(verdict, crate::check::Verdict::Ok, "still a whole file");
        }
    }

    /// T-518: an index naming one place 3000 times gives that preview once, one naming 3000 places
    /// gives 16, and a frame header a megabyte into a preview is not looked for.
    #[test]
    fn a_long_camera_index_gives_a_few_previews() {
        let photo = jpeg(&picture(1200, 800, 120));
        let preview = jpeg(&picture(600, 400, 250));
        let same = crate::check::with_mpf_index(photo.clone(), &preview, 3000, 0);
        assert_eq!(crate::check::mpf_images(&same).map(|v| v.len()), Some(3001));
        assert_eq!(previews(&same).len(), 1);
        let t = embedded(&same, (1200, 800), 256).expect("the preview fits");
        assert_eq!((t.width, t.height), (600, 400));
        let spread = crate::check::with_mpf_index(photo.clone(), &preview, 3000, 1);
        assert_eq!(previews(&spread).len(), MAX_PREVIEWS);
        let far = before_sof(&preview, &vec![0u8; HEADER_REACH]);
        assert!(sof_size(&far).is_some(), "the walk itself resyncs");
        let f = crate::check::with_mpf_index(photo, &far, 1, 0);
        assert!(embedded(&f, (1200, 800), 256).is_none());
    }

    #[test]
    fn a_preview_of_another_shape_or_too_small_falls_through() {
        let photo = jpeg(&picture(1200, 800, 120));
        let wide = jpeg(&picture(640, 360, 250));
        let f = crate::check::with_mpf(photo.clone(), &wide, false);
        assert!(
            embedded(&f, (1200, 800), 256).is_none(),
            "16:9 for a 3:2 photo"
        );
        let small = jpeg(&picture(150, 100, 250));
        let f = crate::check::with_mpf(photo, &small, false);
        assert!(embedded(&f, (1200, 800), 256).is_none(), "150 px < 256");
    }

    #[test]
    fn a_damaged_preview_falls_through_to_the_scaled_decode() {
        let photo = jpeg(&picture(1200, 800, 120));
        let mut preview = jpeg(&picture(600, 400, 250));
        let n = preview.len();
        preview[n / 2..].fill(0); // the scan data gone
        let f = crate::check::with_mpf(photo, &preview, true);
        // the cut preview may still decode (the pure-Rust decoder pads), so the check is the end
        // result: a thumbnail of the right size, whichever source made it
        let t = thumb(&f, 256);
        if cfg!(feature = "turbo") {
            let (t, _) = t.expect("the scaled decode at least");
            assert_eq!((t.width, t.height), (256, 171));
        }
    }

    #[cfg(feature = "turbo")]
    #[test]
    fn the_scaled_decode_applies_the_photo_orientation() {
        // stored 1200x800, EXIF orientation 6 (shown turned CW): the thumbnail is portrait
        let plain = jpeg(&picture(1200, 800, 200));
        let tagged = with_exif(&plain, 6, None);
        let (t, served) = thumb(&tagged, 256).unwrap();
        assert_eq!((t.width, t.height), (171, 256));
        assert_eq!(served, Served::Scaled);
        // turned CW, the stored left (dark) side is now on top
        let top = t.rgba[(t.width as usize / 2) * 4];
        let bottom =
            t.rgba[((t.height as usize - 1) * t.width as usize + t.width as usize / 2) * 4];
        assert!(top < bottom, "top {top} bottom {bottom}");
    }

    /// T-299: libjpeg-turbo's full decode is held to blik's ceiling at its allocation: 640 x 480
    /// (1.2 MB of RGBA) refused under 1 MB, decoded under 2; `turbo_size` reads the stored size.
    #[cfg(feature = "turbo")]
    #[test]
    fn the_full_decode_is_held_to_the_ceiling() {
        let bytes = jpeg(&picture(640, 480, 200));
        assert_eq!(turbo_size(&bytes), Some((640, 480)));
        assert_eq!(turbo_size(b"\x89PNG\r\n\x1a\n"), None);
        assert!(full_within(&bytes, 1).is_none());
        assert_eq!(
            full_within(&bytes, 2).map(|i| (i.width, i.height)),
            Some((640, 480))
        );
    }

    /// A small progressive JPEG, its frame header claiming `w` x `h`.
    #[cfg(feature = "turbo")]
    fn passes(w: u16, h: u16) -> Vec<u8> {
        let mut c = turbojpeg::Compressor::new().unwrap();
        c.set_progressive(true).unwrap();
        c.set_subsamp(turbojpeg::Subsamp::None).unwrap();
        let px = vec![90u8; 64 * 64 * 3];
        let mut b = c
            .compress_to_vec(turbojpeg::Image {
                pixels: px.as_slice(),
                width: 64,
                pitch: 64 * 3,
                height: 64,
                format: turbojpeg::PixelFormat::RGB,
            })
            .unwrap();
        let at = b.windows(2).position(|m| m == [0xFF, 0xC2]).unwrap();
        b[at + 5..at + 7].copy_from_slice(&h.to_be_bytes());
        b[at + 7..at + 9].copy_from_slice(&w.to_be_bytes());
        b
    }

    /// auditer 3054bde0 (T-566): a 200 KB file took 8.4 GB for a thumbnail, whose own size was all that was asked.
    #[cfg(feature = "turbo")]
    #[test]
    fn a_progressive_jpeg_is_held_to_the_ceiling_by_what_the_decoder_keeps() {
        use crate::turbo::{Jpeg, Pixels};
        let b = passes(30_000, 30_000);
        assert_eq!(
            super::kept_whole(&b),
            Some(((30_000, 30_000), 5_400_000_000))
        );
        let jpeg = Jpeg::open(&b).unwrap();
        let e = jpeg
            .decode((1, 8), Pixels::Rgba, 2048)
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("30000 x 30000 needs 5204 MB decoded, over the 2048 MB limit"),
            "{e}"
        );
        assert!(super::scaled_thumb(&b, 256).is_none());
        // the whole path says it too, and libjpeg-turbo itself keeps to what was claimed
        let e = crate::decode::decode_bytes(Some("jpg"), &b)
            .unwrap_err()
            .to_string();
        assert!(e.contains("over the"), "{e}");
        assert!(Jpeg::open(&passes(64, 64))
            .unwrap()
            .decode((1, 8), Pixels::Rgba, 1)
            .is_ok());
    }

    #[cfg(feature = "turbo")]
    #[test]
    fn libjpeg_turbo_stops_at_the_memory_it_was_given_and_at_100_passes() {
        use crate::turbo::{Jpeg, Pixels};
        let b = passes(5_000, 5_000);
        let mut jpeg = Jpeg::open(&b).unwrap();
        jpeg.forget_kept();
        let e = jpeg
            .decode((1, 8), Pixels::Rgba, 2048)
            .unwrap_err()
            .to_string();
        assert!(
            e.to_lowercase().contains("memory") || e.contains("backing store"),
            "{e}"
        );
        // the last pass again and again, as a file that costs time would have it
        let small = passes(64, 64);
        let scan = small.windows(2).rposition(|m| m == [0xFF, 0xDA]).unwrap();
        let (last, end) = (&small[scan..small.len() - 2], &small[small.len() - 2..]);
        let long = [&small[..small.len() - 2], &last.repeat(150), end].concat();
        let jpeg = Jpeg::open(&long).unwrap();
        let e = jpeg
            .decode((1, 1), Pixels::Rgba, 2048)
            .unwrap_err()
            .to_string();
        assert!(e.contains("100 scans"), "{e}");
        let e = crate::edit::optimize_jpeg(&long, false).unwrap_err();
        assert!(e.contains("passes, more than blik takes"), "{e}");
    }

    #[cfg(feature = "turbo")]
    fn lossless(w: usize, h: usize) -> (Vec<u8>, Vec<u8>) {
        let px: Vec<u8> = (0..w * h * 3).map(|i| (i / 7 % 256) as u8).collect();
        let mut c = turbojpeg::Compressor::new().unwrap();
        c.set_lossless(true).unwrap();
        let picture = turbojpeg::Image {
            pixels: px.as_slice(),
            width: w,
            pitch: w * 3,
            height: h,
            format: turbojpeg::PixelFormat::RGB,
        };
        (c.compress_to_vec(picture).unwrap(), px)
    }

    /// auditer 132b2ec4 (T-577): libjpeg-turbo gives a lossless JPEG at full size whatever scale it was told, so a
    /// buffer for an eighth of it was written past its end. 3.2.0 and later refuse rows too short for that, which a
    /// picture one pixel wide does not have.
    #[cfg(feature = "turbo")]
    #[test]
    fn a_lossless_jpeg_is_decoded_at_its_full_size_only() {
        use crate::turbo::{Jpeg, Pixels};
        for (w, h) in [(1usize, 4000usize), (320, 200)] {
            let (b, px) = lossless(w, h);
            for scale in [(1, 8), (1, 4), (1, 2), (2, 1)] {
                let e = Jpeg::open(&b)
                    .unwrap()
                    .decode(scale, Pixels::Rgba, 2048)
                    .map(|(out, w, h)| format!("{} bytes for {w} x {h}", out.len()))
                    .unwrap_err()
                    .to_string();
                assert!(e.contains("lossless"), "{w} x {h} at {scale:?}: {e}");
            }
            assert!(super::scaled_thumb(&b, 32).is_none());
            assert!(super::scaled_cover(&b, (1, 25)).is_none());
            assert!(crate::jpeg_turn::decode_within(&b, 6, 0, 2048).is_none());
            // the picture itself is shown, and gets its thumbnail from the whole of it
            let full = super::full(&b).unwrap();
            assert_eq!((full.width as usize, full.height as usize), (w, h));
            assert_eq!(full.rgba[..3], px[..3]);
            assert_eq!(full.rgba[full.rgba.len() - 4..][..3], px[px.len() - 3..]);
        }
    }

    #[test]
    fn colours_in_scans_of_their_own_are_kept_whole() {
        // SOF0 100 x 50, three colours at 2x2, 1x1, 1x1; then a scan of one or of all three
        let frame = [8, 0, 50, 0, 100, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1];
        let file = |first: u8| {
            let mut b = vec![0xFF, 0xD8, 0xFF, 0xC0, 0, 17];
            b.extend(frame);
            b.extend([0xFF, 0xDA, 0, 3, first]);
            b
        };
        assert!(!super::scans_apart(&file(3)));
        assert_eq!(super::kept_whole(&file(3)), None);
        assert!(super::scans_apart(&file(1)));
        assert_eq!(super::kept_whole(&file(1)), Some(((100, 50), 15_000)));
    }
}
