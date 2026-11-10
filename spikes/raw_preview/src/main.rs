//! Spike S7 (T-053, D-286): find a camera RAW's largest embedded JPEG and the RAW's orientation
//! with three readers, on bench/images/public-raw and turned copies of it:
//!   A libraw  - the system LibRaw 0.22 through shim.c (its thumbnail list, the largest JPEG)
//!   B rawler  - rawler 0.8.0 (dnglab): the largest of `full_image`, `preview_image`,
//!               `thumbnail_image`, already decoded by the image crate
//!   C walk    - this file: TIFF IFDs (IFD0 chain, SubIFDs, the EXIF IFD, Panasonic's JpgFromRaw),
//!               RAF's header, CR3's CMT1 box for the orientation, and a JPEG marker scan when the
//!               tables give no JPEG of 1024 px or more
//! Prints one line per file and reader: found or not, decoded size, orientation (EXIF 1-8), the
//! median ms of 5 runs from the bytes in memory to the JPEG bytes (B: to the decoded picture),
//! and the ms the image crate takes to decode those JPEG bytes.
//! Usage: raw-preview FILE...

use std::time::Instant;

extern "C" {
    fn s7_libraw_preview(
        buf: *const u8,
        len: usize,
        out: *mut *mut u8,
        out_len: *mut usize,
        w: *mut i32,
        h: *mut i32,
        flip: *mut i32,
        count: *mut i32,
    ) -> i32;
    fn free(p: *mut std::ffi::c_void);
}

struct Found {
    jpeg: Option<Vec<u8>>,
    decoded: Option<(u32, u32)>,
    orientation: Option<u16>,
    note: String,
}

fn libraw(bytes: &[u8]) -> Result<Found, String> {
    let (mut out, mut len, mut w, mut h, mut flip, mut count) =
        (std::ptr::null_mut(), 0usize, 0i32, 0i32, 0i32, 0i32);
    let r = unsafe {
        s7_libraw_preview(
            bytes.as_ptr(),
            bytes.len(),
            &mut out,
            &mut len,
            &mut w,
            &mut h,
            &mut flip,
            &mut count,
        )
    };
    if r != 0 {
        return Err(format!("libraw error {r}"));
    }
    let jpeg = unsafe { std::slice::from_raw_parts(out, len) }.to_vec();
    unsafe { free(out as *mut _) };
    // LibRaw's flip: 0 none, 3 180, 5 90 counter-clockwise, 6 90 clockwise
    let orientation = match flip {
        0 => 1,
        3 => 3,
        5 => 8,
        6 => 6,
        other => 100 + other as u16,
    };
    Ok(Found {
        jpeg: Some(jpeg),
        decoded: None,
        orientation: Some(orientation),
        note: format!("{count} thumbnails, LibRaw says {w}x{h}"),
    })
}

fn rawler(bytes: &[u8]) -> Result<Found, String> {
    let src = rawler::rawsource::RawSource::new_from_slice(bytes);
    let dec = rawler::get_decoder(&src).map_err(|e| e.to_string())?;
    let params = rawler::decoders::RawDecodeParams::default();
    let mut best: Option<image::DynamicImage> = None;
    let mut which = "";
    for (name, img) in [
        ("full", dec.full_image(&src, &params)),
        ("preview", dec.preview_image(&src, &params)),
        ("thumbnail", dec.thumbnail_image(&src, &params)),
    ] {
        if let Ok(Some(i)) = img {
            if best
                .as_ref()
                .map_or(true, |b| i.width() * i.height() > b.width() * b.height())
            {
                best = Some(i);
                which = name;
            }
        }
    }
    let md = dec.raw_metadata(&src, &params).map_err(|e| e.to_string())?;
    Ok(Found {
        jpeg: None,
        decoded: best.as_ref().map(|i| (i.width(), i.height())),
        orientation: md.exif.orientation,
        note: format!("from {which}"),
    })
}

fn u16_at(b: &[u8], o: usize, le: bool) -> Option<u16> {
    let s: [u8; 2] = b.get(o..o + 2)?.try_into().ok()?;
    Some(if le {
        u16::from_le_bytes(s)
    } else {
        u16::from_be_bytes(s)
    })
}

fn u32_at(b: &[u8], o: usize, le: bool) -> Option<u32> {
    let s: [u8; 4] = b.get(o..o + 4)?.try_into().ok()?;
    Some(if le {
        u32::from_le_bytes(s)
    } else {
        u32::from_be_bytes(s)
    })
}

/// A JPEG at `off`: its width, height and end, `None` for a lossless or broken one.
fn jpeg_info(b: &[u8], off: usize) -> Option<(u32, u32, usize)> {
    if b.get(off..off + 3)? != [0xFF, 0xD8, 0xFF] {
        return None;
    }
    let mut i = off + 2;
    let mut dims = None;
    loop {
        while *b.get(i)? == 0xFF && *b.get(i + 1)? == 0xFF {
            i += 1;
        }
        if *b.get(i)? != 0xFF {
            return None;
        }
        let m = *b.get(i + 1)?;
        i += 2;
        match m {
            0xD9 => return dims.map(|(w, h)| (w, h, i)),
            0x01 | 0xD0..=0xD7 => continue,
            _ => {}
        }
        let len = u16_at(b, i, false)? as usize;
        match m {
            0xC0..=0xC2 => {
                let h = u16_at(b, i + 3, false)? as u32;
                let w = u16_at(b, i + 5, false)? as u32;
                dims = Some((w, h));
            }
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return None,
            _ => {}
        }
        i += len;
        if m == 0xDA {
            // entropy-coded data up to the next marker that is no stuffed byte or restart
            loop {
                let j = i + b.get(i..)?.iter().position(|&x| x == 0xFF)?;
                let n = *b.get(j + 1)?;
                if n == 0x00 || (0xD0..=0xD7).contains(&n) || n == 0xFF {
                    i = j + 1;
                    continue;
                }
                i = j;
                break;
            }
        }
    }
}

/// Walk a TIFF structure at `base` (offsets relative to it): the JPEG candidates and IFD0's
/// orientation. Accepts the variant magics of ORF (`RO` / `RS`) and RW2 (`U`).
fn tiff_walk(b: &[u8], base: usize, cands: &mut Vec<(usize, usize)>, orient: &mut Option<u16>) {
    let le = match b.get(base..base + 2) {
        Some(b"II") => true,
        Some(b"MM") => false,
        _ => return,
    };
    let Some(first) = u32_at(b, base + 4, le) else {
        return;
    };
    let mut queue = vec![(first as usize, true)];
    let mut seen = std::collections::HashSet::new();
    while let Some((ifd, is_ifd0)) = queue.pop() {
        if ifd == 0 || !seen.insert(ifd) || seen.len() > 64 {
            continue;
        }
        let at = base + ifd;
        let Some(n) = u16_at(b, at, le) else { continue };
        let (mut jif, mut jlen, mut strip, mut strip_len, mut compression) =
            (None, None, None, None, None);
        for e in 0..n as usize {
            let p = at + 2 + e * 12;
            let (Some(tag), Some(typ), Some(count), Some(val)) = (
                u16_at(b, p, le),
                u16_at(b, p + 2, le),
                u32_at(b, p + 4, le),
                u32_at(b, p + 8, le),
            ) else {
                break;
            };
            let short = if typ == 3 {
                u16_at(b, p + 8, le).map(u32::from)
            } else {
                Some(val)
            };
            match tag {
                0x0112 if is_ifd0 => *orient = short.map(|v| v as u16),
                0x0103 => compression = short,
                0x0111 if count == 1 => strip = short,
                0x0117 if count == 1 => strip_len = short,
                0x0201 => jif = Some(val),
                0x0202 => jlen = Some(val),
                0x002E => cands.push((base + val as usize, count as usize)), // RW2 JpgFromRaw
                0x014A | 0x8769 => {
                    if count == 1 {
                        queue.push((val as usize, false));
                    } else {
                        for k in 0..count as usize {
                            if let Some(o) = u32_at(b, base + val as usize + 4 * k, le) {
                                queue.push((o as usize, false));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if let (Some(o), Some(l)) = (jif, jlen) {
            cands.push((base + o as usize, l as usize));
        }
        if let (Some(o), Some(l), Some(6 | 7)) = (strip, strip_len, compression) {
            cands.push((base + o as usize, l as usize));
        }
        if let Some(next) = u32_at(b, at + 2 + n as usize * 12, le) {
            // IFD1 and later: the thumbnail's, never the picture's orientation
            queue.push((next as usize, false));
        }
    }
}

/// The orientation an EXIF APP1 inside the JPEG at `off` gives.
fn jpeg_exif_orientation(b: &[u8], off: usize) -> Option<u16> {
    let mut i = off + 2;
    while b.get(i)? == &0xFF {
        let m = *b.get(i + 1)?;
        let len = u16_at(b, i + 2, false)? as usize;
        if m == 0xE1 && b.get(i + 4..i + 10)? == b"Exif\0\0" {
            let (mut c, mut o) = (Vec::new(), None);
            tiff_walk(b, i + 10, &mut c, &mut o);
            return o;
        }
        if m == 0xDA {
            return None;
        }
        i += 2 + len;
    }
    None
}

fn walk(bytes: &[u8]) -> Result<Found, String> {
    let b = bytes;
    let mut cands = Vec::new();
    let mut orient = None;
    let mut how = Vec::new();
    if b.starts_with(b"FUJIFILMCCD-RAW") {
        let (o, l) = (
            u32_at(b, 84, false).unwrap_or(0) as usize,
            u32_at(b, 88, false).unwrap_or(0) as usize,
        );
        cands.push((o, l));
        orient = jpeg_exif_orientation(b, o);
        how.push("RAF header");
    } else if b.get(4..8) == Some(b"ftyp") {
        // CR3: IFD0 is the CMT1 box's TIFF, near the start
        let head = &b[..b.len().min(1 << 16)];
        if let Some(p) = head.windows(4).position(|w| w == b"CMT1") {
            let mut c = Vec::new();
            tiff_walk(b, p + 4, &mut c, &mut orient);
        }
        how.push("CR3 CMT1");
    } else {
        tiff_walk(b, 0, &mut cands, &mut orient);
        how.push("TIFF walk");
    }
    let mut best: Option<(u32, u32, usize, usize)> = None;
    let consider = |best: &mut Option<(u32, u32, usize, usize)>, off: usize| {
        if let Some((w, h, end)) = jpeg_info(b, off) {
            if best.map_or(true, |(bw, bh, _, _)| w * h > bw * bh) {
                *best = Some((w, h, off, end));
            }
        }
    };
    for &(off, _) in &cands {
        consider(&mut best, off);
    }
    if best.map_or(true, |(w, h, _, _)| w.max(h) < 1024) {
        how.push("+ scan");
        let mut i = 0;
        while let Some(p) = b[i..].windows(3).position(|w| w == [0xFF, 0xD8, 0xFF]) {
            let off = i + p;
            consider(&mut best, off);
            // skip past a JPEG found, so its own embedded thumbnail is not scanned again
            i = jpeg_info(b, off).map_or(off + 3, |(_, _, end)| end);
        }
    }
    let Some((_, _, off, end)) = best else {
        return Err(format!("no JPEG ({})", how.join(" ")));
    };
    if orient.is_none() {
        orient = jpeg_exif_orientation(b, off);
    }
    Ok(Found {
        jpeg: Some(b[off..end].to_vec()),
        decoded: None,
        orientation: orient,
        note: format!("{} candidates, {}", cands.len(), how.join(" ")),
    })
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

fn main() {
    let readers: [(&str, fn(&[u8]) -> Result<Found, String>); 3] =
        [("libraw", libraw), ("rawler", rawler), ("walk", walk)];
    for path in std::env::args().skip(1) {
        let bytes = std::fs::read(&path).expect("read");
        let name = std::path::Path::new(&path)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        for (rname, f) in readers {
            let mut times = Vec::new();
            let mut last = None;
            for _ in 0..5 {
                let t = Instant::now();
                let r = f(&bytes);
                times.push(t.elapsed().as_secs_f64() * 1000.0);
                last = Some(r);
            }
            let ms = median(times);
            match last.unwrap() {
                Err(e) => println!("{name:40} {rname:7} NOT FOUND ({e}) {ms:.1} ms"),
                Ok(mut found) => {
                    let mut decode_ms = 0.0;
                    if let Some(j) = &found.jpeg {
                        let t = Instant::now();
                        match image::load_from_memory_with_format(j, image::ImageFormat::Jpeg) {
                            Ok(i) => found.decoded = Some((i.width(), i.height())),
                            Err(e) => found.note.push_str(&format!(", decode failed: {e}")),
                        }
                        decode_ms = t.elapsed().as_secs_f64() * 1000.0;
                    }
                    let dims = found
                        .decoded
                        .map_or("-".into(), |(w, h)| format!("{w}x{h}"));
                    let o = found.orientation.map_or("-".into(), |o| o.to_string());
                    let kb = found.jpeg.as_ref().map_or(0, |j| j.len() / 1024);
                    println!(
                        "{name:40} {rname:7} {dims:>11} orient {o:>3} {ms:7.1} ms  decode {decode_ms:6.1} ms  {kb:6} KiB  ({})",
                        found.note
                    );
                }
            }
        }
    }
}
