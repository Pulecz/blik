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
/// need it to read CMYK / RGB JPEGs right) and every non-APPn marker; drop all other APPn + COM.
fn jpeg_fate_all(marker: u8, payload: &[u8]) -> Fate {
    match marker {
        0xE0 if payload.starts_with(b"JFIF\0") => Fate::Keep,
        0xE2 if payload.starts_with(ICC_ID) => Fate::Keep,
        0xEE if payload.starts_with(b"Adobe") => Fate::Keep,
        0xE0..=0xEF | 0xFE => Fate::Drop,
        _ => Fate::Keep,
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
            (b"tEXt" | b"iTXt" | b"zTXt" | b"tIME", false) => Fate::Drop,
            (b"eXIf", true) => {
                let mut tiff = data.to_vec();
                if remove_gps(&mut tiff)? {
                    gps = true;
                    Fate::Replace(png_chunk(b"eXIf", &tiff))
                } else {
                    Fate::Keep
                }
            }
            // XMP, and ImageMagick's hex-encoded "Raw profile type exif / xmp / iptc" copies
            (b"tEXt" | b"iTXt" | b"zTXt", true)
                if keyword == b"XML:com.adobe.xmp" || keyword.starts_with(b"Raw profile type") =>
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

/// Remove the GPS directory from a TIFF body in place: its IFD0 pointer entry is taken out (the entries
/// after it move up, the freed 12 bytes are zeroed) and the GPS IFD with every value it points to is
/// zeroed, so no coordinate stays in the file. The size never changes, so no other offset moves.
/// `Ok(false)` = there was no GPS. An entry whose type or extent cannot be checked is an error: better
/// no file than one that may still hold the position.
pub(crate) fn remove_gps(tiff: &mut [u8]) -> Result<bool, String> {
    if tiff.len() < 8 {
        return Err("TIFF header truncated".into());
    }
    let little = match &tiff[..2] {
        b"II" => true,
        b"MM" => false,
        _ => return Err("bad TIFF byte order".into()),
    };
    let rd16 = |b: &[u8], o: usize| {
        let raw = [b[o], b[o + 1]];
        if little {
            u16::from_le_bytes(raw)
        } else {
            u16::from_be_bytes(raw)
        }
    };
    let rd32 = |b: &[u8], o: usize| {
        let raw = [b[o], b[o + 1], b[o + 2], b[o + 3]];
        if little {
            u32::from_le_bytes(raw)
        } else {
            u32::from_be_bytes(raw)
        }
    };
    let ifd0 = rd32(tiff, 4) as usize;
    if ifd0 + 2 > tiff.len() {
        return Err("IFD0 offset out of range".into());
    }
    let n = rd16(tiff, ifd0) as usize;
    let ifd0_end = ifd0 + 2 + n * 12 + 4;
    if ifd0_end > tiff.len() {
        return Err("IFD0 out of range".into());
    }
    let Some(i) = (0..n).find(|i| rd16(tiff, ifd0 + 2 + i * 12) == 0x8825) else {
        return Ok(false);
    };
    let entry = ifd0 + 2 + i * 12;
    let gps = rd32(tiff, entry + 8) as usize;
    if gps + 2 > tiff.len() {
        return Err("GPS directory offset out of range".into());
    }
    let m = rd16(tiff, gps) as usize;
    let gps_entries_end = gps + 2 + m * 12;
    if gps_entries_end > tiff.len() {
        return Err("GPS directory out of range".into());
    }
    for k in 0..m {
        let e = gps + 2 + k * 12;
        let size = match rd16(tiff, e + 2) {
            1 | 2 | 6 | 7 => 1usize,
            3 | 8 => 2,
            4 | 9 | 11 => 4,
            5 | 10 | 12 => 8,
            t => return Err(format!("GPS entry of unknown TIFF type {t}")),
        }
        .checked_mul(rd32(tiff, e + 4) as usize)
        .ok_or("GPS entry size overflows")?;
        if size > 4 {
            let off = rd32(tiff, e + 8) as usize;
            let end = off
                .checked_add(size)
                .filter(|end| *end <= tiff.len())
                .ok_or("GPS value out of range")?;
            tiff[off..end].fill(0);
        }
    }
    // the directory itself, and its next-IFD pointer when the file has room for one
    let gps_end = (gps_entries_end + 4).min(tiff.len());
    tiff[gps..gps_end].fill(0);
    tiff.copy_within(entry + 12..ifd0_end, entry);
    tiff[ifd0_end - 12..ifd0_end].fill(0);
    let count = n as u16 - 1;
    tiff[ifd0..ifd0 + 2].copy_from_slice(&if little {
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
