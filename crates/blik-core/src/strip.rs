//! `blik strip` (D-075): remove metadata WITHOUT decoding - JPEG segments, PNG chunks and WebP chunks
//! are filtered as bytes, so the compressed image data (JPEG scans, PNG IDAT, WebP VP8 / VP8L) leaves
//! byte-identical.
//!
//! Default: everything but the ICC profile goes (EXIF, XMP, IPTC, comments, maker APPn, MPF previews,
//! bytes after the end of the image). A photo whose Orientation is not 1 gets a minimal EXIF holding only
//! Orientation, so it still shows upright. `gps_only`: just the position goes - the EXIF GPS directory is
//! unlinked and zeroed (no orphan coordinates left in the file), XMP and MPF previews are dropped because
//! they can hold their own copy; everything else stays byte-identical.

use crate::jpeg_meta::{exif_segment, splice_after_app0};

/// Note: GPS was found and removed (`gps_only`).
pub const NOTE_GPS_REMOVED: &str = "GPS removed";
/// Note: `gps_only` found no GPS directory.
pub const NOTE_NO_GPS: &str = "had no GPS";
/// Note: a rotated photo kept an Orientation-only EXIF.
pub const NOTE_ORIENTATION_KEPT: &str = "kept Orientation only (rotated photo)";

/// A stripped file and what the summary should say about it.
#[derive(Debug, PartialEq, Eq)]
pub struct Stripped {
    pub bytes: Vec<u8>,
    pub notes: Vec<&'static str>,
}

/// Strip `bytes` (JPEG, PNG or WebP, told apart by their magic bytes). `Ok(None)` = a format without a
/// lossless strip here (AVIF, HEIF, GIF, TIFF, RAW); the caller skips and counts it. An error means the
/// file's structure could not be walked safely - nothing should be written then.
pub fn strip(bytes: &[u8], gps_only: bool) -> Result<Option<Stripped>, String> {
    let orientation = crate::exif::read_orientation_bytes(bytes)
        .and_then(|o| u16::try_from(o).ok())
        .filter(|o| (2..=8).contains(o));
    if bytes.starts_with(&[0xFF, 0xD8]) {
        jpeg(bytes, gps_only, orientation).map(Some)
    } else if bytes.starts_with(PNG_SIGNATURE) {
        png(bytes, gps_only, orientation).map(Some)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        webp(bytes, gps_only, orientation).map(Some)
    } else {
        Ok(None)
    }
}

const EXIF_ID: &[u8] = b"Exif\0\0";
const ICC_ID: &[u8] = b"ICC_PROFILE\0";
const XMP_ID: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const XMP_EXT_ID: &[u8] = b"http://ns.adobe.com/xmp/extension/\0";
const MPF_ID: &[u8] = b"MPF\0";
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// What happens to one segment / chunk.
enum Fate {
    Keep,
    Drop,
    Replace(Vec<u8>),
}

fn jpeg(bytes: &[u8], gps_only: bool, orientation: Option<u16>) -> Result<Stripped, String> {
    let mut out = vec![0xFF, 0xD8];
    let mut notes = Vec::new();
    let mut gps = false;
    let mut pos = 2usize;
    loop {
        if pos + 2 > bytes.len() {
            return Err("JPEG ends before its image data".into());
        }
        if bytes[pos] != 0xFF {
            return Err(format!("JPEG marker sync lost at byte {pos}"));
        }
        let marker = bytes[pos + 1];
        match marker {
            0xFF => {
                // fill byte before a marker
                pos += 1;
                continue;
            }
            0xD9 => {
                // EOI: whatever follows (MPF previews, vendor trailers) is not the image
                out.extend_from_slice(&[0xFF, 0xD9]);
                break;
            }
            0x01 | 0xD0..=0xD7 => {
                out.extend_from_slice(&bytes[pos..pos + 2]);
                pos += 2;
                continue;
            }
            _ => {}
        }
        if pos + 4 > bytes.len() {
            return Err("JPEG segment header truncated".into());
        }
        let seg_len = u16::from_be_bytes([bytes[pos + 2], bytes[pos + 3]]) as usize;
        let end = pos + 2 + seg_len;
        if seg_len < 2 || end > bytes.len() {
            return Err(format!("JPEG segment at byte {pos} overruns the file"));
        }
        let payload = &bytes[pos + 4..end];
        let fate = if gps_only {
            jpeg_fate_gps(marker, payload, &mut gps)?
        } else {
            jpeg_fate_all(marker, payload)
        };
        match fate {
            Fate::Keep => out.extend_from_slice(&bytes[pos..end]),
            Fate::Drop => {}
            Fate::Replace(seg) => out.extend_from_slice(&seg),
        }
        pos = end;
        if marker == 0xDA {
            // Entropy-coded data runs to the next marker that is not a stuffed 0xFF00 or a restart.
            let start = pos;
            while pos + 1 < bytes.len() {
                if bytes[pos] == 0xFF {
                    match bytes[pos + 1] {
                        0x00 | 0xD0..=0xD7 => pos += 2,
                        0xFF => pos += 1,
                        _ => break,
                    }
                } else {
                    pos += 1;
                }
            }
            if pos + 1 >= bytes.len() {
                // Truncated after the scan started: keep what there is (it still shows).
                out.extend_from_slice(&bytes[start..]);
                break;
            }
            out.extend_from_slice(&bytes[start..pos]);
        }
    }
    if !gps_only {
        if let Some(o) = orientation {
            let seg =
                exif_segment(&orientation_tiff(o, true)).expect("a 38-byte TIFF fits one segment");
            splice_after_app0(&mut out, &seg);
            notes.push(NOTE_ORIENTATION_KEPT);
        }
    } else {
        notes.push(if gps { NOTE_GPS_REMOVED } else { NOTE_NO_GPS });
    }
    Ok(Stripped { bytes: out, notes })
}

/// Default strip: keep the JFIF header, the ICC profile, the Adobe colour-transform segment (decoders
/// need it to read CMYK / RGB JPEGs right) and the markers a picture is made of; drop everything else.
fn jpeg_fate_all(marker: u8, payload: &[u8]) -> Fate {
    match marker {
        // its first 14 bytes without the small picture that may follow them
        0xE0 if payload.starts_with(b"JFIF\0") && payload.len() >= 14 => {
            let mut jfif = vec![0xFF, 0xE0, 0, 16];
            jfif.extend_from_slice(&payload[..12]);
            jfif.extend_from_slice(&[0, 0]);
            Fate::Replace(jfif)
        }
        0xE2 if payload.starts_with(ICC_ID) => Fate::Keep,
        0xEE if payload.starts_with(b"Adobe") && payload.len() >= 12 => {
            let mut adobe = vec![0xFF, 0xEE, 0, 14];
            adobe.extend_from_slice(&payload[..12]);
            Fate::Replace(adobe)
        }
        // frames, tables, scans, restart interval, number of lines: what the picture is made of
        0xC0..=0xCF | 0xDA..=0xDF => Fate::Keep,
        _ => Fate::Drop,
    }
}

/// `gps_only`: the EXIF segment loses its GPS directory; XMP and MPF go (they can hold their own copy).
fn jpeg_fate_gps(marker: u8, payload: &[u8], gps: &mut bool) -> Result<Fate, String> {
    Ok(match marker {
        0xE1 if payload.starts_with(EXIF_ID) => {
            let mut tiff = payload[EXIF_ID.len()..].to_vec();
            if remove_gps(&mut tiff)? {
                *gps = true;
                Fate::Replace(exif_segment(&tiff).expect("same size as the original segment"))
            } else {
                Fate::Keep
            }
        }
        0xE1 if payload.starts_with(XMP_ID) || payload.starts_with(XMP_EXT_ID) => Fate::Drop,
        0xE2 if payload.starts_with(MPF_ID) => Fate::Drop,
        _ => Fate::Keep,
    })
}

fn png(bytes: &[u8], gps_only: bool, orientation: Option<u16>) -> Result<Stripped, String> {
    let mut out = PNG_SIGNATURE.to_vec();
    let mut notes = Vec::new();
    let mut gps = false;
    let mut kept_orientation = false;
    let mut pos = PNG_SIGNATURE.len();
    loop {
        if pos + 12 > bytes.len() {
            return Err("PNG ends before IEND".into());
        }
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        let end = pos + 12 + len;
        if end > bytes.len() {
            return Err(format!("PNG chunk at byte {pos} overruns the file"));
        }
        let kind: [u8; 4] = bytes[pos + 4..pos + 8].try_into().unwrap();
        let data = &bytes[pos + 8..pos + 8 + len];
        let keyword = data.split(|b| *b == 0).next().unwrap_or(&[]);
        let fate = match (&kind, gps_only) {
            (b"eXIf", false) => match orientation {
                Some(o) => {
                    kept_orientation = true;
                    Fate::Replace(png_chunk(b"eXIf", &orientation_tiff(o, false)))
                }
                None => Fate::Drop,
            },
            // what the picture is made of and how its colours are meant; a chunk nobody knows may hold anything
            (
                b"IHDR" | b"PLTE" | b"IDAT" | b"IEND" | b"tRNS" | b"cHRM" | b"gAMA" | b"iCCP"
                | b"sBIT" | b"sRGB" | b"cICP" | b"mDCV" | b"cLLI" | b"bKGD" | b"hIST" | b"pHYs"
                | b"acTL" | b"fcTL" | b"fdAT",
                false,
            ) => Fate::Keep,
            (_, false) if kind[0].is_ascii_lowercase() => Fate::Drop,
            (_, false) => {
                let name = String::from_utf8_lossy(&kind).escape_debug().to_string();
                return Err(format!(
                    "a PNG chunk the picture needs and blik does not know: {name}"
                ));
            }
            (b"eXIf", true) => {
                let mut tiff = data.to_vec();
                if remove_gps(&mut tiff)? {
                    gps = true;
                    Fate::Replace(png_chunk(b"eXIf", &tiff))
                } else {
                    Fate::Keep
                }
            }
            // XMP, and ImageMagick's copies: "Raw profile type exif / xmp / iptc" in hex, "exif:GPSLatitude"
            (b"tEXt" | b"iTXt" | b"zTXt", true)
                if keyword == b"XML:com.adobe.xmp"
                    || keyword.starts_with(b"Raw profile type")
                    || keyword.to_ascii_lowercase().windows(3).any(|w| w == b"gps") =>
            {
                Fate::Drop
            }
            _ => Fate::Keep,
        };
        match fate {
            Fate::Keep => out.extend_from_slice(&bytes[pos..end]),
            Fate::Drop => {}
            Fate::Replace(chunk) => out.extend_from_slice(&chunk),
        }
        pos = end;
        if &kind == b"IEND" {
            break;
        }
    }
    if gps_only {
        notes.push(if gps { NOTE_GPS_REMOVED } else { NOTE_NO_GPS });
    } else if kept_orientation {
        notes.push(NOTE_ORIENTATION_KEPT);
    }
    Ok(Stripped { bytes: out, notes })
}

/// Whether a PNG carries text chunks (tEXt / iTXt / zTXt) - what a decode + re-encode drops.
pub(crate) fn png_has_text(bytes: &[u8]) -> bool {
    let mut pos = PNG_SIGNATURE.len();
    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        if matches!(&bytes[pos + 4..pos + 8], b"tEXt" | b"iTXt" | b"zTXt") {
            return true;
        }
        pos += 12 + len;
    }
    false
}

pub(crate) fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut c = (data.len() as u32).to_be_bytes().to_vec();
    c.extend_from_slice(kind);
    c.extend_from_slice(data);
    let crc = crc32(&c[4..]);
    c.extend_from_slice(&crc.to_be_bytes());
    c
}

/// CRC-32 (IEEE, reflected 0xEDB88320) as PNG chunks use it. Bitwise: chunks rewritten here are tiny.
pub(crate) fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn webp(bytes: &[u8], gps_only: bool, orientation: Option<u16>) -> Result<Stripped, String> {
    let all = crate::webp::chunks(bytes)?;
    let mut notes = Vec::new();
    let mut gps = false;
    let mut exif_out = false;
    let mut body = b"WEBP".to_vec();
    let mut pending: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    for c in &all {
        let fate = match (&c.id, gps_only) {
            (b"ANMF", false) => Fate::Replace(webp_frame(c.data)?),
            (b"VP8X" | b"ICCP" | b"ANIM" | b"ANMF" | b"ALPH" | b"VP8 " | b"VP8L", _) => Fate::Keep,
            (b"EXIF", false) => match orientation {
                Some(o) => Fate::Replace(orientation_tiff(o, false)),
                None => Fate::Drop,
            },
            (b"EXIF", true) => {
                // Some writers put the JPEG-style "Exif\0\0" prefix in front of the TIFF body.
                let skip = if c.data.starts_with(EXIF_ID) {
                    EXIF_ID.len()
                } else {
                    0
                };
                let mut data = c.data.to_vec();
                if remove_gps(&mut data[skip..])? {
                    gps = true;
                    Fate::Replace(data)
                } else {
                    Fate::Keep
                }
            }
            (b"XMP ", _) => Fate::Drop,
            // unknown chunks may be metadata too: the default strip keeps only what it knows
            (_, false) => Fate::Drop,
            (_, true) => Fate::Keep,
        };
        match fate {
            Fate::Keep => pending.push((c.id, c.data.to_vec())),
            Fate::Drop => {}
            Fate::Replace(data) => pending.push((c.id, data)),
        }
    }
    for (id, data) in &mut pending {
        if id == b"EXIF" {
            exif_out = true;
        }
        if id == b"VP8X" && !data.is_empty() {
            data[0] &= !(0x08 | 0x04);
        }
    }
    for (id, mut data) in pending {
        if &id == b"VP8X" && exif_out && !data.is_empty() {
            data[0] |= 0x08;
        }
        crate::webp::push_chunk(&mut body, &id, &data);
    }
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    if gps_only {
        notes.push(if gps { NOTE_GPS_REMOVED } else { NOTE_NO_GPS });
    } else if exif_out {
        notes.push(NOTE_ORIENTATION_KEPT);
    }
    Ok(Stripped { bytes: out, notes })
}

/// One picture of an animation: its place and its pixels, without the chunks of others that may stand between them.
fn webp_frame(frame: &[u8]) -> Result<Vec<u8>, String> {
    let short = "a WebP frame ends early";
    let (place, rest) = frame.split_at_checked(16).ok_or(short)?;
    let mut out = place.to_vec();
    let mut pos = 0;
    while let Some(head) = rest.get(pos..pos + 8) {
        let id = [head[0], head[1], head[2], head[3]];
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        let data = rest.get(pos + 8..pos + 8 + len).ok_or(short)?;
        if matches!(&id, b"ALPH" | b"VP8 " | b"VP8L") {
            crate::webp::push_chunk(&mut out, &id, data);
        }
        pos += 8 + len + len % 2;
    }
    Ok(out)
}

/// A minimal little-endian TIFF body: IFD0 with Orientation, plus YCbCrPositioning (centred) for a JPEG
/// - the EXIF spec lists it as required there, and exiftool -validate warns without it.
fn orientation_tiff(orientation: u16, jpeg: bool) -> Vec<u8> {
    let short = |t: &mut Vec<u8>, tag: u16, value: u16| {
        t.extend_from_slice(&tag.to_le_bytes());
        t.extend_from_slice(&3u16.to_le_bytes());
        t.extend_from_slice(&1u32.to_le_bytes());
        t.extend_from_slice(&value.to_le_bytes());
        t.extend_from_slice(&[0, 0]);
    };
    let mut t = b"II\x2a\x00\x08\x00\x00\x00".to_vec();
    t.extend_from_slice(&(1 + jpeg as u16).to_le_bytes());
    short(&mut t, 0x0112, orientation);
    if jpeg {
        short(&mut t, 0x0213, 1);
    }
    t.extend_from_slice(&0u32.to_le_bytes());
    t
}

/// Remove every GPS directory from a TIFF body in place: its pointer is taken out of the directory that holds it (the
/// entries after it move up, the freed 12 bytes are zeroed) and the GPS directory with every value it points to is
/// zeroed, so no coordinate stays in the file. A pointer may stand twice, or in the thumbnail's or the EXIF directory
/// (auditer 557bbbd4). The size never changes, so no other offset moves. `Ok(false)` = there was no GPS. An entry whose
/// type or extent cannot be checked is an error: better no file than one that may still hold the position.
pub(crate) fn remove_gps(tiff: &mut [u8]) -> Result<bool, String> {
    if tiff.len() < 8 {
        return Err("TIFF header truncated".into());
    }
    let little = match &tiff[..2] {
        b"II" => true,
        b"MM" => false,
        _ => return Err("bad TIFF byte order".into()),
    };
    let ifd0 = rd32(tiff, 4, little).unwrap_or(0) as usize;
    if rd16(tiff, ifd0, little).is_none() {
        return Err("IFD0 offset out of range".into());
    }
    let mut found = false;
    let mut dirs = vec![ifd0];
    let mut at = 0;
    let mut left = Left(tiff.len().saturating_mul(16));
    while let Some(&dir) = dirs.get(at) {
        at += 1;
        while remove_one_gps(tiff, dir, dir == ifd0, little, &mut left)? {
            found = true;
        }
        further_dirs(tiff, dir, little, &mut left, &mut dirs)?;
    }
    Ok(found)
}

/// The bytes a search for positions may still read, move and clear, for all directories of a block together (auditer
/// eed4d5b3, T-579): one whose values lie over each other could name every byte thousands of times.
struct Left(usize);

impl Left {
    fn spend(&mut self, bytes: usize) -> Result<(), String> {
        let rest = self.0.checked_sub(bytes);
        self.0 = rest.ok_or("EXIF directories that lie over each other")?;
        Ok(())
    }
}

fn rd16(b: &[u8], at: usize, little: bool) -> Option<u16> {
    let raw = b.get(at..at.checked_add(2)?)?.try_into().ok()?;
    Some(if little {
        u16::from_le_bytes(raw)
    } else {
        u16::from_be_bytes(raw)
    })
}

fn rd32(b: &[u8], at: usize, little: bool) -> Option<u32> {
    let raw = b.get(at..at.checked_add(4)?)?.try_into().ok()?;
    Some(if little {
        u32::from_le_bytes(raw)
    } else {
        u32::from_be_bytes(raw)
    })
}

/// Adds to `dirs` the ones that the one at `dir` leads to: the EXIF one, interoperability, those below, the next. One
/// that lies outside the block is none: no reader finds it either. More of them than any camera writes are an error.
fn further_dirs(
    tiff: &[u8],
    dir: usize,
    little: bool,
    left: &mut Left,
    dirs: &mut Vec<usize>,
) -> Result<(), String> {
    let Some(n) = rd16(tiff, dir, little).map(usize::from) else {
        return Ok(());
    };
    left.spend((n * 12).min(tiff.len()))?;
    let mut lead_to = |to: Option<u32>| {
        let to = to.map_or(0, |to| to as usize);
        if to == 0 || rd16(tiff, to, little).is_none() || dirs.contains(&to) {
            return Ok(());
        }
        if dirs.len() == 64 {
            return Err("more EXIF directories than any camera writes".to_string());
        }
        dirs.push(to);
        Ok(())
    };
    for i in 0..n {
        let entry = dir + 2 + i * 12;
        let (Some(tag), Some(count), Some(value)) = (
            rd16(tiff, entry, little),
            rd32(tiff, entry + 4, little),
            rd32(tiff, entry + 8, little),
        ) else {
            break;
        };
        match tag {
            0x014A if count > 1 => {
                // auditer c7b64ade: every one of them, or none
                let count = (count as usize).min(tiff.len() / 4);
                left.spend(count * 64)?;
                for k in 0..count {
                    lead_to(rd32(tiff, value as usize + k * 4, little))?;
                }
            }
            0x8769 | 0xA005 | 0x014A => lead_to(Some(value))?,
            _ => {}
        }
    }
    lead_to(rd32(tiff, dir + 2 + n * 12, little))
}

/// Takes the first GPS pointer out of the directory at `dir`; false when it has none.
fn remove_one_gps(
    tiff: &mut [u8],
    dir: usize,
    first: bool,
    little: bool,
    left: &mut Left,
) -> Result<bool, String> {
    let n = rd16(tiff, dir, little).map_or(0, usize::from);
    let entries_end = dir + 2 + n * 12;
    if first && entries_end + 4 > tiff.len() {
        return Err("IFD0 out of range".into());
    }
    // the link to the next directory moves up with the entries
    let dir_end = (entries_end + 4).min(tiff.len());
    let entry = (0..n)
        .map(|i| dir + 2 + i * 12)
        .take_while(|e| e + 12 <= dir_end)
        .find(|e| rd16(tiff, *e, little) == Some(0x8825));
    let Some(entry) = entry else {
        return Ok(false);
    };
    let gps = rd32(tiff, entry + 8, little).map_or(usize::MAX, |g| g as usize);
    let m = rd16(tiff, gps, little).ok_or("GPS directory offset out of range")?;
    let gps_entries_end = gps + 2 + usize::from(m) * 12;
    if gps_entries_end > tiff.len() {
        return Err("GPS directory out of range".into());
    }
    for k in 0..usize::from(m) {
        let e = gps + 2 + k * 12;
        let size = match rd16(tiff, e + 2, little).unwrap_or(0) {
            1 | 2 | 6 | 7 => 1usize,
            3 | 8 => 2,
            4 | 9 | 11 => 4,
            5 | 10 | 12 => 8,
            t => return Err(format!("GPS entry of unknown TIFF type {t}")),
        }
        .checked_mul(rd32(tiff, e + 4, little).unwrap_or(0) as usize)
        .ok_or("GPS entry size overflows")?;
        if size > 4 {
            let off = rd32(tiff, e + 8, little).unwrap_or(0) as usize;
            let end = off
                .checked_add(size)
                .filter(|end| *end <= tiff.len())
                .ok_or("GPS value out of range")?;
            left.spend(size)?;
            tiff[off..end].fill(0);
        }
    }
    left.spend(gps_entries_end - gps + dir_end.saturating_sub(dir))?;
    // the directory itself, and its next-IFD pointer when the file has room for one
    let gps_end = (gps_entries_end + 4).min(tiff.len());
    tiff[gps..gps_end].fill(0);
    tiff.copy_within(entry + 12..dir_end, entry);
    tiff[dir_end - 12..dir_end].fill(0);
    let count = n as u16 - 1;
    tiff[dir..dir + 2].copy_from_slice(&if little {
        count.to_le_bytes()
    } else {
        count.to_be_bytes()
    });
    Ok(true)
}

/// Test fixtures shared with the batch and CLI tests.
#[cfg(test)]
pub(crate) mod fixture {
    /// The GPSLatitude value of [`gps_tiff`]: three RATIONALs no other field contains.
    pub(crate) const LATITUDE: [u32; 6] = [49, 1, 12, 1, 345_678, 10_000];

    /// A TIFF body: IFD0 = Make "TestCamera", Orientation `orientation`, an EXIF IFD with
    /// DateTimeOriginal 2026:10:07 14:32:05, and a GPS IFD with GPSLatitudeRef "N" + GPSLatitude.
    pub(crate) fn gps_tiff(little: bool, orientation: u16) -> Vec<u8> {
        let w16 = |t: &mut Vec<u8>, v: u16| {
            t.extend_from_slice(&if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            })
        };
        let w32 = |t: &mut Vec<u8>, v: u32| {
            t.extend_from_slice(&if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            })
        };
        let entry = |t: &mut Vec<u8>, tag: u16, kind: u16, count: u32, value: u32| {
            w16(t, tag);
            w16(t, kind);
            w32(t, count);
            w32(t, value);
        };
        // offsets: IFD0 at 8 (4 entries, ends 62), Make 62..73 (+pad), EXIF IFD 74 (1 entry, ends
        // 92), its date 92..112, GPS IFD 112 (2 entries, ends 142), latitude 142..166
        let mut t = Vec::new();
        t.extend_from_slice(if little { b"II" } else { b"MM" });
        w16(&mut t, 42);
        w32(&mut t, 8);
        w16(&mut t, 4);
        entry(&mut t, 0x010F, 2, 11, 62);
        // Orientation SHORT: the value sits in the first two bytes of the value field
        w16(&mut t, 0x0112);
        w16(&mut t, 3);
        w32(&mut t, 1);
        w16(&mut t, orientation);
        w16(&mut t, 0);
        entry(&mut t, 0x8769, 4, 1, 74);
        entry(&mut t, 0x8825, 4, 1, 112);
        w32(&mut t, 0);
        assert_eq!(t.len(), 62);
        t.extend_from_slice(b"TestCamera\0\0");
        w16(&mut t, 1);
        entry(&mut t, 0x9003, 2, 20, 92);
        w32(&mut t, 0);
        t.extend_from_slice(b"2026:10:07 14:32:05\0");
        assert_eq!(t.len(), 112);
        w16(&mut t, 2);
        w16(&mut t, 0x0001);
        w16(&mut t, 2);
        w32(&mut t, 2);
        t.extend_from_slice(b"N\0\0\0");
        entry(&mut t, 0x0002, 5, 3, 142);
        w32(&mut t, 0);
        for v in LATITUDE {
            w32(&mut t, v);
        }
        assert_eq!(t.len(), 166);
        t
    }

    /// The latitude as it sits in the file, to search for.
    pub(crate) fn latitude_bytes(little: bool) -> Vec<u8> {
        LATITUDE
            .iter()
            .flat_map(|v| {
                if little {
                    v.to_le_bytes()
                } else {
                    v.to_be_bytes()
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::{gps_tiff, latitude_bytes};
    use super::*;
    use crate::encode::{encode, Format, Settings};

    fn has(hay: &[u8], needle: &[u8]) -> bool {
        hay.windows(needle.len()).any(|w| w == needle)
    }

    fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
        let mut s = vec![0xFF, marker];
        s.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
        s.extend_from_slice(payload);
        s
    }

    fn exif_of(bytes: &[u8]) -> Option<exif::Exif> {
        exif::Reader::new()
            .read_from_container(&mut std::io::Cursor::new(bytes))
            .ok()
    }

    /// A real 16x16 JPEG (pure-Rust or turbo encoder) carrying, after its JFIF header: EXIF with GPS
    /// (`orientation`), XMP, IPTC, a comment, an ICC profile, MPF, an Adobe segment - and a trailer.
    fn rich_jpeg(little: bool, orientation: u16) -> Vec<u8> {
        let img = crate::DecodedImage {
            width: 16,
            height: 16,
            rgba: (0..16 * 16 * 4).map(|i| (i * 7 % 251) as u8).collect(),
        };
        let s = Settings {
            quality: 90,
            avif_speed: 10,
            webp_lossless: false,
        };
        let mut j = encode(&img, Format::Jpeg, s, None).unwrap().bytes;
        let mut segs = Vec::new();
        let mut exif = EXIF_ID.to_vec();
        exif.extend(gps_tiff(little, orientation));
        segs.extend(segment(0xE1, &exif));
        let mut xmp = XMP_ID.to_vec();
        xmp.extend_from_slice(b"<x:xmpmeta>exif:GPSLatitude 49,12.3N</x:xmpmeta>");
        segs.extend(segment(0xE1, &xmp));
        segs.extend(segment(0xED, b"Photoshop 3.0\0IPTC city"));
        segs.extend(segment(0xFE, b"a comment"));
        segs.extend(crate::jpeg_meta::icc_segments(&[5u8; 300]).unwrap());
        segs.extend(segment(0xE2, b"MPF\0preview index"));
        segs.extend(segment(0xEE, b"Adobe\0\x64\0\0\0\0\x01"));
        splice_after_app0(&mut j, &segs);
        j.extend_from_slice(b"\xFF\xD8trailer preview\xFF\xD9");
        j
    }

    /// From SOS to the main EOI: the compressed image.
    fn scan(j: &[u8]) -> &[u8] {
        let sos = j.windows(2).position(|w| w == [0xFF, 0xDA]).unwrap();
        let eoi = j.windows(2).rposition(|w| w == [0xFF, 0xD9]).unwrap();
        &j[sos..eoi + 2]
    }

    #[test]
    fn jpeg_default_keeps_only_icc_adobe_and_the_scan() {
        let src = rich_jpeg(true, 6);
        let out = strip(&src, false).unwrap().unwrap();
        let j = &out.bytes;
        let src_scan = scan(&src[..src.len() - 19]);
        assert_eq!(scan(j), src_scan, "compressed data byte-identical");
        assert!(j.ends_with(&[0xFF, 0xD9]), "trailer gone");
        assert_eq!(crate::jpeg_meta::icc(j).unwrap(), vec![5u8; 300]);
        assert!(has(j, b"Adobe"));
        for gone in [
            &b"xmpmeta"[..],
            b"IPTC",
            b"a comment",
            b"MPF\0",
            b"TestCamera",
        ] {
            assert!(!has(j, gone), "{}", String::from_utf8_lossy(gone));
        }
        assert!(!has(j, &latitude_bytes(true)));
        assert_eq!(crate::exif::read_orientation_bytes(j), Some(6));
        assert_eq!(out.notes, [NOTE_ORIENTATION_KEPT]);
        let a = image::load_from_memory(&src).unwrap().to_rgb8();
        let b = image::load_from_memory(j).unwrap().to_rgb8();
        assert_eq!(a, b, "same pixels");
        // upright source: no EXIF at all
        let out = strip(&rich_jpeg(true, 1), false).unwrap().unwrap();
        assert!(!has(&out.bytes, EXIF_ID));
        assert!(out.notes.is_empty());
    }

    #[test]
    fn jpeg_gps_only_removes_the_position_and_keeps_the_rest() {
        for little in [true, false] {
            let src = rich_jpeg(little, 6);
            let out = strip(&src, true).unwrap().unwrap();
            let j = &out.bytes;
            assert_eq!(out.notes, [NOTE_GPS_REMOVED]);
            assert!(!has(j, &latitude_bytes(little)), "no orphan coordinates");
            assert!(!has(j, b"xmpmeta") && !has(j, b"MPF\0") && !has(j, b"trailer"));
            for kept in [&b"IPTC city"[..], b"a comment", b"Adobe", b"TestCamera"] {
                assert!(has(j, kept), "{}", String::from_utf8_lossy(kept));
            }
            let e = exif_of(j).unwrap();
            assert!(e
                .get_field(exif::Tag::GPSLatitude, exif::In::PRIMARY)
                .is_none());
            assert!(e
                .get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY)
                .is_some());
            assert!(e.get_field(exif::Tag::Make, exif::In::PRIMARY).is_some());
            assert_eq!(crate::exif::read_orientation_bytes(j), Some(6));
            assert_eq!(scan(j), scan(&src[..src.len() - 19]));
            // the second pass finds nothing
            let again = strip(j, true).unwrap().unwrap();
            assert_eq!(again.notes, [NOTE_NO_GPS]);
            assert_eq!(&again.bytes, j);
        }
    }

    fn png_with(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut src = Vec::new();
        image::RgbImage::from_fn(5, 4, |x, y| image::Rgb([x as u8 * 40, y as u8 * 60, 9]))
            .write_to(&mut std::io::Cursor::new(&mut src), image::ImageFormat::Png)
            .unwrap();
        // insert the extra chunks right after IHDR (8 signature + 25 IHDR)
        let mut extra = Vec::new();
        for (kind, data) in chunks {
            extra.extend(png_chunk(kind, data));
        }
        src.splice(33..33, extra);
        src
    }

    fn png_kinds(p: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        let mut pos = 8;
        while pos + 12 <= p.len() {
            let len = u32::from_be_bytes(p[pos..pos + 4].try_into().unwrap()) as usize;
            let crc = u32::from_be_bytes(p[pos + 8 + len..pos + 12 + len].try_into().unwrap());
            assert_eq!(crc, crc32(&p[pos + 4..pos + 8 + len]), "CRC of every chunk");
            out.push(String::from_utf8_lossy(&p[pos + 4..pos + 8]).into_owned());
            pos += 12 + len;
        }
        out
    }

    #[test]
    fn png_text_and_exif_chunks() {
        let tiff = gps_tiff(true, 6);
        let src = png_with(&[
            (b"tEXt", b"Comment\0hello"),
            (b"iTXt", b"XML:com.adobe.xmp\0\0\0\0\0<x:xmpmeta/>"),
            (b"eXIf", &tiff),
            (b"tIME", &[7, 234, 10, 7, 12, 0, 0]),
        ]);
        let idat = |p: &[u8]| {
            let at = p.windows(4).position(|w| w == b"IDAT").unwrap() - 4;
            let len = u32::from_be_bytes(p[at..at + 4].try_into().unwrap()) as usize;
            p[at..at + 12 + len].to_vec()
        };
        let out = strip(&src, false).unwrap().unwrap();
        assert_eq!(png_kinds(&out.bytes), ["IHDR", "eXIf", "IDAT", "IEND"]);
        assert_eq!(idat(&out.bytes), idat(&src));
        assert_eq!(crate::exif::read_orientation_bytes(&out.bytes), Some(6));
        assert!(!has(&out.bytes, b"TestCamera"));
        let gps = strip(&src, true).unwrap().unwrap();
        assert_eq!(gps.notes, [NOTE_GPS_REMOVED]);
        assert_eq!(
            png_kinds(&gps.bytes),
            ["IHDR", "tEXt", "eXIf", "tIME", "IDAT", "IEND"]
        );
        assert!(!has(&gps.bytes, &latitude_bytes(true)));
        assert!(has(&gps.bytes, b"TestCamera"));
        let a = image::load_from_memory(&src).unwrap().to_rgb8();
        assert_eq!(image::load_from_memory(&gps.bytes).unwrap().to_rgb8(), a);
        // a decoder reads the default output too (its eXIf has a fresh CRC)
        assert_eq!(image::load_from_memory(&out.bytes).unwrap().to_rgb8(), a);
    }

    /// auditer 2c12a3e9: a chunk or a marker blik does not know went out with the picture.
    #[test]
    fn the_default_strip_keeps_only_what_it_knows() {
        let src = png_with(&[
            (b"gAMA", &45455u32.to_be_bytes()),
            (b"prVt", b"where I live"),
            (b"caNv", b"where I live"),
            (b"dSIG", b"where I live"),
        ]);
        let out = strip(&src, false).unwrap().unwrap().bytes;
        assert_eq!(png_kinds(&out), ["IHDR", "gAMA", "IDAT", "IEND"]);
        let e = strip(&png_with(&[(b"NEED", b"x")]), false).unwrap_err();
        assert!(e.contains("NEED"), "{e}");
        let kept = strip(&src, true).unwrap().unwrap().bytes;
        assert_eq!(png_kinds(&kept).len(), 7, "only the position goes");
        let gps = png_with(&[
            (b"tEXt", b"exif:GPSLatitude\x0050/1"),
            (b"tEXt", b"Comment\0hi"),
        ]);
        let out = strip(&gps, true).unwrap().unwrap().bytes;
        assert_eq!(png_kinds(&out), ["IHDR", "tEXt", "IDAT", "IEND"]);

        // JPEG: a small picture in JFIF, bytes behind Adobe's, a marker without a meaning
        let plain = rich_jpeg(true, 1);
        let mut src = vec![0xFF, 0xD8];
        src.extend([0xFF, 0xE0, 0, 19]);
        src.extend(b"JFIF\0\x01\x02\x01\0\x48\0\x48\x01\x01ABC");
        src.extend([0xFF, 0xF3, 0, 14]);
        src.extend(b"where I live");
        src.extend(&plain[2..]);
        let out = strip(&src, false).unwrap().unwrap().bytes;
        assert!(has(&out, b"JFIF\0\x01\x02\x01\0\x48\0\x48\0\0\xFF"));
        assert!(!has(&out, b"ABC") && !has(&out, b"where I live"));
        let (a, b) = (image::load_from_memory(&src), image::load_from_memory(&out));
        assert_eq!(a.unwrap().to_rgb8(), b.unwrap().to_rgb8());

        // WebP: inside one picture of an animation
        let mut frame = vec![7u8; 16];
        crate::webp::push_chunk(&mut frame, b"VP8L", b"pixels!");
        let clean = frame.clone();
        crate::webp::push_chunk(&mut frame, b"PRVT", b"where I live");
        assert_eq!(webp_frame(&frame).unwrap(), clean);
        assert!(webp_frame(&frame[..frame.len() - 3]).is_err());
        assert!(webp_frame(&frame[..9]).is_err());
    }

    /// auditer 557bbbd4: a second pointer to the position, or one in another directory, stayed.
    #[test]
    fn every_way_to_the_position_is_removed() {
        let put16 = |t: &mut Vec<u8>, v: u16| t.extend(v.to_le_bytes());
        let put32 = |t: &mut Vec<u8>, v: u32| t.extend(v.to_le_bytes());
        let pointer = |t: &mut Vec<u8>, tag: u16, to: u32| {
            put16(t, tag);
            put16(t, 4);
            put32(t, 1);
            put32(t, to);
        };
        // IFD0 at 8 with two GPS pointers and the EXIF one; EXIF at 50, IFD1 at 68, each with one of its own
        let mut t = b"II\x2a\0\x08\0\0\0".to_vec();
        put16(&mut t, 3);
        pointer(&mut t, 0x8825, 86);
        pointer(&mut t, 0x8769, 50);
        pointer(&mut t, 0x8825, 112);
        put32(&mut t, 68);
        assert_eq!(t.len(), 50);
        put16(&mut t, 1);
        pointer(&mut t, 0x8825, 138);
        put32(&mut t, 0);
        assert_eq!(t.len(), 68);
        put16(&mut t, 1);
        pointer(&mut t, 0x8825, 164);
        put32(&mut t, 0);
        for n in 0..4u32 {
            assert_eq!(t.len() as u32, 86 + n * 26);
            put16(&mut t, 1);
            put16(&mut t, 0x0002);
            put16(&mut t, 5);
            put32(&mut t, 1);
            let at = t.len() as u32 + 8;
            put32(&mut t, at);
            put32(&mut t, 0);
            t.extend(b"POSITION");
        }
        let len = t.len();
        assert_eq!(remove_gps(&mut t), Ok(true));
        assert_eq!(t.len(), len);
        assert!(!has(&t, b"POSI") && !has(&t, &0x8825u16.to_le_bytes()));
        assert_eq!(
            remove_gps(&mut t),
            Ok(false),
            "nothing left, and still readable"
        );
        // a directory that names itself as the next one ends
        let mut ring = b"II\x2a\0\x08\0\0\0\0\0\x08\0\0\0".to_vec();
        assert_eq!(remove_gps(&mut ring), Ok(false));
    }

    #[test]
    fn webp_chunks() {
        let mut plain = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut plain)
            .encode(&[90u8; 6 * 4 * 3], 6, 4, image::ExtendedColorType::Rgb8)
            .unwrap();
        let tiff = gps_tiff(false, 8);
        let mut src =
            crate::webp::with_metadata(&plain, 6, 4, Some(&[3u8; 9]), Some(&tiff)).unwrap();
        // add an XMP chunk + its flag the way exiftool would
        crate::webp::push_chunk(&mut src, b"XMP ", b"<x:xmpmeta/>");
        let riff = (src.len() - 8) as u32;
        src[4..8].copy_from_slice(&riff.to_le_bytes());
        src[20] |= 0x04;
        let ids = |w: &[u8]| -> Vec<String> {
            crate::webp::chunks(w)
                .unwrap()
                .iter()
                .map(|c| String::from_utf8_lossy(&c.id).into_owned())
                .collect()
        };
        assert_eq!(ids(&src), ["VP8X", "ICCP", "VP8L", "EXIF", "XMP "]);

        let out = strip(&src, false).unwrap().unwrap();
        assert_eq!(ids(&out.bytes), ["VP8X", "ICCP", "VP8L", "EXIF"]);
        assert_eq!(
            out.bytes[20],
            0x20 | 0x08,
            "ICC + EXIF flags, XMP flag cleared"
        );
        assert_eq!(crate::exif::read_orientation_bytes(&out.bytes), Some(8));
        assert!(!has(&out.bytes, b"TestCamera"));

        let gps = strip(&src, true).unwrap().unwrap();
        assert_eq!(ids(&gps.bytes), ["VP8X", "ICCP", "VP8L", "EXIF"]);
        assert!(!has(&gps.bytes, &latitude_bytes(false)));
        assert!(has(&gps.bytes, b"TestCamera"));
        assert_eq!(gps.notes, [NOTE_GPS_REMOVED]);
        for w in [&out.bytes, &gps.bytes] {
            let img = image::load_from_memory(w).unwrap();
            assert_eq!((img.width(), img.height()), (6, 4));
        }

        // upright: no EXIF left, the flag off
        let up = crate::webp::with_metadata(&plain, 6, 4, None, Some(&gps_tiff(true, 1))).unwrap();
        let out = strip(&up, false).unwrap().unwrap();
        assert_eq!(ids(&out.bytes), ["VP8X", "VP8L"]);
        assert_eq!(out.bytes[20], 0);
    }

    #[test]
    fn a_block_whose_directories_lie_over_each_other_is_refused_at_once() {
        // one position whose 65,000 values are each the same 2 MB, then as many pointers to it
        let entry = |tag: u16, kind: u16, count: u32, value: u32| {
            let mut e = tag.to_le_bytes().to_vec();
            e.extend_from_slice(&kind.to_le_bytes());
            e.extend_from_slice(&count.to_le_bytes());
            e.extend_from_slice(&value.to_le_bytes());
            e
        };
        let n = 65_000u32;
        let gps = 8 + 2 + 12 + 4;
        let whole = gps + 2 + n * 12;
        let mut values = b"II\x2a\0\x08\0\0\0\x01\0".to_vec();
        values.extend(entry(0x8825, 4, 1, gps));
        values.extend_from_slice(&[0; 4]);
        values.extend_from_slice(&(n as u16).to_le_bytes());
        values.extend(entry(2, 1, 2 << 20, whole).repeat(n as usize));
        values.resize(values.len() + (2 << 20), 7);
        let mut pointers = b"II\x2a\0\x08\0\0\0".to_vec();
        pointers.extend_from_slice(&(n as u16).to_le_bytes());
        pointers.extend(entry(0x8825, 4, 1, whole).repeat(n as usize));
        pointers.extend_from_slice(&[0; 40]);
        let begun = std::time::Instant::now();
        for block in [&mut values, &mut pointers] {
            let e = remove_gps(block).unwrap_err();
            assert_eq!(e, "EXIF directories that lie over each other");
        }
        let took = begun.elapsed();
        assert!(took.as_secs() < 5, "{took:?}");
    }

    /// auditer c7b64ade (T-582): of the directories one entry names, the ones after the 64th were not looked at.
    #[test]
    fn a_position_in_the_65th_directory_is_found() {
        let mut t = b"II\x2a\0\x08\0\0\0\x01\0\x4a\x01\x04\0".to_vec();
        t.extend_from_slice(&65u32.to_le_bytes());
        t.extend_from_slice(&26u32.to_le_bytes());
        t.extend_from_slice(&[0; 4]);
        let empty = 26 + 65 * 4u32;
        let last = empty + 6;
        t.extend(u32::to_le_bytes(empty).repeat(64));
        t.extend_from_slice(&last.to_le_bytes());
        t.extend_from_slice(&[0; 6]);
        // one entry: the position, which holds one value of five letters
        t.extend_from_slice(b"\x01\0\x25\x88\x04\0\x01\0\0\0");
        t.extend_from_slice(&(last + 18).to_le_bytes());
        t.extend_from_slice(&[0; 4]);
        t.extend_from_slice(b"\x01\0\x01\0\x02\0\x05\0\0\0");
        t.extend_from_slice(&(last + 36).to_le_bytes());
        t.extend_from_slice(b"\0\0\0\0NORTH");
        assert_eq!(remove_gps(&mut t), Ok(true));
        assert!(t.ends_with(&[0; 5]), "{t:?}");
        assert_eq!(remove_gps(&mut t), Ok(false));
    }

    #[test]
    fn remove_gps_edges() {
        let mut t = gps_tiff(true, 1);
        let before = t.len();
        assert!(remove_gps(&mut t).unwrap());
        assert_eq!(t.len(), before);
        assert!(!remove_gps(&mut t).unwrap(), "second pass: nothing left");
        // an unknown type is refused, not skipped
        let mut bad = gps_tiff(true, 1);
        bad[112 + 2 + 2] = 99;
        assert!(remove_gps(&mut bad).is_err());
        assert!(remove_gps(&mut [0u8; 4]).is_err());
    }

    #[test]
    fn other_formats_and_broken_files() {
        assert_eq!(strip(b"GIF89a....", false).unwrap(), None);
        let j = rich_jpeg(true, 1);
        assert!(strip(&j[..40], false).is_err(), "cut inside the header");
        let mut p = png_with(&[]);
        p.truncate(p.len() - 12);
        assert!(strip(&p, false).is_err(), "no IEND");
    }
}
