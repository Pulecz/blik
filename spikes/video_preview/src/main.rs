//! Spike S17 (T-070): a video's first frame and an animated preview, two ways.
//! Path B (`first`, `preview`, `grid`): libav* in this process through ffmpeg-next.
//! Path A (`hook-preview`, `hook-grid`): the `ffmpeg` / `ffprobe` programs as argv hooks (the
//! single first frame of path A is timed by calling `ffmpeg` directly from bench.py).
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

/// One decoded frame at or after `seek` (microseconds; None = the first), scaled to fit `mw` x `mh`.
fn decoded(
    ictx: &mut ff::format::context::Input,
    seek: Option<i64>,
    mw: u32,
    mh: u32,
) -> Result<(u32, u32, usize, f64, f64), String> {
    let stream = ictx
        .streams()
        .best(Type::Video)
        .ok_or("no video stream")?;
    let idx = stream.index();
    let ctx = ff::codec::context::Context::from_parameters(stream.parameters())
        .map_err(|e| e.to_string())?;
    let mut dec = ctx.decoder().video().map_err(|e| e.to_string())?;
    if let Some(ts) = seek {
        ictx.seek(ts, ..ts).map_err(|e| format!("seek: {e}"))?;
    }
    let t = Instant::now();
    let mut frame = Video::empty();
    let mut got = false;
    for (s, packet) in ictx.packets() {
        if s.index() != idx {
            continue;
        }
        if dec.send_packet(&packet).is_err() {
            continue;
        }
        if dec.receive_frame(&mut frame).is_ok() {
            got = true;
            break;
        }
    }
    if !got {
        let _ = dec.send_eof();
        got = dec.receive_frame(&mut frame).is_ok();
    }
    if !got {
        return Err("no frame decoded".into());
    }
    let decode_ms = ms(t);
    let t = Instant::now();
    let (w, h) = fit(frame.width(), frame.height(), mw, mh);
    let mut sws = Scaler::get(frame.format(), frame.width(), frame.height(), Pixel::RGBA, w, h, Flags::BILINEAR)
        .map_err(|e| e.to_string())?;
    let mut out = Video::empty();
    sws.run(&frame, &mut out).map_err(|e| e.to_string())?;
    Ok((w, h, out.data(0).len(), decode_ms, ms(t)))
}

fn first(path: &Path, mw: u32, mh: u32) -> Result<Frame, String> {
    let t = Instant::now();
    let mut ictx = ff::format::input(path).map_err(|e| e.to_string())?;
    let open_ms = ms(t);
    let (w, h, rgba_len, decode_ms, scale_ms) = decoded(&mut ictx, None, mw, mh)?;
    Ok(Frame { w, h, rgba_len, open_ms, decode_ms, scale_ms })
}

/// `n` frames spread over the clip (one decode after each seek, at the keyframe before it).
fn preview(path: &Path, n: u32, px: u32) -> Result<usize, String> {
    let mut ictx = ff::format::input(path).map_err(|e| e.to_string())?;
    let dur = ictx.duration().max(1); // AV_TIME_BASE (microseconds)
    let mut bytes = 0;
    for k in 0..n {
        let ts = dur * (2 * k as i64 + 1) / (2 * n as i64);
        let (_, _, len, _, _) = decoded(&mut ictx, Some(ts), px, px)?;
        bytes += len;
    }
    Ok(bytes)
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
        "preview" => preview(Path::new(&arg(2)), num(3), num(4)).map(|b| format!("{{\"bytes\":{b}}}")),
        "hook-preview" => hook_preview(Path::new(&arg(2)), num(3), num(4)).map(|_| "{}".to_string()),
        "grid" | "hook-grid" => {
            let (ok, failed) = grid(Path::new(&arg(2)), num(3) as usize, num(4), arg(1) == "hook-grid");
            Ok(format!("{{\"ok\":{ok},\"failed\":{failed}}}"))
        }
        _ => Err("usage: video-preview first|preview|hook-preview|grid|hook-grid ARGS [--stats FILE]".into()),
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
