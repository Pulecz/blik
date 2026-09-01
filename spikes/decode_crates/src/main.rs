//! Decode-crate spike (v0.4.2 perf core, journal 0024): wall-clock decode of the SAME bytes through the
//! crate blik ships (image 0.25) and the candidates, plus the fit-scale step through the two scalers.
//! Headless, read-only. Usage: decode-spike [--runs N] [--fit WxH] FILE...
use std::time::Instant;

fn median(v: &mut Vec<f64>) -> (f64, f64) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let m = v[v.len() / 2];
    let p95 = v[((v.len() as f64) * 0.95) as usize - if v.len() > 1 { 1 } else { 0 }];
    (m, p95)
}

/// Time `f` `runs` times after two warm-ups; returns (median, p95) in ms and the last result.
fn bench<T>(runs: usize, mut f: impl FnMut() -> T) -> ((f64, f64), T) {
    let _ = f();
    let _ = f();
    let mut times = Vec::with_capacity(runs);
    let mut last = None;
    for _ in 0..runs {
        let t = Instant::now();
        last = Some(f());
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    (median(&mut times), last.unwrap())
}

struct Rgba {
    w: u32,
    h: u32,
    px: Vec<u8>,
}

fn via_image(bytes: &[u8]) -> Rgba {
    let img = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .unwrap()
        .decode()
        .unwrap()
        .to_rgba8();
    Rgba {
        w: img.width(),
        h: img.height(),
        px: img.into_raw(),
    }
}

fn via_png(bytes: &[u8]) -> Rgba {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = d.read_info().unwrap();
    let mut buf = vec![0u8; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).unwrap();
    let px = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        other => panic!("unexpected png color type {other:?}"),
    };
    Rgba {
        w: info.width,
        h: info.height,
        px,
    }
}

fn via_zune_png(bytes: &[u8]) -> Rgba {
    use zune_png::zune_core::options::DecoderOptions;
    let mut d = zune_png::PngDecoder::new_with_options(
        std::io::Cursor::new(bytes),
        DecoderOptions::default().png_set_add_alpha_channel(true),
    );
    let out = d.decode().unwrap();
    let (w, h) = d.dimensions().unwrap();
    let px = match out {
        zune_png::zune_core::result::DecodingResult::U8(v) => v,
        _ => panic!("16-bit png"),
    };
    Rgba {
        w: w as u32,
        h: h as u32,
        px,
    }
}

fn via_zune_jpeg(bytes: &[u8]) -> Rgba {
    use zune_jpeg::zune_core::{colorspace::ColorSpace, options::DecoderOptions};
    let mut d = zune_jpeg::JpegDecoder::new_with_options(
        std::io::Cursor::new(bytes),
        DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA),
    );
    let px = d.decode().unwrap();
    let (w, h) = d.dimensions().unwrap();
    Rgba {
        w: w as u32,
        h: h as u32,
        px,
    }
}

fn via_turbojpeg(bytes: &[u8], num: usize, denom: usize) -> Rgba {
    let mut d = turbojpeg::Decompressor::new().unwrap();
    let factor = turbojpeg::ScalingFactor::new(num, denom);
    d.set_scaling_factor(factor).unwrap();
    let header = d.read_header(bytes).unwrap().scaled(factor);
    let mut img = turbojpeg::Image {
        pixels: vec![0u8; header.width * header.height * 4],
        width: header.width,
        pitch: header.width * 4,
        height: header.height,
        format: turbojpeg::PixelFormat::RGBA,
    };
    d.decompress(bytes, img.as_deref_mut()).unwrap();
    Rgba {
        w: header.width as u32,
        h: header.height as u32,
        px: img.pixels,
    }
}

fn fit_dims(w: u32, h: u32, fw: u32, fh: u32) -> (u32, u32) {
    let s = (fw as f64 / w as f64).min(fh as f64 / h as f64).min(1.0);
    (
        ((w as f64 * s).round() as u32).max(1),
        ((h as f64 * s).round() as u32).max(1),
    )
}

fn scale_image_triangle(src: &Rgba, nw: u32, nh: u32) -> Rgba {
    let buf = image::RgbaImage::from_raw(src.w, src.h, src.px.clone()).unwrap();
    let r = image::imageops::resize(&buf, nw, nh, image::imageops::FilterType::Triangle);
    Rgba {
        w: nw,
        h: nh,
        px: r.into_raw(),
    }
}

fn scale_fir(src: &Rgba, nw: u32, nh: u32, alg: fast_image_resize::ResizeAlg) -> Rgba {
    use fast_image_resize as fr;
    let s = fr::images::Image::from_vec_u8(src.w, src.h, src.px.clone(), fr::PixelType::U8x4).unwrap();
    let mut d = fr::images::Image::new(nw, nh, fr::PixelType::U8x4);
    let mut r = fr::Resizer::new();
    r.resize(&s, &mut d, &fr::ResizeOptions::new().resize_alg(alg)).unwrap();
    Rgba {
        w: nw,
        h: nh,
        px: d.into_vec(),
    }
}

fn main() {
    let mut runs = 20usize;
    let mut fit = (3440u32, 1416u32);
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--runs" => runs = args.next().unwrap().parse().unwrap(),
            "--fit" => {
                let v = args.next().unwrap();
                let (w, h) = v.split_once('x').unwrap();
                fit = (w.parse().unwrap(), h.parse().unwrap());
            }
            _ => files.push(a),
        }
    }
    println!("runs={runs} fit={}x{} (median / p95 ms)", fit.0, fit.1);
    println!("| file | variant | median | p95 | out dims |");
    println!("|---|---|---|---|---|");
    for f in &files {
        let bytes = std::fs::read(f).unwrap();
        let name = std::path::Path::new(f)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .chars()
            .take(28)
            .collect::<String>();
        let ext = std::path::Path::new(f)
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let row = |variant: &str, (m, p): (f64, f64), img: &Rgba| {
            println!("| {name} | {variant} | {m:.1} | {p:.1} | {}x{} |", img.w, img.h);
        };
        let (t, base) = bench(runs, || via_image(&bytes));
        row("image 0.25 (ships)", t, &base);
        match ext.as_str() {
            "jpg" | "jpeg" => {
                let (t, i) = bench(runs, || via_zune_jpeg(&bytes));
                row("zune-jpeg 0.5 direct", t, &i);
                for (n, d) in [(1, 1), (1, 2), (1, 4)] {
                    let (t, i) = bench(runs, || via_turbojpeg(&bytes, n, d));
                    row(&format!("turbojpeg 1/{d} (libjpeg-turbo 3.2, DCT scale)"), t, &i);
                }
            }
            "png" => {
                let (t, i) = bench(runs, || via_png(&bytes));
                row("png 0.17 direct", t, &i);
                let (t, i) = bench(runs, || via_zune_png(&bytes));
                row("zune-png 0.5", t, &i);
            }
            _ => {}
        }
        // The fit-scale step every decode-to-fit path pays after a full decode.
        let (nw, nh) = fit_dims(base.w, base.h, fit.0, fit.1);
        if (nw, nh) != (base.w, base.h) {
            let (t, i) = bench(runs, || scale_image_triangle(&base, nw, nh));
            row("scale: image::imageops Triangle (ships)", t, &i);
            use fast_image_resize::{FilterType, ResizeAlg};
            let (t, i) = bench(runs, || scale_fir(&base, nw, nh, ResizeAlg::Convolution(FilterType::Bilinear)));
            row("scale: fast_image_resize 6 Bilinear", t, &i);
            let (t, i) = bench(runs, || scale_fir(&base, nw, nh, ResizeAlg::Convolution(FilterType::Box)));
            row("scale: fast_image_resize 6 Box", t, &i);
            let (t, i) = bench(runs, || scale_fir(&base, nw, nh, ResizeAlg::SuperSampling(FilterType::Bilinear, 2)));
            row("scale: fast_image_resize 6 SuperSampling(Bilinear,2)", t, &i);
        }
    }
}
