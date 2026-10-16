//! Videos inside blik's window through libmpv, the core of the mpv program (T-116, D-164, D-179,
//! D-180). Spike S22 measured the bridge; this is written fresh from its findings (the SPIKE GATE).
//!
//! One mpv core per session, made on the first video, so a still picture's start never loads it.
//! libmpv draws each frame with OpenGL into a framebuffer whose texture egui shows: it needs eframe's
//! glow renderer (`[perf] renderer = "glow"`). Keys and the mouse are handed to mpv's own input system
//! by mpv's key names, so mpv's default bindings, its on-screen controller (OSC) and the input.conf /
//! scripts in blik's mpv folder act on the video as in the mpv program (D-180).
//!
//! What S22 found and this relies on:
//! - VA-API needs the Wayland display (`MPV_RENDER_PARAM_WL_DISPLAY`), or mpv decodes on the CPU;
//! - the render call waits for the frame's display time unless told not to
//!   (`BLOCK_FOR_TARGET_TIME` 0), which would block the window thread ~16 ms a frame;
//! - with FLIP_Y 0 the framebuffer holds the top row first, drawn as is;
//! - a profile applied after `mpv_initialize` sets its `scripts-append` but loads nothing: the
//!   scripts it added are loaded with `load-script` (the list is `:` separated).

#![allow(non_camel_case_types)]

use eframe::egui;
use eframe::glow::{self, HasContext};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The libmpv calls blik makes, from /usr/include/mpv/{client,render,render_gl}.h (mpv 0.41,
/// libmpv.so.2; D-182).
mod ffi {
    use std::ffi::{c_char, c_double, c_int, c_void};

    #[repr(C)]
    pub struct mpv_handle {
        _p: [u8; 0],
    }
    #[repr(C)]
    pub struct mpv_render_context {
        _p: [u8; 0],
    }
    #[repr(C)]
    pub struct mpv_render_param {
        pub type_: c_int,
        pub data: *mut c_void,
    }
    #[repr(C)]
    pub struct mpv_event {
        pub event_id: c_int,
        pub error: c_int,
        pub reply_userdata: u64,
        pub data: *mut c_void,
    }
    #[repr(C)]
    pub struct mpv_opengl_init_params {
        pub get_proc_address:
            Option<unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void>,
        pub get_proc_address_ctx: *mut c_void,
    }
    #[repr(C)]
    pub struct mpv_opengl_fbo {
        pub fbo: c_int,
        pub w: c_int,
        pub h: c_int,
        pub internal_format: c_int,
    }

    /// mpv_node (client.h): a property in its own type; the union read by `format`.
    #[cfg(feature = "ipc")]
    #[repr(C)]
    pub union NodeU {
        pub string: *mut c_char,
        pub flag: c_int,
        pub int64: i64,
        pub double: c_double,
        pub list: *mut NodeList,
    }
    #[cfg(feature = "ipc")]
    #[repr(C)]
    pub struct Node {
        pub u: NodeU,
        pub format: c_int,
    }
    #[cfg(feature = "ipc")]
    #[repr(C)]
    pub struct NodeList {
        pub num: c_int,
        pub values: *mut Node,
        pub keys: *mut *mut c_char,
    }
    #[cfg(feature = "ipc")]
    pub const FORMAT_STRING: c_int = 1;
    #[cfg(feature = "ipc")]
    pub const FORMAT_FLAG: c_int = 3;
    #[cfg(feature = "ipc")]
    pub const FORMAT_INT64: c_int = 4;
    #[cfg(feature = "ipc")]
    pub const FORMAT_DOUBLE: c_int = 5;
    #[cfg(feature = "ipc")]
    pub const FORMAT_NODE: c_int = 6;
    #[cfg(feature = "ipc")]
    pub const FORMAT_NODE_ARRAY: c_int = 7;
    #[cfg(feature = "ipc")]
    pub const FORMAT_NODE_MAP: c_int = 8;

    pub const PARAM_INVALID: c_int = 0;
    pub const PARAM_API_TYPE: c_int = 1;
    pub const PARAM_OPENGL_INIT_PARAMS: c_int = 2;
    pub const PARAM_OPENGL_FBO: c_int = 3;
    pub const PARAM_FLIP_Y: c_int = 4;
    pub const PARAM_WL_DISPLAY: c_int = 9;
    pub const PARAM_BLOCK_FOR_TARGET_TIME: c_int = 12;
    pub const UPDATE_FRAME: u64 = 1;
    pub const EVENT_NONE: c_int = 0;
    pub const EVENT_SHUTDOWN: c_int = 1;

    #[link(name = "mpv")]
    extern "C" {
        pub fn mpv_create() -> *mut mpv_handle;
        pub fn mpv_initialize(ctx: *mut mpv_handle) -> c_int;
        pub fn mpv_terminate_destroy(ctx: *mut mpv_handle);
        pub fn mpv_set_option_string(
            ctx: *mut mpv_handle,
            name: *const c_char,
            data: *const c_char,
        ) -> c_int;
        #[cfg(feature = "ipc")]
        pub fn mpv_get_property(
            ctx: *mut mpv_handle,
            name: *const c_char,
            format: c_int,
            data: *mut c_void,
        ) -> c_int;
        #[cfg(feature = "ipc")]
        pub fn mpv_free_node_contents(node: *mut Node);
        #[cfg(feature = "ipc")]
        pub fn mpv_set_property_string(
            ctx: *mut mpv_handle,
            name: *const c_char,
            data: *const c_char,
        ) -> c_int;
        pub fn mpv_command(ctx: *mut mpv_handle, args: *mut *const c_char) -> c_int;
        pub fn mpv_get_property_string(ctx: *mut mpv_handle, name: *const c_char) -> *mut c_char;
        pub fn mpv_free(data: *mut c_void);
        pub fn mpv_wait_event(ctx: *mut mpv_handle, timeout: c_double) -> *mut mpv_event;
        pub fn mpv_error_string(error: c_int) -> *const c_char;
        pub fn mpv_render_context_create(
            res: *mut *mut mpv_render_context,
            mpv: *mut mpv_handle,
            params: *mut mpv_render_param,
        ) -> c_int;
        pub fn mpv_render_context_set_update_callback(
            ctx: *mut mpv_render_context,
            callback: Option<unsafe extern "C" fn(*mut c_void)>,
            callback_ctx: *mut c_void,
        );
        pub fn mpv_render_context_update(ctx: *mut mpv_render_context) -> u64;
        pub fn mpv_render_context_render(
            ctx: *mut mpv_render_context,
            params: *mut mpv_render_param,
        ) -> c_int;
        pub fn mpv_render_context_report_swap(ctx: *mut mpv_render_context);
        pub fn mpv_render_context_free(ctx: *mut mpv_render_context);
    }
}

/// libmpv's error text for a negative return code (the IPC passes it on).
#[cfg(feature = "ipc")]
pub fn error_text(code: c_int) -> String {
    err(code)
}

/// libmpv's error text for a negative return code.
fn err(code: c_int) -> String {
    // SAFETY: mpv_error_string returns a static string for any code
    unsafe { CStr::from_ptr(ffi::mpv_error_string(code)) }
        .to_string_lossy()
        .into_owned()
}

/// What eframe hands over at start that the core needs later, when the first video comes.
pub struct GlSetup {
    pub gl: Arc<glow::Context>,
    pub get_proc_address: Arc<dyn Fn(&CStr) -> *const c_void + Send + Sync>,
    /// The window's `wl_display`, as an address (VA-API builds its display from it).
    pub wl_display: usize,
}

/// Where the mpv config comes from (D-180): blik's own folder by default, or a controller's
/// (`--mpv-config DIR --mpv-profile NAME`, a media library organizer's uosc + thumbfast profile).
#[derive(Debug, Clone, Default)]
pub struct MpvConfig {
    pub dir: Option<PathBuf>,
    pub profile: Option<String>,
}

impl MpvConfig {
    /// blik's own mpv folder: `$XDG_CONFIG_HOME/blik/mpv` (else ~/.config/blik/mpv).
    pub fn default_dir() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("blik").join("mpv"))
    }
}

/// Set by libmpv's update callback (which may not call back into mpv): a frame or a redraw is due.
struct Wake {
    pending: AtomicBool,
    ctx: egui::Context,
}

/// # Safety
/// `data` is the leaked `Wake` given to `mpv_render_context_set_update_callback`; it lives for the
/// process.
unsafe extern "C" fn on_update(data: *mut c_void) {
    let w = unsafe { &*(data as *const Wake) };
    w.pending.store(true, Ordering::Release);
    w.ctx.request_repaint();
}

type ProcFn<'a> = &'a (dyn Fn(&CStr) -> *const c_void + Send + Sync);

unsafe extern "C" fn get_proc(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `ctx` points at the `ProcFn` on `Video::new`'s stack, alive through the create call
    let f = unsafe { &*(ctx as *const ProcFn<'_>) };
    f(unsafe { CStr::from_ptr(name) }) as *mut c_void
}

/// The framebuffer libmpv draws into, the size of the video's area in pixels.
struct Target {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    id: egui::TextureId,
    size: (i32, i32),
}

/// The core's handle, shared with the event thread. libmpv's client calls are thread-safe; only
/// `mpv_wait_event` must stay on one thread (the event thread).
struct Handle(*mut ffi::mpv_handle);
// SAFETY: libmpv's client API may be called from any thread (client.h, "Threading")
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}

/// The mpv core and its OpenGL renderer.
pub struct Video {
    h: Arc<Handle>,
    rc: *mut ffi::mpv_render_context,
    gl: Arc<glow::Context>,
    wake: &'static Wake,
    target: Option<Target>,
    /// mpv shut itself down (its `quit` from a binding or a script): blik quits too.
    shutdown: Arc<AtomicBool>,
    events: Option<std::thread::JoinHandle<()>>,
    /// The file loaded now, if any.
    current: Option<PathBuf>,
    verbose: bool,
}

impl Video {
    /// Start the core: options, config, the renderer on eframe's OpenGL context. Called inside a
    /// frame (the context is current) on the first video.
    pub fn new(
        setup: &GlSetup,
        ctx: &egui::Context,
        cfg: &MpvConfig,
        verbose: bool,
    ) -> Result<Video, String> {
        // SAFETY: plain constructor; null on failure
        let h = unsafe { ffi::mpv_create() };
        if h.is_null() {
            return Err("libmpv: mpv_create failed".into());
        }
        let dir = cfg.dir.clone().or_else(MpvConfig::default_dir);
        let dir_s = dir.as_ref().map(|d| d.to_string_lossy().into_owned());
        let mut opts: Vec<(&str, &str)> = vec![
            ("vo", "libmpv"),
            ("hwdec", "auto-safe"),
            ("keep-open", "yes"),
            ("idle", "yes"),
            ("terminal", "no"),
            // libmpv's embedding profile switches these off; mpv's own controls back on (D-180)
            ("osc", "yes"),
            ("input-default-bindings", "yes"),
        ];
        if let Some(d) = dir_s.as_deref() {
            opts.push(("config-dir", d));
            opts.push(("config", "yes"));
        }
        for (k, v) in opts {
            let (kc, vc) = (CString::new(k).unwrap(), CString::new(v).unwrap());
            // SAFETY: valid handle, NUL-terminated strings
            let r = unsafe { ffi::mpv_set_option_string(h, kc.as_ptr(), vc.as_ptr()) };
            if r < 0 {
                // SAFETY: the handle is ours and not yet shared
                unsafe { ffi::mpv_terminate_destroy(h) };
                return Err(format!("libmpv: option {k}={v}: {}", err(r)));
            }
        }
        // SAFETY: valid handle; reads the config in dir (if any)
        let r = unsafe { ffi::mpv_initialize(h) };
        if r < 0 {
            unsafe { ffi::mpv_terminate_destroy(h) };
            return Err(format!("libmpv: initialize: {}", err(r)));
        }
        let handle = Arc::new(Handle(h));
        let partial = Partial(Arc::clone(&handle));
        if let Some(p) = cfg.profile.as_deref() {
            if let Err(e) = partial.apply_profile(p, verbose) {
                partial.quit_and_destroy();
                return Err(e);
            }
        }
        // The renderer, on eframe's OpenGL context.
        let gpa: ProcFn<'_> = &*setup.get_proc_address;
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
                data: setup.wl_display as *mut c_void,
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
        // SAFETY: valid handle and params; `gpa` outlives the call (libmpv loads its GL functions here)
        let r = unsafe { ffi::mpv_render_context_create(&mut rc, h, params.as_mut_ptr()) };
        if r < 0 {
            partial.quit_and_destroy();
            return Err(format!("libmpv: OpenGL renderer: {}", err(r)));
        }
        let wake: &'static Wake = Box::leak(Box::new(Wake {
            pending: AtomicBool::new(false),
            ctx: ctx.clone(),
        }));
        // SAFETY: `wake` lives for the process
        unsafe {
            ffi::mpv_render_context_set_update_callback(
                rc,
                Some(on_update),
                wake as *const Wake as *mut c_void,
            )
        };
        let shutdown = Arc::new(AtomicBool::new(false));
        let events = {
            let h = Arc::clone(&handle);
            let flag = Arc::clone(&shutdown);
            let ctx = ctx.clone();
            std::thread::Builder::new()
                .name("blik-mpv-events".into())
                .spawn(move || loop {
                    // SAFETY: the only thread that waits on this handle
                    let ev = unsafe { &*ffi::mpv_wait_event(h.0, -1.0) };
                    if ev.event_id == ffi::EVENT_SHUTDOWN {
                        flag.store(true, Ordering::Release);
                        ctx.request_repaint();
                        return;
                    }
                    if ev.event_id != ffi::EVENT_NONE {
                        // a seek, a pause, the end: the OSC and the end-of-file check redraw
                        ctx.request_repaint();
                    }
                })
                .map_err(|e| format!("libmpv: event thread: {e}"))?
        };
        if verbose {
            println!(
                "blik: video core up (config {})",
                dir_s.as_deref().unwrap_or("none")
            );
        }
        Ok(Video {
            h: handle,
            rc,
            gl: Arc::clone(&setup.gl),
            wake,
            target: None,
            shutdown,
            events: Some(events),
            current: None,
            verbose,
        })
    }

    /// Play `path` (replacing what plays); a no-op when it is already loaded.
    pub fn load(&mut self, path: &Path) {
        if self.current.as_deref() == Some(path) {
            return;
        }
        let s = path.to_string_lossy();
        let r = self.command(&["loadfile", &s, "replace"]);
        if self.verbose {
            println!("blik: video load {s} {r}");
        }
        self.current = Some(path.to_path_buf());
        self.wake.pending.store(true, Ordering::Release);
    }

    /// Stop playing (leaving a video for a picture); the core stays for the next video.
    pub fn stop(&mut self) {
        if self.current.take().is_some() {
            self.command(&["stop"]);
        }
    }

    /// mpv shut itself down (its `quit`): blik follows.
    pub fn shut_down(&self) -> bool {
        self.shutdown.load(Ordering::Acquire)
    }

    /// A libmpv command; returns libmpv's code (negative = error).
    pub fn command(&self, args: &[&str]) -> i32 {
        command(self.h.0, args)
    }

    /// A property as a string (`None` when it is unavailable now).
    pub fn get(&self, name: &str) -> Option<String> {
        get(self.h.0, name)
    }

    /// A property in its own type, as mpv's JSON IPC answers it (`None` when it is unavailable
    /// now): numbers stay numbers, strings strings, lists and maps (track-list, metadata) JSON.
    #[cfg(feature = "ipc")]
    pub fn get_json(&self, name: &str) -> Option<serde_json::Value> {
        let n = CString::new(name).ok()?;
        let mut node = std::mem::MaybeUninit::<ffi::Node>::uninit();
        // SAFETY: valid handle; libmpv fills the node on success and we free it once below
        let r = unsafe {
            ffi::mpv_get_property(
                self.h.0,
                n.as_ptr(),
                ffi::FORMAT_NODE,
                node.as_mut_ptr().cast(),
            )
        };
        if r < 0 {
            return None;
        }
        // SAFETY: filled by libmpv above (r >= 0)
        let mut node = unsafe { node.assume_init() };
        // SAFETY: a node libmpv made, read before it is freed
        let v = unsafe { node_json(&node) };
        // SAFETY: freed once, by the library that made it
        unsafe { ffi::mpv_free_node_contents(&mut node) };
        Some(v)
    }

    /// Set a property from its string form; libmpv's code.
    #[cfg(feature = "ipc")]
    pub fn set(&self, name: &str, value: &str) -> i32 {
        let (Ok(n), Ok(v)) = (CString::new(name), CString::new(value)) else {
            return INVALID_PARAMETER;
        };
        // SAFETY: valid handle, NUL-terminated strings
        unsafe { ffi::mpv_set_property_string(self.h.0, n.as_ptr(), v.as_ptr()) }
    }

    /// The video sits on its last frame (keep-open): Right moves on to the next file (D-180).
    pub fn at_end(&self) -> bool {
        self.get("eof-reached").as_deref() == Some("yes")
    }

    /// Hand a key to mpv by its input.conf name (`keypress`): its bindings act on it.
    pub fn key(&self, name: &str) {
        let r = self.command(&["keypress", name]);
        if self.verbose {
            println!("blik: video key {name} {r}");
        }
    }

    /// The pointer moved to (x, y) in the video area's pixels (mpv's OSD coordinates).
    pub fn mouse_move(&self, x: i32, y: i32) {
        self.command(&["mouse", &x.to_string(), &y.to_string()]);
    }

    /// A mouse button (MBTN_LEFT, MBTN_RIGHT ...) went down or up.
    pub fn button(&self, name: &str, down: bool) {
        let r = self.command(&[if down { "keydown" } else { "keyup" }, name]);
        if self.verbose {
            println!(
                "blik: video mouse {name} {} {r}",
                if down { "down" } else { "up" }
            );
        }
    }

    /// Draw the current frame into the framebuffer when libmpv has one, at `size` pixels, and return
    /// the texture egui shows. Called once per frame while a video is on screen, inside eframe's
    /// frame (its OpenGL context is current).
    pub fn frame(&mut self, frame: &mut eframe::Frame, size: (i32, i32)) -> egui::TextureId {
        // SAFETY: valid render context; tells libmpv a frame was presented (its timing)
        unsafe { ffi::mpv_render_context_report_swap(self.rc) };
        let (fbo, id) = {
            let t = self.target(frame, size);
            (t.fbo, t.id)
        };
        if self.wake.pending.swap(false, Ordering::AcqRel) {
            // SAFETY: valid render context
            let flags = unsafe { ffi::mpv_render_context_update(self.rc) };
            if flags & ffi::UPDATE_FRAME != 0 {
                let mut f = ffi::mpv_opengl_fbo {
                    fbo: fbo.0.get() as c_int,
                    w: size.0,
                    h: size.1,
                    internal_format: 0,
                };
                let mut flip: c_int = 0;
                // never wait for the frame's display time on the window thread (S22)
                let mut block: c_int = 0;
                let mut rp = [
                    ffi::mpv_render_param {
                        type_: ffi::PARAM_BLOCK_FOR_TARGET_TIME,
                        data: (&mut block as *mut c_int).cast(),
                    },
                    ffi::mpv_render_param {
                        type_: ffi::PARAM_OPENGL_FBO,
                        data: (&mut f as *mut ffi::mpv_opengl_fbo).cast(),
                    },
                    ffi::mpv_render_param {
                        type_: ffi::PARAM_FLIP_Y,
                        data: (&mut flip as *mut c_int).cast(),
                    },
                    ffi::mpv_render_param {
                        type_: ffi::PARAM_INVALID,
                        data: std::ptr::null_mut(),
                    },
                ];
                // SAFETY: valid render context, params alive through the call
                let r = unsafe { ffi::mpv_render_context_render(self.rc, rp.as_mut_ptr()) };
                // SAFETY: back to eframe's own framebuffer
                unsafe { self.gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
                if r < 0 {
                    eprintln!("blik: video render: {}", err(r));
                }
            }
        }
        id
    }

    fn target(&mut self, frame: &mut eframe::Frame, size: (i32, i32)) -> &Target {
        let size = (size.0.max(1), size.1.max(1));
        // eframe owns a registered texture and has no call to free one: a new size reallocates the
        // same texture's storage, so the TextureId stays
        if let Some(t) = self.target.as_mut().filter(|t| t.size != size) {
            // SAFETY: our own texture on the current context
            unsafe {
                self.gl.bind_texture(glow::TEXTURE_2D, Some(t.tex));
                self.gl.tex_image_2d(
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
                self.gl.bind_texture(glow::TEXTURE_2D, None);
            }
            t.size = size;
            self.wake.pending.store(true, Ordering::Release);
        }
        if self.target.is_none() {
            let gl = &self.gl;
            // SAFETY: plain object creation on the current context
            let (tex, fbo) = unsafe {
                let tex = gl.create_texture().expect("a GL texture");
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
                let fbo = gl.create_framebuffer().expect("a GL framebuffer");
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(tex),
                    0,
                );
                gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                gl.bind_texture(glow::TEXTURE_2D, None);
                (tex, fbo)
            };
            let id = frame.register_native_glow_texture(tex);
            self.target = Some(Target { fbo, tex, id, size });
            // a new target: draw the current frame into it at once
            self.wake.pending.store(true, Ordering::Release);
        }
        self.target.as_ref().expect("made above")
    }

    /// Close the core: the renderer first (on the current OpenGL context, eframe's `on_exit`), then
    /// mpv's `quit`, the event thread, the handle.
    pub fn close(&mut self) {
        if !self.rc.is_null() {
            // SAFETY: the render context is ours; freed once
            unsafe { ffi::mpv_render_context_free(self.rc) };
            self.rc = std::ptr::null_mut();
        }
        if let Some(t) = self.target.take() {
            // SAFETY: our own framebuffer; the texture is eframe's since it was registered
            unsafe { self.gl.delete_framebuffer(t.fbo) };
        }
        if let Some(ev) = self.events.take() {
            if !self.shut_down() {
                self.command(&["quit"]);
            }
            let _ = ev.join();
            // SAFETY: the event thread is gone; nothing else uses the handle
            unsafe { ffi::mpv_terminate_destroy(self.h.0) };
        }
    }
}

/// A core between `mpv_initialize` and the end of `Video::new`: its profile, and its cleanup when a
/// later step fails.
struct Partial(Arc<Handle>);

impl Partial {
    /// `apply-profile NAME`, then load the scripts the profile appended (mpv loads scripts at start
    /// only).
    fn apply_profile(&self, name: &str, verbose: bool) -> Result<(), String> {
        let before = get(self.0 .0, "scripts").unwrap_or_default();
        let r = command(self.0 .0, &["apply-profile", name]);
        if r < 0 {
            return Err(format!("libmpv: profile {name}: {}", err(r)));
        }
        let after = get(self.0 .0, "scripts").unwrap_or_default();
        for path in new_scripts(&before, &after) {
            let r = command(self.0 .0, &["load-script", path]);
            if verbose {
                println!("blik: video profile {name} script {path} {r}");
            }
        }
        Ok(())
    }

    fn quit_and_destroy(&self) {
        // SAFETY: no event thread exists yet; the handle is destroyed once
        unsafe { ffi::mpv_terminate_destroy(self.0 .0) };
    }
}

/// The entries of mpv's `scripts` path list (`:` between entries) that `after` adds to `before`.
fn new_scripts<'a>(before: &str, after: &'a str) -> Vec<&'a str> {
    let had: Vec<&str> = before.split(':').filter(|x| !x.is_empty()).collect();
    after
        .split(':')
        .filter(|x| !x.is_empty() && !had.contains(x))
        .collect()
}

/// libmpv's MPV_ERROR_INVALID_PARAMETER: a word with a NUL in it (from the IPC socket) never reaches
/// libmpv.
const INVALID_PARAMETER: c_int = -4;

fn command(h: *mut ffi::mpv_handle, args: &[&str]) -> i32 {
    let Ok(owned) = args
        .iter()
        .map(|a| CString::new(*a))
        .collect::<Result<Vec<CString>, _>>()
    else {
        return INVALID_PARAMETER;
    };
    let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    // SAFETY: valid handle; a NULL-terminated array of NUL-terminated strings alive through the call
    unsafe { ffi::mpv_command(h, ptrs.as_mut_ptr()) }
}

fn get(h: *mut ffi::mpv_handle, name: &str) -> Option<String> {
    let n = CString::new(name).ok()?;
    // SAFETY: valid handle; the returned string is ours to free
    let p = unsafe { ffi::mpv_get_property_string(h, n.as_ptr()) };
    if p.is_null() {
        return None;
    }
    let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    unsafe { ffi::mpv_free(p.cast()) };
    Some(s)
}

/// An mpv_node as JSON, the way mpv's own IPC writes it.
///
/// # Safety
/// `node` is a node libmpv returned and has not freed yet.
#[cfg(feature = "ipc")]
unsafe fn node_json(node: &ffi::Node) -> serde_json::Value {
    use serde_json::Value;
    let text = |p: *const c_char| {
        if p.is_null() {
            String::new()
        } else {
            // SAFETY: a NUL-terminated string inside the node
            unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
        }
    };
    // SAFETY: each union field is read only under its format
    unsafe {
        match node.format {
            ffi::FORMAT_STRING => Value::String(text(node.u.string)),
            ffi::FORMAT_FLAG => Value::Bool(node.u.flag != 0),
            ffi::FORMAT_INT64 => Value::from(node.u.int64),
            ffi::FORMAT_DOUBLE => {
                serde_json::Number::from_f64(node.u.double).map_or(Value::Null, Value::Number)
            }
            ffi::FORMAT_NODE_ARRAY | ffi::FORMAT_NODE_MAP if !node.u.list.is_null() => {
                let list = &*node.u.list;
                let n = usize::try_from(list.num).unwrap_or(0);
                let values = if n == 0 || list.values.is_null() {
                    &[][..]
                } else {
                    std::slice::from_raw_parts(list.values, n)
                };
                if node.format == ffi::FORMAT_NODE_ARRAY {
                    Value::Array(values.iter().map(|v| node_json(v)).collect())
                } else {
                    let keys = if n == 0 || list.keys.is_null() {
                        &[][..]
                    } else {
                        std::slice::from_raw_parts(list.keys, n)
                    };
                    Value::Object(
                        keys.iter()
                            .zip(values)
                            .map(|(k, v)| (text(*k), node_json(v)))
                            .collect(),
                    )
                }
            }
            _ => Value::Null,
        }
    }
}

/// mpv's name for an egui pointer button.
pub fn button_name(b: egui::PointerButton) -> &'static str {
    match b {
        egui::PointerButton::Primary => "MBTN_LEFT",
        egui::PointerButton::Secondary => "MBTN_RIGHT",
        egui::PointerButton::Middle => "MBTN_MID",
        egui::PointerButton::Extra1 => "MBTN_BACK",
        egui::PointerButton::Extra2 => "MBTN_FORWARD",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_loads_only_the_scripts_it_added() {
        assert_eq!(
            new_scripts("", "/a/x.lua:/b/uosc"),
            vec!["/a/x.lua", "/b/uosc"]
        );
        assert_eq!(new_scripts("/a/x.lua", "/a/x.lua:/b/uosc"), vec!["/b/uosc"]);
        assert!(new_scripts("/a/x.lua", "/a/x.lua").is_empty());
    }

    #[test]
    fn blik_mpv_folder_sits_under_its_config() {
        let d = MpvConfig::default_dir().expect("HOME or XDG_CONFIG_HOME in tests");
        assert!(d.ends_with("blik/mpv"), "{}", d.display());
    }

    #[cfg(feature = "ipc")]
    #[test]
    fn nodes_come_back_in_mpv_ipc_json() {
        // a hand-built node, the shape of track-list: [{"id": 1, "title": "2001", "default": true,
        // "fps": 59.94}] (a title of digits stays a string)
        let mut keys: Vec<CString> = ["id", "title", "default", "fps"]
            .iter()
            .map(|k| CString::new(*k).unwrap())
            .collect();
        let title = CString::new("2001").unwrap();
        let mut values = [
            ffi::Node {
                u: ffi::NodeU { int64: 1 },
                format: ffi::FORMAT_INT64,
            },
            ffi::Node {
                u: ffi::NodeU {
                    string: title.as_ptr().cast_mut(),
                },
                format: ffi::FORMAT_STRING,
            },
            ffi::Node {
                u: ffi::NodeU { flag: 1 },
                format: ffi::FORMAT_FLAG,
            },
            ffi::Node {
                u: ffi::NodeU { double: 59.94 },
                format: ffi::FORMAT_DOUBLE,
            },
        ];
        let mut key_ptrs: Vec<*mut c_char> =
            keys.iter_mut().map(|k| k.as_ptr().cast_mut()).collect();
        let mut map = ffi::NodeList {
            num: 4,
            values: values.as_mut_ptr(),
            keys: key_ptrs.as_mut_ptr(),
        };
        let mut items = [ffi::Node {
            u: ffi::NodeU { list: &mut map },
            format: ffi::FORMAT_NODE_MAP,
        }];
        let mut array = ffi::NodeList {
            num: 1,
            values: items.as_mut_ptr(),
            keys: std::ptr::null_mut(),
        };
        let top = ffi::Node {
            u: ffi::NodeU { list: &mut array },
            format: ffi::FORMAT_NODE_ARRAY,
        };
        // SAFETY: every pointer above lives to the end of the test
        let v = unsafe { node_json(&top) };
        assert_eq!(
            v,
            serde_json::json!([{"id": 1, "title": "2001", "default": true, "fps": 59.94}])
        );
    }

    #[test]
    fn a_word_with_a_nul_is_refused_before_libmpv() {
        // the handle is never touched: the null pointer would crash libmpv
        assert_eq!(
            command(std::ptr::null_mut(), &["seek", "1\0"]),
            INVALID_PARAMETER
        );
    }
}
