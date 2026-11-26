//! Spike S32b (T-398), copied from S32 (spikes/libplacebo_glow): libplacebo on eframe's glow context, vaapi
//! frames by dmabuf; the `shot` mode renders with mpv 0.42 gpu-next's default parameters (src/shim.c mode 1).
//! S32's own header:
//!
//! One eframe 0.37 glow window. The C shim (src/shim.c) decodes on vaapi with libav, maps each frame into
//! libplacebo by dmabuf (`pl_map_avframe_ex` with no backing textures, so a CPU upload cannot happen) and
//! renders it with `pl_render_image` into a GL texture that egui draws.
//!
//! usage:
//!   blik-libplacebo-glow-spike play CLIP SECS          play on the clip's own clock; per-run counts at the end
//!   blik-libplacebo-glow-spike shot CLIP PTS OUT.ppm   the frame at PTS, native size, mpv's screenshot settings
//!   blik-libplacebo-glow-spike pair CLIP PTS A.ppm B.ppm
//!                                                      two decoders of one clip, a renderer each (a compare
//!                                                      screen's path), every frame to PTS, both read back
//! Lines start with `spike: `; spike code is never promoted.

use std::collections::VecDeque;
use std::ffi::{c_char, c_int, c_uint, c_void, CString};
use std::io::Write;
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Instant;

use eframe::egui;
use eframe::glow::{self, HasContext};

extern "C" {
    fn s32_clip_open(path: *const c_char) -> *mut c_void;
    fn s32_clip_info(c: *mut c_void, w: *mut c_int, h: *mut c_int, fps: *mut f64);
    fn s32_clip_next(c: *mut c_void, pts: *mut f64, vaapi: *mut c_int) -> *mut c_void;
    fn s32_frame_free(f: *mut c_void);
    fn s32_gl_create(gpa: *const c_void, dpy: *mut c_void, ctx: *mut c_void, verbose: c_int) -> *mut c_void;
    fn s32_view_create(g: *mut c_void) -> *mut c_void;
    #[allow(clippy::too_many_arguments)]
    fn s32_render(g: *mut c_void, v: *mut c_void, f: *mut c_void, tex: c_uint, w: c_int, h: c_int, mode: c_int,
                  planes: *mut c_int, dmabuf: *mut c_int, ms: *mut f64) -> c_int;
    fn s32_frame_describe(f: *mut c_void, out: *mut c_char, n: c_int);
    fn s32_gpu_finish(g: *mut c_void);
}

#[link(name = "EGL")]
extern "C" {
    fn eglGetProcAddress(name: *const c_char) -> *const c_void;
    fn eglGetCurrentDisplay() -> *mut c_void;
    fn eglGetCurrentContext() -> *mut c_void;
}

struct Frame {
    ptr: *mut c_void,
    pts: f64,
    vaapi: bool,
}
// SAFETY: an AVFrame is refcounted and may move between threads; only one thread touches it at a time.
unsafe impl Send for Frame {}

enum Msg {
    Info(i32, i32, f64),
    Frame(Frame),
    End,
}

fn say(s: &str) {
    println!("spike: {s}");
    let _ = std::io::stdout().flush();
}

fn open(path: &str) -> *mut c_void {
    let c = CString::new(path).unwrap();
    let clip = unsafe { s32_clip_open(c.as_ptr()) };
    assert!(!clip.is_null(), "cannot open {path} on vaapi");
    clip
}

fn next(clip: *mut c_void) -> Option<Frame> {
    let (mut pts, mut vaapi) = (0.0, 0);
    let ptr = unsafe { s32_clip_next(clip, &mut pts, &mut vaapi) };
    (!ptr.is_null()).then_some(Frame { ptr, pts, vaapi: vaapi != 0 })
}

fn describe(f: &Frame) -> String {
    let mut buf = [0 as c_char; 256];
    unsafe { s32_frame_describe(f.ptr, buf.as_mut_ptr(), 256) };
    unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned()
}

unsafe fn make_tex(gl: &glow::Context, w: i32, h: i32) -> glow::Texture {
    let t = gl.create_texture().unwrap();
    gl.bind_texture(glow::TEXTURE_2D, Some(t));
    gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, w, h);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
    gl.bind_texture(glow::TEXTURE_2D, None);
    t
}

/// libplacebo leaves its own GL state bound; egui's painter sets most of its own, these it may not
unsafe fn reset_gl(gl: &glow::Context) {
    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
    gl.bind_vertex_array(None);
    gl.use_program(None);
    gl.bind_buffer(glow::ARRAY_BUFFER, None);
    gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, None);
    gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, None);
    gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
    gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
    gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
    gl.disable(glow::SCISSOR_TEST);
    gl.disable(glow::BLEND);
    gl.disable(glow::DEPTH_TEST);
    gl.disable(glow::STENCIL_TEST);
}

unsafe fn read_ppm(gl: &glow::Context, tex: glow::Texture, w: i32, h: i32, path: &str) {
    let fb = gl.create_framebuffer().unwrap();
    gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fb));
    gl.framebuffer_texture_2d(glow::READ_FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
    let mut buf = vec![0u8; (w * h * 4) as usize];
    gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
    gl.read_pixels(0, 0, w, h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut buf)));
    gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
    gl.delete_framebuffer(fb);
    // GL's first row in memory is libplacebo's top row: written top first
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    out.reserve((w * h * 3) as usize);
    for px in buf.chunks_exact(4) {
        out.extend_from_slice(&px[..3]);
    }
    std::fs::write(path, out).unwrap();
}

#[derive(Default)]
struct Counts {
    frames: u64,
    vaapi: u64,
    planes: u64,
    dmabuf: u64,
    render_ms: Vec<f64>,
}

impl Counts {
    fn add(&mut self, f: &Frame, planes: c_int, dmabuf: c_int, ms: f64) {
        self.frames += 1;
        self.vaapi += u64::from(f.vaapi);
        self.planes += planes as u64;
        self.dmabuf += dmabuf as u64;
        self.render_ms.push(ms);
    }
    fn line(&mut self) -> String {
        self.render_ms.sort_by(f64::total_cmp);
        let q = |p: f64| self.render_ms.get(((self.render_ms.len() as f64 - 1.0) * p) as usize).copied().unwrap_or(0.0);
        format!("rendered {} frames, vaapi {}, planes {} of which dmabuf {}, render call ms p50 {:.2} p99 {:.2}",
                self.frames, self.vaapi, self.planes, self.dmabuf, q(0.5), q(0.99))
    }
}

struct Play {
    rx: Receiver<Msg>,
    secs: f64,
    fps: f64,
    size: (i32, i32),
    queue: VecDeque<Frame>,
    held: VecDeque<Frame>,
    eof: bool,
    t0: Option<(Instant, f64)>,
    shown: u64,
    skipped: u64,
    late: u64,
    worst_late_ms: f64,
    marks: Vec<f64>,
    last_paint: Option<Instant>,
    paint_ms: Vec<f64>,
    tex: Option<(glow::Texture, egui::TextureId, i32, i32)>,
    counts: Counts,
    done: bool,
}

enum Mode {
    Play(Box<Play>),
    Shot { clip: String, pts: f64, out: String },
    Pair { clip: String, pts: f64, out_a: String, out_b: String },
    Done,
}

struct App {
    gl: Arc<glow::Context>,
    g: *mut c_void,
    view: *mut c_void,
    mode: Mode,
}

impl App {
    fn render(&mut self, view: *mut c_void, f: &Frame, tex: glow::Texture, w: i32, h: i32, mode: c_int,
              counts: &mut Counts) {
        let (mut planes, mut dmabuf, mut ms) = (0, 0, 0.0);
        let r = unsafe { s32_render(self.g, view, f.ptr, tex.0.get(), w, h, mode, &mut planes, &mut dmabuf, &mut ms) };
        unsafe { reset_gl(&self.gl) };
        assert_eq!(r, 0, "s32_render failed");
        counts.add(f, planes, dmabuf, ms);
    }

    fn play(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let Mode::Play(mut p) = std::mem::replace(&mut self.mode, Mode::Done) else { return };
        let now = Instant::now();
        if let Some(t) = p.last_paint {
            p.paint_ms.push((now - t).as_secs_f64() * 1e3);
        }
        p.last_paint = Some(now);
        while p.queue.len() < 8 && !p.eof {
            match p.rx.try_recv() {
                Ok(Msg::Frame(f)) => p.queue.push_back(f),
                Ok(Msg::Info(w, h, fps)) => {
                    p.fps = fps;
                    p.size = (w, h);
                }
                Ok(Msg::End) | Err(TryRecvError::Disconnected) => p.eof = true,
                Err(TryRecvError::Empty) => break,
            }
        }
        // the texture: the video fitted into the window, in physical pixels (as a libmpv tile renders)
        let avail = ui.max_rect();
        let ppp = ui.ctx().pixels_per_point();
        if p.size.0 > 0 {
            let (vw, vh) = (p.size.0 as f32, p.size.1 as f32);
            let s = (avail.width() * ppp / vw).min(avail.height() * ppp / vh);
            let (w, h) = ((vw * s).round() as i32, (vh * s).round() as i32);
            if p.tex.is_none_or(|t| (t.2, t.3) != (w, h)) {
                let t = unsafe { make_tex(&self.gl, w, h) };
                let id = frame.register_native_glow_texture(t);
                p.tex = Some((t, id, w, h));
                say(&format!("screen {w}x{h} in a window of {:.0}x{:.0}", avail.width() * ppp, avail.height() * ppp));
            }
        }
        if p.t0.is_none() && !p.queue.is_empty() && p.tex.is_some() {
            p.t0 = Some((now, p.queue[0].pts));
            say(&format!("first frame {}", describe(&p.queue[0])));
        }
        if let (Some((t0, pts0)), Some((tex, _, w, h))) = (p.t0, p.tex) {
            let due = pts0 + (now - t0).as_secs_f64();
            // frames due before the newest due one are never shown: drops
            while p.queue.len() >= 2 && p.queue[1].pts <= due {
                let f = p.queue.pop_front().unwrap();
                unsafe { s32_frame_free(f.ptr) };
                p.skipped += 1;
            }
            if p.queue.front().is_some_and(|f| f.pts <= due) {
                let f = p.queue.pop_front().unwrap();
                let late_ms = (due - f.pts) * 1e3;
                p.worst_late_ms = p.worst_late_ms.max(late_ms);
                p.late += u64::from(late_ms > 1e3 / p.fps);
                let mut counts = std::mem::take(&mut p.counts);
                self.render(self.view, &f, tex, w, h, 0, &mut counts);
                p.counts = counts;
                p.shown += 1;
                for m in [3.0, 18.0] {
                    if f.pts - pts0 >= m && !p.marks.contains(&m) {
                        p.marks.push(m);
                        say(&format!("at {m:.0}"));
                    }
                }
                p.held.push_back(f);
                // the GPU may still read the last frames' surfaces: two kept back before the pool gets them
                while p.held.len() > 2 {
                    unsafe { s32_frame_free(p.held.pop_front().unwrap().ptr) };
                }
            }
            if !p.done && ((now - t0).as_secs_f64() >= p.secs || (p.eof && p.queue.is_empty())) {
                p.done = true;
                let mut ms = p.paint_ms.clone();
                ms.sort_by(f64::total_cmp);
                let med = ms.get(ms.len() / 2).copied().unwrap_or(0.0);
                say(&format!("play {:.1} s: shown {}, dropped {}, late {} (worst {:.1} ms), {}; paint median {:.2} ms ({:.0} Hz)",
                             (now - t0).as_secs_f64(), p.shown, p.skipped, p.late, p.worst_late_ms, p.counts.line(),
                             med, 1e3 / med.max(0.001)));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if let Some((_, id, w, h)) = p.tex {
            let size = egui::vec2(w as f32 / ppp, h as f32 / ppp);
            let rect = egui::Rect::from_center_size(avail.center(), size);
            ui.painter().image(id, rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                               egui::Color32::WHITE);
        }
        self.mode = Mode::Play(p);
    }

    /// decode to `pts` (the first frame at or after it), rendering every frame into each view when `every`
    fn decode_to(&mut self, clips: &[*mut c_void], views: &[*mut c_void], texs: &[glow::Texture], size: (i32, i32),
                 pts: f64, every: bool, mode: c_int, counts: &mut Counts) -> Vec<Frame> {
        let mut held: Vec<VecDeque<Frame>> = clips.iter().map(|_| VecDeque::new()).collect();
        loop {
            let fs: Vec<Frame> = clips.iter().map(|&c| next(c).expect("the clip ended before the pts")).collect();
            let at = fs[0].pts >= pts - 0.0005;
            for (k, f) in fs.into_iter().enumerate() {
                if every || at {
                    self.render(views[k], &f, texs[k], size.0, size.1, mode, counts);
                }
                held[k].push_back(f);
                while held[k].len() > 2 {
                    unsafe { s32_frame_free(held[k].pop_front().unwrap().ptr) };
                }
            }
            if at {
                unsafe { s32_gpu_finish(self.g) };
                return held.into_iter().map(|mut h| h.pop_back().unwrap()).collect();
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.g.is_null() {
            // libplacebo on eframe's own context, current on this thread now (opengl.h: egl_display and
            // egl_context "Required when importing/exporting dmabufs as textures")
            let (dpy, ctx) = unsafe { (eglGetCurrentDisplay(), eglGetCurrentContext()) };
            assert!(!dpy.is_null() && !ctx.is_null(), "no current EGL context");
            let verbose = c_int::from(std::env::var_os("S32_VERBOSE").is_some());
            self.g = unsafe { s32_gl_create(eglGetProcAddress as *const c_void, dpy, ctx, verbose) };
            assert!(!self.g.is_null(), "libplacebo on eframe's context failed");
            self.view = unsafe { s32_view_create(self.g) };
        }
        match std::mem::replace(&mut self.mode, Mode::Done) {
            m @ Mode::Play(_) => {
                self.mode = m;
                self.play(ui, frame);
            }
            Mode::Shot { clip, pts, out } => {
                let c = open(&clip);
                let (mut w, mut h, mut fps) = (0, 0, 0.0);
                unsafe { s32_clip_info(c, &mut w, &mut h, &mut fps) };
                let tex = unsafe { make_tex(&self.gl, w, h) };
                let mut counts = Counts::default();
                let view = self.view;
                let f = self.decode_to(&[c], &[view], &[tex], (w, h), pts, false, 1, &mut counts);
                unsafe { read_ppm(&self.gl, tex, w, h, &out) };
                say(&format!("shot pts {:.4} {} ({}) -> {out}", f[0].pts, describe(&f[0]), counts.line()));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Mode::Pair { clip, pts, out_a, out_b } => {
                let (a, b) = (open(&clip), open(&clip));
                let (mut w, mut h, mut fps) = (0, 0, 0.0);
                unsafe { s32_clip_info(a, &mut w, &mut h, &mut fps) };
                let texs = unsafe { [make_tex(&self.gl, w, h), make_tex(&self.gl, w, h)] };
                let views = [self.view, unsafe { s32_view_create(self.g) }];
                let mut counts = Counts::default();
                let f = self.decode_to(&[a, b], &views, &texs, (w, h), pts, true, 0, &mut counts);
                unsafe {
                    read_ppm(&self.gl, texs[0], w, h, &out_a);
                    read_ppm(&self.gl, texs[1], w, h, &out_b);
                }
                say(&format!("pair pts {:.4} / {:.4} {} ({}) -> {out_a} {out_b}", f[0].pts, f[1].pts, describe(&f[0]),
                             counts.line()));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Mode::Done => {}
        }
        ui.ctx().request_repaint();
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let usage = "usage: play CLIP SECS | shot CLIP PTS OUT.ppm | pair CLIP PTS A.ppm B.ppm";
    let mode = match a.first().map(String::as_str) {
        Some("play") if a.len() == 3 => {
            let (tx, rx) = sync_channel(4);
            let clip = a[1].clone();
            std::thread::spawn(move || {
                let c = open(&clip);
                let (mut w, mut h, mut fps) = (0, 0, 0.0);
                unsafe { s32_clip_info(c, &mut w, &mut h, &mut fps) };
                let _ = tx.send(Msg::Info(w, h, fps));
                while let Some(f) = next(c) {
                    if tx.send(Msg::Frame(f)).is_err() {
                        return;
                    }
                }
                let _ = tx.send(Msg::End);
            });
            Mode::Play(Box::new(Play {
                rx, secs: a[2].parse().expect(usage), fps: 60.0, size: (0, 0), queue: VecDeque::new(),
                held: VecDeque::new(), eof: false, t0: None, shown: 0, skipped: 0, late: 0, worst_late_ms: 0.0,
                marks: Vec::new(), last_paint: None, paint_ms: Vec::new(), tex: None, counts: Counts::default(),
                done: false,
            }))
        }
        Some("shot") if a.len() == 4 => Mode::Shot { clip: a[1].clone(), pts: a[2].parse().expect(usage), out: a[3].clone() },
        Some("pair") if a.len() == 5 => Mode::Pair {
            clip: a[1].clone(), pts: a[2].parse().expect(usage), out_a: a[3].clone(), out_b: a[4].clone(),
        },
        _ => {
            eprintln!("{usage}");
            std::process::exit(2);
        }
    };
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        // blik's D-318: no egui dither over the frames
        dithering: false,
        viewport: egui::ViewportBuilder::default().with_title("s32").with_app_id("blik-s32"),
        ..Default::default()
    };
    eframe::run_native("s32", options, Box::new(move |cc| {
        let gl = cc.gl.clone().expect("glow");
        Ok(Box::new(App { gl, g: std::ptr::null_mut(), view: std::ptr::null_mut(), mode }))
    }))
    .unwrap();
}
