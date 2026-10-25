//! Spike S24 (T-142): what a huge PNG costs in memory at fit and at 1:1, decoded whole versus
//! streamed row by row. Throwaway code: never promoted into blik (spikes/README.md).
//!
//! big-png full FILE                     the image crate's whole decode + into_rgba8 (blik today)
//! big-png full-rgba FILE                png rows into one RGBA buffer (a whole decode, one copy)
//! big-png fit FILE W H [OUT.png]        png rows box-filtered into a fit-in-W x H buffer
//! big-png window FILE W H YF            png rows, only a W x H window kept, centred at YF of the
//!                                       height (0.5 the middle, 1.0 the bottom); stops after it
//! big-png tofile FILE TMP               png rows written to TMP as raw RGBA (one pass)
//! big-png fromfile TMP SW SH W H YF     a W x H window read out of TMP (SW x SH RGBA) by pread
//! big-png fitfile FILE W H TMP          one pass: the fit buffer and TMP's raw RGBA together
//!
//! Prints one line: the mode, ms, the result's size, VmHWM in MiB. Never the file's name: the
//! owner's picture gives numbers only.

use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::os::unix::fs::FileExt;
use std::time::Instant;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn vm_hwm_mib() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
        .map_or(0, |kb| kb / 1024)
}

/// A png reader that hands out 8-bit rows (palette and low bit depths expanded, 16-bit stripped).
fn open_rows(path: &str) -> Res<png::Reader<BufReader<File>>> {
    let mut dec = png::Decoder::new(BufReader::new(File::open(path)?));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let reader = dec.read_info()?;
    if reader.info().interlaced {
        return Err("interlaced (Adam7): rows do not come top to bottom, not streamed".into());
    }
    Ok(reader)
}

fn samples(reader: &png::Reader<BufReader<File>>) -> usize {
    reader.output_color_type().0.samples()
}

/// One source pixel of `n` samples as RGBA.
#[inline]
fn rgba(px: &[u8]) -> [u8; 4] {
    match px.len() {
        1 => [px[0], px[0], px[0], 255],
        2 => [px[0], px[0], px[0], px[1]],
        3 => [px[0], px[1], px[2], 255],
        _ => [px[0], px[1], px[2], px[3]],
    }
}

fn full(path: &str) -> Res<String> {
    let img = image::ImageReader::open(path)?.with_guessed_format()?;
    let mut img = img;
    img.no_limits();
    let rgba = img.decode()?.into_rgba8();
    Ok(format!("{}x{}", rgba.width(), rgba.height()))
}

fn full_rgba(path: &str) -> Res<String> {
    let mut r = open_rows(path)?;
    let (w, h, n) = (r.info().width as usize, r.info().height as usize, samples(&r));
    let mut out = vec![0u8; w * h * 4];
    let mut y = 0;
    while let Some(row) = r.next_row()? {
        let dst = &mut out[y * w * 4..(y + 1) * w * 4];
        for (d, s) in dst.chunks_exact_mut(4).zip(row.data().chunks_exact(n)) {
            d.copy_from_slice(&rgba(s));
        }
        y += 1;
    }
    std::hint::black_box(&out);
    Ok(format!("{w}x{h}"))
}

fn fit(path: &str, bw: usize, bh: usize, out_png: Option<&str>, raw: Option<&str>) -> Res<String> {
    let mut r = open_rows(path)?;
    let mut raw = match raw {
        Some(p) => Some(BufWriter::with_capacity(1 << 20, File::create(p)?)),
        None => None,
    };
    let (w, h, n) = (r.info().width as usize, r.info().height as usize, samples(&r));
    let scale = (bw as f64 / w as f64).min(bh as f64 / h as f64).min(1.0);
    let ow = ((w as f64 * scale).round() as usize).max(1);
    let oh = ((h as f64 * scale).round() as usize).max(1);
    let col: Vec<usize> = (0..w).map(|x| x * ow / w).collect();
    let mut out = vec![0u8; ow * oh * 4];
    let mut acc = vec![0u64; ow * 4];
    let mut cnt = vec![0u64; ow];
    let mut line = vec![0u8; w * 4];
    let mut cur = 0usize;
    let flush = |oy: usize, acc: &mut [u64], cnt: &mut [u64], out: &mut [u8]| {
        for ox in 0..ow {
            let c = cnt[ox].max(1);
            for k in 0..4 {
                out[(oy * ow + ox) * 4 + k] = ((acc[ox * 4 + k] + c / 2) / c) as u8;
            }
        }
        acc.fill(0);
        cnt.fill(0);
    };
    let mut y = 0usize;
    while let Some(row) = r.next_row()? {
        let oy = y * oh / h;
        if oy != cur {
            flush(cur, &mut acc, &mut cnt, &mut out);
            cur = oy;
        }
        for (x, s) in row.data().chunks_exact(n).enumerate() {
            let ox = col[x];
            let p = rgba(s);
            let a = &mut acc[ox * 4..ox * 4 + 4];
            for k in 0..4 {
                a[k] += u64::from(p[k]);
            }
            cnt[ox] += 1;
            line[x * 4..x * 4 + 4].copy_from_slice(&p);
        }
        if let Some(f) = raw.as_mut() {
            f.write_all(&line)?;
        }
        y += 1;
    }
    flush(cur, &mut acc, &mut cnt, &mut out);
    if let Some(mut f) = raw {
        f.flush()?;
    }
    if let Some(p) = out_png {
        let mut enc = png::Encoder::new(BufWriter::new(File::create(p)?), ow as u32, oh as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()?.write_image_data(&out)?;
    }
    Ok(format!("{ow}x{oh} from {w}x{h} ({n} samples)"))
}

/// The window's top-left corner in a `w` x `h` picture: centred across, centred at `yf` down.
fn window_origin(w: usize, h: usize, ww: usize, wh: usize, yf: f64) -> (usize, usize) {
    let x0 = w.saturating_sub(ww) / 2;
    let want = (yf * h as f64 - wh as f64 / 2.0).round().max(0.0) as usize;
    (x0, want.min(h.saturating_sub(wh)))
}

fn window(path: &str, ww: usize, wh: usize, yf: f64) -> Res<String> {
    let mut r = open_rows(path)?;
    let (w, h, n) = (r.info().width as usize, r.info().height as usize, samples(&r));
    let (ww, wh) = (ww.min(w), wh.min(h));
    let (x0, y0) = window_origin(w, h, ww, wh, yf);
    let mut out = vec![0u8; ww * wh * 4];
    let mut y = 0usize;
    while y < y0 + wh {
        let Some(row) = r.next_row()? else { break };
        if y >= y0 {
            let src = &row.data()[x0 * n..(x0 + ww) * n];
            let dst = &mut out[(y - y0) * ww * 4..(y - y0 + 1) * ww * 4];
            for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(n)) {
                d.copy_from_slice(&rgba(s));
            }
        }
        y += 1;
    }
    std::hint::black_box(&out);
    Ok(format!("{ww}x{wh} at row {y0} of {h} (decoded {y} rows)"))
}

fn tofile(path: &str, tmp: &str) -> Res<String> {
    let mut r = open_rows(path)?;
    let (w, h, n) = (r.info().width as usize, r.info().height as usize, samples(&r));
    let mut f = BufWriter::with_capacity(1 << 20, File::create(tmp)?);
    let mut line = vec![0u8; w * 4];
    while let Some(row) = r.next_row()? {
        for (d, s) in line.chunks_exact_mut(4).zip(row.data().chunks_exact(n)) {
            d.copy_from_slice(&rgba(s));
        }
        f.write_all(&line)?;
    }
    f.flush()?;
    Ok(format!("{w}x{h}, {} MiB on disk", w * h * 4 >> 20))
}

fn fromfile(tmp: &str, sw: usize, sh: usize, ww: usize, wh: usize, yf: f64) -> Res<String> {
    let f = File::open(tmp)?;
    let (ww, wh) = (ww.min(sw), wh.min(sh));
    let (x0, y0) = window_origin(sw, sh, ww, wh, yf);
    let mut out = vec![0u8; ww * wh * 4];
    for (i, dst) in out.chunks_exact_mut(ww * 4).enumerate() {
        f.read_exact_at(dst, (((y0 + i) * sw + x0) * 4) as u64)?;
    }
    std::hint::black_box(&out);
    Ok(format!("{ww}x{wh} at row {y0} of {sh}"))
}

fn main() -> Res<()> {
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize| -> Res<usize> { Ok(a.get(i).ok_or("missing argument")?.parse()?) };
    let fnum = |i: usize| -> Res<f64> { Ok(a.get(i).ok_or("missing argument")?.parse()?) };
    let mode = a.get(1).map_or("", String::as_str);
    let t = Instant::now();
    let what = match mode {
        "full" => full(&a[2])?,
        "full-rgba" => full_rgba(&a[2])?,
        "fit" => fit(&a[2], num(3)?, num(4)?, a.get(5).map(String::as_str), None)?,
        "fitfile" => fit(&a[2], num(3)?, num(4)?, None, Some(&a[5]))?,
        "window" => window(&a[2], num(3)?, num(4)?, fnum(5)?)?,
        "tofile" => tofile(&a[2], &a[3])?,
        "fromfile" => fromfile(&a[2], num(3)?, num(4)?, num(5)?, num(6)?, fnum(7)?)?,
        _ => return Err("usage: see the head of src/main.rs".into()),
    };
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    println!("{mode}: {ms:.0} ms, {what}, VmHWM {} MiB", vm_hwm_mib());
    Ok(())
}
