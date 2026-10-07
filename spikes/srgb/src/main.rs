//! S13 spike: does moxcms (pure Rust, already in blik's tree through image) convert embedded
//! ICC profiles to sRGB as lcms2 does, and fast enough for a batch command? See RUN.md.
//!
//! `gen DIR`  - test pictures tagged with each profile + srgb.icc (the target profile).
//! `run DIR`  - moxcms converts every in-*.png to mox-*.png (no profile), timed.
//! `cmp A B`  - channel differences of two PNGs of the same size and depth.

use std::path::{Path, PathBuf};
use std::time::Instant;

use image::{ImageDecoder, ImageEncoder};
use moxcms::{ColorProfile, Layout, RenderingIntent, TransformOptions};

/// Profiles under test: (name, where the ICC comes from).
const PROFILES: &[(&str, &str)] = &[
    ("a98", "/usr/share/ghostscript/iccprofiles/a98.icc"),
    ("p3", "moxcms:display_p3"),
    (
        "large-v2",
        "/usr/share/color/icc/krita/LargeRGB-elle-V2-g22.icc",
    ),
    (
        "clay-v4",
        "/usr/share/color/icc/krita/ClayRGB-elle-V4-srgbtrc.icc",
    ),
    ("pq", "/usr/share/color/icc/krita/ITUR_2100_PQ_FULL.ICC"),
];

fn icc(source: &str) -> Vec<u8> {
    match source {
        "moxcms:display_p3" => pad4(ColorProfile::new_display_p3().encode().unwrap()),
        "moxcms:srgb" => pad4(ColorProfile::new_srgb().encode().unwrap()),
        path => std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}")),
    }
}

/// moxcms 0.8.1 `encode()` can end a profile off a 4-byte boundary (Display P3: 598 bytes);
/// ICC requires the alignment and libpng drops such a profile ("invalid length"), so pad it
/// and fix the size in the header.
fn pad4(mut p: Vec<u8>) -> Vec<u8> {
    while p.len() % 4 != 0 {
        p.push(0);
    }
    let n = (p.len() as u32).to_be_bytes();
    p[..4].copy_from_slice(&n);
    p
}

/// 4096 x 4096 holding every 8-bit RGB colour exactly once.
fn every_colour() -> (u32, u32, Vec<u8>) {
    let (w, h) = (4096u32, 4096u32);
    let mut px = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            px.extend([
                (x % 256) as u8,
                (y % 256) as u8,
                ((x / 256) + 16 * (y / 256)) as u8,
            ]);
        }
    }
    (w, h, px)
}

/// A smooth 6000 x 4000 picture (photo-sized) for timing, 16 bits per channel.
fn photo16() -> (u32, u32, Vec<u16>) {
    let (w, h) = (6000u32, 4000u32);
    let mut px = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
            px.extend([
                (fx * 65535.0) as u16,
                (fy * 65535.0) as u16,
                (((fx * 9.0).sin() * (fy * 7.0).cos() * 0.5 + 0.5) * 65535.0) as u16,
            ]);
        }
    }
    (w, h, px)
}

fn write_png(
    path: &Path,
    w: u32,
    h: u32,
    bytes: &[u8],
    ct: image::ExtendedColorType,
    profile: Option<Vec<u8>>,
) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut enc = image::codecs::png::PngEncoder::new_with_quality(
        file,
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::Adaptive,
    );
    if let Some(p) = profile {
        enc.set_icc_profile(p).unwrap();
    }
    enc.write_image(bytes, w, h, ct).unwrap();
}

/// image's encoder takes 16-bit samples in native byte order.
fn u16_bytes(px: &[u16]) -> Vec<u8> {
    px.iter().flat_map(|v| v.to_ne_bytes()).collect()
}

fn gen(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("srgb.icc"), icc("moxcms:srgb")).unwrap();
    let (w, h, px) = every_colour();
    for (name, src) in PROFILES {
        write_png(
            &dir.join(format!("in-{name}.png")),
            w,
            h,
            &px,
            image::ExtendedColorType::Rgb8,
            Some(icc(src)),
        );
    }
    let gray: Vec<u8> = (0..w * h).map(|i| (i % 256) as u8).collect();
    write_png(
        &dir.join("in-gray.png"),
        w,
        h,
        &gray,
        image::ExtendedColorType::L8,
        Some(icc("/usr/share/color/icc/krita/Gray-D50-elle-V2-g22.icc")),
    );
    let (w, h, px) = photo16();
    write_png(
        &dir.join("in-a98-16.png"),
        w,
        h,
        &u16_bytes(&px),
        image::ExtendedColorType::Rgb16,
        Some(icc(PROFILES[0].1)),
    );
    println!("gen: wrote {}", dir.display());
}

/// Split `src` / `dst` into row bands, one per thread; `px_in` / `px_out` = samples per pixel.
fn par<V: Copy + Default + Send + Sync>(
    t: &(dyn moxcms::TransformExecutor<V> + Send + Sync),
    src: &[V],
    dst: &mut [V],
    px_in: usize,
    px_out: usize,
    threads: usize,
) -> Result<(), moxcms::CmsError> {
    let pixels = src.len() / px_in;
    let band = pixels.div_ceil(threads).max(1);
    std::thread::scope(|s| {
        let handles: Vec<_> = src
            .chunks(band * px_in)
            .zip(dst.chunks_mut(band * px_out))
            .map(|(a, b)| s.spawn(move || t.transform(a, b)))
            .collect();
        handles.into_iter().try_for_each(|h| h.join().unwrap())
    })
}

/// Relative colorimetric (what the reference runs); `S13_FLOAT=1` turns off moxcms's
/// fixed-point default.
fn options() -> TransformOptions {
    TransformOptions {
        rendering_intent: RenderingIntent::RelativeColorimetric,
        prefer_fixed_point: std::env::var_os("S13_FLOAT").is_none(),
        ..TransformOptions::default()
    }
}

fn run(dir: &Path) {
    let srgb = ColorProfile::new_srgb();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut inputs: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("in-"))
        .collect();
    inputs.sort();
    for input in inputs {
        let name = input
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .trim_start_matches("in-")
            .to_string();
        let mut dec = image::codecs::png::PngDecoder::new(std::io::BufReader::new(
            std::fs::File::open(&input).unwrap(),
        ))
        .unwrap();
        let profile_bytes = dec.icc_profile().unwrap().expect("tagged");
        let (w, h) = dec.dimensions();
        let ct = dec.color_type();
        let mut raw = vec![0u8; dec.total_bytes() as usize];
        dec.read_image(&mut raw).unwrap();
        let profile = match ColorProfile::new_from_slice(&profile_bytes) {
            Ok(p) => p,
            Err(e) => {
                println!("{name}: profile refused: {e:?}");
                continue;
            }
        };
        let out = dir.join(format!("mox-{name}.png"));
        let (layout, samples) = match ct {
            image::ColorType::L8 | image::ColorType::L16 => (Layout::Gray, 1),
            _ => (Layout::Rgb, 3),
        };
        let start;
        let result = if matches!(ct, image::ColorType::Rgb16 | image::ColorType::L16) {
            let src: Vec<u16> = raw
                .chunks_exact(2)
                .map(|b| u16::from_ne_bytes([b[0], b[1]]))
                .collect();
            let t = match profile.create_transform_16bit(layout, &srgb, Layout::Rgb, options()) {
                Ok(t) => t,
                Err(e) => {
                    println!("{name}: transform refused: {e:?}");
                    continue;
                }
            };
            let mut dst = vec![0u16; src.len() / samples * 3];
            start = Instant::now();
            par(t.as_ref(), &src, &mut dst, samples, 3, threads).map(|_| {
                let ms = start.elapsed().as_millis();
                write_png(
                    &out,
                    w,
                    h,
                    &u16_bytes(&dst),
                    image::ExtendedColorType::Rgb16,
                    None,
                );
                ms
            })
        } else {
            let t = match profile.create_transform_8bit(layout, &srgb, Layout::Rgb, options()) {
                Ok(t) => t,
                Err(e) => {
                    println!("{name}: transform refused: {e:?}");
                    continue;
                }
            };
            let mut dst = vec![0u8; raw.len() / samples * 3];
            start = Instant::now();
            par(t.as_ref(), &raw, &mut dst, samples, 3, threads).map(|_| {
                let ms = start.elapsed().as_millis();
                write_png(&out, w, h, &dst, image::ExtendedColorType::Rgb8, None);
                ms
            })
        };
        match result {
            Ok(ms) => {
                let t1 = Instant::now();
                // the same transform on one thread, for the batch case (images in parallel)
                if matches!(ct, image::ColorType::Rgb16 | image::ColorType::L16) {
                    let src: Vec<u16> = raw
                        .chunks_exact(2)
                        .map(|b| u16::from_ne_bytes([b[0], b[1]]))
                        .collect();
                    let t = profile
                        .create_transform_16bit(layout, &srgb, Layout::Rgb, options())
                        .unwrap();
                    let mut dst = vec![0u16; src.len() / samples * 3];
                    t.transform(&src, &mut dst).unwrap();
                } else {
                    let t = profile
                        .create_transform_8bit(layout, &srgb, Layout::Rgb, options())
                        .unwrap();
                    let mut dst = vec![0u8; raw.len() / samples * 3];
                    t.transform(&raw, &mut dst).unwrap();
                }
                println!(
                    "{name}: {w}x{h} {ct:?} -> sRGB in {ms} ms on {threads} threads ({} ms on 1)",
                    t1.elapsed().as_millis()
                );
            }
            Err(e) => println!("{name}: transform failed: {e:?}"),
        }
    }
}

fn load(path: &Path) -> (u32, u32, Vec<u32>, bool) {
    let img = image::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let deep = matches!(
        img.color(),
        image::ColorType::Rgb16 | image::ColorType::Rgba16 | image::ColorType::L16
    );
    if deep {
        let b = img.to_rgb16();
        (
            b.width(),
            b.height(),
            b.into_raw().into_iter().map(u32::from).collect(),
            true,
        )
    } else {
        let b = img.to_rgb8();
        (
            b.width(),
            b.height(),
            b.into_raw().into_iter().map(u32::from).collect(),
            false,
        )
    }
}

fn cmp(a: &Path, b: &Path) {
    let (wa, ha, pa, deep) = load(a);
    let (wb, hb, pb, _) = load(b);
    assert_eq!((wa, ha), (wb, hb), "sizes differ");
    let diffs: Vec<u32> = pa.iter().zip(&pb).map(|(x, y)| x.abs_diff(*y)).collect();
    let max = diffs.iter().max().copied().unwrap_or(0);
    let mean = diffs.iter().map(|&d| d as f64).sum::<f64>() / diffs.len() as f64;
    let over =
        |t: u32| diffs.iter().filter(|&&d| d > t).count() as f64 * 100.0 / diffs.len() as f64;
    let unit = if deep {
        " (16-bit units; 257 = one 8-bit step)"
    } else {
        ""
    };
    println!(
        "{}: max {max}, mean {mean:.4}, samples > 1: {:.4} %, > 2: {:.4} %{unit}",
        a.file_name().unwrap().to_string_lossy(),
        over(1),
        over(2)
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["gen", dir] => gen(Path::new(dir)),
        ["run", dir] => run(Path::new(dir)),
        ["cmp", a, b] => cmp(Path::new(a), Path::new(b)),
        _ => {
            eprintln!("usage: blik-srgb-spike gen DIR | run DIR | cmp A.png B.png");
            std::process::exit(2);
        }
    }
}
