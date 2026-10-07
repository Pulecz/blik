//! S12 decoder strictness: which decoder (or structure walk) reports which damage. See RUN.md.
//! Spike code - never promoted into the app; T-033 lifts the numbers and patterns only.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
enum R {
    Ok,
    Warn(String),
    Damaged(String),
    Panic(String),
    Hang,
}

impl R {
    fn flagged(&self) -> bool {
        matches!(self, R::Damaged(_) | R::Panic(_) | R::Hang)
    }
    fn cell(&self) -> String {
        match self {
            R::Ok => "silent".into(),
            R::Warn(_) => "warn".into(),
            R::Damaged(_) => "DMG".into(),
            R::Panic(_) => "PANIC".into(),
            R::Hang => "HANG".into(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Jpeg,
    Png,
    Webp,
    Gif,
    Tiff,
    Heif,
}

struct Fixture {
    name: &'static str,
    kind: Kind,
    bytes: Vec<u8>,
    gated: bool,
}

// ---------------------------------------------------------------- fixtures

fn photo(w: u32, h: u32) -> image::RgbImage {
    let mut s = 0x2545_F491_4F6C_DD1Du64;
    image::RgbImage::from_fn(w, h, |x, y| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        let n = (s & 31) as i32 - 16;
        let edge = if (x / 97 + y / 61) % 2 == 0 { 40 } else { 0 };
        let c = |v: i32| (v + n).clamp(0, 255) as u8;
        image::Rgb([
            c((x * 255 / w) as i32 + edge),
            c((y * 255 / h) as i32),
            c(((x + y) % 256) as i32 - edge),
        ])
    })
}

fn magick(dir: &Path, src: &Path, out: &str, args: &[&str]) -> Option<Vec<u8>> {
    let dest = dir.join(out);
    let ok = Command::new("magick")
        .arg(src)
        .args(args)
        .arg(&dest)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        eprintln!("magick could not write {out} - fixture skipped");
        return None;
    }
    std::fs::read(&dest).ok()
}

fn encode(img: &image::DynamicImage, fmt: image::ImageFormat) -> Vec<u8> {
    let mut v = Vec::new();
    img.write_to(&mut Cursor::new(&mut v), fmt).unwrap();
    v
}

fn fixtures(dir: &Path) -> Vec<Fixture> {
    std::fs::create_dir_all(dir).unwrap();
    let big = photo(3000, 2000);
    let mut out = Vec::new();

    let mut c = turbojpeg::Compressor::new().unwrap();
    c.set_quality(90).unwrap();
    c.set_subsamp(turbojpeg::Subsamp::Sub2x2).unwrap();
    let jpeg = c
        .compress_to_vec(turbojpeg::Image {
            pixels: big.as_raw().as_slice(),
            width: 3000,
            pitch: 9000,
            height: 2000,
            format: turbojpeg::PixelFormat::RGB,
        })
        .unwrap();
    let src_png = dir.join("src.png");
    big.save(&src_png).unwrap();
    out.push(Fixture { name: "jpeg-baseline", kind: Kind::Jpeg, bytes: jpeg.clone(), gated: true });
    if let Some(b) = magick(dir, &src_png, "prog.jpg", &["-quality", "90", "-interlace", "JPEG"]) {
        out.push(Fixture { name: "jpeg-progressive", kind: Kind::Jpeg, bytes: b, gated: true });
    }
    out.push(Fixture {
        name: "png",
        kind: Kind::Png,
        bytes: encode(&image::DynamicImage::ImageRgb8(big.clone()), image::ImageFormat::Png),
        gated: true,
    });
    if let Some(b) = magick(dir, &src_png, "lossy.webp", &["-quality", "80"]) {
        out.push(Fixture { name: "webp-lossy", kind: Kind::Webp, bytes: b, gated: true });
    }
    out.push(Fixture {
        name: "webp-lossless",
        kind: Kind::Webp,
        bytes: encode(&image::DynamicImage::ImageRgb8(big.clone()), image::ImageFormat::WebP),
        gated: true,
    });
    let small = dir.join("small.png");
    photo(1200, 800).save(&small).unwrap();
    if let Some(b) = magick(dir, &small, "x.avif", &["-quality", "60"]) {
        out.push(Fixture { name: "avif", kind: Kind::Heif, bytes: b, gated: true });
    }
    if let Some(b) = magick(dir, &small, "x.heic", &["-quality", "60"]) {
        out.push(Fixture { name: "heic", kind: Kind::Heif, bytes: b, gated: false });
    }
    out.push(Fixture {
        name: "gif",
        kind: Kind::Gif,
        bytes: encode(&image::DynamicImage::ImageRgb8(photo(600, 400)), image::ImageFormat::Gif),
        gated: false,
    });
    out.push(Fixture {
        name: "tiff",
        kind: Kind::Tiff,
        bytes: encode(&image::DynamicImage::ImageRgb8(photo(1500, 1000)), image::ImageFormat::Tiff),
        gated: false,
    });
    out
}

fn quirky(fx: &[Fixture]) -> Vec<Fixture> {
    let jpeg = &fx.iter().find(|f| f.name == "jpeg-baseline").unwrap().bytes;
    let mut mpf = jpeg.clone();
    // a second complete JPEG after EOI, as cameras store their MPF previews
    let mut c = turbojpeg::Compressor::new().unwrap();
    c.set_quality(70).unwrap();
    let preview = photo(320, 240);
    mpf.extend(
        c.compress_to_vec(turbojpeg::Image {
            pixels: preview.as_raw().as_slice(),
            width: 320,
            pitch: 960,
            height: 240,
            format: turbojpeg::PixelFormat::RGB,
        })
        .unwrap(),
    );
    let mut png = fx.iter().find(|f| f.name == "png").unwrap().bytes.clone();
    png.extend_from_slice(&[0x55; 100]);
    vec![
        Fixture { name: "jpeg+trailer", kind: Kind::Jpeg, bytes: mpf, gated: true },
        Fixture { name: "png+trailer", kind: Kind::Png, bytes: png, gated: true },
    ]
}

// ---------------------------------------------------------------- damage

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// (name, gated, damaged bytes)
fn damages(b: &[u8]) -> Vec<(String, bool, Vec<u8>)> {
    let mut out = Vec::new();
    for pct in [10.0, 50.0, 90.0, 99.9] {
        let n = ((b.len() as f64 * pct / 100.0) as usize).max(1);
        out.push((format!("trunc {pct}%"), true, b[..n].to_vec()));
    }
    let mut z = b.to_vec();
    let start = (b.len() / 2) & !4095;
    let end = (start + 4096).min(b.len());
    z[start..end].fill(0);
    out.push(("zero 4K @50%".into(), true, z));
    for n in [1usize, 8, 64] {
        let mut r = Rng(0x9E37_79B9_7F4A_7C15 ^ n as u64);
        let mut f = b.to_vec();
        let half = b.len() / 2;
        for _ in 0..n {
            let at = half + (r.next() as usize % (b.len() - half));
            f[at] ^= 1 << (r.next() % 8);
        }
        out.push((format!("{n} bit flip"), false, f));
    }
    let mut r = Rng(0xDEAD_BEEF);
    let mut h = b.to_vec();
    for _ in 0..16 {
        let at = r.next() as usize % 64.min(b.len());
        h[at] ^= (r.next() % 255 + 1) as u8;
    }
    out.push(("header 16B".into(), false, h));
    out
}

// ---------------------------------------------------------------- checkers

fn view(kind: Kind, b: &[u8]) -> R {
    let res: Result<(), String> = match kind {
        Kind::Heif => heif(b),
        Kind::Gif => {
            use image::AnimationDecoder;
            image::codecs::gif::GifDecoder::new(Cursor::new(b))
                .map_err(|e| e.to_string())
                .and_then(|d| {
                    d.into_frames()
                        .collect_frames()
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                })
        }
        _ => image::ImageReader::new(Cursor::new(b))
            .with_guessed_format()
            .map_err(|e| e.to_string())
            .and_then(|r| r.decode().map(|_| ()).map_err(|e| e.to_string())),
    };
    match res {
        Ok(()) => R::Ok,
        Err(e) => R::Damaged(e),
    }
}

fn heif(b: &[u8]) -> Result<(), String> {
    use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};
    let lib = LibHeif::new();
    let ctx = HeifContext::read_from_bytes(b).map_err(|e| e.to_string())?;
    let handle = ctx.primary_image_handle().map_err(|e| e.to_string())?;
    lib.decode(&handle, ColorSpace::Rgb(RgbChroma::Rgba), None)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn strict(kind: Kind, b: &[u8]) -> R {
    match kind {
        Kind::Jpeg => {
            let res = (|| -> Result<(), turbojpeg::Error> {
                let mut d = turbojpeg::Decompressor::new()?;
                let h = d.read_header(b)?;
                let mut px = vec![0u8; h.width * h.height * 3];
                d.decompress(
                    b,
                    turbojpeg::Image {
                        pixels: px.as_mut_slice(),
                        width: h.width,
                        pitch: h.width * 3,
                        height: h.height,
                        format: turbojpeg::PixelFormat::RGB,
                    },
                )
            })();
            match res {
                Ok(()) => R::Ok,
                Err(e) => R::Damaged(e.to_string()),
            }
        }
        Kind::Png => {
            let res = (|| -> Result<(), String> {
                let mut d = png::Decoder::new(Cursor::new(b));
                d.ignore_checksums(false);
                let mut r = d.read_info().map_err(|e| e.to_string())?;
                let mut buf = vec![0; r.output_buffer_size().ok_or("output size overflows")?];
                r.next_frame(&mut buf).map_err(|e| e.to_string())?;
                r.finish().map_err(|e| e.to_string())
            })();
            match res {
                Ok(()) => R::Ok,
                Err(e) => R::Damaged(e),
            }
        }
        _ => view(kind, b),
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &x in bytes {
        crc ^= x as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn structure(kind: Kind, b: &[u8]) -> R {
    let res = match kind {
        Kind::Jpeg => jpeg_walk(b),
        Kind::Png => png_walk(b),
        Kind::Webp => riff_walk(b),
        Kind::Heif => bmff_walk(b),
        Kind::Gif => gif_walk(b),
        Kind::Tiff => return R::Ok,
    };
    match res {
        Ok(None) => R::Ok,
        Ok(Some(w)) => R::Warn(w),
        Err(e) => R::Damaged(e),
    }
}

type Walk = Result<Option<String>, String>;

fn trailing(rest: usize) -> Option<String> {
    (rest > 0).then(|| format!("{rest} bytes after the image"))
}

fn jpeg_walk(b: &[u8]) -> Walk {
    if !b.starts_with(&[0xFF, 0xD8]) {
        return Err("no SOI".into());
    }
    let (mut pos, mut sof, mut sos) = (2usize, false, false);
    loop {
        if pos + 2 > b.len() {
            return Err("ends before EOI".into());
        }
        if b[pos] != 0xFF {
            return Err(format!("marker sync lost at {pos}"));
        }
        let m = b[pos + 1];
        match m {
            0xFF => {
                pos += 1;
                continue;
            }
            0xD9 => {
                if !(sof && sos) {
                    return Err("EOI before frame + scan".into());
                }
                return Ok(trailing(b.len() - pos - 2));
            }
            0x01 | 0xD0..=0xD7 => {
                pos += 2;
                continue;
            }
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => sof = true,
            _ => {}
        }
        if pos + 4 > b.len() {
            return Err("segment header cut".into());
        }
        let len = u16::from_be_bytes([b[pos + 2], b[pos + 3]]) as usize;
        if len < 2 || pos + 2 + len > b.len() {
            return Err(format!("segment at {pos} overruns"));
        }
        pos += 2 + len;
        if m == 0xDA {
            sos = true;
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
    if !b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("no signature".into());
    }
    let mut pos = 8;
    loop {
        if pos + 12 > b.len() {
            return Err("ends before IEND".into());
        }
        let len = u32::from_be_bytes(b[pos..pos + 4].try_into().unwrap()) as usize;
        let end = pos.checked_add(12 + len).ok_or("chunk length overflow")?;
        if end > b.len() {
            return Err(format!("chunk at {pos} overruns"));
        }
        let crc = u32::from_be_bytes(b[end - 4..end].try_into().unwrap());
        if crc != crc32(&b[pos + 4..end - 4]) {
            return Err(format!("CRC mismatch at {pos}"));
        }
        let kind = &b[pos + 4..pos + 8];
        pos = end;
        if kind == b"IEND" {
            return Ok(trailing(b.len() - pos));
        }
    }
}

fn riff_walk(b: &[u8]) -> Walk {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WEBP" {
        return Err("no RIFF/WEBP header".into());
    }
    let size = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize + 8;
    if size > b.len() {
        return Err(format!("RIFF says {size} bytes, file has {}", b.len()));
    }
    let mut pos = 12;
    while pos + 8 <= size {
        let len = u32::from_le_bytes(b[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let end = pos + 8 + len + (len & 1);
        if end > size {
            return Err(format!("chunk at {pos} overruns"));
        }
        pos = end;
    }
    if pos != size {
        return Err("chunks do not fill the RIFF size".into());
    }
    Ok(trailing(b.len() - size))
}

fn bmff_walk(b: &[u8]) -> Walk {
    let mut pos = 0usize;
    let mut mdat = false;
    while pos < b.len() {
        if pos + 8 > b.len() {
            return Err("box header cut".into());
        }
        let mut size = u32::from_be_bytes(b[pos..pos + 4].try_into().unwrap()) as usize;
        if &b[pos + 4..pos + 8] == b"mdat" {
            mdat = true;
        }
        if size == 1 {
            if pos + 16 > b.len() {
                return Err("large box header cut".into());
            }
            size = u64::from_be_bytes(b[pos + 8..pos + 16].try_into().unwrap()) as usize;
        } else if size == 0 {
            size = b.len() - pos;
        }
        if size < 8 || pos.checked_add(size).is_none_or(|e| e > b.len()) {
            return Err(format!("box at {pos} overruns"));
        }
        pos += size;
    }
    if !mdat {
        return Err("no mdat box".into());
    }
    Ok(None)
}

fn gif_walk(b: &[u8]) -> Walk {
    if b.len() < 13 || !(b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a")) {
        return Err("no GIF header".into());
    }
    let mut pos = 13;
    if b[10] & 0x80 != 0 {
        pos += 3 << ((b[10] & 7) + 1);
    }
    let sub_blocks = |mut p: usize| -> Result<usize, String> {
        loop {
            let n = *b.get(p).ok_or("sub-block cut")? as usize;
            p += 1 + n;
            if n == 0 {
                return Ok(p);
            }
        }
    };
    loop {
        match b.get(pos) {
            None => return Err("ends before trailer".into()),
            Some(0x3B) => return Ok(trailing(b.len() - pos - 1)),
            Some(0x21) => pos = sub_blocks(pos + 2)?,
            Some(0x2C) => {
                let flags = *b.get(pos + 9).ok_or("descriptor cut")?;
                pos += 10;
                if flags & 0x80 != 0 {
                    pos += 3 << ((flags & 7) + 1);
                }
                pos = sub_blocks(pos + 1)?;
            }
            Some(x) => return Err(format!("unknown block 0x{x:02x} at {pos}")),
        }
    }
}

// ---------------------------------------------------------------- harness

fn guarded(f: fn(Kind, &[u8]) -> R, kind: Kind, b: &[u8]) -> R {
    let (tx, rx) = mpsc::channel();
    let b = b.to_vec();
    std::thread::spawn(move || {
        let r = std::panic::catch_unwind(|| f(kind, &b)).unwrap_or_else(|p| {
            R::Panic(
                p.downcast_ref::<String>()
                    .cloned()
                    .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default(),
            )
        });
        let _ = tx.send(r);
    });
    rx.recv_timeout(Duration::from_secs(10)).unwrap_or(R::Hang)
}

fn ms(f: fn(Kind, &[u8]) -> R, kind: Kind, b: &[u8]) -> f64 {
    let mut t: Vec<f64> = (0..3)
        .map(|_| {
            let s = Instant::now();
            let _ = f(kind, b);
            s.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    t.sort_by(|a, b| a.partial_cmp(b).unwrap());
    t[1]
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/scratch/decoder-strictness");
    let fx = fixtures(&dir);
    let checkers: [(&str, fn(Kind, &[u8]) -> R); 3] = [("A view", view), ("B strict", strict), ("C struct", structure)];
    let mut fails: Vec<String> = Vec::new();
    let mut flip_stats = std::collections::BTreeMap::<String, (usize, usize)>::new();

    println!("## Valid and quirky fixtures (expect silent; quirky: at most a C warning)\n");
    println!("| fixture | bytes | A view | B strict | C struct |\n|---|---|---|---|---|");
    for f in fx.iter().chain(quirky(&fx).iter()) {
        let rs: Vec<R> = checkers.iter().map(|(_, c)| guarded(*c, f.kind, &f.bytes)).collect();
        println!(
            "| {} | {} | {} | {} | {} |",
            f.name,
            f.bytes.len(),
            rs[0].cell(),
            rs[1].cell(),
            rs[2].cell()
        );
        for (r, (name, _)) in rs.iter().zip(&checkers) {
            if r.flagged() {
                fails.push(format!("P2: {name} flags valid {}: {r:?}", f.name));
            }
            if let R::Warn(w) = r {
                if !f.name.contains("trailer") {
                    fails.push(format!("P2: {name} warns on plain {}: {w}", f.name));
                }
            }
        }
    }

    println!("\n## Damage (DMG = reported, silent = decoded without complaint)\n");
    println!("| fixture | damage | A view | B strict | C struct | any |\n|---|---|---|---|---|---|");
    for f in &fx {
        for (dname, gated, bytes) in damages(&f.bytes) {
            let rs: Vec<R> = checkers.iter().map(|(_, c)| guarded(*c, f.kind, &bytes)).collect();
            let any = rs.iter().any(R::flagged);
            println!(
                "| {} | {} | {} | {} | {} | {} |",
                f.name,
                dname,
                rs[0].cell(),
                rs[1].cell(),
                rs[2].cell(),
                if any { "yes" } else { "NO" }
            );
            for (r, (name, _)) in rs.iter().zip(&checkers) {
                if *r == R::Hang {
                    fails.push(format!("P3: {name} hangs on {} {dname}", f.name));
                }
                if let R::Panic(p) = r {
                    println!("  (panic caught in {name}: {p})");
                }
            }
            if gated && f.gated && !any {
                fails.push(format!("P1: nothing reports {} {dname}", f.name));
            }
            if !gated {
                let e = flip_stats.entry(format!("{} {dname}", f.name)).or_default();
                e.0 += any as usize;
                e.1 += 1;
            }
        }
    }

    println!("\n## Time on the valid fixture, ms (median of 3, release)\n");
    println!("| fixture | A view | B strict | C struct |\n|---|---|---|---|");
    for f in &fx {
        let t: Vec<f64> = checkers.iter().map(|(_, c)| ms(*c, f.kind, &f.bytes)).collect();
        println!("| {} | {:.1} | {:.1} | {:.1} |", f.name, t[0], t[1], t[2]);
        if f.name == "jpeg-baseline" && t[1] + t[2] >= 300.0 {
            fails.push(format!("P4: B + C on the 6 MP JPEG = {:.1} ms", t[1] + t[2]));
        }
    }

    println!();
    for f in &fails {
        println!("FAIL {f}");
    }
    let verdict = if fails.is_empty() { "PASS" } else { "FAIL" };
    println!("VERDICT: {verdict} ({} budget failures)", fails.len());
    if !fails.is_empty() {
        std::process::exit(1);
    }
}
