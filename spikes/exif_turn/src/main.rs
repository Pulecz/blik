//! Spike S26 exif_turn (T-151): a JPEG whose EXIF says "turn 90 degrees clockwise" (orientation 6),
//! upright in memory without a second whole picture. Four ways against each other:
//!
//!   exif-turn today FILE        (a) decode, then image::imageops::rotate90 into a new buffer (blik today)
//!   exif-turn lossless FILE     (b) libjpeg-turbo's lossless ROT90 of the file (trim), decoded straight
//!                                   into the final buffer; the trimmed bottom rows decoded from the
//!                                   original and turned into the left columns
//!   exif-turn inplace FILE      (c) decode, then turn in place by following the permutation's cycles,
//!                                   a bitmap marking the pixels already moved
//!   exif-turn strips FILE N     (d) the decode in N horizontal strips (turbojpeg's cropping region), each
//!                                   strip turned into the final buffer
//!   exif-turn compare FILE N    every way against (a): differing pixels and the largest difference
//!
//! Each run prints ms (file read excluded), a checksum and VmHWM. Spike code: never promoted into blik.

use std::time::Instant;
use turbojpeg::raw;

struct Turned {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

fn header(bytes: &[u8]) -> Result<(usize, usize), String> {
    let h = turbojpeg::read_header(bytes).map_err(|e| format!("header: {e}"))?;
    Ok((h.width, h.height))
}

/// Decodes the whole file into `out` (RGBA) with the given pitch in bytes.
fn decode_into(bytes: &[u8], out: &mut [u8], width: usize, height: usize, pitch: usize) -> Result<(), String> {
    let mut d = turbojpeg::Decompressor::new().map_err(|e| format!("decompressor: {e}"))?;
    d.decompress(
        bytes,
        turbojpeg::Image { pixels: out, width, pitch, height, format: turbojpeg::PixelFormat::RGBA },
    )
    .map_err(|e| format!("decode: {e}"))
}

fn decode(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    let (w, h) = header(bytes)?;
    let mut rgba = vec![0u8; w * h * 4];
    decode_into(bytes, &mut rgba, w, h, w * 4)?;
    Ok((w, h, rgba))
}

/// (a) blik today: exif::apply_orientation's case 6.
fn today(bytes: &[u8]) -> Result<Turned, String> {
    let (w, h, rgba) = decode(bytes)?;
    let img = image::RgbaImage::from_raw(w as u32, h as u32, rgba).ok_or("length")?;
    let out = image::imageops::rotate90(&img);
    Ok(Turned { width: out.width() as usize, height: out.height() as usize, rgba: out.into_raw() })
}

/// Writes rows `y0..y0 + rows` of a w-wide RGBA strip, turned clockwise, into `out` (h wide, w high).
/// Source (x, y) lands at column h - 1 - y, row x. Columns of 16 strip rows go out together, so each
/// output row gets 64 contiguous bytes.
fn turn_strip(strip: &[u8], w: usize, y0: usize, rows: usize, out: &mut [u8], h: usize) {
    let src = |x: usize, r: usize| &strip[(r * w + x) * 4..(r * w + x) * 4 + 4];
    let mut r0 = 0;
    while r0 < rows {
        let r1 = (r0 + 16).min(rows);
        for x in 0..w {
            let row = &mut out[x * h * 4..(x + 1) * h * 4];
            for r in r0..r1 {
                let col = h - 1 - (y0 + r);
                row[col * 4..col * 4 + 4].copy_from_slice(src(x, r));
            }
        }
        r0 = r1;
    }
}

/// One libjpeg-turbo decode of rows `y..y + rows` (all columns) into `out` (w * rows * 4 bytes).
fn decode_rows(bytes: &[u8], w: usize, y: usize, rows: usize, out: &mut [u8]) -> Result<(), String> {
    unsafe {
        let tj = raw::tj3Init(raw::TJINIT_TJINIT_DECOMPRESS as i32);
        if tj.is_null() {
            return Err("tj3Init".into());
        }
        let fail = |what: &str| {
            let msg = std::ffi::CStr::from_ptr(raw::tj3GetErrorStr(tj)).to_string_lossy().into_owned();
            format!("{what}: {msg}")
        };
        let r = (|| {
            if raw::tj3DecompressHeader(tj, bytes.as_ptr(), bytes.len() as raw::size_t) != 0 {
                return Err(fail("header"));
            }
            let region = raw::tjregion { x: 0, y: y as i32, w: w as i32, h: rows as i32 };
            if raw::tj3SetCroppingRegion(tj, region) != 0 {
                return Err(fail("crop"));
            }
            // With a cropping region, the output buffer holds only the region.
            if raw::tj3Decompress8(tj, bytes.as_ptr(), bytes.len() as raw::size_t, out.as_mut_ptr(), (w * 4) as i32, raw::TJPF_TJPF_RGBA as i32)
                != 0
            {
                return Err(fail("decode"));
            }
            Ok(())
        })();
        raw::tj3Destroy(tj);
        r
    }
}

/// (b) the lossless turn, then the trimmed bottom rows from the original.
fn lossless(bytes: &[u8]) -> Result<Turned, String> {
    let (w, h) = header(bytes)?;
    let mut t = turbojpeg::Transform::op(turbojpeg::TransformOp::Rot90);
    t.trim = true;
    let turned = turbojpeg::transform(&t, bytes).map_err(|e| format!("transform: {e}"))?;
    let (tw, th) = header(&turned)?; // tw = h minus the trimmed rows, th = w
    if th != w || tw > h {
        return Err(format!("transform gave {tw}x{th} for {w}x{h}"));
    }
    let trimmed = h - tw;
    let mut out = vec![0u8; w * h * 4];
    // The turned picture fills columns trimmed..h of every output row.
    decode_into(&turned, &mut out[trimmed * 4..], tw, th, h * 4)?;
    drop(turned);
    if trimmed > 0 {
        let mut strip = vec![0u8; w * trimmed * 4];
        decode_rows(bytes, w, tw, trimmed, &mut strip)?;
        turn_strip(&strip, w, tw, trimmed, &mut out, h);
    }
    Ok(Turned { width: h, height: w, rgba: out })
}

/// (c) decode, then turn in place: pixel i (source row-major, w wide) goes to p(i); each cycle of p is
/// followed once, a bitmap marking moved pixels.
fn inplace(bytes: &[u8]) -> Result<Turned, String> {
    let (w, h, mut rgba) = decode(bytes)?;
    let n = w * h;
    let px: &mut [[u8; 4]] = rgba.as_chunks_mut::<4>().0;
    let dest = |i: usize| {
        let (x, y) = (i % w, i / w);
        x * h + (h - 1 - y)
    };
    let mut seen = vec![0u64; n.div_ceil(64)];
    for start in 0..n {
        if seen[start / 64] >> (start % 64) & 1 == 1 {
            continue;
        }
        let mut carry = px[start];
        let mut i = start;
        loop {
            seen[i / 64] |= 1 << (i % 64);
            let j = dest(i);
            std::mem::swap(&mut carry, &mut px[j]);
            i = j;
            if i == start {
                break;
            }
        }
    }
    Ok(Turned { width: h, height: w, rgba })
}

/// (d) N strips, each decoded by its own cropped decode and turned into the final buffer.
fn strips(bytes: &[u8], n: usize) -> Result<Turned, String> {
    let (w, h) = header(bytes)?;
    // Strip heights in whole 16-row MCU rows, so every cropped decode starts on an MCU row.
    let per = h.div_ceil(n).div_ceil(16) * 16;
    let mut out = vec![0u8; w * h * 4];
    let mut strip = vec![0u8; w * per * 4];
    let mut y = 0;
    while y < h {
        let rows = per.min(h - y);
        decode_rows(bytes, w, y, rows, &mut strip[..w * rows * 4])?;
        turn_strip(&strip, w, y, rows, &mut out, h);
        y += rows;
    }
    Ok(Turned { width: h, height: w, rgba: out })
}

fn checksum(b: &[u8]) -> u64 {
    let mut s = 0xcbf2_9ce4_8422_2325u64;
    for c in b.chunks(8) {
        let mut x = [0u8; 8];
        x[..c.len()].copy_from_slice(c);
        s = (s ^ u64::from_le_bytes(x)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    s
}

fn vmhwm_mb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse::<u64>().ok()))
        })
        .unwrap_or(0)
        / 1024
}

fn by_mode(mode: &str, bytes: &[u8], n: usize) -> Result<Turned, String> {
    match mode {
        "today" => today(bytes),
        "lossless" => lossless(bytes),
        "inplace" => inplace(bytes),
        "strips" => strips(bytes, n),
        _ => Err("usage: exif-turn today|lossless|inplace|strips|compare FILE [N]".into()),
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("");
    let bytes = std::fs::read(args.get(2).ok_or("FILE")?).map_err(|e| format!("read: {e}"))?;
    let n: usize = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(8);
    if mode == "compare" {
        let a = today(&bytes)?;
        for m in ["lossless", "inplace", "strips"] {
            let b = by_mode(m, &bytes, n)?;
            if (b.width, b.height) != (a.width, a.height) {
                println!("compare={m} size {}x{} against {}x{}", b.width, b.height, a.width, a.height);
                continue;
            }
            let (mut differ, mut max) = (0u64, 0u8);
            for (pa, pb) in a.rgba.chunks_exact(4).zip(b.rgba.chunks_exact(4)) {
                let d = pa.iter().zip(pb).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
                if d > 0 {
                    differ += 1;
                    max = max.max(d);
                }
            }
            println!("compare={m} pixels={} differ={differ} max={max}", a.rgba.len() / 4);
        }
        return Ok(());
    }
    let t0 = Instant::now();
    let out = by_mode(mode, &bytes, n)?;
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!(
        "mode={mode} n={n} size={}x{} ms={ms:.0} sum={:016x} vmhwm_mb={} rgba_mb={}",
        out.width,
        out.height,
        checksum(&out.rgba),
        vmhwm_mb(),
        out.rgba.len() / (1024 * 1024)
    );
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("exif-turn: {e}");
        std::process::exit(1);
    }
}
