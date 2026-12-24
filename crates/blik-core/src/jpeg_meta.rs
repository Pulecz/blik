//! JPEG metadata segments as bytes: collect the APPn / COM segments of a file, splice them into another,
//! and reset the EXIF Orientation tag in place. Pure byte walking - no decode, no libjpeg-turbo - so the
//! edit write-back (`edit`, behind `turbo`) and the batch encoders share it in every build.

/// Collect the metadata segments (APP1..APP15 + COM) of `jpeg` in file order, verbatim including
/// their markers. APP0 is skipped: the re-encoded file brings its own JFIF header.
pub(crate) fn metadata_segments(jpeg: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut pos = 2usize;
    while pos + 4 <= jpeg.len() {
        if jpeg[pos] != 0xFF {
            break;
        }
        let marker = jpeg[pos + 1];
        if marker == 0xDA {
            break;
        }
        let seg_len = u16::from_be_bytes([jpeg[pos + 2], jpeg[pos + 3]]) as usize;
        let end = pos + 2 + seg_len;
        if seg_len < 2 || end > jpeg.len() {
            break;
        }
        if (0xE1..=0xEF).contains(&marker) || marker == 0xFE {
            out.extend_from_slice(&jpeg[pos..end]);
        }
        pos = end;
    }
    out
}

/// Insert `segments` into `jpeg` right after SOI and any APP0 (JFIF) segments, where APPn metadata
/// conventionally lives.
pub(crate) fn splice_after_app0(jpeg: &mut Vec<u8>, segments: &[u8]) {
    let mut pos = 2usize;
    while pos + 4 <= jpeg.len() && jpeg[pos] == 0xFF && jpeg[pos + 1] == 0xE0 {
        let seg_len = u16::from_be_bytes([jpeg[pos + 2], jpeg[pos + 3]]) as usize;
        pos += 2 + seg_len;
    }
    jpeg.splice(pos..pos, segments.iter().copied());
}

/// Reset the EXIF Orientation (tag 0x0112, SHORT, IFD0) inside the first `Exif\0\0` APP1 segment,
/// in place. Two-byte write; everything else in the file is untouched.
pub(crate) fn patch_exif_orientation(jpeg: &mut [u8], value: u16) -> Result<(), String> {
    if jpeg.len() < 4 || jpeg[0] != 0xFF || jpeg[1] != 0xD8 {
        return Err("not a JPEG".into());
    }
    let mut pos = 2usize;
    while pos + 4 <= jpeg.len() {
        if jpeg[pos] != 0xFF {
            return Err(format!("marker sync lost at byte {pos}"));
        }
        let marker = jpeg[pos + 1];
        if marker == 0xDA {
            return Err("no Exif APP1 before image data".into());
        }
        let seg_len = u16::from_be_bytes([jpeg[pos + 2], jpeg[pos + 3]]) as usize;
        let data_start = pos + 4;
        let data_end = pos + 2 + seg_len;
        if seg_len < 2 || data_end > jpeg.len() {
            return Err("segment overruns the file".into());
        }
        if marker == 0xE1 && jpeg[data_start..data_end].starts_with(b"Exif\0\0") {
            return patch_tiff_orientation(&mut jpeg[data_start + 6..data_end], value);
        }
        pos = data_end;
    }
    Err("no Exif APP1 found".into())
}

/// Walk the TIFF header + IFD0 inside the APP1 payload and overwrite the Orientation value.
pub(crate) fn patch_tiff_orientation(tiff: &mut [u8], value: u16) -> Result<(), String> {
    if tiff.len() < 8 {
        return Err("TIFF header truncated".into());
    }
    let little = match &tiff[..2] {
        b"II" => true,
        b"MM" => false,
        _ => return Err("bad TIFF byte order".into()),
    };
    let read_u16 = |b: &[u8], o: usize| {
        let raw = [b[o], b[o + 1]];
        if little {
            u16::from_le_bytes(raw)
        } else {
            u16::from_be_bytes(raw)
        }
    };
    let read_u32 = |b: &[u8], o: usize| {
        let raw = [b[o], b[o + 1], b[o + 2], b[o + 3]];
        if little {
            u32::from_le_bytes(raw)
        } else {
            u32::from_be_bytes(raw)
        }
    };
    let ifd0 = read_u32(tiff, 4) as usize;
    if ifd0 + 2 > tiff.len() {
        return Err("IFD0 offset out of range".into());
    }
    let entries = read_u16(tiff, ifd0) as usize;
    for i in 0..entries {
        let entry = ifd0 + 2 + i * 12;
        if entry + 12 > tiff.len() {
            return Err("IFD0 entry out of range".into());
        }
        // Tag 0x0112, type 3 (SHORT): the 2-byte value sits in the entry's inline value field.
        if read_u16(tiff, entry) == 0x0112 && read_u16(tiff, entry + 2) == 3 {
            let bytes = if little {
                value.to_le_bytes()
            } else {
                value.to_be_bytes()
            };
            tiff[entry + 8] = bytes[0];
            tiff[entry + 9] = bytes[1];
            return Ok(());
        }
    }
    Err("no Orientation entry in IFD0".into())
}

/// The metadata segments before the scan, as (marker, payload) pairs - payload without the 4-byte marker +
/// length header. Stops quietly at the first malformed length (the caller treats what it got as all).
fn segments(jpeg: &[u8]) -> Vec<(u8, &[u8])> {
    let mut out = Vec::new();
    if jpeg.len() < 4 || jpeg[0] != 0xFF || jpeg[1] != 0xD8 {
        return out;
    }
    let mut pos = 2usize;
    while pos + 4 <= jpeg.len() && jpeg[pos] == 0xFF {
        let marker = jpeg[pos + 1];
        if marker == 0xDA {
            break;
        }
        let seg_len = u16::from_be_bytes([jpeg[pos + 2], jpeg[pos + 3]]) as usize;
        let end = pos + 2 + seg_len;
        if seg_len < 2 || end > jpeg.len() {
            break;
        }
        out.push((marker, &jpeg[pos + 4..end]));
        pos = end;
    }
    out
}

pub(crate) const EXIF_ID: &[u8] = b"Exif\0\0";
pub(crate) const ICC_ID: &[u8] = b"ICC_PROFILE\0";
/// An APP2 ICC chunk carries the id, a 1-based sequence number and the chunk count before its data.
const ICC_HEADER: usize = 14;
/// The largest payload one segment can hold (the 16-bit length counts its own two bytes).
pub(crate) const MAX_PAYLOAD: usize = 65533;

/// The TIFF body of the first `Exif` APP1 segment (what PNG `eXIf`, WebP `EXIF` and AVIF carry).
pub(crate) fn exif_tiff(jpeg: &[u8]) -> Option<Vec<u8>> {
    segments(jpeg)
        .into_iter()
        .find(|(m, p)| *m == 0xE1 && p.starts_with(EXIF_ID))
        .map(|(_, p)| p[EXIF_ID.len()..].to_vec())
}

/// The embedded ICC profile, reassembled from its APP2 chunks in sequence order. `None` when there is
/// none or the chunks are incomplete (a partial profile is worse than none).
pub(crate) fn icc(jpeg: &[u8]) -> Option<Vec<u8>> {
    let mut chunks: Vec<(u8, u8, &[u8])> = segments(jpeg)
        .into_iter()
        .filter(|(m, p)| *m == 0xE2 && p.len() >= ICC_HEADER && p.starts_with(ICC_ID))
        .map(|(_, p)| (p[12], p[13], &p[ICC_HEADER..]))
        .collect();
    let count = chunks.first()?.1;
    chunks.sort_by_key(|c| c.0);
    let complete = chunks.len() == count as usize
        && chunks
            .iter()
            .enumerate()
            .all(|(i, c)| c.0 as usize == i + 1 && c.1 == count);
    complete.then(|| chunks.iter().flat_map(|c| c.2.iter().copied()).collect())
}

/// `segments` (whole APPn / COM segments back to back, as [`metadata_segments`] returns them)
/// without the ICC profile's APP2 segments: a picture converted to sRGB must not keep claiming
/// its old colour space (T-041).
pub(crate) fn without_icc(segments: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(segments.len());
    let mut pos = 0usize;
    while pos + 4 <= segments.len() && segments[pos] == 0xFF {
        let len = u16::from_be_bytes([segments[pos + 2], segments[pos + 3]]) as usize;
        let end = (pos + 2 + len).min(segments.len());
        let payload = &segments[(pos + 4).min(end)..end];
        if !(segments[pos + 1] == 0xE2 && payload.starts_with(ICC_ID)) {
            out.extend_from_slice(&segments[pos..end]);
        }
        pos = end;
    }
    out
}

pub(crate) const XMP_ID: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
pub(crate) const MPF_ID: &[u8] = b"MPF\0";

/// The XMP packet of the first standard XMP APP1 segment (extended XMP is not joined).
pub(crate) fn xmp(jpeg: &[u8]) -> Option<Vec<u8>> {
    segments(jpeg)
        .into_iter()
        .find(|(m, p)| *m == 0xE1 && p.starts_with(XMP_ID))
        .map(|(_, p)| p[XMP_ID.len()..].to_vec())
}

/// Whether the file holds metadata a PNG / WebP target cannot carry: IPTC, comments, vendor APPn,
/// extended XMP. EXIF, ICC and standard XMP travel (T-044); the MPF block indexes the camera's
/// preview images, which are not metadata and are never carried.
pub(crate) fn has_other_metadata(jpeg: &[u8]) -> bool {
    segments(jpeg).into_iter().any(|(m, p)| {
        let exif = m == 0xE1 && p.starts_with(EXIF_ID);
        let xmp = m == 0xE1 && p.starts_with(XMP_ID);
        let icc = m == 0xE2 && p.starts_with(ICC_ID);
        let mpf = m == 0xE2 && p.starts_with(MPF_ID);
        ((0xE1..=0xEF).contains(&m) || m == 0xFE) && !exif && !xmp && !icc && !mpf
    })
}

/// Set an XMP `tiff:Orientation` (attribute or element form) to 1 in place - the same reset the EXIF
/// tag gets, so an XMP-aware viewer does not turn upright pixels again. One digit changes, nothing
/// moves; any other text is untouched.
pub(crate) fn patch_xmp_orientation(buf: &mut [u8]) {
    for pat in [
        &b"tiff:Orientation=\""[..],
        b"tiff:Orientation='",
        b"<tiff:Orientation>",
    ] {
        let mut from = 0;
        while let Some(i) = buf[from..].windows(pat.len()).position(|w| w == pat) {
            let at = from + i + pat.len();
            if buf.get(at).is_some_and(|c| (b'2'..=b'8').contains(c))
                && buf.get(at + 1).is_some_and(|c| !c.is_ascii_digit())
            {
                buf[at] = b'1';
            }
            from = at;
        }
    }
}

/// An `Exif` APP1 segment around a TIFF body, ready for [`splice_after_app0`]. `None` when it does not
/// fit one segment.
pub(crate) fn exif_segment(tiff: &[u8]) -> Option<Vec<u8>> {
    let len = EXIF_ID.len() + tiff.len();
    if len > MAX_PAYLOAD {
        return None;
    }
    let mut seg = vec![0xFF, 0xE1];
    seg.extend_from_slice(&((len + 2) as u16).to_be_bytes());
    seg.extend_from_slice(EXIF_ID);
    seg.extend_from_slice(tiff);
    Some(seg)
}

/// An ICC profile as APP2 chunks (as many as it needs, at most 255), ready for [`splice_after_app0`].
pub(crate) fn icc_segments(profile: &[u8]) -> Option<Vec<u8>> {
    let per = MAX_PAYLOAD - ICC_HEADER;
    let parts: Vec<&[u8]> = profile.chunks(per).collect();
    if parts.is_empty() || parts.len() > 255 {
        return None;
    }
    let mut out = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        out.extend_from_slice(&[0xFF, 0xE2]);
        out.extend_from_slice(&((ICC_HEADER + part.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(ICC_ID);
        out.extend_from_slice(&[(i + 1) as u8, parts.len() as u8]);
        out.extend_from_slice(part);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A TIFF header + IFD0 holding one Orientation entry (SHORT) with `value`.
    fn tiff(little: bool, value: u16) -> Vec<u8> {
        let u16b = |v: u16| {
            if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            }
        };
        let u32b = |v: u32| {
            if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            }
        };
        let mut t = Vec::new();
        t.extend_from_slice(if little { b"II" } else { b"MM" });
        t.extend_from_slice(&u16b(42));
        t.extend_from_slice(&u32b(8));
        t.extend_from_slice(&u16b(1));
        t.extend_from_slice(&u16b(0x0112));
        t.extend_from_slice(&u16b(3));
        t.extend_from_slice(&u32b(1));
        t.extend_from_slice(&u16b(value));
        t.extend_from_slice(&[0, 0]);
        t.extend_from_slice(&u32b(0));
        t
    }

    fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
        let mut s = vec![0xFF, marker];
        s.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
        s.extend_from_slice(payload);
        s
    }

    /// SOI, APP0 (JFIF), APP1 (Exif), COM, then SOS + a few scan bytes + EOI.
    fn jpeg(little: bool, orientation: u16) -> Vec<u8> {
        let mut j = vec![0xFF, 0xD8];
        j.extend(segment(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"));
        let mut exif = b"Exif\0\0".to_vec();
        exif.extend(tiff(little, orientation));
        j.extend(segment(0xE1, &exif));
        j.extend(segment(0xFE, b"a comment"));
        j.extend(segment(0xDA, &[1, 1, 0, 0, 63, 0]));
        j.extend_from_slice(&[0x12, 0x34, 0xFF, 0xD9]);
        j
    }

    #[test]
    fn collects_app1_and_com_but_not_app0_or_scan() {
        let j = jpeg(true, 6);
        let m = metadata_segments(&j);
        assert_eq!(&m[..2], &[0xFF, 0xE1]);
        assert!(m.windows(9).any(|w| w == b"a comment"));
        assert!(!m.windows(4).any(|w| w == b"JFIF"));
        assert!(!m.contains(&0xDA));
    }

    #[test]
    fn splice_lands_after_app0() {
        let src = jpeg(true, 6);
        let meta = metadata_segments(&src);
        let mut bare = vec![0xFF, 0xD8];
        bare.extend(segment(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"));
        let app0_end = bare.len();
        bare.extend_from_slice(&[0xFF, 0xD9]);
        splice_after_app0(&mut bare, &meta);
        assert_eq!(&bare[app0_end..app0_end + meta.len()], meta.as_slice());
        assert_eq!(&bare[bare.len() - 2..], &[0xFF, 0xD9]);
    }

    #[test]
    fn orientation_reset_in_both_byte_orders() {
        for little in [true, false] {
            let mut j = jpeg(little, 6);
            let before = j.clone();
            patch_exif_orientation(&mut j, 1).unwrap();
            let changed: Vec<usize> = (0..j.len()).filter(|&i| j[i] != before[i]).collect();
            assert_eq!(changed.len(), 1, "only the value's low byte moves (6 -> 1)");
            assert_eq!(crate::exif::read_orientation_bytes(&j), Some(1));
        }
    }

    #[test]
    fn orientation_reset_refuses_without_exif() {
        let mut j = vec![0xFF, 0xD8];
        j.extend(segment(0xDA, &[0]));
        assert!(patch_exif_orientation(&mut j, 1).is_err());
        assert!(patch_exif_orientation(&mut [0u8; 2], 1).is_err());
    }

    #[test]
    fn exif_and_icc_round_trip_through_segments() {
        let j = jpeg(false, 3);
        let tiff = exif_tiff(&j).unwrap();
        assert!(tiff.starts_with(b"MM"));
        // a profile larger than one segment comes back whole, in order
        let profile: Vec<u8> = (0..150_000u32).map(|i| (i % 251) as u8).collect();
        let mut out = vec![0xFF, 0xD8];
        out.extend(exif_segment(&tiff).unwrap());
        out.extend(icc_segments(&profile).unwrap());
        out.extend(segment(0xDA, &[0]));
        assert_eq!(exif_tiff(&out).unwrap(), tiff);
        assert_eq!(icc(&out).unwrap(), profile);
        assert!(!has_other_metadata(&out), "EXIF + ICC only");
        assert!(has_other_metadata(&j), "the test file carries a comment");
    }

    #[test]
    fn xmp_is_read_mpf_is_not_other_and_orientation_resets() {
        let mut j = vec![0xFF, 0xD8];
        let mut x = XMP_ID.to_vec();
        x.extend_from_slice(b"<rdf tiff:Orientation=\"6\"/><tiff:Orientation>8</tiff:Orientation>");
        j.extend(segment(0xE1, &x));
        j.extend(segment(0xE2, b"MPF\0index"));
        j.extend(segment(0xDA, &[0]));
        let mut packet = xmp(&j).unwrap();
        assert!(packet.starts_with(b"<rdf"));
        assert!(!has_other_metadata(&j), "XMP travels, MPF is no metadata");
        patch_xmp_orientation(&mut packet);
        assert_eq!(
            packet,
            b"<rdf tiff:Orientation=\"1\"/><tiff:Orientation>1</tiff:Orientation>"
        );
        let mut k = vec![0xFF, 0xD8];
        k.extend(segment(0xED, b"Photoshop 3.0\0IPTC"));
        k.extend(segment(0xDA, &[0]));
        assert!(has_other_metadata(&k), "IPTC cannot travel");
    }

    #[test]
    fn incomplete_icc_is_none() {
        let profile = vec![7u8; 70_000];
        let segs = icc_segments(&profile).unwrap();
        // drop the second chunk
        let first_len = u16::from_be_bytes([segs[2], segs[3]]) as usize + 2;
        let mut out = vec![0xFF, 0xD8];
        out.extend_from_slice(&segs[..first_len]);
        out.extend(segment(0xDA, &[0]));
        assert_eq!(icc(&out), None);
    }
}
