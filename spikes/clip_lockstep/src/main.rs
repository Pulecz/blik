//! Spike S29 (T-215, D-265): clips of one scene on one frame, two ways, in one glow window.
//!
//! `--way tiles`: one libmpv core and render context per clip (S27's pattern), each drawn into its
//! own framebuffer at its tile's size; the spike sends every pause, seek, step, loop and speed to
//! all cores, snaps them to the reference core's frame at a pause (ezcomp's exact seek to a frame
//! index), and with `--sync speed` nudges a playing core's speed while it is a frame off.
//! `--way stack`: one core plays clip 1 with the others as `external-files`, composed by ffmpeg's
//! `xstack` (`lavfi-complex`), drawn into one framebuffer of the window's size.
//!
//! The clips carry their frame number as a barcode in a top band (14 blocks: a white marker,
//! 12 bits, a black marker; run.py makes them). With `--read bars` the spike reads each tile's
//! band back from its framebuffer every window frame, so the numbers are what the window shows
//! together, and writes one JSON line per frame to `--out`. `--read none` reads nothing back
//! (its runs give the drops, CPU and RSS without the readback's stalls).
//!
//! Spike code, never promoted (CLAUDE.md, SPIKE GATE).
//!
//! usage: blik-clip-lockstep-spike --way tiles|stack [--read bars|none] [--sync none|speed]
//!        [--draw update|always] [--hwdec MODE] --fps F --vsize WxH --out FILE CLIP...

mod ffi;

use eframe::egui;
use eframe::glow::{self, HasContext};
use std::ffi::{c_char, c_void, CStr, CString};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn err(code: i32) -> String {
    // SAFETY: libmpv returns a static string for any code
    unsafe { CStr::from_ptr(ffi::mpv_error_string(code)) }
        .to_string_lossy()
        .into_owned()
}

#[derive(Clone, Copy)]
struct Handle(*mut ffi::mpv_handle);
// SAFETY: libmpv's client API may be called from any thread until the handle is destroyed; the
// window thread destroys each handle only after its event thread has ended (`on_exit`).
unsafe impl Send for Handle {}

impl Handle {
    fn raw(self) -> *mut ffi::mpv_handle {
        self.0
    }

    /// A command that waits for the core (start and end only).
    fn command(self, args: &[&str]) -> i32 {
        let owned: Vec<CString> = args.iter().map(|a| CString::new(*a).unwrap()).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        // SAFETY: a live handle and a NULL-terminated array of NUL-terminated strings
        unsafe { ffi::mpv_command(self.0, ptrs.as_mut_ptr()) }
    }

    /// A command queued to the core: the window thread never waits on a busy core (blik's D-243).
    fn send(self, args: &[&str]) -> i32 {
        let owned: Vec<CString> = args.iter().map(|a| CString::new(*a).unwrap()).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        // SAFETY: a live handle; libmpv copies the arguments before returning
        unsafe { ffi::mpv_command_async(self.0, 0, ptrs.as_mut_ptr()) }
    }

    /// A property set queued to the core, as `send`.
    fn set(self, name: &str, value: &str) -> i32 {
        let (n, v) = (CString::new(name).unwrap(), CString::new(value).unwrap());
        let mut vp: *const c_char = v.as_ptr();
        // SAFETY: a live handle; MPV_FORMAT_STRING takes a char**, copied before returning
        unsafe {
            ffi::mpv_set_property_async(self.0, 0, n.as_ptr(), ffi::FORMAT_STRING, (&mut vp as *mut *const c_char).cast())
        }
    }

    fn get(self, name: &str) -> Option<String> {
        let n = CString::new(name).unwrap();
        // SAFETY: a live handle; a non-null result is libmpv's string, freed with mpv_free
        unsafe {
            let p = ffi::mpv_get_property_string(self.0, n.as_ptr());
            if p.is_null() {
                return None;
            }
            let s = CStr::from_ptr(p).to_string_lossy().into_owned();
            ffi::mpv_free(p.cast());
            Some(s)
        }
    }

    fn get_i64(self, name: &str) -> Option<i64> {
        self.get(name).and_then(|s| s.trim().parse::<f64>().ok()).map(|f| f as i64)
    }
}

impl Core {
    /// The frame the core's `time-pos` names (frame k starts at k / fps), or None.
    fn frame(&self, fps: f64) -> Option<i64> {
        let p = f64::from_bits(self.pos.load(Ordering::Acquire));
        p.is_finite().then(|| (p * fps + 0.5).floor() as i64)
    }
}

struct Wake {
    pending: AtomicBool,
    ctx: egui::Context,
}

/// # Safety
/// `ctx` is a leaked `Wake` registered with `mpv_render_context_set_update_callback`.
unsafe extern "C" fn on_update(ctx: *mut c_void) {
    // SAFETY: see above; the `Wake` lives for the process
    let w = unsafe { &*(ctx as *const Wake) };
    w.pending.store(true, Ordering::Release);
    w.ctx.request_repaint_after(Duration::from_millis(1));
}

struct Target {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    id: egui::TextureId,
    size: (i32, i32),
}

struct Core {
    h: Handle,
    /// `time-pos` as the event thread last saw it, as f64 bits (NaN: none yet)
    pos: &'static std::sync::atomic::AtomicU64,
    rc: *mut ffi::mpv_render_context,
    wake: &'static Wake,
    target: Option<Target>,
    events: Option<std::thread::JoinHandle<()>>,
    rendered: bool,
    speed_set: f64,
}

type ProcFn<'a> = &'a dyn Fn(&CStr) -> *const c_void;

unsafe extern "C" fn get_proc(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `ctx` points at a `ProcFn` that outlives `mpv_render_context_create`
    let f = unsafe { &*(ctx as *const ProcFn<'_>) };
    f(unsafe { CStr::from_ptr(name) }) as *mut c_void
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Tiles,
    Stack,
}

/// One step of the timeline: what is sent at its start, and how long it holds.
#[derive(Clone, Debug)]
enum Op {
    Nop,
    Play,
    Pause,
    Seek(f64),
    Step(i32),
    Loop(f64, f64),
    LoopOff,
    Speed(f64),
}

/// The timeline every run follows (RUN.md): name, op, seconds held, judged while paused.
fn timeline() -> Vec<(String, Op, f64, bool)> {
    let mut t: Vec<(String, Op, f64, bool)> = vec![
        ("paused0".into(), Op::Nop, 0.6, true),
        ("play".into(), Op::Play, 3.0, false),
        ("pause".into(), Op::Pause, 1.0, true),
        ("seek4".into(), Op::Seek(4.0), 1.0, true),
    ];
    for k in 1..=5 {
        t.push((format!("step+{k}"), Op::Step(1), 0.5, true));
    }
    for k in 1..=5 {
        t.push((format!("step-{k}"), Op::Step(-1), 0.9, true));
    }
    t.push(("loop".into(), Op::Loop(2.0, 6.0), 9.0, false));
    t.push(("loopoff".into(), Op::LoopOff, 1.0, true));
    t.push(("slow".into(), Op::Speed(0.25), 3.0, false));
    t.push(("end".into(), Op::Pause, 0.6, true));
    t
}

struct Args {
    way: Way,
    read: bool,
    sync_speed: bool,
    draw_always: bool,
    step_seek: bool,
    opts: Vec<(String, String)>,
    hwdec: String,
    fps: f64,
    vsize: (f64, f64),
    out: std::path::PathBuf,
    clips: Vec<String>,
}

struct App {
    gl: Arc<glow::Context>,
    a: Args,
    cores: Vec<Core>,
    t0: Instant,
    out: std::io::BufWriter<std::fs::File>,
    steps: Vec<(String, Op, f64, bool)>,
    /// index into `steps`; None until every core has drawn its first frame
    at: Option<usize>,
    step_t: Instant,
    base_speed: f64,
    playing: bool,
    frames: u64,
    snap_due: bool,
    same_done: bool,
    done: bool,
    same_stats: String,
    /// the frame the last op asked for (a step counts from it, not from a lagging position)
    idx: i64,
}

/// A core: blik's video options plus the spike's; `extra` adds the stack's two.
fn core(i: usize, a: &Args, extra: &[(&str, String)]) -> Result<Handle, String> {
    // SAFETY: plain constructor; null on failure
    let h = unsafe { ffi::mpv_create() };
    if h.is_null() {
        return Err("mpv_create failed".into());
    }
    let mut opts: Vec<(&str, String)> = vec![
        ("vo", "libmpv".into()),
        ("hwdec", a.hwdec.clone()),
        ("gpu-hwdec-interop", "vaapi".into()),
        ("keep-open", "yes".into()),
        ("pause", "yes".into()),
        ("hr-seek", "yes".into()),
        ("audio", "no".into()),
        ("osd-level", "0".into()),
        ("terminal", "no".into()),
        ("config", "no".into()),
        // one tone-map for every tile: the peak is the clip's tag, never measured per core
        ("hdr-compute-peak", "no".into()),
        ("tone-mapping", "bt.2390".into()),
    ];
    opts.extend(extra.iter().cloned());
    opts.extend(a.opts.iter().map(|(k, v)| (k.as_str(), v.clone())));
    for (k, v) in &opts {
        let (kc, vc) = (CString::new(*k).unwrap(), CString::new(v.as_str()).unwrap());
        // SAFETY: a live handle, NUL-terminated strings
        let r = unsafe { ffi::mpv_set_option_string(h, kc.as_ptr(), vc.as_ptr()) };
        if r < 0 {
            // SAFETY: not yet shared
            unsafe { ffi::mpv_terminate_destroy(h) };
            return Err(format!("core {i}: option {k}={v}: {}", err(r)));
        }
    }
    // SAFETY: a configured handle
    let r = unsafe { ffi::mpv_initialize(h) };
    if r < 0 {
        // SAFETY: not yet shared
        unsafe { ffi::mpv_terminate_destroy(h) };
        return Err(format!("core {i}: initialize: {}", err(r)));
    }
    Ok(Handle(h))
}

fn event_thread(
    i: usize,
    h: Handle,
    ctx: egui::Context,
    pos: &'static std::sync::atomic::AtomicU64,
) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name(format!("core-{i}-events"))
        .spawn(move || loop {
            // SAFETY: the handle lives until this thread has ended (`on_exit` joins it first)
            let ev = unsafe { &*ffi::mpv_wait_event(h.raw(), 1.0) };
            match ev.event_id {
                ffi::EVENT_SHUTDOWN => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                ffi::EVENT_PROPERTY_CHANGE => {
                    // SAFETY: a property event's data is an mpv_event_property, valid until the next wait
                    let p = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                    let v = if p.format == ffi::FORMAT_DOUBLE && !p.data.is_null() {
                        // SAFETY: MPV_FORMAT_DOUBLE data points at a double
                        unsafe { *(p.data as *const f64) }
                    } else {
                        f64::NAN
                    };
                    pos.store(v.to_bits(), Ordering::Release);
                }
                _ => {}
            }
        })
        .expect("event thread")
}

/// Columns and rows for `n` tiles, as square as the count allows (S27's grid: 2 = 2 x 1).
fn grid(n: usize) -> (usize, usize) {
    let cols = (n as f64).sqrt().ceil().max(1.0) as usize;
    (cols, n.div_ceil(cols).max(1))
}

/// `xstack`'s layout for `n` equal inputs in `grid(n)`.
fn xstack_layout(n: usize) -> String {
    let (cols, _) = grid(n);
    (0..n)
        .map(|i| {
            let (c, r) = (i % cols, i / cols);
            let x = if c == 0 {
                "0".to_string()
            } else {
                (0..c).map(|k| format!("w{k}")).collect::<Vec<_>>().join("+")
            };
            let y = if r == 0 {
                "0".to_string()
            } else {
                (0..r).map(|k| format!("h{}", k * cols)).collect::<Vec<_>>().join("+")
            };
            format!("{x}_{y}")
        })
        .collect::<Vec<_>>()
        .join("|")
}

/// The rectangle (x, y, w, h, in framebuffer pixels from the picture's top) a `vw:vh` picture
/// fills when fitted, centred, into a `fw x fh` framebuffer (mpv's keepaspect).
fn fit(fw: f64, fh: f64, vw: f64, vh: f64) -> (f64, f64, f64, f64) {
    let s = (fw / vw).min(fh / vh);
    let (w, h) = (vw * s, vh * s);
    ((fw - w) / 2.0, (fh - h) / 2.0, w, h)
}

/// The frame number in one tile's band: 14 block centres on the band's middle row, read from
/// `row` (RGBA, `w` pixels from the picture rect's left). None when a marker is wrong or a block
/// is neither dark nor light (a blend between two frames, or a misplaced read).
fn decode(row: &[u8], w: usize) -> Option<i64> {
    let lum = |k: usize| -> Option<u8> {
        let cx = ((k as f64 + 0.5) * w as f64 / 14.0) as usize;
        let mut sum = 0u32;
        let mut n = 0u32;
        for x in cx.saturating_sub(2)..(cx + 3).min(w) {
            let p = &row[x * 4..x * 4 + 3];
            sum += (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) / 3;
            n += 1;
        }
        (n > 0).then(|| (sum / n) as u8)
    };
    let bit = |k: usize| -> Option<bool> {
        let l = lum(k)?;
        if l >= 160 {
            Some(true)
        } else if l <= 96 {
            Some(false)
        } else {
            None
        }
    };
    if bit(0)? != true || bit(13)? {
        return None;
    }
    let mut v = 0i64;
    for b in 0..12 {
        if bit(b + 1)? {
            v |= 1 << b;
        }
    }
    Some(v)
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, a: Args) -> Result<App, Box<dyn std::error::Error + Send + Sync>> {
        let gl = cc.gl.clone().ok_or("eframe gave no glow context (run on glow)")?;
        let gpa_arc = cc.get_proc_address.clone().ok_or("eframe gave no get_proc_address")?;
        let gpa: ProcFn<'_> = &*gpa_arc;
        use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
        let wl = match cc.display_handle().map(|d| d.as_raw()) {
            Ok(RawDisplayHandle::Wayland(h)) => h.display.as_ptr(),
            _ => return Err("not a Wayland display".into()),
        };
        let mut cores = Vec::new();
        let n_cores = if a.way == Way::Tiles { a.clips.len() } else { 1 };
        for i in 0..n_cores {
            let extra: Vec<(&str, String)> = if a.way == Way::Stack {
                let n = a.clips.len();
                let ins: String = (1..=n).map(|k| format!("[vid{k}]")).collect();
                vec![
                    ("external-files", a.clips[1..].join(":")),
                    (
                        "lavfi-complex",
                        format!("{ins}xstack=inputs={n}:layout={}[vo]", xstack_layout(n)),
                    ),
                ]
            } else {
                vec![]
            };
            let h = core(i, &a, &extra)?;
            let mut init = ffi::mpv_opengl_init_params {
                get_proc_address: Some(get_proc),
                get_proc_address_ctx: (&gpa as *const ProcFn<'_>) as *mut c_void,
            };
            let api = CString::new("opengl").unwrap();
            let mut params = [
                ffi::mpv_render_param { type_: ffi::PARAM_API_TYPE, data: api.as_ptr() as *mut c_void },
                ffi::mpv_render_param { type_: ffi::PARAM_WL_DISPLAY, data: wl },
                ffi::mpv_render_param {
                    type_: ffi::PARAM_OPENGL_INIT_PARAMS,
                    data: (&mut init as *mut ffi::mpv_opengl_init_params).cast(),
                },
                ffi::mpv_render_param { type_: ffi::PARAM_INVALID, data: std::ptr::null_mut() },
            ];
            let mut rc: *mut ffi::mpv_render_context = std::ptr::null_mut();
            // SAFETY: an initialized core; libmpv loads its GL functions during this call
            let r = unsafe { ffi::mpv_render_context_create(&mut rc, h.0, params.as_mut_ptr()) };
            if r < 0 {
                return Err(format!("core {i}: render_context_create: {}", err(r)).into());
            }
            let wake: &'static Wake = Box::leak(Box::new(Wake {
                pending: AtomicBool::new(false),
                ctx: cc.egui_ctx.clone(),
            }));
            // SAFETY: a live render context; `wake` lives for the process
            unsafe {
                ffi::mpv_render_context_set_update_callback(rc, Some(on_update), wake as *const Wake as *mut c_void)
            };
            let pos: &'static std::sync::atomic::AtomicU64 =
                Box::leak(Box::new(std::sync::atomic::AtomicU64::new(f64::NAN.to_bits())));
            let name = CString::new("time-pos").unwrap();
            // SAFETY: a live handle, a NUL-terminated name
            unsafe { ffi::mpv_observe_property(h.0, 1, name.as_ptr(), ffi::FORMAT_DOUBLE) };
            let events = event_thread(i, h, cc.egui_ctx.clone(), pos);
            let r = h.command(&["loadfile", &a.clips[i]]);
            if r < 0 {
                return Err(format!("core {i}: loadfile: {}", err(r)).into());
            }
            cores.push(Core { h, pos, rc, wake, target: None, events: Some(events), rendered: false, speed_set: 1.0 });
        }
        let out = std::io::BufWriter::new(std::fs::File::create(&a.out)?);
        let steps = timeline();
        Ok(App {
            gl,
            a,
            cores,
            t0: Instant::now(),
            out,
            steps,
            at: None,
            step_t: Instant::now(),
            base_speed: 1.0,
            playing: false,
            frames: 0,
            snap_due: false,
            same_done: false,
            done: false,
            same_stats: String::new(),
            idx: 0,
        })
    }

    fn all(&self, f: impl Fn(Handle)) {
        for c in &self.cores {
            f(c.h);
        }
    }

    fn send(&mut self, op: &Op) {
        match *op {
            Op::Nop => {}
            Op::Play => {
                self.all(|h| {
                    h.set("pause", "no");
                });
                self.playing = true;
            }
            Op::Pause => {
                self.all(|h| {
                    h.set("pause", "yes");
                });
                self.playing = false;
                self.snap_due = self.a.way == Way::Tiles;
            }
            Op::Seek(t) => {
                self.idx = (t * self.a.fps + 0.5).floor() as i64;
                let s = format!("{t}");
                self.all(|h| {
                    h.send(&["seek", &s, "absolute", "exact"]);
                });
            }
            Op::Step(d) => {
                self.idx = (self.idx + i64::from(d)).max(0);
                if self.a.step_seek {
                    // ezcomp's step: an exact seek into the middle of the wanted frame
                    let t = format!("{:.6}", (self.idx as f64 + 0.5) / self.a.fps);
                    self.all(|h| {
                        h.send(&["seek", &t, "absolute", "exact"]);
                    });
                } else {
                    let c = if d > 0 { "frame-step" } else { "frame-back-step" };
                    self.all(|h| {
                        h.send(&[c]);
                    });
                }
            }
            Op::Loop(a, b) => {
                self.idx = (a * self.a.fps + 0.5).floor() as i64;
                let (a, b) = (format!("{a}"), format!("{b}"));
                self.all(|h| {
                    h.set("ab-loop-a", &a);
                    h.set("ab-loop-b", &b);
                    h.send(&["seek", &a, "absolute", "exact"]);
                    h.set("pause", "no");
                });
                self.playing = true;
            }
            Op::LoopOff => {
                self.all(|h| {
                    h.set("ab-loop-a", "no");
                    h.set("ab-loop-b", "no");
                    h.set("pause", "yes");
                });
                self.playing = false;
                self.snap_due = self.a.way == Way::Tiles;
            }
            Op::Speed(s) => {
                let v = format!("{s}");
                self.base_speed = s;
                self.all(|h| {
                    h.set("speed", &v);
                    h.set("pause", "no");
                });
                for c in &mut self.cores {
                    c.speed_set = s;
                }
                self.playing = true;
            }
        }
    }

    /// The tiles at a pause: every core to the reference core's frame by an exact seek to the
    /// frame's middle (ezcomp's pattern).
    fn snap(&mut self) {
        if let Some(idx) = self.cores[0].frame(self.a.fps) {
            self.idx = idx;
            let t = format!("{:.6}", (idx as f64 + 0.5) / self.a.fps);
            self.all(|h| {
                h.send(&["seek", &t, "absolute", "exact"]);
            });
        }
    }

    /// `--sync speed`: a playing core a frame or more off the reference runs 3 % slower or faster
    /// until it is back; a jump of more than a second (a loop's restart) is left alone.
    fn nudge(&mut self, est: &[Option<i64>]) {
        let Some(r) = est[0] else { return };
        let base = self.base_speed;
        for (k, c) in self.cores.iter_mut().enumerate().skip(1) {
            let Some(e) = est[k] else { continue };
            let d = e - r;
            let want = if d.abs() as f64 > self.a.fps {
                base
            } else if d >= 1 {
                base * 0.97
            } else if d <= -1 {
                base * 1.03
            } else {
                base
            };
            if (want - c.speed_set).abs() > 1e-9 {
                c.h.set("speed", &format!("{want}"));
                c.speed_set = want;
            }
        }
    }

    /// Each tile's picture rect inside its framebuffer (x, y, w, h from the picture's top), with
    /// the framebuffer it sits in.
    fn rects(&self) -> Vec<(glow::Framebuffer, (f64, f64, f64, f64))> {
        let (vw, vh) = self.a.vsize;
        let mut v = Vec::new();
        match self.a.way {
            Way::Tiles => {
                for c in &self.cores {
                    if let Some(t) = &c.target {
                        v.push((t.fbo, fit(t.size.0 as f64, t.size.1 as f64, vw, vh)));
                    }
                }
            }
            Way::Stack => {
                if let Some(t) = &self.cores[0].target {
                    let n = self.a.clips.len();
                    let (cols, rows) = grid(n);
                    let (x0, y0, w, h) =
                        fit(t.size.0 as f64, t.size.1 as f64, vw * cols as f64, vh * rows as f64);
                    let (sw, sh) = (w / cols as f64, h / rows as f64);
                    for i in 0..n {
                        v.push((t.fbo, (x0 + (i % cols) as f64 * sw, y0 + (i / cols) as f64 * sh, sw, sh)));
                    }
                }
            }
        }
        v
    }

    fn read_px(&self, fbo: glow::Framebuffer, x: i32, y: i32, w: i32, h: i32) -> Vec<u8> {
        let mut buf = vec![0u8; (w * h * 4) as usize];
        // SAFETY: a framebuffer of this context; the buffer holds w * h RGBA pixels
        unsafe {
            self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fbo));
            self.gl.read_pixels(x, y, w, h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut buf)));
            self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
        }
        buf
    }

    /// The frame number each tile shows now (its band read back), or None.
    fn shown(&self) -> Vec<Option<i64>> {
        self.rects()
            .into_iter()
            .map(|(fbo, (x, y, w, h))| {
                let row_y = (y + h / 24.0).round() as i32;
                let w_px = w.floor() as i32;
                let row = self.read_px(fbo, x.round() as i32, row_y, w_px, 1);
                decode(&row, w_px as usize)
            })
            .collect()
    }

    /// Bytes that differ between tile 0's and tile 1's whole picture (the same clip twice: one
    /// tone-map means 0), and how many bytes were compared.
    fn same_diff(&mut self) -> Option<(u64, u64)> {
        let r = self.rects();
        if r.len() < 2 {
            return None;
        }
        let (w, h) = (r[0].1 .2.min(r[1].1 .2).floor() as i32, r[0].1 .3.min(r[1].1 .3).floor() as i32);
        let a = self.read_px(r[0].0, r[0].1 .0.round() as i32, r[0].1 .1.round() as i32, w, h);
        let b = self.read_px(r[1].0, r[1].1 .0.round() as i32, r[1].1 .1.round() as i32, w, h);
        let d = a.iter().zip(&b).filter(|(x, y)| (**x as i16 - **y as i16).abs() > 1).count() as u64;
        let mut max = 0i16;
        let mut sum_abs = 0u64;
        let mut means = [[0u64; 3]; 2];
        for (i, (x, y)) in a.iter().zip(&b).enumerate() {
            let dd = (*x as i16 - *y as i16).abs();
            max = max.max(dd);
            sum_abs += dd as u64;
            if i % 4 < 3 {
                means[0][i % 4] += *x as u64;
                means[1][i % 4] += *y as u64;
            }
        }
        let px = (a.len() / 4).max(1) as u64;
        if let Ok(dir) = std::env::var("S29_DUMP") {
            let _ = std::fs::write(format!("{dir}/same-a-{w}x{h}.rgba"), &a);
            let _ = std::fs::write(format!("{dir}/same-b-{w}x{h}.rgba"), &b);
        }
        self.same_stats = format!(
            "\"max\":{max},\"mean_abs\":{:.3},\"rgb0\":[{:.2},{:.2},{:.2}],\"rgb1\":[{:.2},{:.2},{:.2}]",
            sum_abs as f64 / a.len().max(1) as f64,
            means[0][0] as f64 / px as f64, means[0][1] as f64 / px as f64, means[0][2] as f64 / px as f64,
            means[1][0] as f64 / px as f64, means[1][1] as f64 / px as f64, means[1][2] as f64 / px as f64,
        );
        Some((d, a.len() as u64))
    }

    fn summary(&mut self) {
        if self.done {
            return;
        }
        self.done = true;
        let mut cores = Vec::new();
        for (i, c) in self.cores.iter().enumerate() {
            let g = |k: &str| c.h.get(k).unwrap_or_else(|| "null".into());
            cores.push(format!(
                "{{\"core\":{i},\"hwdec\":\"{}\",\"drops\":{},\"decoder_drops\":{},\"delayed\":{}}}",
                g("hwdec-current"),
                c.h.get_i64("frame-drop-count").unwrap_or(-1),
                c.h.get_i64("decoder-frame-drop-count").unwrap_or(-1),
                c.h.get_i64("vo-delayed-frame-count").unwrap_or(-1),
            ));
        }
        let secs = self.t0.elapsed().as_secs_f64();
        let _ = writeln!(
            self.out,
            "{{\"summary\":true,\"window_frames\":{},\"secs\":{secs:.2},\"cores\":[{}]}}",
            self.frames,
            cores.join(",")
        );
        let _ = self.out.flush();
    }
}

fn target<'t>(gl: &glow::Context, frame: &mut eframe::Frame, core: &'t mut Core, size: (i32, i32)) -> &'t Target {
    if core.target.as_ref().is_some_and(|t| t.size != size) {
        let t = core.target.take().unwrap();
        // SAFETY: objects of this context, no longer drawn
        unsafe {
            gl.delete_framebuffer(t.fbo);
            gl.delete_texture(t.tex);
        }
    }
    if core.target.is_none() {
        // SAFETY: plain GL object setup on the current context
        let (tex, fbo) = unsafe {
            let tex = gl.create_texture().unwrap();
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                size.0,
                size.1,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            let fbo = gl.create_framebuffer().unwrap();
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.bind_texture(glow::TEXTURE_2D, None);
            (tex, fbo)
        };
        let id = frame.register_native_glow_texture(tex);
        core.target = Some(Target { fbo, tex, id, size });
        core.wake.pending.store(true, Ordering::Release);
    }
    core.target.as_ref().unwrap()
}

/// Draw the core's frame: on libmpv's update flag (blik's way, `--draw update`), or every window
/// frame (`--draw always`, the update still read so libmpv's state moves on).
fn render(gl: &glow::Context, core: &mut Core, fbo: glow::Framebuffer, size: (i32, i32), always: bool) {
    let mut draw = always;
    if core.wake.pending.swap(false, Ordering::AcqRel) {
        // SAFETY: a live render context
        let flags = unsafe { ffi::mpv_render_context_update(core.rc) };
        draw |= flags & ffi::UPDATE_FRAME != 0;
    }
    if !draw {
        return;
    }
    let mut f = ffi::mpv_opengl_fbo { fbo: fbo.0.get() as i32, w: size.0, h: size.1, internal_format: 0 };
    let (mut flip, mut block): (i32, i32) = (0, 0);
    let mut rp = [
        ffi::mpv_render_param { type_: ffi::PARAM_BLOCK_FOR_TARGET_TIME, data: (&mut block as *mut i32).cast() },
        ffi::mpv_render_param { type_: ffi::PARAM_OPENGL_FBO, data: (&mut f as *mut ffi::mpv_opengl_fbo).cast() },
        ffi::mpv_render_param { type_: ffi::PARAM_FLIP_Y, data: (&mut flip as *mut i32).cast() },
        ffi::mpv_render_param { type_: ffi::PARAM_INVALID, data: std::ptr::null_mut() },
    ];
    // SAFETY: a live render context, params valid for the call
    let rr = unsafe { ffi::mpv_render_context_render(core.rc, rp.as_mut_ptr()) };
    // SAFETY: back to the window's framebuffer for egui
    unsafe { gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
    if rr >= 0 {
        core.rendered = true;
    }
}

fn json_list(v: &[Option<i64>]) -> String {
    let s: Vec<String> = v.iter().map(|x| x.map_or("null".into(), |n| n.to_string())).collect();
    format!("[{}]", s.join(","))
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let full = ctx.content_rect();
        let ppp = ctx.pixels_per_point();
        let painter = ui.painter().clone();
        painter.rect_filled(full, 0.0, egui::Color32::BLACK);
        let gl = Arc::clone(&self.gl);
        let n = self.cores.len();
        let always = self.a.draw_always;
        let (cols, rows) = if self.a.way == Way::Tiles { grid(n) } else { (1, 1) };
        let cell = egui::vec2(full.width() / cols as f32, full.height() / rows as f32);
        for (i, core) in self.cores.iter_mut().enumerate() {
            let r = egui::Rect::from_min_size(
                full.min + egui::vec2((i % cols) as f32 * cell.x, (i / cols) as f32 * cell.y),
                cell,
            );
            let size = ((r.width() * ppp).round() as i32, (r.height() * ppp).round() as i32);
            // SAFETY: a live render context; this frame's swap
            unsafe { ffi::mpv_render_context_report_swap(core.rc) };
            let (fbo, id) = {
                let t = target(&gl, frame, core, size);
                (t.fbo, t.id)
            };
            render(&gl, core, fbo, size, always);
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            painter.image(id, r, uv, egui::Color32::WHITE);
        }
        self.frames += 1;
        let ms = self.t0.elapsed().as_secs_f64() * 1000.0;
        let fps = self.a.fps;
        let est: Vec<Option<i64>> = self.cores.iter().map(|c| c.frame(fps)).collect();
        let shown = if self.a.read { self.shown() } else { vec![] };
        // the start: every core drew a frame and knows its position (and every band reads, when read)
        let Some(at) = self.at else {
            let ready = self.cores.iter().all(|c| c.rendered)
                && est.iter().all(Option::is_some)
                && (!self.a.read || shown.iter().all(Option::is_some));
            if ready {
                self.at = Some(0);
                self.step_t = Instant::now();
                let op = self.steps[0].1.clone();
                self.send(&op);
                let _ = writeln!(self.out, "{{\"t\":{ms:.1},\"start\":true}}");
            } else if self.t0.elapsed() > Duration::from_secs(30) {
                let _ = writeln!(self.out, "{{\"t\":{ms:.1},\"error\":\"not ready in 30 s\",\"est\":{}}}", json_list(&est));
                self.summary();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint_after(Duration::from_millis(5));
            return;
        };
        if self.snap_due && self.step_t.elapsed() > Duration::from_millis(100) {
            self.snap_due = false;
            self.snap();
        }
        if self.playing && self.a.sync_speed && self.a.way == Way::Tiles {
            self.nudge(&est);
        }
        let (name, _, hold, judged) = self.steps[at].clone();
        let in_step = self.step_t.elapsed().as_secs_f64();
        let _ = writeln!(
            self.out,
            "{{\"t\":{ms:.1},\"op\":\"{name}\",\"in\":{in_step:.3},\"paused\":{},\"tail\":{},\"shown\":{},\"est\":{}}}",
            !self.playing,
            judged && in_step > hold - 0.3,
            json_list(&shown),
            json_list(&est)
        );
        if name == "seek4" && !self.same_done && in_step > hold - 0.2 && self.a.read {
            self.same_done = true;
            if let Some((d, of)) = self.same_diff() {
                let _ = writeln!(self.out, "{{\"same_diff\":{d},\"of\":{of},{}}}", self.same_stats);
            }
        }
        if in_step >= hold {
            if at + 1 == self.steps.len() {
                self.summary();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            self.at = Some(at + 1);
            self.step_t = Instant::now();
            let op = self.steps[at + 1].1.clone();
            self.send(&op);
        }
        ctx.request_repaint_after(Duration::from_millis(5));
    }

    fn on_exit(&mut self, _gl: Option<&glow::Context>) {
        let _ = self.out.flush();
        for c in &mut self.cores {
            // SAFETY: a live render context, freed once, the GL context current
            unsafe { ffi::mpv_render_context_free(c.rc) };
        }
        for c in &mut self.cores {
            c.h.command(&["quit"]);
            if let Some(t) = c.events.take() {
                let _ = t.join();
            }
            // SAFETY: its render context is freed and its event thread has ended
            unsafe { ffi::mpv_terminate_destroy(c.h.0) };
        }
    }
}

fn parse() -> Result<Args, String> {
    let mut a = Args {
        way: Way::Tiles,
        read: true,
        sync_speed: false,
        draw_always: false,
        step_seek: false,
        opts: Vec::new(),
        hwdec: "auto-safe".into(),
        fps: 0.0,
        vsize: (0.0, 0.0),
        out: std::path::PathBuf::new(),
        clips: Vec::new(),
    };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        let mut val = || it.next().ok_or(format!("{x} needs a value"));
        match x.as_str() {
            "--way" => {
                a.way = match val()?.as_str() {
                    "tiles" => Way::Tiles,
                    "stack" => Way::Stack,
                    o => return Err(format!("--way {o}: tiles or stack")),
                }
            }
            "--read" => a.read = val()? == "bars",
            "--sync" => a.sync_speed = val()? == "speed",
            "--draw" => a.draw_always = val()? == "always",
            "--step" => a.step_seek = val()? == "seek",
            "--opt" => {
                let v = val()?;
                let (k, x) = v.split_once('=').ok_or("--opt K=V")?;
                a.opts.push((k.to_string(), x.to_string()));
            }
            "--hwdec" => a.hwdec = val()?,
            "--fps" => a.fps = val()?.parse().map_err(|e| format!("--fps: {e}"))?,
            "--vsize" => {
                let v = val()?;
                let (w, h) = v.split_once('x').ok_or("--vsize WxH")?;
                a.vsize = (w.parse().map_err(|_| "--vsize W")?, h.parse().map_err(|_| "--vsize H")?);
            }
            "--out" => a.out = val()?.into(),
            o if o.starts_with("--") => return Err(format!("unknown option {o}")),
            _ => a.clips.push(x),
        }
    }
    if a.clips.len() < 2 || a.fps <= 0.0 || a.vsize.0 <= 0.0 || a.out.as_os_str().is_empty() {
        return Err("usage: blik-clip-lockstep-spike --way tiles|stack [--read bars|none] [--sync none|speed] [--hwdec MODE] --fps F --vsize WxH --out FILE CLIP CLIP...".into());
    }
    Ok(a)
}

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let a = parse()?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_fullscreen(true)
            .with_app_id("blik-clip-lockstep-spike")
            .with_title("blik-clip-lockstep-spike"),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "blik-clip-lockstep-spike",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, a)?) as Box<dyn eframe::App>)),
    )
    .map_err(|e| e.to_string().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xstack_layouts() {
        assert_eq!(xstack_layout(2), "0_0|w0_0");
        assert_eq!(xstack_layout(4), "0_0|w0_0|0_h0|w0_h0");
        assert_eq!(xstack_layout(6), "0_0|w0_0|w0+w1_0|0_h0|w0_h0|w0+w1_h0");
    }

    #[test]
    fn a_band_decodes_its_number() {
        let w = 140usize;
        let mut row = vec![0u8; w * 4];
        let n = 0b1010_0110_0101i64;
        for k in 0..14 {
            let on = k == 0 || (1..=12).contains(&k) && (n >> (k - 1)) & 1 == 1;
            for x in k * 10..k * 10 + 10 {
                for c in 0..3 {
                    row[x * 4 + c] = if on { 235 } else { 16 };
                }
            }
        }
        assert_eq!(decode(&row, w), Some(n));
        // a wrong end marker refuses the read
        for c in 0..3 {
            for x in 130..140 {
                row[x * 4 + c] = 235;
            }
        }
        assert_eq!(decode(&row, w), None);
    }

    #[test]
    fn fit_centres() {
        assert_eq!(fit(200.0, 100.0, 16.0, 9.0).1, (100.0 - 112.5_f64.min(100.0)) / 2.0);
        let (x, y, w, h) = fit(1600.0, 1600.0, 16.0, 9.0);
        assert_eq!((x, w), (0.0, 1600.0));
        assert_eq!((y, h), (350.0, 900.0));
    }
}
