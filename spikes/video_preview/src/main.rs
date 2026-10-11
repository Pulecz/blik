//! Spike S17 (T-070): a video's first frame and an animated preview, two ways.
//! Path B (`first`, `preview`, `grid`): libav* in this process through ffmpeg-next.
//! Path A (`hook-preview`, `hook-grid`): the `ffmpeg` / `ffprobe` programs as argv hooks (the
//! single first frame of path A is timed by calling `ffmpeg` directly from bench.py).
//! Looking (H-56): `sheet` writes the first frame and the 8 preview frames as one PNG; `diff`
//! compares B's first frame (swscale's default matrix and the stream's own) with the `ffmpeg`
//! program's.
//! Throwaway code: blik never imports it (CLAUDE.md, the spike gate).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ffmpeg_next as ff;
use ff::format::Pixel;
use ff::media::Type;
use ff::software::scaling::{Context as Scaler, Flags};
use ff::util::frame::video::Video;
use ff::color::{Range, Space};
use ff::ffi;
use ff::Rescale;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn fit(w: u32, h: u32, mw: u32, mh: u32) -> (u32, u32) {
    let s = (mw as f64 / w as f64).min(mh as f64 / h as f64).min(1.0);
    (((w as f64 * s).round() as u32).max(2), ((h as f64 * s).round() as u32).max(2))
}

struct Frame {
    w: u32,
    h: u32,
    rgba_len: usize,
    open_ms: f64,
    decode_ms: f64,
    scale_ms: f64,
}

/// The YUV -> RGB coefficients the scaler uses. `Default` is swscale's own: BT.601, and limited
/// range unless the pixel format is a full-range yuvj*. `Stream` takes the frame's colour space and
/// range (an untagged frame 720 lines or taller is taken as BT.709, as players do).
#[derive(Clone, Copy, PartialEq)]
enum Matrix {
    Default,
    Stream,
}

fn set_matrix(sws: &mut Scaler, frame: &Video) -> Result<(), String> {
    let cs = match frame.color_space() {
        Space::BT709 => ffi::SWS_CS_ITU709,
        Space::BT2020NCL | Space::BT2020CL => ffi::SWS_CS_BT2020,
        Space::Unspecified if frame.height() >= 720 => ffi::SWS_CS_ITU709,
        _ => ffi::SWS_CS_ITU601,
    };
    unsafe {
        let c = sws.as_mut_ptr();
        let (mut inv, mut table) = (std::ptr::null_mut(), std::ptr::null_mut());
        let (mut src_range, mut dst_range, mut bri, mut con, mut sat) = (0, 0, 0, 0, 0);
        if ffi::sws_getColorspaceDetails(c, &mut inv, &mut src_range, &mut table, &mut dst_range, &mut bri, &mut con, &mut sat) < 0 {
            return Err("sws_getColorspaceDetails failed".into());
        }
        let full = src_range != 0 || frame.color_range() == Range::JPEG;
        let coeffs = ffi::sws_getCoefficients(cs);
        if ffi::sws_setColorspaceDetails(c, coeffs, full as i32, table, dst_range, bri, con, sat) < 0 {
            return Err("sws_setColorspaceDetails failed".into());
        }
    }
    Ok(())
}

/// The scaled frame's pixels as tight RGBA rows (the frame's own rows carry a stride).
fn rgba(out: &Video) -> Vec<u8> {
    let (w, h, stride) = (out.width() as usize, out.height() as usize, out.stride(0));
    let data = out.data(0);
    (0..h).flat_map(|y| &data[y * stride..y * stride + w * 4]).copied().collect()
}

/// One decoded frame after `seek` (microseconds; None = the first), scaled to fit `mw` x `mh`, and
/// its timestamp. Not `exact`: the keyframe at or before `seek` (one decode). `exact`: decoding goes
/// on from that keyframe up to `seek` (the frame a player shows there).
fn decoded(
    ictx: &mut ff::format::context::Input,
    seek: Option<i64>,
    mw: u32,
    mh: u32,
    matrix: Matrix,
    exact: bool,
) -> Result<(Video, f64, f64, Option<i64>), String> {
    let stream = ictx
        .streams()
        .best(Type::Video)
        .ok_or("no video stream")?;
    let idx = stream.index();
    let target = seek.filter(|_| exact).map(|ts| ts.rescale(ff::rescale::TIME_BASE, stream.time_base()));
    let reached = |f: &Video| target.is_none_or(|t| f.timestamp().or(f.pts()).is_none_or(|p| p >= t));
    let mut ctx = ff::codec::context::Context::from_parameters(stream.parameters())
        .map_err(|e| e.to_string())?;
    // `exact` decodes runs of frames, where frame threads pay off (count 0 = one per core); a
    // single keyframe gains nothing from them and would wait for a thread's worth of packets.
    if exact && seek.is_some() && std::env::var_os("S17_ONE_THREAD").is_none() {
        let mut cfg = ff::codec::threading::Config::kind(ff::codec::threading::Type::Frame);
        cfg.count = 0;
        ctx.set_threading(cfg);
    }
    let mut dec = ctx.decoder().video().map_err(|e| e.to_string())?;
    if let Some(ts) = seek {
        ictx.seek(ts, ..ts).map_err(|e| format!("seek: {e}"))?;
    }
    let t = Instant::now();
    let mut frame = Video::empty();
    let mut got = false;
    'packets: for (s, packet) in ictx.packets() {
        if s.index() != idx {
            continue;
        }
        if dec.send_packet(&packet).is_err() {
            continue;
        }
        while dec.receive_frame(&mut frame).is_ok() {
            if reached(&frame) {
                got = true;
                break 'packets;
            }
        }
    }
    if !got {
        // Past the last packet (or a seek beyond the end): the decoder's last frames.
        let _ = dec.send_eof();
        while dec.receive_frame(&mut frame).is_ok() {
            got = true;
            if reached(&frame) {
                break;
            }
        }
    }
    if !got {
        return Err("no frame decoded".into());
    }
    let decode_ms = ms(t);
    let t = Instant::now();
    let (w, h) = fit(frame.width(), frame.height(), mw, mh);
    let mut sws = Scaler::get(frame.format(), frame.width(), frame.height(), Pixel::RGBA, w, h, Flags::BILINEAR)
        .map_err(|e| e.to_string())?;
    if matrix == Matrix::Stream {
        set_matrix(&mut sws, &frame)?;
    }
    let mut out = Video::empty();
    sws.run(&frame, &mut out).map_err(|e| e.to_string())?;
    Ok((out, decode_ms, ms(t), frame.timestamp().or(frame.pts())))
}

fn first(path: &Path, mw: u32, mh: u32) -> Result<Frame, String> {
    let t = Instant::now();
    let mut ictx = ff::format::input(path).map_err(|e| e.to_string())?;
    let open_ms = ms(t);
    let (out, decode_ms, scale_ms, _) = decoded(&mut ictx, None, mw, mh, Matrix::Default, false)?;
    let (w, h, rgba_len) = (out.width(), out.height(), out.data(0).len());
    Ok(Frame { w, h, rgba_len, open_ms, decode_ms, scale_ms })
}

/// `n` frames spread over the clip, and how many of them differ (by timestamp). Not `exact`: the
/// keyframe before each point, one decode each; a clip with fewer keyframes repeats frames.
fn preview(path: &Path, n: u32, px: u32, exact: bool) -> Result<(usize, usize), String> {
    let mut ictx = ff::format::input(path).map_err(|e| e.to_string())?;
    let dur = ictx.duration().max(1); // AV_TIME_BASE (microseconds)
    let mut bytes = 0;
    let mut seen = std::collections::HashSet::new();
    for k in 0..n {
        let ts = dur * (2 * k as i64 + 1) / (2 * n as i64);
        let (out, _, _, pts) = decoded(&mut ictx, Some(ts), px, px, Matrix::Default, exact)?;
        bytes += out.data(0).len();
        seen.insert(pts);
    }
    Ok((bytes, seen.len()))
}

const CELL: usize = 256;
const GAP: usize = 4;

/// The first frame and the 8 preview frames, 3 x 3 cells in clip order, as one PNG.
fn sheet(path: &Path, png_out: &Path, matrix: Matrix, exact: bool) -> Result<usize, String> {
    let side = 3 * CELL + 4 * GAP;
    let mut canvas = [24u8, 24, 24, 255].repeat(side * side);
    let mut ictx = ff::format::input(path).map_err(|e| e.to_string())?;
    let dur = ictx.duration().max(1);
    let mut seeks = vec![None];
    seeks.extend((0..8i64).map(|k| Some(dur * (2 * k + 1) / 16)));
    for (i, seek) in seeks.into_iter().enumerate() {
        let (out, _, _, _) = decoded(&mut ictx, seek, CELL as u32, CELL as u32, matrix, exact)?;
        let (w, h) = (out.width() as usize, out.height() as usize);
        let px = rgba(&out);
        let x0 = GAP + (i % 3) * (CELL + GAP) + (CELL - w) / 2;
        let y0 = GAP + (i / 3) * (CELL + GAP) + (CELL - h) / 2;
        for y in 0..h {
            let at = ((y0 + y) * side + x0) * 4;
            canvas[at..at + w * 4].copy_from_slice(&px[y * w * 4..(y + 1) * w * 4]);
        }
    }
    let f = std::fs::File::create(png_out).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), side as u32, side as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(&canvas).map_err(|e| e.to_string())?;
    Ok(canvas.len())
}

/// The first frame through the `ffmpeg` program at exactly `w` x `h`, bilinear like path B.
fn hook_rgba(path: &Path, w: u32, h: u32) -> Result<Vec<u8>, String> {
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(path)
        .args(["-frames:v", "1", "-vf", &format!("scale={w}:{h}:flags=bilinear"), "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() && out.stdout.len() == (w * h * 4) as usize {
        Ok(out.stdout)
    } else {
        Err(format!("ffmpeg: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

fn mean_rgb(px: &[u8]) -> [f64; 3] {
    let n = (px.len() / 4).max(1) as f64;
    let mut m = [0.0; 3];
    for p in px.chunks_exact(4) {
        for c in 0..3 {
            m[c] += p[c] as f64;
        }
    }
    m.map(|v| v / n)
}

/// Mean absolute difference per colour channel, 0-255.
fn mad(a: &[u8], b: &[u8]) -> f64 {
    let sum: u64 = a.chunks_exact(4).zip(b.chunks_exact(4))
        .map(|(p, q)| (0..3).map(|c| p[c].abs_diff(q[c]) as u64).sum::<u64>())
        .sum();
    sum as f64 / (3 * (a.len() / 4).max(1)) as f64
}

/// B's first frame (both matrices) against the `ffmpeg` program's, at the 256 px fit.
fn diff(path: &Path) -> Result<String, String> {
    let mut frames = Vec::new();
    let mut tags = String::new();
    for m in [Matrix::Default, Matrix::Stream] {
        let mut ictx = ff::format::input(path).map_err(|e| e.to_string())?;
        if tags.is_empty() {
            let stream = ictx.streams().best(Type::Video).ok_or("no video stream")?;
            let p = stream.parameters();
            let ctx = ff::codec::context::Context::from_parameters(p).map_err(|e| e.to_string())?;
            let dec = ctx.decoder().video().map_err(|e| e.to_string())?;
            tags = format!("\"space\":\"{:?}\",\"range\":\"{:?}\",\"pix\":\"{:?}\"", dec.color_space(), dec.color_range(), dec.format());
        }
        let (out, _, _, _) = decoded(&mut ictx, None, CELL as u32, CELL as u32, m, false)?;
        frames.push((out.width(), out.height(), rgba(&out)));
    }
    let (w, h, _) = frames[0];
    let a = hook_rgba(path, w, h)?;
    let [ad, bd, bs] = [mean_rgb(&a), mean_rgb(&frames[0].2), mean_rgb(&frames[1].2)];
    let f = |m: [f64; 3]| format!("[{:.1},{:.1},{:.1}]", m[0], m[1], m[2]);
    Ok(format!(
        "{{{tags},\"a_rgb\":{},\"b_default_rgb\":{},\"b_stream_rgb\":{},\"mad_default\":{:.2},\"mad_stream\":{:.2}}}",
        f(ad), f(bd), f(bs), mad(&frames[0].2, &a), mad(&frames[1].2, &a)
    ))
}

fn clips(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_file()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Every clip's first frame at `px` on `workers` threads; `hook` = through the ffmpeg program.
fn grid(dir: &Path, workers: usize, px: u32, hook: bool) -> (usize, usize) {
    let queue = Arc::new(Mutex::new(clips(dir)));
    let done = Arc::new(Mutex::new((0usize, 0usize)));
    let threads: Vec<_> = (0..workers)
        .map(|_| {
            let (queue, done) = (Arc::clone(&queue), Arc::clone(&done));
            std::thread::spawn(move || loop {
                let Some(p) = queue.lock().unwrap().pop() else { break };
                let ok = if hook { hook_frame(&p, px, None).is_ok() } else { first(&p, px, px).is_ok() };
                let mut d = done.lock().unwrap();
                if ok { d.0 += 1 } else { d.1 += 1 }
            })
        })
        .collect();
    for t in threads {
        let _ = t.join();
    }
    let d = done.lock().unwrap();
    (d.0, d.1)
}

/// Path A: one frame through `ffmpeg` (the seek before the input is the fast keyframe seek).
fn hook_frame(path: &Path, px: u32, seek: Option<f64>) -> Result<(), String> {
    let mut c = Command::new("ffmpeg");
    c.args(["-v", "error", "-nostdin"]);
    if let Some(s) = seek {
        c.args(["-ss", &format!("{s:.3}")]);
    }
    c.arg("-i").arg(path).args([
        "-frames:v", "1",
        "-vf", &format!("scale={px}:{px}:force_original_aspect_ratio=decrease"),
        "-f", "rawvideo", "-pix_fmt", "rgba", "-",
    ]);
    let out = c.output().map_err(|e| e.to_string())?;
    if out.status.success() && !out.stdout.is_empty() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Path A preview: `ffprobe` for the duration, then `n` seeks, one `ffmpeg` each.
fn hook_preview(path: &Path, n: u32, px: u32) -> Result<(), String> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"])
        .arg(path)
        .output()
        .map_err(|e| e.to_string())?;
    let dur: f64 = String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .map_err(|_| "ffprobe: no duration".to_string())?;
    for k in 0..n {
        hook_frame(path, px, Some(dur * (2 * k + 1) as f64 / (2 * n) as f64))?;
    }
    Ok(())
}

fn stats(path: Option<&String>, json: String) {
    if let Some(p) = path {
        std::fs::write(p, json).expect("write stats");
    } else {
        println!("{json}");
    }
}

fn main() {
    ff::init().expect("ffmpeg init");
    ff::log::set_level(ff::log::Level::Error);
    let a: Vec<String> = std::env::args().collect();
    let arg = |i: usize| a.get(i).cloned().unwrap_or_default();
    let num = |i: usize| arg(i).parse::<u32>().unwrap_or(0);
    let stats_path = a.iter().position(|x| x == "--stats").and_then(|i| a.get(i + 1));
    let t = Instant::now();
    let res: Result<String, String> = match arg(1).as_str() {
        "first" => first(Path::new(&arg(2)), num(3), num(4)).map(|f| {
            format!(
                "{{\"w\":{},\"h\":{},\"bytes\":{},\"open_ms\":{:.2},\"decode_ms\":{:.2},\"scale_ms\":{:.2}}}",
                f.w, f.h, f.rgba_len, f.open_ms, f.decode_ms, f.scale_ms
            )
        }),
        "preview" | "preview-exact" => preview(Path::new(&arg(2)), num(3), num(4), arg(1) == "preview-exact")
            .map(|(b, d)| format!("{{\"bytes\":{b},\"distinct\":{d}}}")),
        "sheet" => {
            let m = if a.iter().any(|x| x == "default") { Matrix::Default } else { Matrix::Stream };
            let exact = a.iter().any(|x| x == "exact");
            sheet(Path::new(&arg(2)), Path::new(&arg(3)), m, exact).map(|b| format!("{{\"bytes\":{b}}}"))
        }
        "diff" => diff(Path::new(&arg(2))),
        "hook-preview" => hook_preview(Path::new(&arg(2)), num(3), num(4)).map(|_| "{}".to_string()),
        "grid" | "hook-grid" => {
            let (ok, failed) = grid(Path::new(&arg(2)), num(3) as usize, num(4), arg(1) == "hook-grid");
            Ok(format!("{{\"ok\":{ok},\"failed\":{failed}}}"))
        }
        _ => Err("usage: video-preview first|preview|preview-exact|sheet|diff|hook-preview|grid|hook-grid ARGS [--stats FILE]".into()),
    };
    match res {
        Ok(j) => {
            let j = format!("{},\"internal_ms\":{:.2}}}", j.trim_end_matches('}'), ms(t));
            stats(stats_path, j.replace("{,", "{"));
        }
        Err(e) => {
            eprintln!("video-preview: {e}");
            std::process::exit(1);
        }
    }
}
