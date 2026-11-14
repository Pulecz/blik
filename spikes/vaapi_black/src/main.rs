//! Spike S34 (T-286): T-285's black outside blik.
//!
//! Started from S28's source (spikes/collage_video_cells, spike to spike; nothing here goes into
//! crates/). One eframe glow window; each cell is its own libmpv core with a render context and a
//! framebuffer, set up as blik's collage cells are (crates/blik/src/video.rs `Video::new`,
//! collage_video.rs: `hwdec=auto-safe`, `gpu-hwdec-interop=vaapi`, `keep-open=yes`, `osc=yes`,
//! `loop-file=inf`, muted). A steps file replays an open / close order:
//!
//! ```text
//! step
//! open 2 /path/v1.mkv 684 456
//! close 9
//! size 3 733 412
//! ```
//!
//! A step's cores open after its closes; a cell closes as blik's (`force-window=no`, `vid=no`, the
//! render context freed, its texture shrunk to one pixel, `quit`, the handle destroyed). The next
//! step starts once every core the step opened has drawn its first frame and been read 1 s later:
//! - `spike: fbo STEP CELL W H L0 L1 L2`: the framebuffer's lit share at 1/4, 1/2, 3/4 of its height
//!   (blik's `read_lit`: every 4th pixel, any channel over 12);
//! - `spike: decoder STEP CELL HWDEC W H L0 L1 L2`: the same three rows of the decoder's own frame,
//!   `screenshot-raw video` (no GL interop), read on a thread of its own;
//! - `spike: no-first-frame STEP CELL` when 10 s pass without one.
//!
//! Spike code, never promoted (CLAUDE.md, SPIKE GATE).
//!
//! Arm E (T-287): `--upload WxH` puts a texture of that size in, in the frame of every step that opens
//! cores, before the cells render (blik's hidden current picture in a page turn's frames, journal 0336);
//! `--upload-how` picks the path: `egui` (`load_texture`, the step before's freed, as blik's
//! `texture_of`), `raw` (glow: `UNPACK_ALIGNMENT 1`, `tex_image_2d`, the previous deleted), `unpack`
//! (only the unpack state) or `delete` (only the delete of a 1x1 texture made the frame before). Each
//! prints `spike: upload STEP W H HOW`. Arm F: `--upload-frames N` repeats it in each of the N frames from
//! the open frame on (blik's upload comes once its picture is decoded, a frame or more after the opens,
//! while the new cores' decoders start).
//!
//! usage: blik-vaapi-black-spike --steps FILE [--hwdec auto-safe|vaapi-copy|no] [--no-wl] [--log-dir DIR]
//!        [--upload WxH] [--upload-how egui|raw|unpack|delete] [--upload-frames N]

mod ffi;

use eframe::egui;
use eframe::glow::{self, HasContext};
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// When a core's picture is read after its first frame (blik's first lit sample, T-221).
const SAMPLE_AFTER: Duration = Duration::from_secs(1);
/// How long a step waits for a core's first frame before it goes on without it.
const FIRST_FRAME_WAIT: Duration = Duration::from_secs(10);

fn err(code: i32) -> String {
    // SAFETY: libmpv returns a static string for any code
    unsafe { CStr::from_ptr(ffi::mpv_error_string(code)) }
        .to_string_lossy()
        .into_owned()
}

/// blik's `lit_share`: every 4th pixel of a row of 4-byte pixels, lit when any of its first three
/// channels is over 12.
fn lit_share(row: &[u8]) -> f32 {
    let (mut n, mut lit) = (0u32, 0u32);
    for px in row.chunks_exact(4).step_by(4) {
        n += 1;
        lit += u32::from(px[..3].iter().any(|&c| c > 12));
    }
    if n == 0 {
        0.0
    } else {
        lit as f32 / n as f32
    }
}

fn args_c(args: &[&str]) -> (Vec<CString>, Vec<*const c_char>) {
    let owned: Vec<CString> = args.iter().map(|a| CString::new(*a).unwrap()).collect();
    let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    (owned, ptrs)
}

/// A core's handle, handed to its event and sampler threads (libmpv's client API is thread-safe).
#[derive(Clone, Copy)]
struct Handle(*mut ffi::mpv_handle);
// SAFETY: libmpv allows any thread to call the client API on a handle until it is destroyed; the
// window thread destroys a handle only after its event and sampler threads have ended.
unsafe impl Send for Handle {}

impl Handle {
    fn raw(self) -> *mut ffi::mpv_handle {
        self.0
    }

    fn command(self, args: &[&str]) -> i32 {
        let (_owned, mut ptrs) = args_c(args);
        // SAFETY: a live handle and a NULL-terminated array of NUL-terminated strings
        unsafe { ffi::mpv_command(self.0, ptrs.as_mut_ptr()) }
    }

    fn command_async(self, args: &[&str]) -> i32 {
        let (_owned, mut ptrs) = args_c(args);
        // SAFETY: as `command`; libmpv copies the arguments before it returns
        unsafe { ffi::mpv_command_async(self.0, 0, ptrs.as_mut_ptr()) }
    }

    fn get_string(self, name: &str) -> Option<String> {
        let n = CString::new(name).unwrap();
        // SAFETY: a live handle; the returned string is libmpv's, freed with mpv_free
        let p = unsafe { ffi::mpv_get_property_string(self.0, n.as_ptr()) };
        if p.is_null() {
            return None;
        }
        // SAFETY: a NUL-terminated string from libmpv
        let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        // SAFETY: libmpv's allocation, freed once
        unsafe { ffi::mpv_free(p.cast()) };
        Some(s)
    }

    /// The decoder's current frame (`screenshot-raw video`, bgr0): its size and the lit share of the
    /// rows at 1/4, 1/2 and 3/4 of its height.
    fn decoder_lit(self) -> Result<(i64, i64, [f32; 3]), String> {
        let (_owned, mut ptrs) = args_c(&["screenshot-raw", "video"]);
        // SAFETY: a zeroed node is MPV_FORMAT_NONE, what mpv_command_ret expects to fill
        let mut node: ffi::mpv_node = unsafe { std::mem::zeroed() };
        // SAFETY: a live handle, NULL-terminated args, a node libmpv fills
        let r = unsafe { ffi::mpv_command_ret(self.0, ptrs.as_mut_ptr(), &mut node) };
        if r < 0 {
            return Err(err(r));
        }
        let out = (|| {
            if node.format != ffi::FORMAT_NODE_MAP {
                return Err(format!("node format {}", node.format));
            }
            // SAFETY: a NODE_MAP node's union holds its list
            let list = unsafe { &*node.u.list };
            let (mut w, mut h, mut stride, mut data) = (0i64, 0i64, 0i64, None);
            for k in 0..list.num as usize {
                // SAFETY: `num` keys and values, NUL-terminated keys
                let (key, v) = unsafe {
                    (
                        CStr::from_ptr(*list.keys.add(k))
                            .to_string_lossy()
                            .into_owned(),
                        &*list.values.add(k),
                    )
                };
                // SAFETY: each union field read matches the value's format
                unsafe {
                    match (key.as_str(), v.format) {
                        ("w", ffi::FORMAT_INT64) => w = v.u.int64,
                        ("h", ffi::FORMAT_INT64) => h = v.u.int64,
                        ("stride", ffi::FORMAT_INT64) => stride = v.u.int64,
                        ("data", ffi::FORMAT_BYTE_ARRAY) => {
                            let ba = &*v.u.ba;
                            data = Some(std::slice::from_raw_parts(ba.data as *const u8, ba.size));
                        }
                        _ => {}
                    }
                }
            }
            let data = data.ok_or("no data")?;
            let mut lit = [0.0; 3];
            for (share, y) in lit.iter_mut().zip([h / 4, h / 2, h * 3 / 4]) {
                let start = (y * stride) as usize;
                let end = start + (w * 4) as usize;
                *share = lit_share(data.get(start..end).ok_or("row out of the frame")?);
            }
            Ok((w, h, lit))
        })();
        // SAFETY: the node libmpv filled, freed once
        unsafe { ffi::mpv_free_node_contents(&mut node) };
        out
    }
}

/// What libmpv's update callback touches: a "new frame" flag and the window to wake.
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

type ProcFn<'a> = &'a dyn Fn(&CStr) -> *const c_void;

unsafe extern "C" fn get_proc(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `ctx` points at a `ProcFn` that outlives `mpv_render_context_create`
    let f = unsafe { &*(ctx as *const ProcFn<'_>) };
    f(unsafe { CStr::from_ptr(name) }) as *mut c_void
}

struct Target {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    id: egui::TextureId,
    size: (i32, i32),
}

struct Cell {
    id: usize,
    step: usize,
    h: Handle,
    rc: *mut ffi::mpv_render_context,
    wake: &'static Wake,
    size: (i32, i32),
    target: Option<Target>,
    events: Option<std::thread::JoinHandle<()>>,
    opened: Instant,
    first: Option<Instant>,
    fbo_read: bool,
    sampler: Option<std::thread::JoinHandle<()>>,
    given_up: bool,
}

impl Cell {
    /// This step's samples are in (or its first frame never came).
    fn settled(&self) -> bool {
        self.given_up || (self.fbo_read && self.sampler.as_ref().is_some_and(|s| s.is_finished()))
    }
}

enum Op {
    Open {
        id: usize,
        file: String,
        size: (i32, i32),
    },
    Close {
        id: usize,
    },
    Size {
        id: usize,
        size: (i32, i32),
    },
}

fn parse_steps(text: &str) -> Result<Vec<Vec<Op>>, String> {
    let mut steps: Vec<Vec<Op>> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let w: Vec<&str> = line.split_whitespace().collect();
        let num = |s: &str| {
            s.parse::<i64>()
                .map_err(|e| format!("line {}: {s}: {e}", n + 1))
        };
        match w.as_slice() {
            [] => {}
            [c, ..] if c.starts_with('#') => {}
            ["step"] => steps.push(Vec::new()),
            ["open", id, file, wd, ht] => {
                steps
                    .last_mut()
                    .ok_or("open before a step")?
                    .push(Op::Open {
                        id: num(id)? as usize,
                        file: (*file).to_string(),
                        size: (num(wd)? as i32, num(ht)? as i32),
                    })
            }
            ["close", id] => steps
                .last_mut()
                .ok_or("close before a step")?
                .push(Op::Close {
                    id: num(id)? as usize,
                }),
            ["size", id, wd, ht] => steps
                .last_mut()
                .ok_or("size before a step")?
                .push(Op::Size {
                    id: num(id)? as usize,
                    size: (num(wd)? as i32, num(ht)? as i32),
                }),
            _ => return Err(format!("line {}: {line}", n + 1)),
        }
    }
    Ok(steps)
}

/// Arm E's path for the upload in a step's open frame (T-287).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Upload {
    Egui,
    Raw,
    Unpack,
    Delete,
}

impl Upload {
    fn parse(s: &str) -> Result<Self, String> {
        match s {
            "egui" => Ok(Self::Egui),
            "raw" => Ok(Self::Raw),
            "unpack" => Ok(Self::Unpack),
            "delete" => Ok(Self::Delete),
            _ => Err(format!("--upload-how {s}: egui, raw, unpack or delete")),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Egui => "egui",
            Self::Raw => "raw",
            Self::Unpack => "unpack",
            Self::Delete => "delete",
        }
    }
}

/// A fixed gradient of `w` x `h` RGBA pixels (never one colour, so no driver shortcut for a flat fill).
fn gradient(w: usize, h: usize) -> Vec<u8> {
    let mut p = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            p.extend_from_slice(&[
                (x * 255 / w.max(1)) as u8,
                (y * 255 / h.max(1)) as u8,
                ((x + y) % 256) as u8,
                255,
            ]);
        }
    }
    p
}

fn parse_size(s: &str) -> Result<(usize, usize), String> {
    let (w, h) = s.split_once('x').ok_or(format!("--upload {s}: want WxH"))?;
    let n = |v: &str| v.parse::<usize>().map_err(|e| format!("--upload {s}: {e}"));
    Ok((n(w)?, n(h)?))
}

struct App {
    gl: Arc<glow::Context>,
    get_proc: Arc<dyn Fn(&CStr) -> *const c_void + Send + Sync>,
    wl: *mut c_void,
    hwdec: String,
    log_dir: Option<PathBuf>,
    ctx: egui::Context,
    steps: Vec<Vec<Op>>,
    next: usize,
    cells: Vec<Cell>,
    frames_in_step: u32,
    started: usize,
    t0: Instant,
    /// arm E: the size to put in at each step that opens cores, its path, its pixels
    upload: Option<(usize, usize)>,
    upload_how: Upload,
    /// arm F: frames from the open frame on that each get the upload, and how many are left of the step's
    upload_frames: u32,
    upload_left: u32,
    pixels: Vec<u8>,
    /// the `egui` path's texture: replaced at each upload, so egui frees the one before; held, never read
    #[allow(dead_code)]
    photo: Option<egui::TextureHandle>,
    /// the `raw` and `delete` paths' texture
    raw_tex: Option<glow::Texture>,
}

impl App {
    /// Arm E's upload in the frame of `step`'s opens (T-287).
    fn put_upload(&mut self, step: usize) {
        let Some((w, h)) = self.upload else { return };
        match self.upload_how {
            Upload::Egui => {
                let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &self.pixels);
                self.photo = Some(
                    self.ctx
                        .load_texture("current", img, egui::TextureOptions::LINEAR),
                );
            }
            // SAFETY: plain GL calls on eframe's current context, inside its frame
            Upload::Raw => unsafe {
                let gl = &self.gl;
                let t = gl.create_texture().expect("a texture");
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    w as i32,
                    h as i32,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&self.pixels)),
                );
                gl.bind_texture(glow::TEXTURE_2D, None);
                if let Some(old) = self.raw_tex.replace(t) {
                    gl.delete_texture(old);
                }
            },
            // SAFETY: one GL state call on eframe's current context
            Upload::Unpack => unsafe { self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1) },
            // SAFETY: deletes a texture this program made a frame or more before
            Upload::Delete => unsafe {
                if let Some(old) = self.raw_tex.take() {
                    self.gl.delete_texture(old);
                }
            },
        }
        println!("spike: upload {step} {w} {h} {}", self.upload_how.name());
    }

    /// The `delete` path's 1x1 texture, made in the frame after a step's opens, for the next step's delete.
    fn make_one_pixel(&mut self) {
        if self.upload_how != Upload::Delete || self.upload.is_none() || self.raw_tex.is_some() {
            return;
        }
        // SAFETY: plain GL calls on eframe's current context, inside its frame
        unsafe {
            let gl = &self.gl;
            let t = gl.create_texture().expect("a texture");
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                1,
                1,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&[0, 0, 0, 255])),
            );
            gl.bind_texture(glow::TEXTURE_2D, None);
            self.raw_tex = Some(t);
        }
    }

    fn open(
        &mut self,
        id: usize,
        file: &str,
        size: (i32, i32),
        step: usize,
    ) -> Result<Cell, String> {
        // SAFETY: plain constructor; null on failure
        let h = unsafe { ffi::mpv_create() };
        if h.is_null() {
            return Err("mpv_create failed".into());
        }
        self.started += 1;
        let log = self.log_dir.as_ref().map(|d| {
            d.join(format!("core{}-cell{id}.log", self.started))
                .to_string_lossy()
                .into_owned()
        });
        let name = format!("s34-cell-{id}");
        let mut opts: Vec<(&str, &str)> = vec![
            ("vo", "libmpv"),
            ("hwdec", &self.hwdec),
            ("gpu-hwdec-interop", "vaapi"),
            ("keep-open", "yes"),
            ("idle", "yes"),
            ("terminal", "no"),
            ("osc", "yes"),
            ("input-default-bindings", "yes"),
            ("config", "no"),
            ("audio-client-name", &name),
            ("loop-file", "inf"),
            ("mute", "yes"),
        ];
        if let Some(l) = log.as_deref() {
            opts.push(("log-file", l));
        }
        for (k, v) in opts {
            let (kc, vc) = (CString::new(k).unwrap(), CString::new(v).unwrap());
            // SAFETY: a live handle, NUL-terminated strings
            let r = unsafe { ffi::mpv_set_option_string(h, kc.as_ptr(), vc.as_ptr()) };
            if r < 0 {
                // SAFETY: not yet shared
                unsafe { ffi::mpv_terminate_destroy(h) };
                return Err(format!("cell {id}: option {k}={v}: {}", err(r)));
            }
        }
        // SAFETY: a configured handle
        let r = unsafe { ffi::mpv_initialize(h) };
        if r < 0 {
            // SAFETY: not yet shared
            unsafe { ffi::mpv_terminate_destroy(h) };
            return Err(format!("cell {id}: initialize: {}", err(r)));
        }
        let gpa: ProcFn<'_> = &*self.get_proc;
        let mut init = ffi::mpv_opengl_init_params {
            get_proc_address: Some(get_proc),
            get_proc_address_ctx: (&gpa as *const ProcFn<'_>) as *mut c_void,
        };
        let api = CString::new("opengl").unwrap();
        let mut params = vec![
            ffi::mpv_render_param {
                type_: ffi::PARAM_API_TYPE,
                data: api.as_ptr() as *mut c_void,
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_OPENGL_INIT_PARAMS,
                data: (&mut init as *mut ffi::mpv_opengl_init_params).cast(),
            },
        ];
        if !self.wl.is_null() {
            params.push(ffi::mpv_render_param {
                type_: ffi::PARAM_WL_DISPLAY,
                data: self.wl,
            });
        }
        params.push(ffi::mpv_render_param {
            type_: ffi::PARAM_INVALID,
            data: std::ptr::null_mut(),
        });
        let mut rc: *mut ffi::mpv_render_context = std::ptr::null_mut();
        // SAFETY: an initialized core; libmpv loads its GL functions during this call
        let r = unsafe { ffi::mpv_render_context_create(&mut rc, h, params.as_mut_ptr()) };
        if r < 0 {
            // SAFETY: not yet shared
            unsafe { ffi::mpv_terminate_destroy(h) };
            return Err(format!("cell {id}: render_context_create: {}", err(r)));
        }
        let wake: &'static Wake = Box::leak(Box::new(Wake {
            pending: AtomicBool::new(false),
            ctx: self.ctx.clone(),
        }));
        // SAFETY: a live render context; `wake` lives for the process
        unsafe {
            ffi::mpv_render_context_set_update_callback(
                rc,
                Some(on_update),
                wake as *const Wake as *mut c_void,
            )
        };
        let hd = Handle(h);
        let events = std::thread::Builder::new()
            .name(format!("cell-{id}-events"))
            .spawn(move || loop {
                // SAFETY: the handle lives until this thread has ended (`close` joins it first)
                let ev = unsafe { &*ffi::mpv_wait_event(hd.raw(), 1.0) };
                if ev.event_id == ffi::EVENT_SHUTDOWN {
                    return;
                }
            })
            .expect("event thread");
        let r = hd.command(&["loadfile", file]);
        println!(
            "spike: open {step} {id} core {} loadfile {r} {:.1}",
            self.started,
            self.t0.elapsed().as_secs_f64() * 1000.0
        );
        Ok(Cell {
            id,
            step,
            h: hd,
            rc,
            wake,
            size,
            target: None,
            events: Some(events),
            opened: Instant::now(),
            first: None,
            fbo_read: false,
            sampler: None,
            given_up: false,
        })
    }

    /// blik's close order (video.rs `vo_first`, `close`, `retire`).
    fn close(&self, mut c: Cell) {
        c.h.command_async(&["set", "force-window", "no"]);
        c.h.command_async(&["set", "vid", "no"]);
        // the frames the vo queues meanwhile are taken undrawn, for up to 50 ms
        let until = Instant::now() + Duration::from_millis(50);
        while Instant::now() < until {
            // SAFETY: a live render context
            let flags = unsafe { ffi::mpv_render_context_update(c.rc) };
            if flags & ffi::UPDATE_FRAME != 0 {
                if let Some(t) = &c.target {
                    render(c.rc, t.fbo, t.size);
                    // SAFETY: back to the window's framebuffer
                    unsafe { self.gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
                }
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        // SAFETY: the render context is ours; freed once
        unsafe { ffi::mpv_render_context_free(c.rc) };
        if let Some(t) = c.target.take() {
            // SAFETY: our own objects on the current context
            unsafe {
                self.gl.delete_framebuffer(t.fbo);
                self.gl.bind_texture(glow::TEXTURE_2D, Some(t.tex));
                self.gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    1,
                    1,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                self.gl.bind_texture(glow::TEXTURE_2D, None);
            }
        }
        if let Some(s) = c.sampler.take() {
            let _ = s.join();
        }
        c.h.command(&["quit"]);
        if let Some(e) = c.events.take() {
            let _ = e.join();
        }
        // SAFETY: its render context is freed and its threads have ended
        unsafe { ffi::mpv_terminate_destroy(c.h.raw()) };
        println!(
            "spike: close {} {:.1}",
            c.id,
            self.t0.elapsed().as_secs_f64() * 1000.0
        );
    }

    fn apply(&mut self, step: usize) -> Result<(), String> {
        let ops = std::mem::take(&mut self.steps[step]);
        for op in &ops {
            if let Op::Close { id } = op {
                let k = self
                    .cells
                    .iter()
                    .position(|c| c.id == *id)
                    .ok_or(format!("close {id}: not open"))?;
                let c = self.cells.remove(k);
                self.close(c);
            }
        }
        for op in &ops {
            match op {
                Op::Size { id, size } => {
                    let c = self
                        .cells
                        .iter_mut()
                        .find(|c| c.id == *id)
                        .ok_or(format!("size {id}: not open"))?;
                    c.size = *size;
                }
                Op::Open { id, file, size } => {
                    let c = self.open(*id, file, *size, step)?;
                    self.cells.push(c);
                }
                Op::Close { .. } => {}
            }
        }
        Ok(())
    }

    fn read_fbo(&self, fbo: glow::Framebuffer, (w, h): (i32, i32)) -> [f32; 3] {
        let mut row = vec![0u8; w as usize * 4];
        let mut lit = [0.0; 3];
        for (share, y) in lit.iter_mut().zip([h / 4, h / 2, h * 3 / 4]) {
            // SAFETY: our own framebuffer on the current context; `row` holds one row of RGBA8
            unsafe {
                self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fbo));
                self.gl.read_pixels(
                    0,
                    y,
                    w,
                    1,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut row)),
                );
                self.gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
            }
            *share = lit_share(&row);
        }
        lit
    }
}

fn render(rc: *mut ffi::mpv_render_context, fbo: glow::Framebuffer, size: (i32, i32)) -> i32 {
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
    unsafe { ffi::mpv_render_context_render(rc, rp.as_mut_ptr()) }
}

/// A cell's framebuffer at its size: made new (cleared black) when the size changes, as blik's.
fn target<'t>(gl: &glow::Context, frame: &mut eframe::Frame, cell: &'t mut Cell) -> &'t Target {
    let size = cell.size;
    if cell.target.as_ref().is_some_and(|t| t.size != size) {
        let t = cell.target.take().unwrap();
        // SAFETY: objects of this context, no longer drawn
        unsafe {
            gl.delete_framebuffer(t.fbo);
            gl.delete_texture(t.tex);
        }
    }
    if cell.target.is_none() {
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
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            let fbo = gl.create_framebuffer().unwrap();
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(tex),
                0,
            );
            let scissor = gl.is_enabled(glow::SCISSOR_TEST);
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            if scissor {
                gl.enable(glow::SCISSOR_TEST);
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.bind_texture(glow::TEXTURE_2D, None);
            (tex, fbo)
        };
        let id = frame.register_native_glow_texture(tex);
        cell.target = Some(Target { fbo, tex, id, size });
        cell.wake.pending.store(true, Ordering::Release);
    }
    cell.target.as_ref().unwrap()
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.request_repaint();
        let full = ctx.content_rect();
        let painter = ui.painter().clone();
        painter.rect_filled(full, 0.0, egui::Color32::BLACK);
        // the next step once this one's samples are in (and two frames drawn after a step without
        // a new core)
        self.frames_in_step += 1;
        let settled = self
            .cells
            .iter()
            .filter(|c| c.step + 1 == self.next)
            .all(|c| c.settled());
        if settled && self.frames_in_step >= 2 {
            if self.next == self.steps.len() {
                println!(
                    "spike: done {:.1}",
                    self.t0.elapsed().as_secs_f64() * 1000.0
                );
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                println!(
                    "spike: step {} {:.1}",
                    self.next,
                    self.t0.elapsed().as_secs_f64() * 1000.0
                );
                let opens = self.steps[self.next]
                    .iter()
                    .any(|o| matches!(o, Op::Open { .. }));
                if let Err(e) = self.apply(self.next) {
                    eprintln!("spike: step {}: {e}", self.next);
                    std::process::exit(2);
                }
                // T-287: in the frame of the step's opens, before the cells render (blik's order)
                if opens {
                    self.put_upload(self.next);
                    self.upload_left = self.upload_frames.saturating_sub(1);
                }
                self.next += 1;
                self.frames_in_step = 0;
            }
        } else if self.upload_left > 0 {
            // arm F: the frames after the opens, while the new cores' decoders start
            self.upload_left -= 1;
            self.put_upload(self.next - 1);
        }
        if self.frames_in_step == 1 {
            self.make_one_pixel();
        }
        let gl = Arc::clone(&self.gl);
        let cols = 4usize;
        let cell_w = full.width() / cols as f32;
        let mut reads = Vec::new();
        for (k, cell) in self.cells.iter_mut().enumerate() {
            // SAFETY: a live render context; this frame's swap
            unsafe { ffi::mpv_render_context_report_swap(cell.rc) };
            let (fbo, id, size) = {
                let t = target(&gl, frame, cell);
                (t.fbo, t.id, t.size)
            };
            if cell.wake.pending.swap(false, Ordering::AcqRel) {
                // SAFETY: a live render context
                let flags = unsafe { ffi::mpv_render_context_update(cell.rc) };
                if flags & ffi::UPDATE_FRAME != 0 {
                    let rr = render(cell.rc, fbo, size);
                    // SAFETY: back to the window's framebuffer for egui
                    unsafe { gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
                    if rr < 0 {
                        eprintln!("spike: cell {} render: {}", cell.id, err(rr));
                    } else if cell.first.is_none() {
                        cell.first = Some(Instant::now());
                    }
                }
            }
            if cell.step + 1 == self.next && !cell.given_up {
                match cell.first {
                    None if cell.opened.elapsed() > FIRST_FRAME_WAIT => {
                        println!("spike: no-first-frame {} {}", cell.step, cell.id);
                        cell.given_up = true;
                    }
                    Some(f) if !cell.fbo_read && f.elapsed() >= SAMPLE_AFTER => {
                        cell.fbo_read = true;
                        reads.push((cell.step, cell.id, fbo, size));
                        let (h, step, id) = (cell.h, cell.step, cell.id);
                        cell.sampler = Some(
                            std::thread::Builder::new()
                                .name(format!("cell-{id}-sampler"))
                                .spawn(move || {
                                    let hw = h.get_string("hwdec-current").unwrap_or_else(|| "none".into());
                                    match h.decoder_lit() {
                                        Ok((w, ht, l)) => println!(
                                            "spike: decoder {step} {id} {hw} {w} {ht} {:.2} {:.2} {:.2}",
                                            l[0], l[1], l[2]
                                        ),
                                        Err(e) => println!("spike: decoder {step} {id} {hw} error {e}"),
                                    }
                                })
                                .expect("sampler thread"),
                        );
                    }
                    _ => {}
                }
            }
            let r = egui::Rect::from_min_size(
                full.min
                    + egui::vec2(
                        (k % cols) as f32 * cell_w,
                        (k / cols) as f32 * cell_w * 9.0 / 16.0,
                    ),
                egui::vec2(cell_w, cell_w * 9.0 / 16.0),
            );
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            painter.image(id, r, uv, egui::Color32::WHITE);
        }
        for (step, id, fbo, size) in reads {
            let l = self.read_fbo(fbo, size);
            println!(
                "spike: fbo {step} {id} {} {} {:.2} {:.2} {:.2}",
                size.0, size.1, l[0], l[1], l[2]
            );
        }
    }

    fn on_exit(&mut self, _gl: Option<&glow::Context>) {
        for c in std::mem::take(&mut self.cells) {
            self.close(c);
        }
        if let Some(t) = self.raw_tex.take() {
            // SAFETY: this program's texture, eframe's context still current in on_exit
            unsafe { self.gl.delete_texture(t) };
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut steps_file: Option<PathBuf> = None;
    let mut hwdec = "auto-safe".to_string();
    let mut wl_on = true;
    let mut log_dir: Option<PathBuf> = None;
    let mut upload: Option<(usize, usize)> = None;
    let mut upload_how = Upload::Egui;
    let mut upload_frames: u32 = 1;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--steps" => {
                steps_file = Some(PathBuf::from(args.next().ok_or("--steps needs a file")?))
            }
            "--hwdec" => hwdec = args.next().ok_or("--hwdec needs a value")?,
            "--no-wl" => wl_on = false,
            "--upload" => {
                upload = Some(parse_size(&args.next().ok_or("--upload needs WxH")?)?)
            }
            "--upload-frames" => {
                upload_frames = args
                    .next()
                    .ok_or("--upload-frames needs N")?
                    .parse::<u32>()
                    .map_err(|e| format!("--upload-frames: {e}"))?
                    .max(1)
            }
            "--upload-how" => {
                upload_how = Upload::parse(&args.next().ok_or("--upload-how needs a path")?)?
            }
            "--log-dir" => {
                log_dir = Some(PathBuf::from(
                    args.next().ok_or("--log-dir needs a folder")?,
                ))
            }
            _ => return Err(format!("unknown argument {a}").into()),
        }
    }
    let steps_file = steps_file.ok_or(
        "usage: blik-vaapi-black-spike --steps FILE [--hwdec H] [--no-wl] [--log-dir DIR] [--upload WxH] \
         [--upload-how egui|raw|unpack|delete] [--upload-frames N]",
    )?;
    let steps = parse_steps(&std::fs::read_to_string(&steps_file)?)?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_fullscreen(true)
            .with_app_id("blik-vaapi-black-spike")
            .with_title("blik-vaapi-black-spike"),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "blik-vaapi-black-spike",
        options,
        Box::new(move |cc| {
            let gl = cc
                .gl
                .clone()
                .ok_or("eframe gave no glow context (run on glow)")?;
            let get_proc = cc
                .get_proc_address
                .clone()
                .ok_or("eframe gave no get_proc_address")?;
            use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
            let wl = match cc.display_handle().map(|d| d.as_raw()) {
                Ok(RawDisplayHandle::Wayland(h)) => h.display.as_ptr(),
                _ => return Err("not a Wayland display".into()),
            };
            // SAFETY: a plain GL query on the current context
            let renderer = unsafe { gl.get_parameter_string(glow::RENDERER) };
            // SAFETY: the same, the driver's version string (Mesa's release on both boxes, T-287)
            let version = unsafe { gl.get_parameter_string(glow::VERSION) };
            println!(
                "spike: gl {renderer}, {version}; {} steps, hwdec {hwdec}, wl display {}, upload {}",
                steps.len(),
                if wl_on { "given" } else { "not given" },
                match upload {
                    Some((w, h)) => format!("{w}x{h} {} for {upload_frames} frames", upload_how.name()),
                    None => "none".to_string(),
                }
            );
            Ok(Box::new(App {
                gl,
                get_proc,
                wl: if wl_on { wl } else { std::ptr::null_mut() },
                hwdec,
                log_dir,
                ctx: cc.egui_ctx.clone(),
                steps,
                next: 0,
                cells: Vec::new(),
                frames_in_step: 0,
                started: 0,
                t0: Instant::now(),
                upload,
                upload_how,
                upload_frames,
                upload_left: 0,
                pixels: upload.map(|(w, h)| gradient(w, h)).unwrap_or_default(),
                photo: None,
                raw_tex: None,
            }) as Box<dyn eframe::App>)
        }),
    )
    .map_err(|e| e.to_string().into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn steps_parse_in_order() {
        let s = super::parse_steps("# c\nstep\nopen 2 /a.mkv 10 20\nstep\nclose 2\nsize 3 5 6\n")
            .unwrap();
        assert_eq!(s.len(), 2);
        assert!(matches!(
            s[0][0],
            super::Op::Open {
                id: 2,
                size: (10, 20),
                ..
            }
        ));
        assert!(matches!(
            s[1][1],
            super::Op::Size {
                id: 3,
                size: (5, 6)
            }
        ));
        assert!(super::parse_steps("open 2 /a 1 1\n").is_err());
    }

    #[test]
    fn upload_args_parse() {
        assert_eq!(super::parse_size("1888x1416").unwrap(), (1888, 1416));
        assert!(super::parse_size("1888").is_err());
        assert_eq!(super::Upload::parse("raw").unwrap(), super::Upload::Raw);
        assert!(super::Upload::parse("gl").is_err());
        let g = super::gradient(4, 2);
        assert_eq!(g.len(), 4 * 2 * 4);
        assert_ne!(g[0..4], g[4..8]);
    }

    #[test]
    fn lit_share_reads_every_fourth_pixel() {
        let mut row = Vec::new();
        for k in 0..8 {
            row.extend_from_slice(&if k == 4 {
                [200, 0, 0, 0]
            } else {
                [5, 0, 0, 255]
            });
        }
        assert!((super::lit_share(&row) - 0.5).abs() < 1e-6);
    }
}
