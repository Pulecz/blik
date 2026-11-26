//! Spike S33 (T-263, DESIGN 32 piece 4): N clips on one clock, a ring of drawn frames per clip.
//!
//! One eframe 0.37 glow window, N screens in a 3 x 2 grid. Each clip has its own decoder thread (S32's shim:
//! libav on vaapi, libplacebo by dmabuf). The window thread owns the one clock: at each paint it picks the
//! frame number every screen shows, and a screen changes only when every clip has that frame (a barrier:
//! all or none in one paint). The last RING frames each screen drew stay as textures, so a step back inside
//! them draws no frame. A step past the ring, and a seek, seek every clip to the same frame (exact: the
//! frames before it are dropped).
//!
//! usage: blik-clip-clock-spike CLIP N    (the script below, then a summary; lines start with `spike: `)
//! The clip carries its frame number in bars (run.py's filter); the spike reads each screen's bars back after
//! every op and every 12th frame played, so "one frame" is checked on the pixels, not on its own counters.

use std::collections::VecDeque;
use std::ffi::{c_char, c_int, c_uint, c_void, CString};
use std::io::Write;
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, TryRecvError, TrySendError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::glow::{self, HasContext};

extern "C" {
    fn s32_clip_open(path: *const c_char) -> *mut c_void;
    fn s32_clip_info(c: *mut c_void, w: *mut c_int, h: *mut c_int, fps: *mut f64, dur: *mut f64);
    fn s32_clip_seek(c: *mut c_void, pts: f64) -> c_int;
    fn s32_clip_next(c: *mut c_void, pts: *mut f64, vaapi: *mut c_int) -> *mut c_void;
    fn s32_frame_free(f: *mut c_void);
    fn s32_gl_create(gpa: *const c_void, dpy: *mut c_void, ctx: *mut c_void, verbose: c_int) -> *mut c_void;
    fn s32_view_create(g: *mut c_void) -> *mut c_void;
    #[allow(clippy::too_many_arguments)]
    fn s33_derive(f: *mut c_void) -> *mut c_void;
    fn s32_render(g: *mut c_void, v: *mut c_void, f: *mut c_void, tex: c_uint, w: c_int, h: c_int, mode: c_int,
                  planes: *mut c_int, dmabuf: *mut c_int, ms: *mut f64) -> c_int;
}

#[link(name = "EGL")]
extern "C" {
    fn eglGetProcAddress(name: *const c_char) -> *const c_void;
    fn eglGetCurrentDisplay() -> *mut c_void;
    fn eglGetCurrentContext() -> *mut c_void;
}

const RING: usize = 40;
const QUEUE: usize = 6;

fn say(s: &str) {
    println!("spike: {s}");
    let _ = std::io::stdout().flush();
}

struct Dec {
    ptr: *mut c_void,
    idx: i64,
    gen: u64,
    vaapi: bool,
}
// SAFETY: an AVFrame is refcounted; one thread touches it at a time.
unsafe impl Send for Dec {}

struct Seek {
    idx: i64,
    gen: u64,
}

/// One clip's decoder: frames numbered on the clock (a loop adds the clip's length), an exact seek on demand.
fn decoder(k: usize, path: String, fps: f64, total: i64, cmd: Receiver<Seek>, tx: std::sync::mpsc::SyncSender<Dec>) {
    let p = CString::new(path).unwrap();
    let c = unsafe { s32_clip_open(p.as_ptr()) };
    assert!(!c.is_null());
    let (mut gen, mut target, mut lap) = (0u64, 0i64, 0i64);
    let derive = std::env::var_os("S33_DERIVE").is_some();
    // a seek's start and the frames it dropped, printed at its first frame
    let mut sought: Option<(Instant, i64)> = None;
    'outer: loop {
        if let Ok(s) = cmd.try_recv() {
            gen = s.gen;
            target = s.idx;
            lap = s.idx.div_euclid(total);
            sought = Some((Instant::now(), 0));
            unsafe { s32_clip_seek(c, s.idx.rem_euclid(total) as f64 / fps) };
        }
        let (mut pts, mut vaapi) = (0.0, 0);
        let ptr = unsafe { s32_clip_next(c, &mut pts, &mut vaapi) };
        if ptr.is_null() {
            // the end: the loop goes on from the clip's start, numbered one lap on
            lap += 1;
            unsafe { s32_clip_seek(c, 0.0) };
            continue;
        }
        let idx = lap * total + (pts * fps).round() as i64;
        if idx < target {
            unsafe { s32_frame_free(ptr) };
            if let Some(s) = sought.as_mut() {
                s.1 += 1;
            }
            continue;
        }
        if let Some((t, n)) = sought.take() {
            if k == 0 {
                say(&format!("decoder 0: seek to {idx}: {n} frames before it decoded and dropped, {:.1} ms",
                             t.elapsed().as_secs_f64() * 1e3));
            }
        }
        let ptr = if derive && vaapi != 0 { unsafe { s33_derive(ptr) } } else { ptr };
        assert!(!ptr.is_null(), "derive failed");
        let mut d = Dec { ptr, idx, gen, vaapi: vaapi != 0 };
        loop {
            match tx.try_send(d) {
                Ok(()) => break,
                Err(TrySendError::Full(back)) => {
                    d = back;
                    // a seek waiting: this frame is from before it
                    if let Ok(s) = cmd.try_recv() {
                        unsafe { s32_frame_free(d.ptr) };
                        gen = s.gen;
                        target = s.idx;
                        lap = s.idx.div_euclid(total);
                        sought = Some((Instant::now(), 0));
                        unsafe { s32_clip_seek(c, s.idx.rem_euclid(total) as f64 / fps) };
                        continue 'outer;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(TrySendError::Disconnected(_)) => return,
            }
        }
    }
}

struct Clip {
    cmd: Sender<Seek>,
    rx: Receiver<Dec>,
    queue: VecDeque<Dec>,
    ring: VecDeque<(i64, glow::Texture, egui::TextureId)>,
    spare: Vec<(glow::Texture, egui::TextureId)>,
    view: *mut c_void,
    shown: Option<(glow::Texture, egui::TextureId)>,
    held: VecDeque<Dec>,
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Play(f64, &'static str),
    StepF(u32),
    StepB(u32),
    Seek(i64),
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Start,
    Fwd,
    BackRing,
    BackSeek,
    Seek,
}

struct App {
    gl: Arc<glow::Context>,
    g: *mut c_void,
    clips: Vec<Clip>,
    fps: f64,
    total: i64,
    size: (i32, i32),
    gen: u64,
    cur: i64,
    script: VecDeque<Op>,
    // the op in flight: (target, kind, issued, remaining steps)
    pending: Option<(i64, Kind, Instant, u32)>,
    playing: Option<(Instant, i64, f64, &'static str, i64, u64, u64, u64)>,
    lat: Vec<(Kind, f64)>,
    checks: (u64, u64),
    bad: Vec<String>,
    frames: u64,
    dmabuf_planes: (u64, u64),
    // this play segment's: every paint's show() ms, every gap between paints ms
    seg: (Vec<f64>, Vec<f64>),
    last_paint: Option<Instant>,
    sizes: (egui::Vec2, u32, Option<Instant>),
    started: bool,
    done: bool,
}

impl App {
    unsafe fn tex(&self) -> glow::Texture {
        let gl = &self.gl;
        let t = gl.create_texture().unwrap();
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, self.size.0, self.size.1);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.bind_texture(glow::TEXTURE_2D, None);
        t
    }

    unsafe fn reset_gl(&self) {
        let gl = &self.gl;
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
    }

    /// The frame number in a screen's bars (run.py's filter: a black strip of h/12 on top, bit b a white box
    /// at x = w * (b + 1) / 14)
    unsafe fn bars(&self, t: glow::Texture) -> i64 {
        let gl = &self.gl;
        let (w, h) = self.size;
        let fb = gl.create_framebuffer().unwrap();
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fb));
        gl.framebuffer_texture_2d(glow::READ_FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(t), 0);
        let mut px = [0u8; 4];
        let mut n = 0i64;
        for b in 0..12 {
            let x = (w as f64 * (b as f64 + 1.5) / 14.0) as i32;
            let y = (h as f64 / 24.0) as i32;
            gl.read_pixels(x, y, 1, 1, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
            if px[1] > 128 {
                n |= 1 << b;
            }
        }
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
        gl.delete_framebuffer(fb);
        n
    }

    fn pull(&mut self) {
        for c in &mut self.clips {
            while c.queue.len() < QUEUE {
                match c.rx.try_recv() {
                    Ok(d) if d.gen == self.gen => c.queue.push_back(d),
                    Ok(d) => unsafe { s32_frame_free(d.ptr) },
                    Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
                }
            }
        }
    }

    /// Can every clip show frame `i` now (its ring, or its queue once the frames before are dropped)?
    fn ready(&mut self, i: i64) -> bool {
        self.clips.iter_mut().all(|c| {
            if c.ring.iter().any(|r| r.0 == i) {
                return true;
            }
            while c.queue.front().is_some_and(|d| d.idx < i) {
                let d = c.queue.pop_front().unwrap();
                unsafe { s32_frame_free(d.ptr) };
            }
            c.queue.front().is_some_and(|d| d.idx == i)
        })
    }

    /// Every screen shows frame `i` in this paint: from its ring, or drawn now (ready() was true)
    fn show(&mut self, i: i64) {
        for k in 0..self.clips.len() {
            if let Some(&(_, t, id)) = self.clips[k].ring.iter().find(|r| r.0 == i) {
                self.clips[k].shown = Some((t, id));
                continue;
            }
            let d = self.clips[k].queue.pop_front().unwrap();
            let (t, id) = match self.clips[k].spare.pop() {
                Some(s) => s,
                None if self.clips[k].ring.len() >= RING => {
                    let (_, t, id) = self.clips[k].ring.pop_front().unwrap();
                    (t, id)
                }
                None => unreachable!("spare textures run out before the ring fills"),
            };
            let (mut planes, mut dmabuf, mut ms) = (0, 0, 0.0);
            let r = unsafe { s32_render(self.g, self.clips[k].view, d.ptr, t.0.get(), self.size.0, self.size.1, 0,
                                        &mut planes, &mut dmabuf, &mut ms) };
            unsafe { self.reset_gl() };
            assert_eq!(r, 0, "render failed");
            self.frames += 1;
            self.dmabuf_planes.0 += planes as u64;
            self.dmabuf_planes.1 += if d.vaapi { dmabuf as u64 } else { 0 };
            let c = &mut self.clips[k];
            // keep the ring in frame order: a frame drawn below the ring's start (a step back past it) restarts it
            if c.ring.back().is_some_and(|r| r.0 >= i) || c.ring.front().is_some_and(|r| r.0 > i) {
                while let Some((_, t2, id2)) = c.ring.pop_front() {
                    c.spare.push((t2, id2));
                }
            }
            c.ring.push_back((i, t, id));
            c.shown = Some((t, id));
            c.held.push_back(d);
            while c.held.len() > 2 {
                unsafe { s32_frame_free(c.held.pop_front().unwrap().ptr) };
            }
        }
        self.cur = i;
    }

    /// The pixels: every screen's bars read the frame number the clock shows
    fn verify(&mut self, what: &str) {
        let want = self.cur.rem_euclid(self.total);
        let got: Vec<i64> = self.clips.iter().map(|c| unsafe { self.bars(c.shown.unwrap().0) }).collect();
        self.checks.0 += 1;
        if got.iter().all(|&g| g == want) {
            self.checks.1 += 1;
        } else if self.bad.len() < 8 {
            self.bad.push(format!("{what} at {}: bars {got:?}", self.cur));
        }
    }

    fn seek_all(&mut self, i: i64) {
        self.gen += 1;
        for c in &mut self.clips {
            while let Some(d) = c.queue.pop_front() {
                unsafe { s32_frame_free(d.ptr) };
            }
            let _ = c.cmd.send(Seek { idx: i, gen: self.gen });
        }
    }

    fn step(&mut self, now: Instant) {
        if let Some(mut pl) = self.playing {
            // (start, base frame, seconds, name, unused, dropped, barrier waits, frames shown)
            let el = (now - pl.0).as_secs_f64();
            let d = pl.1 + (el * self.fps).floor() as i64;
            if d > self.cur {
                if self.ready(d) {
                    // the frames between the last one shown and this one: no screen ever showed them
                    pl.5 += (d - self.cur - 1).max(0) as u64;
                    pl.7 += 1;
                    let t = Instant::now();
                    self.show(d);
                    self.seg.0.push(t.elapsed().as_secs_f64() * 1e3);
                    if pl.7 % 12 == 0 {
                        self.verify(pl.3);
                    }
                } else {
                    pl.6 += 1;
                }
            }
            if el >= pl.2 {
                self.playing = None;
                let q = |v: &mut Vec<f64>| {
                    v.sort_by(f64::total_cmp);
                    (v.get(v.len() / 2).copied().unwrap_or(0.0), v.last().copied().unwrap_or(0.0))
                };
                let (mut a, mut b) = std::mem::take(&mut self.seg);
                let (sm, sx, gm, gx) = { let x = q(&mut a); let y = q(&mut b); (x.0, x.1, y.0, y.1) };
                say(&format!("play {}: {} frames on every screen, dropped {}, barrier waits {} paints; a paint's draw of \
                              the six median {sm:.1} ms max {sx:.1}; paint gaps median {gm:.1} ms max {gx:.1}",
                             pl.3, pl.7, pl.5, pl.6));
            } else {
                self.playing = Some(pl);
            }
            return;
        }
        if let Some((target, kind, t0, left)) = self.pending {
            if self.ready(target) {
                self.show(target);
                let ms = (now - t0).as_secs_f64() * 1e3;
                self.lat.push((kind, ms));
                self.verify(match kind {
                    Kind::Fwd => "step forward",
                    Kind::BackRing => "step back (ring)",
                    Kind::BackSeek => "step back (past the ring)",
                    Kind::Seek => "seek",
                    Kind::Start => "the first frame",
                });
                self.pending = None;
                if left > 0 {
                    let op = if kind == Kind::Fwd { Op::StepF(left) } else { Op::StepB(left) };
                    self.script.push_front(op);
                }
            }
            return;
        }
        match self.script.pop_front() {
            Some(Op::Play(secs, name)) => {
                self.playing = Some((now, self.cur + 1, secs, name, self.cur, 0, 0, 0));
            }
            Some(Op::StepF(n)) => self.pending = Some((self.cur + 1, Kind::Fwd, now, n - 1)),
            Some(Op::StepB(n)) => {
                let i = self.cur - 1;
                let in_ring = self.clips.iter().all(|c| c.ring.iter().any(|r| r.0 == i));
                if !in_ring {
                    self.seek_all(i);
                }
                self.pending = Some((i, if in_ring { Kind::BackRing } else { Kind::BackSeek }, now, n - 1));
            }
            Some(Op::Seek(i)) => {
                self.seek_all(i);
                for c in &mut self.clips {
                    while let Some((_, t, id)) = c.ring.pop_front() {
                        c.spare.push((t, id));
                    }
                }
                self.pending = Some((i, Kind::Seek, now, 0));
            }
            None => {
                let med = |k: Kind| {
                    let mut v: Vec<f64> = self.lat.iter().filter(|l| l.0 == k).map(|l| l.1).collect();
                    v.sort_by(f64::total_cmp);
                    (v.len(), v.get(v.len() / 2).copied().unwrap_or(0.0), v.last().copied().unwrap_or(0.0))
                };
                let (f, b, s, k) = (med(Kind::Fwd), med(Kind::BackRing), med(Kind::BackSeek), med(Kind::Seek));
                say(&format!("steps forward {} median {:.1} ms max {:.1}; back in the ring {} median {:.1} ms max {:.1}; \
                              back past the ring {} median {:.1} ms; seeks {} median {:.1} ms", f.0, f.1, f.2, b.0, b.1,
                             b.2, s.0, s.1, k.0, k.1));
                say(&format!("pixels: {} of {} checks every screen's bars on the clock's frame; {} frames drawn, planes {} \
                              of which dmabuf {}; {:?}", self.checks.1, self.checks.0, self.frames, self.dmabuf_planes.0,
                             self.dmabuf_planes.1, self.bad));
                self.done = true;
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let now = Instant::now();
        if self.playing.is_some() {
            if let Some(t) = self.last_paint {
                self.seg.1.push((now - t).as_secs_f64() * 1e3);
            }
        }
        self.last_paint = Some(now);
        let ppp = ui.ctx().pixels_per_point();
        let area = ui.max_rect();
        let n = self.clips.len();
        let (cols, rows) = (3, n.div_ceil(3));
        let cell = egui::vec2(area.width() / cols as f32, area.height() / rows as f32);
        if !self.started {
            let first = *self.sizes.2.get_or_insert(now);
            if self.sizes.0 == area.size() {
                self.sizes.1 += 1;
            } else {
                self.sizes = (area.size(), 0, Some(first));
            }
            let tiled = area.size() != egui::vec2(800.0, 600.0) || (now - first).as_secs_f64() > 3.0;
            if self.sizes.1 < 10 || !tiled {
                ui.ctx().request_repaint();
                return;
            }
        }
        if !self.started {
            let (dpy, ctx) = unsafe { (eglGetCurrentDisplay(), eglGetCurrentContext()) };
            self.g = unsafe { s32_gl_create(eglGetProcAddress as *const c_void, dpy, ctx, 0) };
            assert!(!self.g.is_null());
            let s = (cell.x * ppp / 16.0).min(cell.y * ppp / 9.0);
            self.size = ((16.0 * s).round() as i32, (9.0 * s).round() as i32);
            for k in 0..n {
                self.clips[k].view = unsafe { s32_view_create(self.g) };
                for _ in 0..RING {
                    let t = unsafe { self.tex() };
                    let id = frame.register_native_glow_texture(t);
                    self.clips[k].spare.push((t, id));
                }
            }
            say(&format!("{n} screens of {}x{} in a window of {:.0}x{:.0}", self.size.0, self.size.1,
                         area.width() * ppp, area.height() * ppp));
            self.started = true;
            self.pending = Some((0, Kind::Start, now, 0));
        }
        self.pull();
        if !self.done {
            self.step(now);
            if self.done {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        for (k, c) in self.clips.iter().enumerate() {
            if let Some((_, id)) = c.shown {
                let o = area.min + egui::vec2((k % cols) as f32 * cell.x, (k / cols) as f32 * cell.y);
                let r = egui::Rect::from_center_size(o + cell / 2.0, egui::vec2(self.size.0 as f32, self.size.1 as f32) / ppp);
                ui.painter().image(id, r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                   egui::Color32::WHITE);
            }
        }
        ui.ctx().request_repaint();
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 2 {
        eprintln!("usage: CLIP N");
        std::process::exit(2);
    }
    let n: usize = a[1].parse().unwrap();
    let p = CString::new(a[0].clone()).unwrap();
    let (mut w, mut h, mut fps, mut dur) = (0, 0, 0.0, 0.0);
    unsafe {
        let c = s32_clip_open(p.as_ptr());
        assert!(!c.is_null());
        s32_clip_info(c, &mut w, &mut h, &mut fps, &mut dur);
    }
    let total = (dur * fps).round() as i64;
    say(&format!("clip {w}x{h} at {fps} fps, {total} frames, {n} decoders"));
    let clips = (0..n).map(|k| {
        let (ctx, crx) = channel();
        let (tx, rx) = sync_channel(QUEUE);
        let path = a[0].clone();
        std::thread::spawn(move || decoder(k, path, fps, total, crx, tx));
        Clip { cmd: ctx, rx, queue: VecDeque::new(), ring: VecDeque::new(), spare: Vec::new(), view: std::ptr::null_mut(),
               shown: None, held: VecDeque::new() }
    }).collect();
    // the script: play, steps both ways inside the ring, a resume, a seek, steps past the ring, the loop
    let script = VecDeque::from([
        Op::Play(3.0, "start"), Op::StepF(12), Op::StepB(12), Op::Play(3.0, "resume after steps"),
        Op::Seek(10 * fps.round() as i64), Op::StepF(3), Op::StepB(5), Op::Play(2.0, "resume after a seek"),
        Op::Seek(total - fps.round() as i64), Op::Play(3.0, "across the loop"), Op::StepB(3),
    ]);
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        dithering: false,
        viewport: egui::ViewportBuilder::default().with_title("s33").with_app_id("blik-s33"),
        ..Default::default()
    };
    eframe::run_native("s33", options, Box::new(move |cc| {
        let gl = cc.gl.clone().expect("glow");
        Ok(Box::new(App { gl, g: std::ptr::null_mut(), clips, fps, total, size: (0, 0), gen: 0, cur: -1,
                          script, pending: None, playing: None, lat: Vec::new(), checks: (0, 0), bad: Vec::new(),
                          frames: 0, dmabuf_planes: (0, 0), seg: (Vec::new(), Vec::new()), last_paint: None,
                          sizes: (egui::Vec2::ZERO, 0, None), started: false, done: false }))
    }))
    .unwrap();
}
