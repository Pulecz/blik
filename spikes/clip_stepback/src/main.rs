//! Spike S31 (T-259, D-306): a step back on libmpv as fast as a step forward, every tile on one
//! frame.
//!
//! S29b's tiles (spikes/clip_barrier: one libmpv core and render context per clip, each drawn into
//! its own framebuffer, a barrier after every op that waits until every tile's band shows the
//! target frame) with one step-back way per arm (`--arm`):
//! - `native`: mpv's `frame-back-step` (S29b's way, the baseline);
//! - `cache`: `native` with the demuxer cache kept for seeking back (`cache=yes`, a 1 GiB back
//!   buffer, `demuxer-seekable-cache=yes`);
//! - `seek`: a step back is an exact seek to the previous frame's time (`hr-seek-framedrop=no`), so
//!   mpv seeks to the keyframe before that frame, not 0.5 s before it, and merges queued seeks;
//! - `seekdrop`: `seek` with mpv's decoder frame drop on (`hr-seek-framedrop=yes`);
//! - `backward`: mpv's backward playback: the first step back sets `play-direction=backward` (an
//!   exact seek mpv makes itself), then `frame-step` moves back; a step forward sets the direction
//!   back first;
//! - `ring`: the frames blik already drew, kept as textures (`--ring N` per tile): a step back or
//!   forward inside the ring shows a kept frame and sends mpv nothing; outside it, `native`'s way.
//!
//! The clips carry their frame number as a barcode in a top band (run.py makes them); each tile's
//! band is read back every window frame, so the numbers are what the window shows. One JSON line
//! per window frame and per barrier goes to `--out`.
//!
//! Spike code, never promoted (CLAUDE.md, SPIKE GATE).
//!
//! usage: blik-clip-stepback-spike --arm ARM [--ring N] [--hwdec MODE] [--opt K=V]... --fps F
//!        --vsize WxH --seek1 S --seek2 S --out FILE CLIP...

mod ffi;

use eframe::egui;
use eframe::glow::{self, HasContext};
use std::ffi::{c_char, c_void, CStr, CString};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
    /// The raw pointer (a method, so a closure captures the whole Send `Handle`).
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
            ffi::mpv_set_property_async(
                self.0,
                0,
                n.as_ptr(),
                ffi::FORMAT_STRING,
                (&mut vp as *mut *const c_char).cast(),
            )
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
        self.get(name)
            .and_then(|s| s.trim().parse::<f64>().ok())
            .map(|f| f as i64)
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

/// A framebuffer with its texture: a core's target, or one kept frame of the ring.
struct Target {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    id: egui::TextureId,
    size: (i32, i32),
}

/// One kept frame of a tile's ring (`--arm ring`): its texture and the frame number its band read.
struct Slot {
    t: Target,
    frame: Option<i64>,
}

/// What a core is waiting for after blik sent it something.
#[derive(Clone, Copy, Debug)]
enum Inflight {
    /// a native step from this frame: done when the position moves
    Step(Option<i64>, Instant),
    /// an exact seek: done when the position is the target
    Seek(Instant),
    /// a `play-direction` change: done at mpv's next playback restart past this count
    Turn(u64, Instant),
}

struct Core {
    h: Handle,
    /// `time-pos` as the event thread last saw it, as f64 bits (NaN: none yet)
    pos: &'static AtomicU64,
    /// mpv's playback restarts so far (a seek's end, a direction change's end)
    restarts: &'static AtomicU64,
    rc: *mut ffi::mpv_render_context,
    wake: &'static Wake,
    target: Option<Target>,
    events: Option<std::thread::JoinHandle<()>>,
    rendered: bool,
    /// the frame blik wants this tile on (None while playing)
    want: Option<i64>,
    inflight: Option<Inflight>,
    /// `backward`: the direction this core plays in now
    back: bool,
    /// `ring`: the kept frames, the next slot to write, and the slot shown instead of the core
    ring: Vec<Slot>,
    ring_next: usize,
    showing: Option<usize>,
    /// the band of the core's own target after its last render
    live: Option<i64>,
}

impl Core {
    /// The frame the core's `time-pos` names (frame k starts at k / fps), or None.
    fn frame(&self, fps: f64) -> Option<i64> {
        let p = f64::from_bits(self.pos.load(Ordering::Acquire));
        p.is_finite().then(|| (p * fps + 0.5).floor() as i64)
    }

    fn ring_slot(&self, frame: i64) -> Option<usize> {
        self.ring.iter().position(|s| s.frame == Some(frame))
    }
}

type ProcFn<'a> = &'a dyn Fn(&CStr) -> *const c_void;

unsafe extern "C" fn get_proc(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `ctx` points at a `ProcFn` that outlives `mpv_render_context_create`
    let f = unsafe { &*(ctx as *const ProcFn<'_>) };
    f(unsafe { CStr::from_ptr(name) }) as *mut c_void
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Arm {
    Native,
    Cache,
    Seek,
    SeekDrop,
    Backward,
    Ring,
    /// `ring` with `seekdrop`'s moves outside the ring (added after the screen set, 2026-11-13:
    /// `ring` sends a neighbour frame to the slow `frame-back-step`)
    RingSeek,
}

impl Arm {
    /// The arms that keep the frames blik drew.
    fn keeps(self) -> bool {
        matches!(self, Arm::Ring | Arm::RingSeek)
    }
}

/// One step of the timeline: what is sent at its start.
#[derive(Clone, Debug)]
enum Op {
    Nop,
    Play,
    /// pause every core, then snap the laggards forward to the furthest tile by native steps
    Pause,
    Seek(f64),
    Step(i32),
}

/// The timeline every run follows (RUN.md): name, op, seconds played (a paused op holds until its
/// barrier is met, then TAIL judged).
fn timeline(seek1: f64, seek2: f64) -> Vec<(String, Op, f64)> {
    let mut t: Vec<(String, Op, f64)> = vec![
        ("paused0".into(), Op::Nop, 0.0),
        ("seek1".into(), Op::Seek(seek1), 0.0),
    ];
    for k in 1..=5 {
        t.push((format!("fwd+{k}"), Op::Step(1), 0.0));
    }
    // 5 back over the frames just stepped, then 3 before the seek's frame (never drawn)
    for k in 1..=8 {
        t.push((format!("back-{k}"), Op::Step(-1), 0.0));
    }
    for k in 1..=3 {
        t.push((format!("fwd2+{k}"), Op::Step(1), 0.0));
    }
    t.push(("seek2".into(), Op::Seek(seek2), 0.0));
    t.push(("play".into(), Op::Play, 1.5));
    t.push(("pause".into(), Op::Pause, 0.0));
    // back over frames just played
    for k in 1..=8 {
        t.push((format!("pback-{k}"), Op::Step(-1), 0.0));
    }
    t
}

/// A paused op's judged time after its barrier, and the barrier's longest wait.
const TAIL: f64 = 0.3;
const BARRIER_MAX: f64 = 8.0;
/// A tile further than this from its target is sent an exact seek, not native steps.
const STEP_MAX: i64 = 30;
/// Something sent whose result has not come after this long is sent again.
const RESEND: Duration = Duration::from_secs(4);

struct Args {
    arm: Arm,
    ring: usize,
    opts: Vec<(String, String)>,
    hwdec: String,
    fps: f64,
    vsize: (f64, f64),
    seek1: f64,
    seek2: f64,
    out: std::path::PathBuf,
    clips: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    /// waiting until every tile shows its target frame
    Barrier,
    /// the barrier met: judged for TAIL seconds
    Tail,
    Playing,
}

struct App {
    gl: Arc<glow::Context>,
    a: Args,
    cores: Vec<Core>,
    t0: Instant,
    out: std::io::BufWriter<std::fs::File>,
    steps: Vec<(String, Op, f64)>,
    /// index into `steps`; None until every core has drawn its first frame
    at: Option<usize>,
    step_t: Instant,
    phase: Phase,
    phase_t: Instant,
    /// a pause's snap waits for the positions to settle before it sets the targets
    snap_at: Option<Instant>,
    frames: u64,
    last_frame: Instant,
    done: bool,
}

/// A core: blik's video options plus the arm's and the run's.
fn core(i: usize, a: &Args) -> Result<Handle, String> {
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
        // clip screens' cores (D-296): a late frame shows late, never skipped
        ("framedrop", "no".into()),
    ];
    match a.arm {
        Arm::Cache | Arm::Backward => {
            opts.push(("cache", "yes".into()));
            opts.push(("demuxer-max-back-bytes", "1GiB".into()));
            opts.push(("demuxer-seekable-cache", "yes".into()));
        }
        Arm::Seek => opts.push(("hr-seek-framedrop", "no".into())),
        Arm::SeekDrop | Arm::RingSeek => opts.push(("hr-seek-framedrop", "yes".into())),
        Arm::Native | Arm::Ring => {}
    }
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
    pos: &'static AtomicU64,
    restarts: &'static AtomicU64,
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
                ffi::EVENT_PLAYBACK_RESTART => {
                    restarts.fetch_add(1, Ordering::AcqRel);
                    ctx.request_repaint();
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
    if !bit(0)? || bit(13)? {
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

/// A texture and framebuffer of `size`, cleared, registered with egui.
fn make_target(gl: &glow::Context, frame: &mut eframe::Frame, size: (i32, i32)) -> Target {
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
        for (k, v) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
        let fbo = gl.create_framebuffer().unwrap();
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(tex),
            0,
        );
        gl.disable(glow::SCISSOR_TEST);
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.bind_texture(glow::TEXTURE_2D, None);
        (tex, fbo)
    };
    let id = frame.register_native_glow_texture(tex);
    Target { fbo, tex, id, size }
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        a: Args,
    ) -> Result<App, Box<dyn std::error::Error + Send + Sync>> {
        let gl = cc
            .gl
            .clone()
            .ok_or("eframe gave no glow context (run on glow)")?;
        let gpa_arc = cc
            .get_proc_address
            .clone()
            .ok_or("eframe gave no get_proc_address")?;
        let gpa: ProcFn<'_> = &*gpa_arc;
        use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
        let wl = match cc.display_handle().map(|d| d.as_raw()) {
            Ok(RawDisplayHandle::Wayland(h)) => h.display.as_ptr(),
            _ => return Err("not a Wayland display".into()),
        };
        let mut cores = Vec::new();
        for i in 0..a.clips.len() {
            let h = core(i, &a)?;
            let mut init = ffi::mpv_opengl_init_params {
                get_proc_address: Some(get_proc),
                get_proc_address_ctx: (&gpa as *const ProcFn<'_>) as *mut c_void,
            };
            let api = CString::new("opengl").unwrap();
            let mut params = [
                ffi::mpv_render_param {
                    type_: ffi::PARAM_API_TYPE,
                    data: api.as_ptr() as *mut c_void,
                },
                ffi::mpv_render_param {
                    type_: ffi::PARAM_WL_DISPLAY,
                    data: wl,
                },
                ffi::mpv_render_param {
                    type_: ffi::PARAM_OPENGL_INIT_PARAMS,
                    data: (&mut init as *mut ffi::mpv_opengl_init_params).cast(),
                },
                ffi::mpv_render_param {
                    type_: ffi::PARAM_INVALID,
                    data: std::ptr::null_mut(),
                },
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
                ffi::mpv_render_context_set_update_callback(
                    rc,
                    Some(on_update),
                    wake as *const Wake as *mut c_void,
                )
            };
            let pos: &'static AtomicU64 = Box::leak(Box::new(AtomicU64::new(f64::NAN.to_bits())));
            let restarts: &'static AtomicU64 = Box::leak(Box::new(AtomicU64::new(0)));
            let name = CString::new("time-pos").unwrap();
            // SAFETY: a live handle, a NUL-terminated name
            unsafe { ffi::mpv_observe_property(h.0, 1, name.as_ptr(), ffi::FORMAT_DOUBLE) };
            let events = event_thread(i, h, cc.egui_ctx.clone(), pos, restarts);
            let r = h.command(&["loadfile", &a.clips[i]]);
            if r < 0 {
                return Err(format!("core {i}: loadfile: {}", err(r)).into());
            }
            cores.push(Core {
                h,
                pos,
                restarts,
                rc,
                wake,
                target: None,
                events: Some(events),
                rendered: false,
                want: None,
                inflight: None,
                back: false,
                ring: Vec::new(),
                ring_next: 0,
                showing: None,
                live: None,
            });
        }
        let out = std::io::BufWriter::new(std::fs::File::create(&a.out)?);
        let steps = timeline(a.seek1, a.seek2);
        Ok(App {
            gl,
            a,
            cores,
            t0: Instant::now(),
            out,
            steps,
            at: None,
            step_t: Instant::now(),
            phase: Phase::Barrier,
            phase_t: Instant::now(),
            snap_at: None,
            frames: 0,
            last_frame: Instant::now(),
            done: false,
        })
    }

    fn line(&mut self, s: String) {
        let _ = writeln!(self.out, "{s}");
    }

    /// `backward`: every core plays forward again (before a seek op or play).
    fn forward_all(&mut self) {
        for c in &mut self.cores {
            if c.back {
                c.back = false;
                c.h.set("play-direction", "forward");
            }
        }
    }

    fn seek_all(&mut self, secs: f64) {
        self.forward_all();
        let f = (secs * self.a.fps + 0.5).floor() as i64;
        let s = format!("{secs}");
        for c in &mut self.cores {
            c.h.set("pause", "yes");
            c.h.send(&["seek", &s, "absolute", "exact"]);
            c.inflight = Some(Inflight::Seek(Instant::now()));
            c.want = Some(f);
            c.showing = None;
        }
        self.phase = Phase::Barrier;
        self.phase_t = Instant::now();
    }

    fn send(&mut self, op: &Op) {
        match *op {
            Op::Nop => {
                let f = self.cores[0].frame(self.a.fps);
                for c in &mut self.cores {
                    c.want = f;
                }
                self.phase = Phase::Barrier;
                self.phase_t = Instant::now();
            }
            Op::Play => {
                self.forward_all();
                for c in &mut self.cores {
                    c.want = None;
                    c.inflight = None;
                    c.showing = None;
                    c.h.set("pause", "no");
                }
                self.phase = Phase::Playing;
                self.phase_t = Instant::now();
            }
            Op::Pause => {
                for c in &self.cores {
                    c.h.set("pause", "yes");
                }
                // the targets are set once the positions settle (the furthest tile's frame)
                self.snap_at = Some(Instant::now() + Duration::from_millis(150));
                for c in &mut self.cores {
                    c.want = None;
                }
                self.phase = Phase::Barrier;
                self.phase_t = Instant::now();
            }
            Op::Seek(t) => self.seek_all(t),
            Op::Step(d) => {
                for c in &mut self.cores {
                    c.want = c.want.map(|w| (w + i64::from(d)).max(0));
                }
                self.phase = Phase::Barrier;
                self.phase_t = Instant::now();
            }
        }
    }

    /// One move of a core toward `want` from `now` (its position), by the arm's way.
    fn move_core(c: &mut Core, arm: Arm, fps: f64, now: i64, want: i64) {
        // the ring arm's frames outside the ring: one native step to a neighbour, else one seek
        let far = if arm == Arm::Ring { 1 } else { STEP_MAX };
        if (want - now).abs() > far {
            let s = format!("{:.6}", want as f64 / fps);
            c.h.send(&["seek", &s, "absolute", "exact"]);
            c.inflight = Some(Inflight::Seek(Instant::now()));
            return;
        }
        let forward = want > now;
        match arm {
            Arm::Native | Arm::Cache | Arm::Ring => {
                c.h.send(&[if forward {
                    "frame-step"
                } else {
                    "frame-back-step"
                }]);
                c.inflight = Some(Inflight::Step(Some(now), Instant::now()));
            }
            Arm::Seek | Arm::SeekDrop | Arm::RingSeek => {
                if forward {
                    c.h.send(&["frame-step"]);
                    c.inflight = Some(Inflight::Step(Some(now), Instant::now()));
                } else {
                    let s = format!("{:.6}", want as f64 / fps);
                    c.h.send(&["seek", &s, "absolute", "exact"]);
                    c.inflight = Some(Inflight::Seek(Instant::now()));
                }
            }
            Arm::Backward => {
                if forward == c.back {
                    // the wrong direction for this move: turn first (mpv seeks exactly to the
                    // current time), the step once that seek has ended
                    c.back = !forward;
                    c.h.set(
                        "play-direction",
                        if c.back { "backward" } else { "forward" },
                    );
                    c.inflight = Some(Inflight::Turn(
                        c.restarts.load(Ordering::Acquire),
                        Instant::now(),
                    ));
                } else {
                    // `frame-step` moves one frame in the play direction (backward: one back)
                    c.h.send(&["frame-step"]);
                    c.inflight = Some(Inflight::Step(Some(now), Instant::now()));
                }
            }
        }
    }

    /// The barrier's driver, once per window frame: each tile not yet showing its target and with
    /// nothing in flight gets one move toward it. True when every tile shows its target (its
    /// band).
    fn drive(&mut self, est: &[Option<i64>], shown: &[Option<i64>]) -> bool {
        if let Some(at) = self.snap_at {
            if Instant::now() < at {
                return false;
            }
            self.snap_at = None;
            let furthest = est.iter().flatten().copied().max();
            for c in &mut self.cores {
                c.want = furthest;
            }
        }
        let (fps, arm) = (self.a.fps, self.a.arm);
        let mut all = true;
        for (k, c) in self.cores.iter_mut().enumerate() {
            let Some(want) = c.want else {
                all = false;
                continue;
            };
            let at = est[k];
            if let Some(inf) = c.inflight {
                let over = match inf {
                    Inflight::Step(from, t) => {
                        (from.is_some() && at != from) || t.elapsed() > RESEND
                    }
                    Inflight::Seek(t) => at == Some(want) || t.elapsed() > RESEND,
                    Inflight::Turn(n, t) => {
                        c.restarts.load(Ordering::Acquire) > n || t.elapsed() > RESEND
                    }
                };
                if over {
                    c.inflight = None;
                }
            }
            if shown.get(k).copied().flatten() == Some(want) {
                continue;
            }
            all = false;
            if arm.keeps() {
                if let Some(s) = c.ring_slot(want) {
                    // a kept frame: shown from the next window frame, mpv not asked
                    c.showing = (c.live != Some(want)).then_some(s);
                    continue;
                }
                if c.showing.take().is_some() && c.live == Some(want) {
                    continue;
                }
            }
            if c.inflight.is_some() {
                continue;
            }
            let Some(now) = at else { continue };
            if now == want {
                continue; // the position is there, the band not yet drawn
            }
            Self::move_core(c, arm, fps, now, want);
        }
        all
    }

    /// Each tile's picture rect inside the framebuffer it shows now (a ring slot or its target).
    fn rects(&self) -> Vec<(glow::Framebuffer, (f64, f64, f64, f64))> {
        let (vw, vh) = self.a.vsize;
        let mut v = Vec::new();
        for c in &self.cores {
            let t = match c.showing {
                Some(s) => Some(&c.ring[s].t),
                None => c.target.as_ref(),
            };
            if let Some(t) = t {
                v.push((t.fbo, fit(t.size.0 as f64, t.size.1 as f64, vw, vh)));
            }
        }
        v
    }

    fn read_band(
        gl: &glow::Context,
        fbo: glow::Framebuffer,
        r: (f64, f64, f64, f64),
    ) -> Option<i64> {
        let (x, y, w, h) = r;
        let row_y = (y + h / 24.0).round() as i32;
        let w_px = w.floor() as i32;
        let mut buf = vec![0u8; (w_px * 4) as usize];
        // SAFETY: a framebuffer of this context; the buffer holds w_px RGBA pixels
        unsafe {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fbo));
            gl.read_pixels(
                x.round() as i32,
                row_y,
                w_px,
                1,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut buf)),
            );
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
        }
        decode(&buf, w_px as usize)
    }

    /// The frame number each tile shows now (its band read back), or None.
    fn shown(&self) -> Vec<Option<i64>> {
        self.rects()
            .into_iter()
            .map(|(fbo, r)| Self::read_band(&self.gl, fbo, r))
            .collect()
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
                "{{\"core\":{i},\"hwdec\":\"{}\",\"drops\":{},\"decoder_drops\":{},\"ring\":{}}}",
                g("hwdec-current"),
                c.h.get_i64("frame-drop-count").unwrap_or(-1),
                c.h.get_i64("decoder-frame-drop-count").unwrap_or(-1),
                c.ring.len(),
            ));
        }
        let ring_bytes: i64 = self
            .cores
            .iter()
            .flat_map(|c| c.ring.iter())
            .map(|s| i64::from(s.t.size.0) * i64::from(s.t.size.1) * 4)
            .sum();
        let secs = self.t0.elapsed().as_secs_f64();
        self.line(format!(
            "{{\"summary\":true,\"window_frames\":{},\"secs\":{secs:.2},\"ring_bytes\":{ring_bytes},\"cores\":[{}]}}",
            self.frames,
            cores.join(",")
        ));
        let _ = self.out.flush();
    }
}

/// The core's target at `size`: a new texture and framebuffer when the size changes (D-305).
fn target<'t>(
    gl: &glow::Context,
    frame: &mut eframe::Frame,
    core: &'t mut Core,
    size: (i32, i32),
) -> &'t Target {
    if core.target.as_ref().is_some_and(|t| t.size != size) {
        let t = core.target.take().unwrap();
        // SAFETY: objects of this context, no longer drawn
        unsafe {
            gl.delete_framebuffer(t.fbo);
            gl.delete_texture(t.tex);
        }
    }
    if core.target.is_none() {
        core.target = Some(make_target(gl, frame, size));
        core.wake.pending.store(true, Ordering::Release);
    }
    core.target.as_ref().unwrap()
}

/// Draw the core's frame every window frame (S29b: libmpv's update flag missed paused frames with
/// several cores); the update is still read so libmpv's state moves on.
fn render(gl: &glow::Context, core: &mut Core, fbo: glow::Framebuffer, size: (i32, i32)) {
    if core.wake.pending.swap(false, Ordering::AcqRel) {
        // SAFETY: a live render context
        let _ = unsafe { ffi::mpv_render_context_update(core.rc) };
    }
    let mut f = ffi::mpv_opengl_fbo {
        fbo: fbo.0.get() as i32,
        w: size.0,
        h: size.1,
        internal_format: 0,
    };
    let (mut flip, mut block): (i32, i32) = (0, 0);
    let mut rp = [
        ffi::mpv_render_param {
            type_: ffi::PARAM_BLOCK_FOR_TARGET_TIME,
            data: (&mut block as *mut i32).cast(),
        },
        ffi::mpv_render_param {
            type_: ffi::PARAM_OPENGL_FBO,
            data: (&mut f as *mut ffi::mpv_opengl_fbo).cast(),
        },
        ffi::mpv_render_param {
            type_: ffi::PARAM_FLIP_Y,
            data: (&mut flip as *mut i32).cast(),
        },
        ffi::mpv_render_param {
            type_: ffi::PARAM_INVALID,
            data: std::ptr::null_mut(),
        },
    ];
    // SAFETY: a live render context, params valid for the call
    let rr = unsafe { ffi::mpv_render_context_render(core.rc, rp.as_mut_ptr()) };
    // SAFETY: back to the window's framebuffer for egui
    unsafe { gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
    if rr >= 0 {
        core.rendered = true;
    }
}

/// `ring`: keep the core's newly drawn frame (its band differs from the newest kept one) by a
/// copy of its target into the next slot.
fn keep(gl: &glow::Context, frame: &mut eframe::Frame, core: &mut Core, cap: usize) {
    let Some(live) = core.live else { return };
    let newest = if core.ring.is_empty() {
        None
    } else {
        core.ring[(core.ring_next + cap - 1) % cap.max(1)].frame
    };
    if core.ring_slot(live).is_some() || newest == Some(live) {
        return;
    }
    let Some(t) = core.target.as_ref() else {
        return;
    };
    let (fbo, size) = (t.fbo, t.size);
    if core.ring.len() < cap {
        let t = make_target(gl, frame, size);
        core.ring.push(Slot { t, frame: None });
    }
    let k = core.ring_next;
    if core.showing == Some(k) {
        return;
    }
    if core.ring[k].t.size != size {
        // a slot made at an earlier tile size (the first window frames): made again at this one;
        // a return here stopped the ring at that slot for good once it wrapped
        let t = make_target(gl, frame, size);
        let old = std::mem::replace(&mut core.ring[k].t, t);
        // SAFETY: objects of this context; the slot is not shown (checked above)
        unsafe {
            gl.delete_framebuffer(old.fbo);
            gl.delete_texture(old.tex);
        }
    }
    // SAFETY: two framebuffers of this context, the same size; egui's scissor would clip a blit
    unsafe {
        gl.disable(glow::SCISSOR_TEST);
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fbo));
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(core.ring[k].t.fbo));
        gl.blit_framebuffer(
            0,
            0,
            size.0,
            size.1,
            0,
            0,
            size.0,
            size.1,
            glow::COLOR_BUFFER_BIT,
            glow::NEAREST,
        );
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, None);
    }
    core.ring[k].frame = Some(live);
    core.ring_next = (k + 1) % cap;
}

fn json_list(v: &[Option<i64>]) -> String {
    let s: Vec<String> = v
        .iter()
        .map(|x| x.map_or("null".into(), |n| n.to_string()))
        .collect();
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
        let (cols, rows) = grid(n);
        let (vw, vh) = self.a.vsize;
        let cap = self.a.ring;
        let ring = self.a.arm.keeps();
        let cell = egui::vec2(full.width() / cols as f32, full.height() / rows as f32);
        for (i, core) in self.cores.iter_mut().enumerate() {
            let r = egui::Rect::from_min_size(
                full.min + egui::vec2((i % cols) as f32 * cell.x, (i / cols) as f32 * cell.y),
                cell,
            );
            let size = (
                (r.width() * ppp).round() as i32,
                (r.height() * ppp).round() as i32,
            );
            // SAFETY: a live render context; this frame's swap
            unsafe { ffi::mpv_render_context_report_swap(core.rc) };
            let fbo = target(&gl, frame, core, size).fbo;
            render(&gl, core, fbo, size);
            let pr = fit(size.0 as f64, size.1 as f64, vw, vh);
            core.live = App::read_band(&gl, fbo, pr);
            if ring && cap > 0 {
                keep(&gl, frame, core, cap);
            }
            let id = match core.showing {
                Some(s) => core.ring[s].t.id,
                None => core.target.as_ref().unwrap().id,
            };
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            painter.image(id, r, uv, egui::Color32::WHITE);
        }
        self.frames += 1;
        let dt = self.last_frame.elapsed().as_secs_f64() * 1000.0;
        self.last_frame = Instant::now();
        let ms = self.t0.elapsed().as_secs_f64() * 1000.0;
        let fps = self.a.fps;
        let est: Vec<Option<i64>> = self.cores.iter().map(|c| c.frame(fps)).collect();
        let shown = self.shown();
        // the start: every core drew a frame, knows its position, and every band reads
        let Some(at) = self.at else {
            let ready = self.cores.iter().all(|c| c.rendered)
                && est.iter().all(Option::is_some)
                && shown.iter().all(Option::is_some);
            if ready {
                self.at = Some(0);
                self.step_t = Instant::now();
                let op = self.steps[0].1.clone();
                self.send(&op);
                self.line(format!("{{\"t\":{ms:.1},\"start\":true}}"));
            } else if self.t0.elapsed() > Duration::from_secs(30) {
                self.line(format!(
                    "{{\"t\":{ms:.1},\"error\":\"not ready in 30 s\",\"est\":{}}}",
                    json_list(&est)
                ));
                self.summary();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint_after(Duration::from_millis(5));
            return;
        };
        let (name, _, play_secs) = self.steps[at].clone();
        if self.phase == Phase::Barrier {
            let met = self.drive(&est, &shown);
            let waited = self.phase_t.elapsed().as_secs_f64();
            if met || waited > BARRIER_MAX {
                let ring_shown: Vec<bool> =
                    self.cores.iter().map(|c| c.showing.is_some()).collect();
                // each tile's kept frames: [count, lowest, highest] (-1 when none)
                let kept: Vec<String> = self
                    .cores
                    .iter()
                    .map(|c| {
                        let f: Vec<i64> = c.ring.iter().filter_map(|s| s.frame).collect();
                        let lo = f.iter().min().copied().unwrap_or(-1);
                        let hi = f.iter().max().copied().unwrap_or(-1);
                        format!("[{},{lo},{hi}]", f.len())
                    })
                    .collect();
                self.line(format!(
                    "{{\"barrier\":\"{name}\",\"ms\":{:.1},\"met\":{met},\"shown\":{},\"est\":{},\"from_ring\":{ring_shown:?},\"kept\":[{}]}}",
                    waited * 1000.0,
                    json_list(&shown),
                    json_list(&est),
                    kept.join(",")
                ));
                self.phase = Phase::Tail;
                self.phase_t = Instant::now();
            }
        }
        let in_step = self.step_t.elapsed().as_secs_f64();
        self.line(format!(
            "{{\"t\":{ms:.1},\"dt\":{dt:.2},\"op\":\"{name}\",\"in\":{in_step:.3},\"phase\":\"{:?}\",\"shown\":{},\"est\":{}}}",
            self.phase,
            json_list(&shown),
            json_list(&est)
        ));
        let next = match self.phase {
            Phase::Tail => self.phase_t.elapsed().as_secs_f64() >= TAIL,
            Phase::Playing => self.phase_t.elapsed().as_secs_f64() >= play_secs,
            Phase::Barrier => false,
        };
        if next {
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
        arm: Arm::Native,
        ring: 60,
        opts: Vec::new(),
        hwdec: "auto-safe".into(),
        fps: 0.0,
        vsize: (0.0, 0.0),
        seek1: -1.0,
        seek2: -1.0,
        out: std::path::PathBuf::new(),
        clips: Vec::new(),
    };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        let mut val = || it.next().ok_or(format!("{x} needs a value"));
        let num = |v: String, k: &str| v.parse::<f64>().map_err(|e| format!("{k}: {e}"));
        match x.as_str() {
            "--arm" => {
                a.arm = match val()?.as_str() {
                    "native" => Arm::Native,
                    "cache" => Arm::Cache,
                    "seek" => Arm::Seek,
                    "seekdrop" => Arm::SeekDrop,
                    "backward" => Arm::Backward,
                    "ring" => Arm::Ring,
                    "ringseek" => Arm::RingSeek,
                    o => {
                        return Err(format!(
                            "--arm {o}: native|cache|seek|seekdrop|backward|ring|ringseek"
                        ))
                    }
                }
            }
            "--ring" => a.ring = val()?.parse().map_err(|e| format!("--ring: {e}"))?,
            "--opt" => {
                let v = val()?;
                let (k, x) = v.split_once('=').ok_or("--opt K=V")?;
                a.opts.push((k.to_string(), x.to_string()));
            }
            "--hwdec" => a.hwdec = val()?,
            "--fps" => a.fps = num(val()?, "--fps")?,
            "--seek1" => a.seek1 = num(val()?, "--seek1")?,
            "--seek2" => a.seek2 = num(val()?, "--seek2")?,
            "--vsize" => {
                let v = val()?;
                let (w, h) = v.split_once('x').ok_or("--vsize WxH")?;
                a.vsize = (
                    w.parse().map_err(|_| "--vsize W")?,
                    h.parse().map_err(|_| "--vsize H")?,
                );
            }
            "--out" => a.out = val()?.into(),
            o if o.starts_with("--") => return Err(format!("unknown option {o}")),
            _ => a.clips.push(x),
        }
    }
    if a.clips.is_empty()
        || a.fps <= 0.0
        || a.vsize.0 <= 0.0
        || a.seek1 < 0.0
        || a.seek2 < 0.0
        || a.out.as_os_str().is_empty()
    {
        return Err("usage: blik-clip-stepback-spike --arm ARM [--ring N] [--hwdec MODE] [--opt K=V]... --fps F --vsize WxH --seek1 S --seek2 S --out FILE CLIP...".into());
    }
    Ok(a)
}

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let a = parse()?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_fullscreen(true)
            .with_app_id("blik-clip-stepback-spike")
            .with_title("blik-clip-stepback-spike"),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "blik-clip-stepback-spike",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, a)?) as Box<dyn eframe::App>)),
    )
    .map_err(|e| e.to_string().into())
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }

    #[test]
    fn the_timeline_steps_back_past_the_seek() {
        let t = timeline(5.8, 2.6);
        let backs = t.iter().filter(|s| matches!(s.1, Op::Step(-1))).count();
        let fwds = t.iter().filter(|s| matches!(s.1, Op::Step(1))).count();
        assert_eq!((backs, fwds), (16, 8));
    }
}
