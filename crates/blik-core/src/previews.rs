//! The old picture inside a picture (T-568, D-466). A camera writes a small copy of the photo into its metadata, and
//! programs add more: who crops a face away and sends the file sends the face with it. Whatever blik writes with other
//! pixels than it read loses every such copy; the text of the metadata stays.
//!
//! Where they are: the second directory of the EXIF block, a JPEG inside a maker note, Photoshop's block (APP13), the
//! `xmpGImg:image` of XMP and Google's `GImage:Data` in extended XMP, JFXX, FlashPix, C2PA and the vendors' own APPn. The
//! multi-picture index (MPF) goes too: the pictures behind the end it points at are not carried.

use crate::jpeg_meta::{EXIF_ID, ICC_ID, MAX_PAYLOAD, MPF_ID, XMP_ID};
use std::ops::Range;

const PHOTOSHOP: &[u8] = b"Photoshop 3.0\0";
const XMP_MORE: &[u8] = b"http://ns.adobe.com/xmp/extension/\0";
/// Photoshop's own numbers for its thumbnail, the old form and the new one.
const PHOTOSHOP_THUMBNAILS: [u16; 2] = [0x0409, 0x040C];
/// The XMP properties that hold a picture as text.
const IN_XMP: [&[u8]; 3] = [b"xmpGImg:image", b"GImage:Data", b"GDepth:Data"];

/// A JPEG without the old pictures in its metadata; the scan and everything behind it as they were.
#[cfg(any(feature = "turbo", test))]
pub(crate) fn drop_from_jpeg(jpeg: &[u8]) -> Vec<u8> {
    let Some(rest) = jpeg.strip_prefix(&[0xFF, 0xD8]) else {
        return jpeg.to_vec();
    };
    let (kept, read) = filter(rest);
    [&jpeg[..2], &kept, &rest[read..]].concat()
}

/// The same for metadata segments one after the other, as `jpeg_meta::metadata_segments` collects them.
pub(crate) fn drop_from_segments(segments: &[u8]) -> Vec<u8> {
    let (mut kept, read) = filter(segments);
    kept.extend_from_slice(&segments[read..]);
    kept
}

/// The segments up to the scan, filtered, and how many bytes of `from` they were.
fn filter(from: &[u8]) -> (Vec<u8>, usize) {
    let mut parts: Vec<(u8, &[u8])> = Vec::new();
    let mut at = 0;
    while let Some(&[0xFF, marker, a, b]) = from.get(at..at + 4) {
        let len = usize::from(u16::from_be_bytes([a, b]));
        let Some(payload) = from.get(at + 4..at + 2 + len) else {
            break;
        };
        if marker == 0xDA {
            break;
        }
        parts.push((marker, payload));
        at += 2 + len;
    }
    let is_vendor = |m: u8, p: &[u8]| {
        (0xE1..=0xEF).contains(&m)
            && m != 0xEE
            && ![EXIF_ID, XMP_ID, XMP_MORE, ICC_ID, PHOTOSHOP]
                .iter()
                .any(|id| p.starts_with(id))
    };
    // a preview runs on from one segment into the next: with one start found, none of them stays
    let vendor_preview = parts
        .iter()
        .any(|(m, p)| is_vendor(*m, p) && starts(p).next().is_some());
    let more: Vec<u8> = parts
        .iter()
        .filter(|(_, p)| p.starts_with(XMP_MORE))
        .flat_map(|(_, p)| p.get(XMP_MORE.len() + 40..).unwrap_or_default())
        .copied()
        .collect();
    let picture_in_more = IN_XMP.iter().any(|name| find(&more, name, 0).is_some());
    let photoshop: Vec<u8> = parts
        .iter()
        .filter(|(m, p)| *m == 0xED && p.starts_with(PHOTOSHOP))
        .flat_map(|(_, p)| &p[PHOTOSHOP.len()..])
        .copied()
        .collect();
    let mut photoshop = Some(photoshop_without(&photoshop));

    let mut out = Vec::new();
    for (marker, payload) in parts {
        let gone = (marker == 0xE0 && payload.starts_with(b"JFXX"))
            || (marker == 0xE2 && (payload.starts_with(MPF_ID) || payload.starts_with(b"FPXR")))
            || (vendor_preview && is_vendor(marker, payload))
            || (picture_in_more && payload.starts_with(XMP_MORE));
        if gone {
            continue;
        }
        if marker == 0xED && payload.starts_with(PHOTOSHOP) {
            // the whole block where its first part was
            for part in photoshop
                .take()
                .unwrap_or_default()
                .chunks(MAX_PAYLOAD - PHOTOSHOP.len())
            {
                push(&mut out, marker, &[PHOTOSHOP, part]);
            }
        } else if marker == 0xE1 && payload.starts_with(EXIF_ID) {
            let mut tiff = payload[EXIF_ID.len()..].to_vec();
            drop_from_tiff(&mut tiff);
            push(&mut out, marker, &[EXIF_ID, &tiff]);
        } else if marker == 0xE1 && payload.starts_with(XMP_ID) {
            let mut packet = payload.to_vec();
            blank_in_xmp(&mut packet);
            push(&mut out, marker, &[&packet]);
        } else {
            push(&mut out, marker, &[payload]);
        }
    }
    (out, at)
}

fn push(out: &mut Vec<u8>, marker: u8, payload: &[&[u8]]) {
    let len: usize = payload.iter().map(|p| p.len()).sum();
    out.extend_from_slice(&[0xFF, marker]);
    out.extend_from_slice(&((len + 2) as u16).to_be_bytes());
    out.extend(payload.iter().copied().flatten());
}

/// Photoshop's resources without its thumbnails. What cannot be read as one stays, without a JPEG in it.
fn photoshop_without(block: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some((id, len)) = resource(&block[at..]) {
        if !PHOTOSHOP_THUMBNAILS.contains(&id) {
            out.extend_from_slice(&block[at..at + len]);
        }
        at += len;
    }
    let mut rest = block[at..].to_vec();
    blank_jpegs(&mut rest);
    out.append(&mut rest);
    out
}

/// The first resource's number and its whole length: `8BIM`, number, name, size, data, each part of even length.
fn resource(block: &[u8]) -> Option<(u16, usize)> {
    let rest = block.strip_prefix(b"8BIM")?;
    let id = u16::from_be_bytes(rest.get(..2)?.try_into().ok()?);
    let name = (usize::from(*rest.get(2)?) + 1).next_multiple_of(2);
    let size = rest.get(2 + name..6 + name)?;
    let size = u32::from_be_bytes(size.try_into().ok()?) as usize;
    let end = 10 + name + size;
    (end <= block.len()).then(|| (id, end.next_multiple_of(2).min(block.len())))
}

/// Overwrites the pictures in an XMP packet with spaces: nothing moves, and the XML stays whole.
pub(crate) fn blank_in_xmp(packet: &mut [u8]) {
    for name in IN_XMP {
        let ends = [b"</", name].concat();
        let mut at = 0;
        while let Some(i) = find(packet, name, at) {
            at = i + name.len();
            if packet[..i].ends_with(b"<") {
                // `<name ...>...</name>`, or the picture as a value in the tag itself (T-582)
                let tag = blank_long_values(packet, at);
                at = tag;
                if tag < packet.len() && packet[tag - 1] != b'/' {
                    at = find(packet, &ends, tag).unwrap_or(packet.len());
                    packet[tag + 1..at].fill(b' ');
                }
            } else if !packet[..i].ends_with(b"</") {
                // `name="..."` or `name='...'`
                let gap = |c: &u8| !matches!(c, b'=' | b' ' | b'\t' | b'\r' | b'\n');
                let quote = packet[at..].iter().position(gap).map(|n| at + n);
                if let Some(quote) = quote.filter(|q| {
                    packet[at..*q].contains(&b'=') && matches!(packet[*q], b'"' | b'\'')
                }) {
                    at = close_of(packet, quote);
                    packet[quote + 1..at].fill(b' ');
                }
            }
        }
    }
}

/// Where the quote at `quote` closes, or the end of `packet`.
fn close_of(packet: &[u8], quote: usize) -> usize {
    let len = memchr::memchr(packet[quote], &packet[quote + 1..]);
    len.map_or(packet.len(), |n| quote + 1 + n)
}

/// Overwrites the long values in the tag that goes on at `at`, and says where its `>` is, or the end of `packet`. No
/// picture is as short as the values that say what the element is.
fn blank_long_values(packet: &mut [u8], mut at: usize) -> usize {
    while let Some(n) = memchr::memchr3(b'"', b'\'', b'>', &packet[at..]) {
        let quote = at + n;
        if packet[quote] == b'>' {
            return quote;
        }
        let close = close_of(packet, quote);
        if close - quote > 200 {
            packet[quote + 1..close].fill(b' ');
        }
        at = close + 1;
        if at >= packet.len() {
            break;
        }
    }
    packet.len()
}

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    let found = memchr::memmem::find(hay.get(from..)?, needle)?;
    Some(from + found)
}

/// Where a JPEG may start.
fn starts(bytes: &[u8]) -> impl Iterator<Item = usize> + '_ {
    memchr::memmem::find_iter(bytes, &[0xFF, 0xD8, 0xFF]).filter(|i| {
        let next = bytes.get(i + 3);
        next.is_none_or(|m| matches!(m, 0xC0..=0xCF | 0xDB..=0xEF | 0xFE))
    })
}

/// Overwrites every JPEG inside `bytes` with zeros, from its start to its end, or to the end of `bytes`.
fn blank_jpegs(bytes: &mut [u8]) {
    let found: Vec<usize> = starts(bytes).collect();
    if found.is_empty() {
        return;
    }
    let mut done = 0;
    // where a walk came by that led nowhere: the next one that comes there ends (T-579)
    let mut nowhere = vec![false; bytes.len()];
    for start in found {
        if start < done {
            continue;
        }
        let mut at = start + 2;
        // through its segments to the scan; four bytes that only look like a start lead nowhere
        let real = loop {
            if nowhere.get(at).is_some_and(|n| *n) {
                break false;
            }
            match bytes.get(at..at + 4) {
                None => break true,
                Some(&[0xFF, 0xDA, ..]) => break true,
                Some(&[0xFF, m, a, b]) if m >= 0xC0 && [a, b] > [0, 1] => {
                    nowhere[at] = true;
                    at += 2 + usize::from(u16::from_be_bytes([a, b]));
                }
                Some(_) => break false,
            }
        };
        if real {
            let end = find(bytes, &[0xFF, 0xD9], at).map_or(bytes.len(), |e| e + 2);
            bytes[start..end].fill(0);
            done = end;
        }
    }
}

/// An EXIF block (its TIFF body) without the thumbnail: every directory after the first, the pixels they name, and any
/// JPEG in a maker note. Offsets stay as they are; what was wiped at the end is cut off.
pub(crate) fn drop_from_tiff(tiff: &mut Vec<u8>) {
    let little = tiff.starts_with(b"II");
    if little || tiff.starts_with(b"MM") {
        let mut wiped = Vec::new();
        // a block that ends in the middle of a directory: what was found until there goes
        let first = later_directories(tiff, little, &mut wiped).unwrap_or(8);
        wiped.sort_by_key(|r| std::cmp::Reverse(r.end));
        // each byte once, however many of them say it
        let mut done = tiff.len();
        for r in wiped {
            // nothing of the header or the first directory, whatever a broken file says
            let r = r.start.max(first).min(done)..r.end.min(done);
            if r.is_empty() {
                continue;
            }
            done = r.start;
            tiff[r.clone()].fill(0);
            if r.end == tiff.len() {
                tiff.truncate(r.start);
            }
        }
    }
    blank_jpegs(tiff);
}

/// Unlinks the directories behind the first one and lists what they take. Gives where the first one ends.
fn later_directories(
    tiff: &mut [u8],
    little: bool,
    wiped: &mut Vec<Range<usize>>,
) -> Option<usize> {
    let num = |b: &[u8], at: usize, len: usize| -> Option<usize> {
        let raw = b.get(at..at.checked_add(len)?)?;
        let digits: &mut dyn Iterator<Item = &u8> = if little {
            &mut raw.iter().rev()
        } else {
            &mut raw.iter()
        };
        Some(digits.fold(0, |n, d| n << 8 | usize::from(*d)))
    };
    let first = num(tiff, 4, 4)?;
    let link = first + 2 + num(tiff, first, 2)? * 12;
    let mut next = num(tiff, link, 4)?;
    tiff[link..link + 4].fill(0);
    let end = link + 4;
    // T-579 (auditer 5ee69c75): lists that do not lie over each other hold no more values than the block has bytes
    let mut left = tiff.len();
    // a chain that comes back to itself ends here; no camera writes more than two
    for _ in 0..8 {
        if next == 0 {
            break;
        }
        let count = num(tiff, next, 2)?;
        let link = next + 2 + count * 12;
        let mut offsets = Vec::new();
        let mut lengths = Vec::new();
        for entry in (next + 2..link).step_by(12) {
            let (Some(tag), Some(kind), Some(values)) = (
                num(tiff, entry, 2),
                num(tiff, entry + 2, 2),
                num(tiff, entry + 4, 4),
            ) else {
                break;
            };
            let size = if kind == 3 { 2 } else { 4 };
            let list = match tag {
                // a JPEG, or strips of plain pixels
                0x0201 | 0x0111 => &mut offsets,
                0x0202 | 0x0117 => &mut lengths,
                _ => continue,
            };
            let at = if values.saturating_mul(size) > 4 {
                num(tiff, entry + 8, 4)?
            } else {
                entry + 8
            };
            for i in 0..values.min(tiff.len() / size) {
                if left == 0 {
                    // made to cost time: nothing behind the first directory stays
                    wiped.push(end..tiff.len());
                    return Some(end);
                }
                left -= 1;
                let Some(n) = num(tiff, at + i * size, size) else {
                    break;
                };
                list.push(n);
            }
        }
        let pixels = offsets.iter().zip(&lengths);
        wiped.extend(pixels.map(|(o, n)| *o..o.saturating_add(*n)));
        wiped.push(next..link + 4);
        next = num(tiff, link, 4).unwrap_or(0);
    }
    Some(end)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::jpeg_meta;

    /// A small JPEG with a text to look for in it.
    fn old(name: &str) -> Vec<u8> {
        let mut out = vec![0xFF, 0xD8];
        push(&mut out, 0xFE, &[b"OLD PICTURE ", name.as_bytes()]);
        push(&mut out, 0xDA, &[&[1, 2, 3]]);
        out.extend_from_slice(&[9; 40]);
        out.extend_from_slice(&[0xFF, 0xD9]);
        out
    }

    /// Orientation 6 and a maker note with a JPEG in it, then a directory with a thumbnail.
    fn tiff(little: bool) -> Vec<u8> {
        let n16 = |v: u16| {
            if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            }
        };
        let n32 = |v: usize| {
            let v = v as u32;
            if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            }
        };
        let entry = |tag: u16, kind: u16, values: usize, value: [u8; 4]| {
            [&n16(tag)[..], &n16(kind), &n32(values), &value].concat()
        };
        let short = |v: u16| {
            let [a, b] = n16(v);
            [a, b, 0, 0]
        };
        let (note, thumb) = (
            [b"NOTE".to_vec(), old("note"), b"MORE".to_vec()].concat(),
            old("exif"),
        );
        let (second, note_at) = (38, 38 + 2 + 36 + 4);
        let thumb_at = note_at + note.len();
        let mut out = if little {
            b"II\x2a\0".to_vec()
        } else {
            b"MM\0\x2a".to_vec()
        };
        out.extend(n32(8));
        out.extend(n16(2));
        out.extend(entry(0x0112, 3, 1, short(6)));
        out.extend(entry(0x927C, 7, note.len(), n32(note_at)));
        out.extend(n32(second));
        assert_eq!(out.len(), second);
        out.extend(n16(3));
        out.extend(entry(0x0103, 3, 1, short(6)));
        out.extend(entry(0x0201, 4, 1, n32(thumb_at)));
        out.extend(entry(0x0202, 4, 1, n32(thumb.len())));
        out.extend(n32(0));
        out.extend(note);
        out.extend(thumb);
        out
    }

    fn resource(id: u16, data: &[u8]) -> Vec<u8> {
        let mut out = [
            b"8BIM",
            &id.to_be_bytes()[..],
            &[0, 0],
            &(data.len() as u32).to_be_bytes(),
        ]
        .concat();
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(2), 0);
        out
    }

    /// Every place an old picture can be in, each beside a text that has to stay.
    pub(crate) fn segments_with_old_pictures() -> Vec<u8> {
        let mut out = Vec::new();
        push(&mut out, 0xE0, &[b"JFXX\0\x10", &old("jfxx")]);
        push(&mut out, 0xE1, &[EXIF_ID, &tiff(true)]);
        let xmp = br#"<x tiff:Orientation="6" a="KEPT xmp"><xmpGImg:image>OLD PICTURE xmp</xmpGImg:image><b xmpGImg:image="OLD PICTURE too"/></x>"#;
        push(&mut out, 0xE1, &[XMP_ID, xmp]);
        push(
            &mut out,
            0xE1,
            &[XMP_MORE, &[b'g'; 40], b"<x GImage:Data=\"OLD PIC"],
        );
        push(&mut out, 0xE1, &[XMP_MORE, &[b'g'; 40], b"TURE more\"/>"]);
        push(&mut out, 0xE2, &[MPF_ID, b"OLD PICTURE index"]);
        let vendor = old("vendor");
        push(&mut out, 0xE4, &[&vendor[..9]]);
        push(&mut out, 0xE4, &[&vendor[9..]]);
        let block = [
            resource(0x0404, b"KEPT iptc"),
            resource(0x040C, &[&[0; 28], &old("photoshop")[..]].concat()),
            resource(0x0409, b"OLD PICTURE plain"),
            resource(0x0425, b"KEPT digest"),
        ]
        .concat();
        push(&mut out, 0xED, &[PHOTOSHOP, &block[..60]]);
        push(&mut out, 0xED, &[PHOTOSHOP, &block[60..]]);
        push(&mut out, 0xFE, &[b"KEPT comment"]);
        out
    }

    /// auditer 4060e0f2, 79c30d73 (T-582): the first quote after the name was the attribute's, and the picture stayed.
    #[test]
    fn an_old_picture_goes_however_the_xmp_is_written() {
        let long = "OLD PICTURE".repeat(30);
        for (xmp, stays) in [
            (
                "<xmpGImg:image rdf:parseType=\"Resource\">OLD PICTURE</xmpGImg:image>",
                "rdf:parseType=\"Resource\">",
            ),
            (
                "<xmpGImg:image a='b>c' >OLD PICTURE</xmpGImg:image>",
                "a='b>c' >",
            ),
            (
                "<xmpGImg:image><![CDATA[OLD PICTURE]]></xmpGImg:image>",
                "</xmpGImg:image>",
            ),
            (
                "<xmpGImg:image><rdf:Description rdf:value=\"OLD PICTURE\"/></xmpGImg:image>",
                "</xmpGImg:image>",
            ),
            (&format!("<xmpGImg:image rdf:value=\"{long}\"/>"), "\"/>"),
            (
                &format!("<xmpGImg:image x=\"y\" rdf:value='{long}'></xmpGImg:image>"),
                "x=\"y\" ",
            ),
            (
                "<a xmpGImg:image = 'OLD PICTURE' b=\"KEPT\"/>",
                "b=\"KEPT\"/>",
            ),
            ("<xmpGImg:image/><b>KEPT</b>", "<xmpGImg:image/><b>KEPT</b>"),
            (
                "<a b=\"xmpGImg:image\" c=\"KEPT\">KEPT</a>",
                "c=\"KEPT\">KEPT</a>",
            ),
            ("<xmpGImg:image>OLD PICTURE", "<xmpGImg:image>"),
            ("<xmpGImg:image a=\"OLD", "<xmpGImg:image a=\""),
            ("<xmpGImg:image a=\"\"", "<xmpGImg:image a=\"\""),
            ("<a xmpGImg:image=\"OLD PICTURE", "<a xmpGImg:image=\""),
            ("<a xmpGImg:image=\"", "<a xmpGImg:image=\""),
            ("xmpGImg:image", "xmpGImg:image"),
        ] {
            let mut packet = xmp.as_bytes().to_vec();
            blank_in_xmp(&mut packet);
            let left = String::from_utf8(packet).unwrap();
            assert!(
                !left.contains("OLD PICTURE") && left.contains(stays),
                "{xmp}: {left}"
            );
            assert_eq!(left.len(), xmp.len());
        }
    }

    pub(crate) fn count(bytes: &[u8], text: &str) -> usize {
        memchr::memmem::find_iter(bytes, text.as_bytes()).count()
    }

    #[test]
    fn every_old_picture_goes_and_every_text_stays() {
        let all = segments_with_old_pictures();
        assert_eq!(count(&all, "OLD PICTURE"), 8, "two more are cut in half");
        let kept = drop_from_segments(&all);
        let left = String::from_utf8_lossy(&kept);
        assert_eq!(count(&kept, "OLD PIC") + count(&kept, "TURE "), 0, "{left}");
        for text in [
            "KEPT xmp",
            "KEPT iptc",
            "KEPT digest",
            "KEPT comment",
            "NOTE",
            "MORE",
        ] {
            assert_eq!(count(&kept, text), 1, "{text}: {left}");
        }
        assert_eq!(
            drop_from_segments(&kept),
            kept,
            "a second time changes nothing"
        );
        let mut jpeg = [
            &[0xFF, 0xD8][..],
            &all,
            &[0xFF, 0xDA, 0, 2, 1, 2, 3, 0xFF, 0xD9],
        ]
        .concat();
        jpeg = drop_from_jpeg(&jpeg);
        assert_eq!(jpeg[2..2 + kept.len()], kept);
        assert!(jpeg.ends_with(&[0xFF, 0xDA, 0, 2, 1, 2, 3, 0xFF, 0xD9]));
    }

    #[test]
    fn exif_stays_readable_in_both_byte_orders() {
        for little in [true, false] {
            let mut t = tiff(little);
            let before = t.len();
            drop_from_tiff(&mut t);
            assert_eq!(t.len(), before - old("exif").len(), "cut off at the end");
            assert_eq!(count(&t, "OLD"), 0);
            assert_eq!((count(&t, "NOTE"), count(&t, "MORE")), (1, 1));
            let read = exif::Reader::new().read_raw(t.clone()).unwrap();
            assert!(read.fields().all(|f| f.ifd_num == exif::In::PRIMARY));
            assert!(jpeg_meta::patch_tiff_orientation(&mut t, 1).is_ok());
        }
    }

    /// auditer 5ee69c75, 1f8c7814 (T-579): four million values from a block of 200 KB, each the whole block; and as many
    /// walks along one chain of empty segments.
    #[test]
    fn a_block_made_to_cost_time_is_done_at_once() {
        let mut t = b"II\x2a\0\x08\0\0\0\0\0\x0e\0\0\0".to_vec();
        let entries: u16 = 16_000;
        t.extend_from_slice(&entries.to_le_bytes());
        for i in 0..entries {
            let tag: u16 = if i % 2 == 0 { 0x0111 } else { 0x0117 };
            t.extend_from_slice(&tag.to_le_bytes());
            t.extend_from_slice(&4u16.to_le_bytes());
            t.extend_from_slice(&50_000u32.to_le_bytes());
            t.extend_from_slice(&8u32.to_le_bytes());
        }
        t.resize(t.len() + 8, 0);
        let mut chain = b"MM\0\x2a".to_vec();
        chain.extend([0xFF, 0xD8, 0xFF, 0xE1, 0xFF, 0x00].repeat(9_000));
        chain.extend([0xFF, 0xE1, 0, 2].repeat(500_000));
        chain.push(0);
        let begun = std::time::Instant::now();
        let mut kept = t.clone();
        drop_from_tiff(&mut kept);
        assert_eq!(kept.len(), 14, "nothing behind the first directory stays");
        drop_from_tiff(&mut chain);
        let took = begun.elapsed();
        assert!(took.as_secs() < 5, "{took:?}");
    }

    #[test]
    fn a_broken_block_neither_panics_nor_loses_its_first_directory() {
        let whole = tiff(true);
        for cut in 0..whole.len() {
            drop_from_tiff(&mut whole[..cut].to_vec());
        }
        for at in 0..whole.len() {
            for value in [0, 0x7F, 0xFF] {
                let mut t = whole.clone();
                t[at] = value;
                drop_from_tiff(&mut t);
            }
        }
        // a thumbnail that claims to be the whole block
        let mut t = whole;
        t[60..64].copy_from_slice(&0u32.to_le_bytes());
        t[72..76].copy_from_slice(&u32::MAX.to_le_bytes());
        drop_from_tiff(&mut t);
        assert!(jpeg_meta::patch_tiff_orientation(&mut t, 1).is_ok());
    }
}
