//! `blik check` (D-076, D-077): find damaged image files - read-only, nothing is moved.
//!
//! Spike S12 (journal 0057) measured which method sees which damage, and this module uses what won:
//! - JPEG: a marker walk to EOI (every truncation, 0.5 ms) + a full libjpeg-turbo decode (it reports
//!   truncation and lost sectors; blik's view decoder, zune-jpeg, pads them silently and is NOT used).
//! - PNG: every chunk CRC + IEND, then a decode.
//! - WebP (RIFF sizes), GIF (block walk to the trailer), HEIF / AVIF (ISOBMFF box sizes), then a
//!   decode. A damaged region INSIDE WebP / AVIF / HEIC picture data is invisible to every decoder -
//!   those formats carry no checksum - so only truncation and header damage are found there.
//! - TIFF, BMP, SVG: the decoder alone.
//!
//! Bytes after the image are a warning, except camera previews (a second JPEG after a JPEG's EOI)
//! and zero padding, which are normal.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::decode::DecodeError;

/// What a check found in one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    /// Readable, but something is off (bytes after the image).
    Warn(String),
    Damaged(String),
    /// Not looked at, and why: no image format blik reads, over the limit, or its decoder is not there.
    Unsupported(String),
}

/// The formats a check tells apart (by magic bytes, not extension).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Jpeg,
    Png,
    Webp,
    Gif,
    Heif,
    Tiff,
    Bmp,
    Svg,
    Jxl,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Jpeg => "JPEG",
            Kind::Png => "PNG",
            Kind::Webp => "WebP",
            Kind::Gif => "GIF",
            Kind::Heif => "HEIF/AVIF",
            Kind::Tiff => "TIFF",
            Kind::Bmp => "BMP",
            Kind::Jxl => "JPEG XL",
            Kind::Svg => "SVG",
        }
    }

    /// Whether damage inside the picture data can go unnoticed (no checksum over it).
    pub fn partial(self) -> bool {
        matches!(
            self,
            Kind::Webp | Kind::Heif | Kind::Tiff | Kind::Bmp | Kind::Jxl
        ) || (self == Kind::Jpeg && !cfg!(feature = "turbo"))
    }
}

/// The format of `bytes` by their magic, `ext` only for SVG (text has no magic).
pub fn sniff(ext: Option<&str>, bytes: &[u8]) -> Option<Kind> {
    if bytes.starts_with(&[0xFF, 0xD8]) {
        Some(Kind::Jpeg)
    } else if bytes.starts_with(PNG_SIGNATURE) {
        Some(Kind::Png)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(Kind::Webp)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(Kind::Gif)
    } else if crate::decode::looks_like_jxl(bytes) {
        Some(Kind::Jxl)
    } else if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        Some(Kind::Heif)
    } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        Some(Kind::Tiff)
    } else if bytes.starts_with(b"BM") {
        Some(Kind::Bmp)
    } else if crate::decode::is_vector(ext, bytes) {
        Some(Kind::Svg)
    } else {
        None
    }
}

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Check one file's bytes. A panic inside a decoder counts as damage, never escapes.
pub fn check_bytes(ext: Option<&str>, bytes: &[u8]) -> (Option<Kind>, Verdict) {
    let Some(kind) = sniff(ext, bytes) else {
        return (None, Verdict::Unsupported("no picture blik reads".into()));
    };
    let verdict = std::panic::catch_unwind(|| check_kind(kind, ext, bytes))
        .unwrap_or_else(|_| Verdict::Damaged("the decoder crashed on it (caught)".into()));
    (Some(kind), verdict)
}

fn check_kind(kind: Kind, ext: Option<&str>, bytes: &[u8]) -> Verdict {
    let walked = match kind {
        Kind::Jpeg => jpeg_walk(bytes),
        Kind::Png => png_walk(bytes),
        Kind::Webp => riff_walk(bytes),
        Kind::Gif => gif_walk(bytes),
        Kind::Heif => bmff_walk(bytes),
        Kind::Tiff | Kind::Bmp | Kind::Svg | Kind::Jxl => Ok(None),
    };
    let warning = match walked {
        Err(e) => return Verdict::Damaged(e),
        Ok(w) => w,
    };
    // an MP4 is built like a HEIC
    let video = kind == Kind::Heif && ext.is_some_and(|e| crate::scan::VIDEO_EXTS.contains(&e));
    let decoded = match kind {
        Kind::Jpeg => jpeg_decode(bytes),
        // without libheif the size walk is all there is
        Kind::Heif if !cfg!(feature = "heif") && !video => Ok(()),
        _ => crate::decode::decode_bytes(ext, bytes).map(|_| ()),
    };
    match (decoded, warning) {
        (Err(_), _) if video => Verdict::Unsupported("a video, no picture".into()),
        // T-622: such a picture was called damaged, and it was whole
        (Err(DecodeError::Unable(why)), _) => Verdict::Unsupported(why),
        (Err(e), _) => Verdict::Damaged(e.to_string()),
        (Ok(()), Some(w)) => Verdict::Warn(w),
        (Ok(()), None) => Verdict::Ok,
    }
}

#[cfg(feature = "turbo")]
fn jpeg_decode(bytes: &[u8]) -> Result<(), DecodeError> {
    jpeg_decode_within(bytes, crate::decode::max_mb())
}

/// [`jpeg_decode`] under `max_mb`: the size libjpeg-turbo reads from the header is held to blik's
/// decode ceiling (D-202) before the buffer exists (T-301, the class of T-299).
#[cfg(feature = "turbo")]
fn jpeg_decode_within(bytes: &[u8], max_mb: usize) -> Result<(), DecodeError> {
    // A libjpeg warning (premature end, corrupt data) is an error at this API (S12 finding 1).
    crate::decode::guarded(|| {
        crate::turbo::Jpeg::open(bytes)
            .map_err(DecodeError::Format)?
            .decode((1, 1), crate::turbo::Pixels::Rgb, max_mb)
            .map(|_| ())
    })
}

/// Without libjpeg-turbo the pure-Rust decoder runs; it pads damage silently, so only the marker walk
/// really checks (the summary says so).
#[cfg(not(feature = "turbo"))]
fn jpeg_decode(bytes: &[u8]) -> Result<(), DecodeError> {
    crate::decode::decode_bytes(Some("jpg"), bytes).map(|_| ())
}

/// `Ok(Some(warning))` = intact with something odd; `Err` = damaged.
type Walk = Result<Option<String>, String>;

/// A warning for bytes after an image: none for zero padding, else the count and the first bytes in
/// hex, so a false alarm on some camera's files explains itself.
fn trailing(rest: &[u8]) -> Option<String> {
    let odd = rest.iter().position(|b| *b != 0)?;
    Some(format!(
        "{} bytes after the end of the image (at +{odd}: {})",
        rest.len(),
        hex(&rest[odd..])
    ))
}

fn hex(b: &[u8]) -> String {
    let shown: Vec<String> = b.iter().take(8).map(|x| format!("{x:02x}")).collect();
    shown.join(" ")
}

/// Why a JPEG's structure is broken (cut off, a broken block), from the 0.5 ms marker walk; `None`
/// for an intact JPEG or any other format. The viewer uses it (T-045): the view decoder pads a cut-off
/// JPEG without an error.
pub fn jpeg_damage(bytes: &[u8]) -> Option<String> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    jpeg_end(bytes, 0).err()
}

/// Bytes between camera images that are not a problem: Panasonic starts each MPF image and ends the
/// file on a 512-byte boundary and leaves whatever was in its buffer in the gaps (owner diagnostic
/// 2026-10-07, journal 0060).
const CAMERA_SLACK: usize = 512;

/// The main JPEG's walk, then what follows it. With the camera's MPF index, every listed preview
/// must be where the index says and whole, and unlisted bytes may only be alignment slack. Without
/// one, 0x00 / 0xFF padding and chained whole JPEGs are normal. Anything else is a warning naming
/// where it starts.
fn jpeg_walk(b: &[u8]) -> Walk {
    let end = jpeg_end(b, 0)?;
    if end == b.len() {
        return Ok(None);
    }
    Ok(match mpf_images(b) {
        Some(images) => mpf_trailer(b, end, &images),
        None => chained_trailer(b, end),
    })
}

fn chained_trailer(b: &[u8], end: usize) -> Option<String> {
    let mut pos = end;
    loop {
        while pos < b.len() && (b[pos] == 0 || (b[pos] == 0xFF && b.get(pos + 1) != Some(&0xD8))) {
            pos += 1;
        }
        if pos == b.len() {
            return None;
        }
        if b[pos + 1..].first() != Some(&0xD8) {
            return Some(unexpected(b, end, pos));
        }
        match jpeg_end(b, pos) {
            Ok(e) => pos = e,
            Err(_) => {
                return Some(format!(
                    "a camera preview after the image is cut off ({} bytes after the end)",
                    b.len() - end
                ))
            }
        }
    }
}

fn mpf_trailer(b: &[u8], end: usize, images: &[Listed]) -> Option<String> {
    let mut covered = vec![(0, end)];
    // T-518: each place is walked once, and pictures that lie side by side are never longer together
    // than the file; an index of overlapping ones ends there instead of walking the file per entry
    let mut seen = std::collections::HashSet::new();
    let mut walked = end;
    for (
        i,
        &Listed {
            at: start, size, ..
        },
    ) in images.iter().enumerate().skip(1)
    {
        if !seen.insert((start, size)) {
            continue;
        }
        let stop = start.saturating_add(size);
        if size == 0 || stop > b.len() {
            return Some(format!(
                "camera preview {i} is cut off (listed up to byte {stop}, the file has {})",
                b.len()
            ));
        }
        if !b[start..].starts_with(&[0xFF, 0xD8]) {
            return Some(format!(
                "camera preview {i} is not where the camera's index says (byte {start}: {})",
                hex(&b[start..])
            ));
        }
        match jpeg_end(b, start) {
            Ok(e) if e <= stop => {
                covered.push((start, e));
                walked += e - start;
            }
            _ => return Some(format!("camera preview {i} is damaged")),
        }
        if walked > b.len() {
            return Some(format!("camera preview {i} lies over another picture"));
        }
    }
    covered.sort_unstable();
    let slack = |gap: &[u8]| gap.len() < CAMERA_SLACK || gap.iter().all(|x| *x == 0 || *x == 0xFF);
    let mut pos = 0;
    for (s, e) in covered {
        if s > pos && !slack(&b[pos..s]) {
            return Some(unexpected(b, end, pos));
        }
        pos = pos.max(e);
    }
    (!slack(&b[pos..])).then(|| unexpected(b, end, pos))
}

/// The warning for data after the image that is neither padding nor a camera preview.
fn unexpected(b: &[u8], end: usize, at: usize) -> String {
    format!(
        "{} bytes after the end of the image; unexpected data at +{} ({})",
        b.len() - end,
        at - end,
        hex(&b[at..])
    )
}

/// An image a camera's index lists.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Listed {
    /// Where it begins in the file.
    pub at: usize,
    pub size: usize,
    /// The photo itself, smaller. Not so a gain map (an Ultra HDR photo's grey picture of its brightness), the second eye
    /// of a stereo pair, or a part of a panorama.
    pub preview: bool,
}

/// The images the camera's MPF index (APP2 `MPF\0`) lists; the first is the main image (offset 0). Offsets of the others
/// count from the index's own TIFF header. `None` when there is no index or it cannot be read.
pub(crate) fn mpf_images(b: &[u8]) -> Option<Vec<Listed>> {
    let mut pos = 2usize;
    while pos + 4 <= b.len() && b[pos] == 0xFF {
        let m = b[pos + 1];
        if m == 0xDA {
            break;
        }
        let len = u16::from_be_bytes([b[pos + 2], b[pos + 3]]) as usize;
        let end = pos + 2 + len;
        if len < 2 || end > b.len() {
            return None;
        }
        let payload = &b[pos + 4..end];
        if m == 0xE2 && payload.starts_with(b"MPF\0") {
            return mpf_entries(&payload[4..], pos + 8);
        }
        pos = end;
    }
    None
}

fn mpf_entries(t: &[u8], base: usize) -> Option<Vec<Listed>> {
    let little = match t.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let rd16 = |o: usize| -> Option<usize> {
        let r: [u8; 2] = t.get(o..o + 2)?.try_into().ok()?;
        Some(if little {
            u16::from_le_bytes(r)
        } else {
            u16::from_be_bytes(r)
        } as usize)
    };
    let rd32 = |o: usize| -> Option<usize> {
        let r: [u8; 4] = t.get(o..o + 4)?.try_into().ok()?;
        Some(if little {
            u32::from_le_bytes(r)
        } else {
            u32::from_be_bytes(r)
        } as usize)
    };
    let ifd = rd32(4)?;
    for i in 0..rd16(ifd)? {
        let e = ifd + 2 + i * 12;
        if rd16(e)? != 0xB002 {
            continue;
        }
        let (count, off) = (rd32(e + 4)?, rd32(e + 8)?);
        let mut out = Vec::new();
        for k in 0..count / 16 {
            let q = off + k * 16;
            let (kind, size, offset) = (rd32(q)?, rd32(q + 4)?, rd32(q + 8)?);
            out.push(Listed {
                at: if k == 0 { 0 } else { base + offset },
                size,
                // "large thumbnail" in the index's own words; a gain map's kind is 0, "undefined"
                preview: kind & 0xFF_0000 == 0x01_0000,
            });
        }
        return Some(out);
    }
    None
}

/// Test data: `main` with an MPF index (APP2) listing it and `preview`, which follows right after it
/// (the camera layout without Panasonic's alignment bytes).
#[cfg(test)]
pub(crate) fn with_mpf(mut main: Vec<u8>, preview: &[u8], little: bool) -> Vec<u8> {
    let w16 = |v: u16| {
        if little {
            v.to_le_bytes()
        } else {
            v.to_be_bytes()
        }
    };
    let w32 = |v: u32| {
        if little {
            v.to_le_bytes()
        } else {
            v.to_be_bytes()
        }
    };
    let mut tiff: Vec<u8> = if little {
        b"II".to_vec()
    } else {
        b"MM".to_vec()
    };
    tiff.extend_from_slice(&w16(42));
    tiff.extend_from_slice(&w32(8));
    tiff.extend_from_slice(&w16(1));
    tiff.extend_from_slice(&w16(0xB002));
    tiff.extend_from_slice(&w16(7));
    tiff.extend_from_slice(&w32(32));
    tiff.extend_from_slice(&w32(26));
    tiff.extend_from_slice(&w32(0));
    tiff.extend_from_slice(&[0u8; 32]); // the two entries, patched below
    let mut seg = vec![0xFF, 0xE2];
    seg.extend_from_slice(&((2 + 4 + tiff.len()) as u16).to_be_bytes());
    seg.extend_from_slice(b"MPF\0");
    seg.extend_from_slice(&tiff);
    crate::jpeg_meta::splice_after_app0(&mut main, &seg);
    let base = main.windows(4).position(|w| w == b"MPF\0").unwrap() + 4;
    let main_len = main.len();
    main.extend_from_slice(preview);
    let entries = base + 26;
    let mut put = |at: usize, v: u32| main[at..at + 4].copy_from_slice(&w32(v));
    put(entries, 0x2003_0000); // the photo
    put(entries + 4, main_len as u32);
    put(entries + 16, 0x4001_0002); // its preview, the larger kind
    put(entries + 16 + 4, preview.len() as u32);
    put(entries + 16 + 8, (main_len - base) as u32);
    main
}

/// Test data (T-518): `main` with a little-endian MPF index of `n` entries besides its own, all naming
/// `preview`, which follows it, each `step` bytes further in and shorter than the one before.
#[cfg(test)]
pub(crate) fn with_mpf_index(mut main: Vec<u8>, preview: &[u8], n: u32, step: u32) -> Vec<u8> {
    let bytes = (n + 1) * 16;
    let mut tiff = b"II*\0\x08\0\0\0\x01\0\x02\xB0\x07\0".to_vec();
    tiff.extend_from_slice(&bytes.to_le_bytes());
    tiff.extend_from_slice(&26u32.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    tiff.resize(tiff.len() + bytes as usize, 0); // the entries, patched below
    let mut seg = vec![0xFF, 0xE2];
    seg.extend_from_slice(&((2 + 4 + tiff.len()) as u16).to_be_bytes());
    seg.extend_from_slice(b"MPF\0");
    seg.extend_from_slice(&tiff);
    crate::jpeg_meta::splice_after_app0(&mut main, &seg);
    let base = main.windows(4).position(|w| w == b"MPF\0").unwrap() + 4;
    let main_len = main.len();
    main.extend_from_slice(preview);
    for k in 0..n {
        let at = base + 26 + (k as usize + 1) * 16;
        let size = preview.len() as u32 - k * step;
        let offset = (main_len - base) as u32 + k * step;
        main[at..at + 4].copy_from_slice(&0x4001_0001u32.to_le_bytes());
        main[at + 4..at + 8].copy_from_slice(&size.to_le_bytes());
        main[at + 8..at + 12].copy_from_slice(&offset.to_le_bytes());
    }
    main
}

/// Walk one JPEG starting at `start` (its SOI) to its EOI; the offset just after the EOI.
fn jpeg_end(b: &[u8], start: usize) -> Result<usize, String> {
    let (mut pos, mut frame, mut scan) = (start + 2, false, false);
    loop {
        if pos + 2 > b.len() {
            return Err("cut off (no end-of-image marker)".into());
        }
        if b[pos] != 0xFF {
            return Err(format!("broken structure at byte {pos}"));
        }
        let m = b[pos + 1];
        match m {
            0xFF => {
                pos += 1;
                continue;
            }
            0xD9 => {
                if !(frame && scan) {
                    return Err("end-of-image marker before the image data".into());
                }
                return Ok(pos + 2);
            }
            0x01 | 0xD0..=0xD7 => {
                pos += 2;
                continue;
            }
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => frame = true,
            _ => {}
        }
        if pos + 4 > b.len() {
            return Err("cut off inside a header".into());
        }
        let len = u16::from_be_bytes([b[pos + 2], b[pos + 3]]) as usize;
        if len < 2 || pos + 2 + len > b.len() {
            return Err(format!("cut off (block at byte {pos} runs past the end)"));
        }
        pos += 2 + len;
        if m == 0xDA {
            scan = true;
            while pos + 1 < b.len() {
                if b[pos] == 0xFF {
                    match b[pos + 1] {
                        0x00 | 0xD0..=0xD7 => pos += 2,
                        0xFF => pos += 1,
                        _ => break,
                    }
                } else {
                    pos += 1;
                }
            }
        }
    }
}

fn png_walk(b: &[u8]) -> Walk {
    let mut pos = PNG_SIGNATURE.len();
    loop {
        if pos + 12 > b.len() {
            return Err("cut off (no IEND)".into());
        }
        let len = u32::from_be_bytes(b[pos..pos + 4].try_into().unwrap()) as usize;
        let end = pos
            .checked_add(12 + len)
            .filter(|e| *e <= b.len())
            .ok_or_else(|| format!("cut off (chunk at byte {pos} runs past the end)"))?;
        let crc = u32::from_be_bytes(b[end - 4..end].try_into().unwrap());
        if crc != crate::strip::crc32(&b[pos + 4..end - 4]) {
            return Err(format!("checksum mismatch in the chunk at byte {pos}"));
        }
        let kind = &b[pos + 4..pos + 8];
        pos = end;
        if kind == b"IEND" {
            return Ok(trailing(&b[pos..]));
        }
    }
}

fn riff_walk(b: &[u8]) -> Walk {
    let size = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize + 8;
    if size > b.len() {
        return Err(format!("cut off ({} of {size} bytes)", b.len()));
    }
    let mut pos = 12;
    while pos + 8 <= size {
        let len = u32::from_le_bytes(b[pos + 4..pos + 8].try_into().unwrap()) as usize;
        pos = pos
            .checked_add(8 + len + (len & 1))
            .filter(|e| *e <= size)
            .ok_or_else(|| format!("broken chunk at byte {pos}"))?;
    }
    if pos != size {
        return Err("chunks do not fill the file's stated size".into());
    }
    Ok(trailing(&b[size..]))
}

fn bmff_walk(b: &[u8]) -> Walk {
    let mut pos = 0usize;
    let mut mdat = false;
    while pos < b.len() {
        if pos + 8 > b.len() {
            return Err("cut off inside a box header".into());
        }
        let mut size = u32::from_be_bytes(b[pos..pos + 4].try_into().unwrap()) as usize;
        mdat |= &b[pos + 4..pos + 8] == b"mdat";
        if size == 1 {
            if pos + 16 > b.len() {
                return Err("cut off inside a box header".into());
            }
            size = u64::from_be_bytes(b[pos + 8..pos + 16].try_into().unwrap()) as usize;
        } else if size == 0 {
            size = b.len() - pos;
        }
        if size < 8 || pos.checked_add(size).is_none_or(|e| e > b.len()) {
            return Err(format!("cut off (box at byte {pos} runs past the end)"));
        }
        pos += size;
    }
    if !mdat {
        return Err("no image data box (mdat)".into());
    }
    Ok(None)
}

fn gif_walk(b: &[u8]) -> Walk {
    if b.len() < 13 {
        return Err("cut off inside the header".into());
    }
    let mut pos = 13;
    if b[10] & 0x80 != 0 {
        pos += 3 << ((b[10] & 7) + 1);
    }
    let sub_blocks = |mut p: usize| -> Result<usize, String> {
        loop {
            let n = *b.get(p).ok_or("cut off inside image data")? as usize;
            p += 1 + n;
            if n == 0 {
                return Ok(p);
            }
        }
    };
    loop {
        match b.get(pos) {
            None => return Err("cut off (no trailer)".into()),
            Some(0x3B) => return Ok(trailing(&b[pos + 1..])),
            Some(0x21) => pos = sub_blocks(pos + 2)?,
            Some(0x2C) => {
                let flags = *b.get(pos + 9).ok_or("cut off inside a frame header")?;
                pos += 10;
                if flags & 0x80 != 0 {
                    pos += 3 << ((flags & 7) + 1);
                }
                pos = sub_blocks(pos + 1)?;
            }
            Some(x) => return Err(format!("unknown block 0x{x:02x} at byte {pos}")),
        }
    }
}

// ---- the folder run ----

/// The files to check: a file is itself, a folder its images (`recursive`: and its subfolders').
pub fn expand(inputs: &[PathBuf], recursive: bool) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for input in inputs {
        if input.is_dir() {
            let found = crate::scan::scan_dir_with(input, recursive);
            if found.is_empty() {
                return Err(format!("no images in {}", input.display()));
            }
            files.extend(found);
        } else if input.is_file() {
            files.push(input.clone());
        } else {
            return Err(format!("not found: {}", input.display()));
        }
    }
    Ok(files)
}

/// The counts a run prints.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Summary {
    pub ok: usize,
    pub warned: usize,
    pub damaged: usize,
    pub unsupported: usize,
    pub unreadable: usize,
    pub bytes: u64,
    /// Files checked per format whose damage inside the picture data can go unnoticed.
    pub partial: std::collections::BTreeMap<Kind, usize>,
}

impl Summary {
    /// e.g. `check: 120 ok, 1 warning, 2 damaged, 0 unsupported, 0 unreadable; 812.4 MB read`
    pub fn line(&self) -> String {
        let mut s = format!(
            "check: {} ok, {} warning, {} damaged, {} unsupported, {} unreadable; {:.1} MB read",
            self.ok,
            self.warned,
            self.damaged,
            self.unsupported,
            self.unreadable,
            self.bytes as f64 / 1_000_000.0
        );
        if !self.partial.is_empty() {
            let kinds: Vec<String> = self
                .partial
                .iter()
                .map(|(k, n)| format!("{} {n}", k.name()))
                .collect();
            s += &format!(
                "; checked for cut-off and header damage only: {} (no checksum over the picture data)",
                kinds.join(", ")
            );
        }
        s
    }
}

/// Check `files` on `jobs` workers (0 = up to 4). `report` gets every file that is not plain ok, from
/// a worker thread, as it finishes.
pub fn run(files: &[PathBuf], jobs: usize, report: &(dyn Fn(&Path, &Verdict) + Sync)) -> Summary {
    let workers = match jobs {
        0 => std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .min(4),
        n => n,
    }
    .clamp(1, files.len().max(1));
    let next = AtomicUsize::new(0);
    let summary = Mutex::new(Summary::default());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(path) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let one = crate::os::read_file(path).map(|bytes| {
                        let ext = path
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(str::to_ascii_lowercase);
                        let (kind, verdict) = check_bytes(ext.as_deref(), &bytes);
                        (kind, verdict, bytes.len() as u64)
                    });
                    let mut s = summary.lock().unwrap_or_else(|p| p.into_inner());
                    match one {
                        Err(e) => {
                            s.unreadable += 1;
                            drop(s);
                            report(path, &Verdict::Damaged(format!("cannot read: {e}")));
                        }
                        Ok((kind, verdict, len)) => {
                            s.bytes += len;
                            match &verdict {
                                Verdict::Ok => s.ok += 1,
                                Verdict::Warn(_) => s.warned += 1,
                                Verdict::Damaged(_) => s.damaged += 1,
                                Verdict::Unsupported(_) => s.unsupported += 1,
                            }
                            let looked = !matches!(verdict, Verdict::Unsupported(_));
                            if let Some(k) = kind.filter(|k| looked && k.partial()) {
                                *s.partial.entry(k).or_default() += 1;
                            }
                            drop(s);
                            if verdict != Verdict::Ok {
                                report(path, &verdict);
                            }
                        }
                    }
                }
            });
        }
    });
    summary.into_inner().unwrap_or_else(|p| p.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::{encode, Format, Settings};

    fn photo(w: u32, h: u32) -> crate::DecodedImage {
        let rgba = (0..w * h)
            .flat_map(|i| {
                let (x, y) = (i % w, i / w);
                [
                    ((x * 7) ^ (y * 3)) as u8,
                    (x * 255 / w) as u8,
                    (y * 255 / h) as u8,
                    255,
                ]
            })
            .collect();
        crate::DecodedImage {
            width: w,
            height: h,
            rgba,
        }
    }

    fn file(format: Format, lossless: bool) -> Vec<u8> {
        let s = Settings {
            quality: 85,
            avif_speed: 10,
            webp_lossless: lossless,
        };
        encode(&photo(256, 160), format, s, None).unwrap().bytes
    }

    fn damaged(v: &Verdict) -> bool {
        matches!(v, Verdict::Damaged(_))
    }

    fn cut(b: &[u8], pct: usize) -> Vec<u8> {
        b[..b.len() * pct / 100].to_vec()
    }

    /// T-622: `blik check a.mp4` said that the video is damaged.
    #[test]
    fn a_video_is_not_checked() {
        let mp4 = b"\0\0\0\x10ftypisom\0\0\0\0\0\0\0\x0cmdat1234";
        let got = check_bytes(Some("mp4"), mp4).1;
        assert_eq!(got, Verdict::Unsupported("a video, no picture".into()));
        assert!(matches!(
            check_bytes(Some("mp4"), &mp4[..20]).1,
            Verdict::Damaged(_)
        ));
    }

    #[cfg(feature = "turbo")]
    #[test]
    fn the_jpeg_check_is_held_to_the_ceiling() {
        let s = Settings {
            quality: 85,
            avif_speed: 10,
            webp_lossless: false,
        };
        // 640 x 480 x 4 = 1.17 MB: over a 1 MB ceiling, under 2 MB
        let b = encode(&photo(640, 480), Format::Jpeg, s, None)
            .unwrap()
            .bytes;
        let e = jpeg_decode_within(&b, 1).unwrap_err();
        assert!(matches!(e, DecodeError::Unable(_)), "{e}");
        assert!(e.to_string().contains("over the 1 MB limit"), "{e}");
        assert!(jpeg_decode_within(&b, 2).is_ok());
    }

    #[test]
    fn good_files_are_ok() {
        for (f, lossless) in [
            (Format::Jpeg, false),
            (Format::Png, false),
            (Format::Webp, true),
            (Format::Webp, false),
        ] {
            let b = file(f, lossless);
            assert_eq!(check_bytes(None, &b).1, Verdict::Ok, "{f:?} {lossless}");
        }
    }

    #[test]
    fn truncation_is_found_in_every_format() {
        for (f, lossless) in [
            (Format::Jpeg, false),
            (Format::Png, false),
            (Format::Webp, true),
            (Format::Webp, false),
        ] {
            let b = file(f, lossless);
            for pct in [10, 50, 90, 99] {
                let (_, v) = check_bytes(None, &cut(&b, pct));
                assert!(damaged(&v), "{f:?} cut at {pct}%: {v:?}");
            }
        }
    }

    #[cfg(feature = "turbo")]
    #[test]
    fn a_zeroed_sector_in_a_jpeg_is_found() {
        // big enough that the zeroed block lands inside the scan
        let s = Settings {
            quality: 90,
            avif_speed: 10,
            webp_lossless: false,
        };
        let mut b = encode(&photo(1024, 768), Format::Jpeg, s, None)
            .unwrap()
            .bytes;
        let start = b.len() / 2;
        b[start..start + 4096].fill(0);
        assert!(jpeg_walk(&b).is_ok(), "the structure still looks whole");
        assert!(damaged(&check_bytes(None, &b).1));
    }

    #[test]
    fn png_checksums_catch_one_flipped_bit() {
        let mut b = file(Format::Png, false);
        let at = b.len() / 2;
        b[at] ^= 0x10;
        assert!(damaged(&check_bytes(None, &b).1));
    }

    #[test]
    fn trailing_bytes_warn_but_camera_previews_and_padding_do_not() {
        let jpeg = file(Format::Jpeg, false);
        let mut with_preview = jpeg.clone();
        with_preview.extend_from_slice(&jpeg);
        assert_eq!(check_bytes(None, &with_preview).1, Verdict::Ok);
        let mut padded = jpeg.clone();
        padded.extend_from_slice(&[0u8; 512]);
        assert_eq!(check_bytes(None, &padded).1, Verdict::Ok);
        let mut junk = jpeg.clone();
        junk.extend_from_slice(b"junk");
        match check_bytes(None, &junk).1 {
            Verdict::Warn(w) => assert!(
                w.contains("4 bytes") && w.contains("at +0 (6a 75 6e 6b"),
                "{w}"
            ),
            v => panic!("{v:?}"),
        }
        let mut png = file(Format::Png, false);
        png.extend_from_slice(b"junk");
        assert!(matches!(check_bytes(None, &png).1, Verdict::Warn(_)));
    }

    #[test]
    fn padded_and_chained_camera_previews_are_normal() {
        let jpeg = file(Format::Jpeg, false);
        for pad in [0x00u8, 0xFF] {
            let mut f = jpeg.clone();
            f.extend_from_slice(&[pad; 300]);
            f.extend_from_slice(&jpeg);
            f.extend_from_slice(&[0u8; 17]);
            f.extend_from_slice(&jpeg);
            assert_eq!(check_bytes(None, &f).1, Verdict::Ok, "padding {pad:#x}");
        }
        let mut cut = jpeg.clone();
        cut.extend_from_slice(&[0u8; 64]);
        cut.extend_from_slice(&jpeg[..jpeg.len() / 2]);
        match check_bytes(None, &cut).1 {
            Verdict::Warn(w) => assert!(w.contains("preview after the image is cut off"), "{w}"),
            v => panic!("{v:?}"),
        }
        let mut odd = jpeg.clone();
        odd.extend_from_slice(&[0u8; 8]);
        odd.extend_from_slice(b"MPF\0rest");
        match check_bytes(None, &odd).1 {
            Verdict::Warn(w) => assert!(w.contains("at +8 (4d 50 46 00"), "{w}"),
            v => panic!("{v:?}"),
        }
    }

    /// A Panasonic-style file: main JPEG with an MPF index, junk up to the next 512 boundary, the
    /// preview there, junk to the next 512 multiple (the owner's diagnostic, journal 0060).
    fn panasonic(little: bool) -> Vec<u8> {
        let w16 = |v: u16| {
            if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            }
        };
        let w32 = |v: u32| {
            if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            }
        };
        let mut tiff: Vec<u8> = if little {
            b"II".to_vec()
        } else {
            b"MM".to_vec()
        };
        tiff.extend_from_slice(&w16(42));
        tiff.extend_from_slice(&w32(8));
        tiff.extend_from_slice(&w16(1));
        tiff.extend_from_slice(&w16(0xB002));
        tiff.extend_from_slice(&w16(7));
        tiff.extend_from_slice(&w32(32));
        tiff.extend_from_slice(&w32(26));
        tiff.extend_from_slice(&w32(0));
        tiff.extend_from_slice(&[0u8; 32]); // the two entries, patched below
        let mut seg = vec![0xFF, 0xE2];
        seg.extend_from_slice(&((2 + 4 + tiff.len()) as u16).to_be_bytes());
        seg.extend_from_slice(b"MPF\0");
        seg.extend_from_slice(&tiff);
        let mut main = file(Format::Jpeg, false);
        crate::jpeg_meta::splice_after_app0(&mut main, &seg);
        let base = main.windows(4).position(|w| w == b"MPF\0").unwrap() + 4;
        let main_len = main.len();
        let preview = file(Format::Jpeg, false);
        // the next 512 boundary, at least one junk byte away (the owner's files: 165 / 258 bytes)
        let start = (main_len + 1).div_ceil(512) * 512;
        let mut f = main;
        f.extend((main_len..start).map(|i| (i * 7 % 251) as u8));
        f.extend_from_slice(&preview);
        let total = f.len().div_ceil(512) * 512;
        f.extend((f.len()..total).map(|i| (i * 13 % 251) as u8 | 1));
        let entries = base + 26;
        let put = |f: &mut Vec<u8>, at: usize, v: u32| f[at..at + 4].copy_from_slice(&w32(v));
        put(&mut f, entries + 4, main_len as u32);
        put(&mut f, entries + 16 + 4, preview.len() as u32);
        put(&mut f, entries + 16 + 8, (start - base) as u32);
        f
    }

    #[test]
    fn camera_previews_with_alignment_junk_are_normal() {
        for little in [true, false] {
            let f = panasonic(little);
            assert_eq!(f.len() % 512, 0);
            assert_eq!(check_bytes(None, &f).1, Verdict::Ok, "little {little}");
            // the copy lost its last 1000 bytes: the preview is cut, the photo itself is whole
            match check_bytes(None, &f[..f.len() - 1000]).1 {
                Verdict::Warn(w) => assert!(w.contains("camera preview 1 is cut off"), "{w}"),
                v => panic!("{v:?}"),
            }
            // 4 KiB of something unlisted after everything: a warning that says where the unlisted run
            // starts (right after the preview: the alignment tail joins it)
            let mut extra = f.clone();
            extra.extend((0..4096).map(|i| (i % 7 + 1) as u8));
            match check_bytes(None, &extra).1 {
                Verdict::Warn(w) => {
                    let end = jpeg_end(&f, 0).unwrap();
                    let total = format!("{} bytes after the end", extra.len() - end);
                    assert!(
                        w.contains(&total) && w.contains("unexpected data at +"),
                        "{w}"
                    )
                }
                v => panic!("{v:?}"),
            }
        }
    }

    #[test]
    fn unknown_bytes_are_unsupported_and_heif_sizes_are_walked() {
        let none = check_bytes(None, b"plain text").1;
        assert!(matches!(none, Verdict::Unsupported(_)));
        // ftyp + a cut-off mdat box
        let mut heif = Vec::new();
        heif.extend_from_slice(&16u32.to_be_bytes());
        heif.extend_from_slice(b"ftypheic\0\0\0\0");
        heif.extend_from_slice(&1000u32.to_be_bytes());
        heif.extend_from_slice(b"mdat");
        heif.extend_from_slice(&[1u8; 100]);
        let (kind, v) = check_bytes(None, &heif);
        assert_eq!(kind, Some(Kind::Heif));
        assert!(damaged(&v), "{v:?}");
    }

    #[test]
    fn gif_walk_finds_the_trailer() {
        let mut g = Vec::new();
        image::RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255]))
            .write_to(&mut std::io::Cursor::new(&mut g), image::ImageFormat::Gif)
            .unwrap();
        assert_eq!(check_bytes(None, &g).1, Verdict::Ok);
        assert!(damaged(&check_bytes(None, &g[..g.len() - 1]).1));
    }

    #[test]
    fn run_counts_and_reports() {
        let dir = std::env::temp_dir().join(format!("blik-check-{}", std::process::id()));
        crate::testutil::remove_tree(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let good = file(Format::Jpeg, false);
        std::fs::write(dir.join("a.jpg"), &good).unwrap();
        std::fs::write(dir.join("b.jpg"), cut(&good, 50)).unwrap();
        std::fs::write(dir.join("c.webp"), file(Format::Webp, true)).unwrap();
        let files = expand(std::slice::from_ref(&dir), false).unwrap();
        let reported = Mutex::new(Vec::new());
        let s = run(&files, 2, &|p, v| {
            reported
                .lock()
                .unwrap()
                .push((p.file_name().unwrap().to_owned(), damaged(v)))
        });
        assert_eq!((s.ok, s.damaged, s.warned), (2, 1, 0));
        assert_eq!(s.partial.get(&Kind::Webp), Some(&1));
        assert_eq!(*reported.lock().unwrap(), [("b.jpg".into(), true)]);
        assert!(s
            .line()
            .contains("WebP 1 (no checksum over the picture data)"));
        assert!(expand(&[dir.join("nope")], false).is_err());
        crate::testutil::remove_tree(&dir);
    }
}
