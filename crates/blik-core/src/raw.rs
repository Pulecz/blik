//! Camera RAW files by their embedded preview (T-053, D-286, D-288, DESIGN 31): the largest JPEG a
//! camera stored inside its RAW, turned by the RAW's own orientation. blik develops no sensor data.
//!
//! [`preview_jpeg`] hands the viewer, the grid and the batch decoders a plain JPEG: the preview's
//! bytes with its EXIF block replaced by one holding only the RAW's orientation, so every JPEG path
//! (libjpeg-turbo, the scaled first paint, the turn in strips, colour management) takes it as any
//! other JPEG. The reader walks the container (spike S7: TIFF IFDs, RAF's header, CR3's CMT1 box)
//! and scans for JPEG markers when the tables name no JPEG of [`BIG`] px or more.

use std::collections::HashSet;
use std::path::Path;

/// The RAW formats blik opens (D-286), lowercase extensions.
pub const VIEW_RAW_EXTS: &[&str] = &[
    "cr2", "cr3", "nef", "arw", "rw2", "orf", "raf", "pef", "dng",
];

/// A preview at least this long on its long side ends the table walk without a scan.
const BIG: u32 = 1024;

/// The most IFDs a walk queues, and the most JPEG offsets it keeps (a hostile file's loops end here).
const MAX_IFDS: usize = 64;

/// Whether `ext` (any case) is a RAW format blik opens.
pub fn is_raw_ext(ext: Option<&str>) -> bool {
    ext.is_some_and(|e| VIEW_RAW_EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Whether the file at `p` is a RAW blik opens, by its extension.
pub fn is_raw_path(p: &Path) -> bool {
    is_raw_ext(p.extension().and_then(|e| e.to_str()))
}

/// Whether `bytes` are a RAW: by the extension, or by a signature only RAWs carry (RAF, CR3,
/// ORF, RW2; the plain TIFF ones need the extension, a TIFF would read as one otherwise).
pub fn is_raw(ext: Option<&str>, bytes: &[u8]) -> bool {
    is_raw_ext(ext) || signature(bytes).is_some()
}

fn signature(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"FUJIFILMCCD-RAW") {
        Some("RAF")
    } else if b.get(4..12) == Some(b"ftypcrx ") {
        Some("CR3")
    } else if b.starts_with(b"IIRO") || b.starts_with(b"IIRS") || b.starts_with(b"MMOR") {
        Some("ORF")
    } else if b.starts_with(b"IIU\0") {
        Some("RW2")
    } else {
        None
    }
}

/// A RAW's format name for `i` ("RW2"), from its signature, else its extension.
pub fn format_name(ext: Option<&str>, bytes: &[u8]) -> String {
    signature(bytes)
        .map(str::to_string)
        .unwrap_or_else(|| ext.unwrap_or_default().to_ascii_uppercase())
}

/// The largest embedded JPEG of a RAW: its byte range, its size as stored and the RAW's
/// orientation (EXIF 1-8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub start: usize,
    pub end: usize,
    pub width: u32,
    pub height: u32,
    pub orientation: u16,
}

fn u16_at(b: &[u8], o: usize, le: bool) -> Option<u16> {
    let s: [u8; 2] = b.get(o..o.checked_add(2)?)?.try_into().ok()?;
    Some(if le {
        u16::from_le_bytes(s)
    } else {
        u16::from_be_bytes(s)
    })
}

fn u32_at(b: &[u8], o: usize, le: bool) -> Option<u32> {
    let s: [u8; 4] = b.get(o..o.checked_add(4)?)?.try_into().ok()?;
    Some(if le {
        u32::from_le_bytes(s)
    } else {
        u32::from_be_bytes(s)
    })
}

/// A baseline or progressive JPEG starting at `off`: its stored width, height and end (one past
/// its EOI). `None` for a lossless or hierarchical JPEG (a RAW's sensor data) or a broken one.
#[cfg(test)]
fn jpeg_at(b: &[u8], off: usize) -> Option<(u32, u32, usize)> {
    let mut budget = usize::MAX;
    jpeg_walk(b, off, &mut budget)
}

/// The bytes all JPEG walks of one `find_preview` may pass over together: four times the file and
/// 1 MiB. A real RAW walks its previews once and fails its few false starts within a few bytes,
/// well under one file's length; a crafted file of false starts whose marker chains each run to its
/// end (auditer 88ca0337633e6902: `FF D8 FF E0 FF FE 00 00` repeated, n/8 starts walking n bytes
/// each, minutes for a 200 MB body) stops after about four of them.
fn walk_budget(len: usize) -> usize {
    len.saturating_mul(4).saturating_add(1 << 20)
}

/// `jpeg_at` charged to `budget`: the bytes it passes over from `off` are taken from it, and the
/// walk ends (`None`) where the budget does. One `find_preview` shares one budget.
fn jpeg_walk(b: &[u8], off: usize, budget: &mut usize) -> Option<(u32, u32, usize)> {
    // An offset read from the file may point past its end: nothing to walk there, and the charge
    // below needs `off <= stop` (T-467, auditer 9566a7792038250b: `clamp` panicked).
    if off >= b.len() {
        return None;
    }
    let stop = off.saturating_add(*budget).min(b.len());
    let mut reach = off;
    let found = jpeg_in(b.get(..stop)?, off, &mut reach);
    *budget -= reach.clamp(off, stop) - off;
    found
}

/// The walk of `jpeg_at` inside `b`; `reach` is set to the furthest byte it read, so the caller
/// charges what a failed walk cost as well as a found one.
fn jpeg_in(b: &[u8], off: usize, reach: &mut usize) -> Option<(u32, u32, usize)> {
    if b.get(off..off.checked_add(3)?)? != [0xFF, 0xD8, 0xFF] {
        return None;
    }
    let mut i = off + 2;
    let mut size = None;
    loop {
        // fill bytes before a marker
        while b.get(i) == Some(&0xFF) && b.get(i + 1) == Some(&0xFF) {
            i += 1;
        }
        *reach = i;
        if *b.get(i)? != 0xFF {
            return None;
        }
        let marker = *b.get(i + 1)?;
        i += 2;
        match marker {
            0xD9 => return size.map(|(w, h)| (w, h, i)),
            0x01 | 0xD0..=0xD7 => continue,
            0xD8 => return None,
            _ => {}
        }
        let len = u16_at(b, i, false)? as usize;
        if len < 2 {
            return None;
        }
        match marker {
            0xC0..=0xC2 => {
                let h = u32::from(u16_at(b, i + 3, false)?);
                let w = u32::from(u16_at(b, i + 5, false)?);
                size = Some((w, h));
            }
            // lossless, hierarchical and arithmetic-coded frames: not a preview
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return None,
            _ => {}
        }
        i += len;
        if marker == 0xDA {
            // the entropy-coded data runs to the next marker that is no stuffed 00 or restart
            loop {
                *reach = i;
                let Some(p) = b.get(i..)?.iter().position(|&x| x == 0xFF) else {
                    *reach = b.len(); // the search read to the end
                    return None;
                };
                let j = i + p;
                *reach = j;
                let next = *b.get(j + 1)?;
                if next == 0x00 || next == 0xFF || (0xD0..=0xD7).contains(&next) {
                    i = j + 1;
                } else {
                    i = j;
                    break;
                }
            }
        }
    }
}

/// What a TIFF walk found: JPEG offsets (absolute) and IFD0's orientation.
#[derive(Default)]
struct Walked {
    jpegs: Vec<usize>,
    orientation: Option<u16>,
}

impl Walked {
    /// Keeps a JPEG's offset, once, up to [`MAX_IFDS`] of them (a RAW names fewer than ten).
    fn jpeg(&mut self, off: usize) {
        if self.jpegs.len() < MAX_IFDS && !self.jpegs.contains(&off) {
            self.jpegs.push(off);
        }
    }
}

/// The directories a walk has still to read. An offset counts against [`MAX_IFDS`] when it is queued
/// and not when it is read, so no table in a file makes the queue longer (T-517).
#[derive(Default)]
struct Dirs {
    waiting: Vec<(usize, bool)>,
    seen: HashSet<usize>,
}

impl Dirs {
    fn queue(&mut self, ifd: usize, is_ifd0: bool) {
        if ifd != 0 && self.seen.len() < MAX_IFDS && self.seen.insert(ifd) {
            self.waiting.push((ifd, is_ifd0));
        }
    }
}

/// Walk the TIFF structure whose header is at `base` (its offsets count from there): IFD0 and its
/// chain, SubIFDs, the EXIF IFD; JPEGInterchangeFormat, single JPEG strips and Panasonic's
/// JpgFromRaw (tag 0x2E). Accepts ORF's and RW2's own magic numbers. Returns how many directories
/// it queued.
fn walk_tiff(b: &[u8], base: usize, out: &mut Walked) -> usize {
    let le = match b.get(base..base + 2) {
        Some(b"II") => true,
        Some(b"MM") => false,
        _ => return 0,
    };
    let Some(first) = u32_at(b, base + 4, le) else {
        return 0;
    };
    let mut dirs = Dirs::default();
    dirs.queue(first as usize, true);
    while let Some((ifd, is_ifd0)) = dirs.waiting.pop() {
        let at = base + ifd;
        let Some(n) = u16_at(b, at, le) else {
            continue;
        };
        let (mut jpeg_off, mut strip, mut compression) = (None, None, None);
        for e in 0..usize::from(n) {
            let p = at + 2 + e * 12;
            let (Some(tag), Some(kind), Some(count), Some(value)) = (
                u16_at(b, p, le),
                u16_at(b, p + 2, le),
                u32_at(b, p + 4, le),
                u32_at(b, p + 8, le),
            ) else {
                break;
            };
            // a SHORT sits in the first two bytes of the value field
            let short = if kind == 3 {
                u16_at(b, p + 8, le).map(u32::from)
            } else {
                Some(value)
            };
            match tag {
                0x0112 if is_ifd0 => out.orientation = short.and_then(|v| u16::try_from(v).ok()),
                0x0103 => compression = short,
                0x0111 if count == 1 => strip = short,
                0x0201 => jpeg_off = Some(value),
                0x002E => out.jpeg(base + value as usize),
                0x014A | 0x8769 => {
                    if count == 1 {
                        dirs.queue(value as usize, false);
                    } else {
                        for k in 0..(count as usize).min(MAX_IFDS) {
                            if let Some(o) = u32_at(b, base + value as usize + 4 * k, le) {
                                dirs.queue(o as usize, false);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(o) = jpeg_off {
            out.jpeg(base + o as usize);
        }
        if let (Some(o), Some(6 | 7)) = (strip, compression) {
            out.jpeg(base + o as usize);
        }
        // the chain's next IFD describes a thumbnail: never IFD0's orientation
        if let Some(next) = u32_at(b, at + 2 + usize::from(n) * 12, le) {
            dirs.queue(next as usize, false);
        }
    }
    dirs.seen.len()
}

/// The orientation in the EXIF block of the JPEG at `off`.
fn jpeg_exif_orientation(b: &[u8], off: usize) -> Option<u16> {
    let mut i = off + 2;
    while *b.get(i)? == 0xFF {
        let marker = *b.get(i + 1)?;
        if marker == 0xDA {
            return None;
        }
        let len = u16_at(b, i + 2, false)? as usize;
        if marker == 0xE1 && b.get(i + 4..i + 10)? == b"Exif\0\0" {
            let mut w = Walked::default();
            walk_tiff(b, i + 10, &mut w);
            return w.orientation;
        }
        i += 2 + len;
    }
    None
}

/// The largest embedded JPEG of a RAW and the RAW's orientation; `None` when it holds no JPEG.
pub fn find_preview(b: &[u8]) -> Option<Preview> {
    let mut walked = Walked::default();
    let mut from_jpeg_exif = false;
    if b.starts_with(b"FUJIFILMCCD-RAW") {
        // RAF: the JPEG's offset at byte 84; its EXIF is the RAW's
        if let Some(o) = u32_at(b, 84, false) {
            walked.jpegs.push(o as usize);
        }
        from_jpeg_exif = true;
    } else if b.get(4..8) == Some(b"ftyp") {
        // CR3: IFD0 is the TIFF in the CMT1 box near the start; the JPEGs are found by the scan
        let head = &b[..b.len().min(1 << 16)];
        if let Some(p) = head.windows(4).position(|w| w == b"CMT1") {
            let mut cmt = Walked::default();
            walk_tiff(b, p + 4, &mut cmt);
            walked.orientation = cmt.orientation;
        }
    } else {
        walk_tiff(b, 0, &mut walked);
    }
    let mut best: Option<Preview> = None;
    let mut budget = walk_budget(b.len());
    // The JPEG at `off` kept when it is the largest yet; its end, or `None` for no JPEG there.
    let take = |best: &mut Option<Preview>, off: usize, budget: &mut usize| {
        let (width, height, end) = jpeg_walk(b, off, budget)?;
        let bigger = best.as_ref().is_none_or(|p| {
            u64::from(width) * u64::from(height) > u64::from(p.width) * u64::from(p.height)
        });
        if bigger {
            *best = Some(Preview {
                start: off,
                end,
                width,
                height,
                orientation: 1,
            });
        }
        Some(end)
    };
    for &off in &walked.jpegs {
        take(&mut best, off, &mut budget);
    }
    if best.as_ref().is_none_or(|p| p.width.max(p.height) < BIG) {
        let mut i = 0;
        while budget > 0 {
            let Some(p) = b
                .get(i..)
                .and_then(|s| s.windows(3).position(|w| w == [0xFF, 0xD8, 0xFF]))
            else {
                break;
            };
            let off = i + p;
            // past a JPEG found, so its own thumbnail inside is not counted again
            i = take(&mut best, off, &mut budget).unwrap_or(off + 3);
        }
    }
    let mut preview = best?;
    let orientation = if from_jpeg_exif {
        jpeg_exif_orientation(b, preview.start)
    } else {
        walked
            .orientation
            .or_else(|| jpeg_exif_orientation(b, preview.start))
    };
    preview.orientation = orientation.filter(|o| (1..=8).contains(o)).unwrap_or(1);
    Some(preview)
}

/// An EXIF APP1 segment holding only `orientation` (a little-endian TIFF with one IFD entry).
pub(crate) fn orientation_app1(orientation: u16) -> Vec<u8> {
    let mut tiff = Vec::with_capacity(26);
    tiff.extend_from_slice(b"II*\0");
    tiff.extend_from_slice(&8u32.to_le_bytes());
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&0x0112u16.to_le_bytes());
    tiff.extend_from_slice(&3u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&u32::from(orientation).to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    let len = (2 + 6 + tiff.len()) as u16;
    let mut seg = vec![0xFF, 0xE1];
    seg.extend_from_slice(&len.to_be_bytes());
    seg.extend_from_slice(b"Exif\0\0");
    seg.extend_from_slice(&tiff);
    seg
}

/// The preview of a RAW as a plain JPEG: its bytes with every EXIF APP1 replaced by one that holds
/// only the RAW's orientation (other segments, an ICC profile included, kept). `None` for bytes
/// that are no RAW or hold no JPEG.
pub fn preview_jpeg(ext: Option<&str>, bytes: &[u8]) -> Option<(Vec<u8>, Preview)> {
    if !is_raw(ext, bytes) {
        return None;
    }
    let p = find_preview(bytes)?;
    let jpeg = &bytes[p.start..p.end];
    let mut out = Vec::with_capacity(jpeg.len() + 40);
    out.extend_from_slice(&jpeg[..2]);
    out.extend_from_slice(&orientation_app1(p.orientation));
    let mut i = 2;
    // the segments before the frame: drop the EXIF ones, keep the rest
    while i + 4 <= jpeg.len() && jpeg[i] == 0xFF && (0xE0..=0xEF).contains(&jpeg[i + 1]) {
        let len = usize::from(u16::from_be_bytes([jpeg[i + 2], jpeg[i + 3]]));
        let end = (i + 2 + len).min(jpeg.len());
        let exif = jpeg[i + 1] == 0xE1 && jpeg.get(i + 4..i + 10) == Some(b"Exif\0\0");
        if !exif {
            out.extend_from_slice(&jpeg[i..end]);
        }
        i = end;
    }
    out.extend_from_slice(&jpeg[i..]);
    Some((out, p))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small JPEG of one colour (the image crate's encoder), `w` x `h`.
    fn jpeg(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(w, h, image::Rgb(rgb));
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
            .encode_image(&img)
            .unwrap();
        out
    }

    /// One IFD entry, little-endian.
    fn entry(tag: u16, kind: u16, count: u32, value: u32) -> Vec<u8> {
        let mut e = Vec::new();
        e.extend_from_slice(&tag.to_le_bytes());
        e.extend_from_slice(&kind.to_le_bytes());
        e.extend_from_slice(&count.to_le_bytes());
        e.extend_from_slice(&value.to_le_bytes());
        e
    }

    /// A little-endian TIFF RAW: IFD0 with the orientation and JPEGInterchangeFormat -> `small`,
    /// a SubIFD whose single JPEG strip (compression 6) is `big`, and IFD1 in IFD0's chain saying
    /// orientation 1 (a thumbnail's, never the picture's): the NEF / DNG / ARW / PEF / CR2 shape.
    fn tiff_raw(orientation: u16, small: &[u8], big: &[u8]) -> Vec<u8> {
        let ifd0 = 8u32;
        let sub = ifd0 + 2 + 4 * 12 + 4;
        let ifd1 = sub + 2 + 2 * 12 + 4;
        let small_off = ifd1 + 2 + 12 + 4;
        let big_off = small_off + small.len() as u32;
        let mut b = b"II*\0".to_vec();
        b.extend_from_slice(&ifd0.to_le_bytes());
        b.extend_from_slice(&4u16.to_le_bytes());
        for e in [
            entry(0x0112, 3, 1, u32::from(orientation)),
            entry(0x014A, 4, 1, sub),
            entry(0x0201, 4, 1, small_off),
            entry(0x0202, 4, 1, small.len() as u32),
        ] {
            b.extend_from_slice(&e);
        }
        b.extend_from_slice(&ifd1.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&entry(0x0103, 3, 1, 6));
        b.extend_from_slice(&entry(0x0111, 4, 1, big_off));
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&entry(0x0112, 3, 1, 1));
        b.extend_from_slice(&0u32.to_le_bytes());
        assert_eq!(b.len() as u32, small_off);
        b.extend_from_slice(small);
        b.extend_from_slice(big);
        b
    }

    #[test]
    fn jpeg_at_reads_size_and_end_and_refuses_lossless() {
        let j = jpeg(40, 30, [200, 10, 10]);
        let mut b = vec![0u8; 5];
        b.extend_from_slice(&j);
        b.extend_from_slice(b"tail");
        assert_eq!(jpeg_at(&b, 5), Some((40, 30, 5 + j.len())));
        let mut lossless = j.clone();
        let sof = lossless.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
        lossless[sof + 1] = 0xC3;
        assert_eq!(jpeg_at(&lossless, 0), None);
        assert_eq!(jpeg_at(b"\xFF\xD8\xFF\xE0", 0), None, "truncated");
    }

    /// auditer 88ca0337633e6902: in a file of this 8-byte unit every start's marker chain runs to
    /// the file's end (65538 bytes a segment, 2 more than a multiple of 8). The walks share one
    /// budget, so the scan stops after a few of them, not one per start.
    #[test]
    fn a_file_of_false_starts_is_walked_a_few_times_not_once_per_start() {
        let unit = [0xFF, 0xD8, 0xFF, 0xE0, 0xFF, 0xFE, 0x00, 0x00];
        let b: Vec<u8> = unit.iter().copied().cycle().take(32 << 20).collect();
        let mut budget = usize::MAX;
        assert_eq!(jpeg_walk(&b, 0, &mut budget), None);
        assert!(
            usize::MAX - budget > b.len() / 2,
            "a failed walk is charged what it read"
        );
        let mut small = 1000;
        assert_eq!(jpeg_walk(&b, 0, &mut small), None);
        assert_eq!(small, 0, "the walk ends where its budget does");
        let t = std::time::Instant::now();
        assert!(find_preview(&b).is_none());
        // unbounded, the scan walked 4 M starts of 512 segments each, twice (minutes in a debug build)
        let took = t.elapsed();
        assert!(took < std::time::Duration::from_secs(5), "{took:?}");
    }

    /// auditer 9566a7792038250b: a JPEG offset read from the file past its end (here a RAF's u32
    /// at byte 84) is no preview. Before T-467 the walk's charge clamped with its bounds crossed and
    /// panicked, killing the prefetch or thumbnail worker that read the file.
    #[test]
    fn an_offset_past_the_end_is_no_preview() {
        let mut b = b"FUJIFILMCCD-RAW".to_vec();
        b.resize(84, 0);
        b.extend_from_slice(&[0xFF; 4]);
        assert_eq!(b.len(), 88);
        assert!(find_preview(&b).is_none());
        assert!(preview_jpeg(Some("raf"), &b).is_none());
        for off in [b.len(), b.len() + 1, usize::MAX] {
            let mut budget = 10;
            assert_eq!(jpeg_walk(&b, off, &mut budget), None, "{off}");
            assert_eq!(budget, 10, "nothing walked at {off}");
        }
    }

    /// T-517: a made-up directory of 200 SubIFD entries, each naming its own 64 offsets, queues 64
    /// directories in all, and 200 different JPEG offsets keep 64.
    #[test]
    fn a_files_tables_never_grow_the_walk_past_its_cap() {
        let entries = 200u32;
        let table = 8 + 2 + entries * 12 + 4;
        let build = |tag: u16, count: u32| {
            let mut b = b"II*\0\x08\0\0\0".to_vec();
            b.extend_from_slice(&(entries as u16).to_le_bytes());
            for e in 0..entries {
                b.extend_from_slice(&entry(tag, 4, count, table + e * 256));
            }
            b.extend_from_slice(&0u32.to_le_bytes());
            // the offsets: all different, all inside the file
            for o in 0..entries * 64 {
                b.extend_from_slice(&(table + o).to_le_bytes());
            }
            b
        };
        let mut found = Walked::default();
        assert_eq!(walk_tiff(&build(0x014A, 64), 0, &mut found), MAX_IFDS);
        let mut found = Walked::default();
        walk_tiff(&build(0x002E, 1), 0, &mut found);
        assert_eq!(found.jpegs.len(), MAX_IFDS);
        let mut dirs = Dirs::default();
        (0..10_000).for_each(|o| dirs.queue(o, false));
        assert_eq!((dirs.waiting.len(), dirs.seen.len()), (MAX_IFDS, MAX_IFDS));
    }

    #[test]
    fn the_signatures_and_extensions_name_the_raws() {
        assert!(is_raw_path(Path::new("a/IMG_1.CR2")) && is_raw_path(Path::new("x.dng")));
        assert!(!is_raw_path(Path::new("x.tif")) && !is_raw_path(Path::new("x.srw")));
        assert!(is_raw(None, b"FUJIFILMCCD-RAW 0201"));
        assert!(is_raw(None, b"\0\0\0\x18ftypcrx \0\0\0\x01"));
        assert!(!is_raw(None, b"\0\0\0\x18ftypheic"));
        assert!(!is_raw(Some("tif"), b"II*\0\x08\0\0\0"), "a TIFF is no RAW");
        assert_eq!(format_name(Some("cr2"), b"II*\0"), "CR2");
        assert_eq!(format_name(Some("raw"), b"IIU\0"), "RW2");
    }

    /// Every container shape S7 met, built small: the largest JPEG and the RAW's orientation.
    #[test]
    fn each_container_gives_its_largest_jpeg_and_orientation() {
        let small = jpeg(160, 120, [0, 0, 255]);
        let big = jpeg(1600, 1200, [255, 0, 0]);
        // NEF / DNG / ARW / PEF / CR2 style: IFD0's JPEG small, the SubIFD's strip big
        let b = tiff_raw(6, &small, &big);
        let p = find_preview(&b).expect("found");
        assert_eq!(
            (p.width, p.height, p.orientation),
            (1600, 1200, 6),
            "TIFF walk"
        );
        assert_eq!(&b[p.start..p.end], &big[..]);

        // RW2 style: magic IIU, the big JPEG in IFD0's tag 0x2E
        let mut rw2 = b"IIU\0".to_vec();
        rw2.extend_from_slice(&8u32.to_le_bytes());
        rw2.extend_from_slice(&2u16.to_le_bytes());
        let data = 8 + 2 + 24 + 4;
        rw2.extend_from_slice(&entry(0x0112, 3, 1, 8));
        rw2.extend_from_slice(&entry(0x002E, 7, big.len() as u32, data));
        rw2.extend_from_slice(&0u32.to_le_bytes());
        rw2.extend_from_slice(&big);
        let p = find_preview(&rw2).expect("rw2");
        assert_eq!((p.width, p.orientation), (1600, 8), "JpgFromRaw");

        // ORF style: the preview named by no table (a maker note), found by the scan
        let mut orf = b"IIRO".to_vec();
        orf.extend_from_slice(&8u32.to_le_bytes());
        orf.extend_from_slice(&1u16.to_le_bytes());
        orf.extend_from_slice(&entry(0x0112, 3, 1, 3));
        orf.extend_from_slice(&0u32.to_le_bytes());
        orf.extend_from_slice(&[0x55; 300]);
        orf.extend_from_slice(&small);
        orf.extend_from_slice(&[0xFF, 0xD8, 0xFF, 0x00, 0x12]); // a false start in the data
        orf.extend_from_slice(&big);
        let p = find_preview(&orf).expect("orf");
        assert_eq!((p.width, p.orientation), (1600, 3), "scan");

        // RAF: the header's offset, the orientation from the JPEG's own EXIF
        let turned = with_exif_orientation(&big, 6);
        let mut raf = b"FUJIFILMCCD-RAW 0201FF383501".to_vec();
        raf.resize(84, 0);
        raf.extend_from_slice(&100u32.to_be_bytes());
        raf.extend_from_slice(&(turned.len() as u32).to_be_bytes());
        raf.resize(100, 0);
        raf.extend_from_slice(&turned);
        let p = find_preview(&raf).expect("raf");
        assert_eq!((p.width, p.orientation), (1600, 6), "RAF header");

        // CR3: ISO-BMFF; the orientation in CMT1's TIFF, the JPEGs found by the scan
        let mut cr3 = b"\0\0\0\x18ftypcrx \0\0\0\x01crx isom".to_vec();
        cr3.extend_from_slice(b"\0\0\0\x30CMT1II*\0");
        cr3.extend_from_slice(&8u32.to_le_bytes());
        cr3.extend_from_slice(&1u16.to_le_bytes());
        cr3.extend_from_slice(&entry(0x0112, 3, 1, 6));
        cr3.extend_from_slice(&0u32.to_le_bytes());
        cr3.extend_from_slice(&small);
        cr3.extend_from_slice(&big);
        let p = find_preview(&cr3).expect("cr3");
        assert_eq!((p.width, p.orientation), (1600, 6), "CMT1 + scan");

        assert_eq!(
            find_preview(b"II*\0\x08\0\0\0\0\0\0\0\0\0"),
            None,
            "no JPEG"
        );
    }

    /// `jpeg` with an EXIF APP1 holding `orientation`, right after its SOI.
    fn with_exif_orientation(jpeg: &[u8], orientation: u16) -> Vec<u8> {
        let mut out = jpeg[..2].to_vec();
        out.extend_from_slice(&orientation_app1(orientation));
        out.extend_from_slice(&jpeg[2..]);
        out
    }

    #[test]
    fn the_preview_jpeg_carries_only_the_raws_orientation() {
        // a preview whose own EXIF says 1 inside a RAW that says 6: the RAW wins
        let preview = with_exif_orientation(&jpeg(1200, 800, [10, 200, 10]), 1);
        let mut rw2 = b"IIU\0".to_vec();
        rw2.extend_from_slice(&8u32.to_le_bytes());
        rw2.extend_from_slice(&2u16.to_le_bytes());
        rw2.extend_from_slice(&entry(0x0112, 3, 1, 6));
        rw2.extend_from_slice(&entry(0x002E, 7, preview.len() as u32, 38));
        rw2.extend_from_slice(&0u32.to_le_bytes());
        rw2.extend_from_slice(&preview);
        let (j, p) = preview_jpeg(Some("rw2"), &rw2).expect("a JPEG");
        assert_eq!((p.width, p.height, p.orientation), (1200, 800, 6));
        assert_eq!(crate::exif::read_orientation_bytes(&j), Some(6));
        let frames = crate::decode::decode_bytes(Some("jpg"), &j).unwrap();
        let img = &frames.frames[0].image;
        assert_eq!((img.width, img.height), (800, 1200), "turned upright");
        assert_eq!(preview_jpeg(Some("jpg"), &j), None, "a JPEG is no RAW");
    }

    /// The CC0 files of the public-raw set, read from the local copy bench/local/public-raw
    /// (`just test-sets`, gitignored, D-327), never from bench/images on the NAS (T-325: nine
    /// files read there held `just test` 927 s): each opens by its largest preview, the sizes S7
    /// measured. Under `just test` (BLIK_TEST_SETS=1) a missing copy fails; elsewhere (the
    /// tarball's check()) the test skips and says so.
    #[test]
    fn the_public_raw_set_opens_by_its_previews() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/local/public-raw");
        let want = [
            ("raw-arw-sony-ilce-7m5.ARW", 4608, 3072),
            ("raw-cr2-canon-eos-kiss-f.CR2", 1936, 1288),
            ("raw-cr3-canon-eos-r6-mark-iii.CR3", 4320, 2880),
            ("raw-dng-pentax-k-r.DNG", 4288, 2848),
            ("raw-nef-nikon-z-fc.NEF", 5568, 3712),
            ("raw-orf-om-system-om-5-mark-ii.ORF", 3200, 2400),
            ("raw-pef-pentax-k-r.PEF", 4288, 2848),
            ("raw-raf-fujifilm-x-t30-iii.RAF", 4416, 2944),
            ("raw-rw2-panasonic-dc-fz83.RW2", 1920, 1440),
        ];
        if !dir.join(want[0].0).exists() {
            assert!(
                std::env::var_os("BLIK_TEST_SETS").is_none(),
                "bench/local/public-raw is missing: run `just test-sets` (D-327)"
            );
            eprintln!("bench/local/public-raw missing: {} skipped", want.len());
            return;
        }
        for (name, w, h) in want {
            let bytes = std::fs::read(dir.join(name)).unwrap();
            let ext = name.rsplit('.').next();
            let (jpeg, p) =
                preview_jpeg(ext, &bytes).unwrap_or_else(|| panic!("{name}: no preview"));
            assert_eq!((p.width, p.height, p.orientation), (w, h, 1), "{name}");
            let frames = crate::decode::decode_bytes(ext, &bytes).unwrap();
            let img = &frames.frames[0].image;
            assert_eq!((img.width, img.height), (w, h), "{name}: decode_bytes");
            assert!(jpeg.len() < bytes.len(), "{name}");
        }
    }
}
