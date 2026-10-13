//! S20 (T-082): decode JPEG XL files with jxl-oxide (blik's decoder today, pure Rust, rayon) and with
//! libjxl through jpegxl-rs (two thread runners: libjxl's resizable runner sized per picture, as
//! swayimg does, and its thread pool on every core). Each round decodes every file once with every
//! decoder, alternating; prints ms per decode, then medians, then the largest pixel difference
//! between the decoders' 8-bit RGBA. `noop` exits at once (the binary-size builds).
//!
//! usage: blik-spike-s20 ROUNDS FILE... | blik-spike-s20 noop

use std::time::Instant;

#[cfg(feature = "oxide")]
fn oxide(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    use jxl_oxide::JxlImage;
    let image = JxlImage::builder().read(bytes).expect("jxl-oxide reads it");
    let render = image.render_frame(0).expect("jxl-oxide renders it");
    let mut stream = render.stream();
    let (w, h, ch) = (stream.width(), stream.height(), stream.channels() as usize);
    let mut s = vec![0u8; w as usize * h as usize * ch];
    stream.write_to_buffer(&mut s);
    (w, h, to_rgba(s, ch))
}

#[cfg(feature = "libjxl")]
fn libjxl(bytes: &[u8], resizable: bool) -> (u32, u32, Vec<u8>) {
    use jpegxl_rs::decode::PixelFormat;
    use jpegxl_rs::{decoder_builder, ResizableRunner, ThreadsRunner};
    let fmt = PixelFormat {
        num_channels: 4,
        ..Default::default()
    };
    let (meta, px) = if resizable {
        let runner = ResizableRunner::default();
        let d = decoder_builder().parallel_runner(&runner).pixel_format(fmt).build().unwrap();
        d.decode_with::<u8>(bytes).expect("libjxl reads it")
    } else {
        let runner = ThreadsRunner::default();
        let d = decoder_builder().parallel_runner(&runner).pixel_format(fmt).build().unwrap();
        d.decode_with::<u8>(bytes).expect("libjxl reads it")
    };
    (meta.width, meta.height, px)
}

#[cfg(feature = "oxide")]
fn to_rgba(s: Vec<u8>, ch: usize) -> Vec<u8> {
    match ch {
        4 => s,
        3 => s.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        2 => s.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        _ => s.iter().flat_map(|&g| [g, g, g, 255]).collect(),
    }
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("noop") {
        return;
    }
    let rounds: usize = args[0].parse().expect("ROUNDS");
    let files = &args[1..];
    #[allow(unused_mut)]
    let mut decoders: Vec<(&str, Box<dyn Fn(&[u8]) -> (u32, u32, Vec<u8>)>)> = Vec::new();
    #[cfg(feature = "oxide")]
    decoders.push(("jxl-oxide", Box::new(oxide)));
    #[cfg(feature = "libjxl")]
    {
        decoders.push(("libjxl-resizable", Box::new(|b| libjxl(b, true))));
        decoders.push(("libjxl-threads", Box::new(|b| libjxl(b, false))));
    }
    for f in files {
        let bytes = std::fs::read(f).expect("read");
        let name = std::path::Path::new(f).file_name().unwrap().to_string_lossy();
        let mut ms: Vec<Vec<f64>> = vec![Vec::new(); decoders.len()];
        let mut last: Vec<Vec<u8>> = vec![Vec::new(); decoders.len()];
        let mut dims = (0, 0);
        for _ in 0..rounds {
            for (i, (_, dec)) in decoders.iter().enumerate() {
                let t = Instant::now();
                let (w, h, px) = dec(&bytes);
                ms[i].push(t.elapsed().as_secs_f64() * 1000.0);
                dims = (w, h);
                last[i] = px;
            }
        }
        let mp = dims.0 as f64 * dims.1 as f64 / 1e6;
        for (i, (dname, _)) in decoders.iter().enumerate() {
            let all: Vec<String> = ms[i].iter().map(|m| format!("{m:.0}")).collect();
            println!(
                "{name} {}x{} {mp:.1}MP {dname}: median {:.1} ms [{}]",
                dims.0,
                dims.1,
                median(&mut ms[i].clone()),
                all.join(" ")
            );
        }
        for i in 1..decoders.len() {
            let max = last[0]
                .iter()
                .zip(&last[i])
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap_or(0);
            let same_len = last[0].len() == last[i].len();
            println!(
                "{name} pixels {} vs {}: max diff {max} levels, same size {same_len}",
                decoders[0].0, decoders[i].0
            );
        }
    }
}
