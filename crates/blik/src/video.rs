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
use std::sync::atomic::{
    AtomicBool, AtomicI64, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering,
};
use std::sync::Arc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use blik_core::DecodeError;

mod hdr;
mod ring;

/// The libmpv calls blik makes, from /usr/include/mpv/{client,render,render_gl}.h (mpv 0.41,
/// libmpv.so.2; D-182).
mod ffi {
    use std::ffi::{c_char, c_double, c_int, c_void, CStr};
    use std::sync::OnceLock;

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
    #[repr(C)]
    pub union NodeU {
        pub string: *mut c_char,
        pub flag: c_int,
        pub int64: i64,
        pub double: c_double,
        pub list: *mut NodeList,
    }
    #[repr(C)]
    pub struct Node {
        pub u: NodeU,
        pub format: c_int,
    }
    #[repr(C)]
    pub struct NodeList {
        pub num: c_int,
        pub values: *mut Node,
        pub keys: *mut *mut c_char,
    }
    pub const FORMAT_NONE: c_int = 0;
    pub const FORMAT_STRING: c_int = 1;
    pub const FORMAT_FLAG: c_int = 3;
    pub const FORMAT_INT64: c_int = 4;
    pub const FORMAT_DOUBLE: c_int = 5;
    pub const FORMAT_NODE: c_int = 6;
    pub const FORMAT_NODE_ARRAY: c_int = 7;
    pub const FORMAT_NODE_MAP: c_int = 8;

    pub const PARAM_INVALID: c_int = 0;
    pub const PARAM_API_TYPE: c_int = 1;
    pub const PARAM_OPENGL_INIT_PARAMS: c_int = 2;
    pub const PARAM_OPENGL_FBO: c_int = 3;
    pub const PARAM_FLIP_Y: c_int = 4;
    pub const PARAM_WL_DISPLAY: c_int = 9;
    pub const PARAM_BLOCK_FOR_TARGET_TIME: c_int = 12;
    pub const PARAM_SKIP_RENDERING: c_int = 13;
    pub const PARAM_SW_SIZE: c_int = 17;
    pub const PARAM_SW_FORMAT: c_int = 18;
    pub const PARAM_SW_STRIDE: c_int = 19;
    pub const PARAM_SW_POINTER: c_int = 20;
    pub const UPDATE_FRAME: u64 = 1;
    pub const EVENT_NONE: c_int = 0;
    pub const EVENT_SHUTDOWN: c_int = 1;
    pub const EVENT_LOG_MESSAGE: c_int = 2;
    pub const EVENT_CLIENT_MESSAGE: c_int = 16;
    pub const EVENT_COMMAND_REPLY: c_int = 5;
    pub const EVENT_START_FILE: c_int = 6;
    pub const EVENT_END_FILE: c_int = 7;
    pub const EVENT_FILE_LOADED: c_int = 8;
    pub const EVENT_VIDEO_RECONFIG: c_int = 17;
    pub const EVENT_PLAYBACK_RESTART: c_int = 21;
    pub const FORMAT_FLAG_OBSERVE: c_int = 3;
    pub const FORMAT_INT64_OBSERVE: c_int = 4;
    pub const FORMAT_DOUBLE_OBSERVE: c_int = 5;
    pub const EVENT_PROPERTY_CHANGE: c_int = 22;
    pub const PARAM_NEXT_FRAME_INFO: c_int = 11;
    pub const FRAME_INFO_PRESENT: u64 = 1;
    pub const FRAME_INFO_REDRAW: u64 = 1 << 1;
    pub const FRAME_INFO_REPEAT: u64 = 1 << 2;
    #[repr(C)]
    pub struct mpv_render_frame_info {
        pub flags: u64,
        pub target_time: i64,
    }
    #[repr(C)]
    pub struct mpv_event_property {
        pub name: *const c_char,
        pub format: c_int,
        pub data: *mut c_void,
    }
    #[repr(C)]
    pub struct mpv_event_log_message {
        pub prefix: *const c_char,
        pub level: *const c_char,
        pub text: *const c_char,
        pub log_level: c_int,
    }

    /// libmpv's functions, loaded at the first video instead of linked (T-016, D-214): a linked libmpv put
    /// its ~190 libraries (ffmpeg, gnutls, pipewire, SDL3 ...) and their constructors in front of every
    /// start, about 25-30 ms before main() even when blik only shows a picture (journal 0202).
    struct Lib {
        mpv_create: unsafe extern "C" fn() -> *mut mpv_handle,
        mpv_initialize: unsafe extern "C" fn(*mut mpv_handle) -> c_int,
        mpv_terminate_destroy: unsafe extern "C" fn(*mut mpv_handle),
        mpv_set_option_string:
            unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int,
        mpv_get_property:
            unsafe extern "C" fn(*mut mpv_handle, *const c_char, c_int, *mut c_void) -> c_int,
        mpv_free_node_contents: unsafe extern "C" fn(*mut Node),
        mpv_set_property_string:
            unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int,
        mpv_command: unsafe extern "C" fn(*mut mpv_handle, *mut *const c_char) -> c_int,
        mpv_command_async: unsafe extern "C" fn(*mut mpv_handle, u64, *mut *const c_char) -> c_int,
        mpv_get_property_string:
            unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> *mut c_char,
        mpv_get_property_osd_string:
            unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> *mut c_char,
        mpv_free: unsafe extern "C" fn(*mut c_void),
        mpv_observe_property:
            unsafe extern "C" fn(*mut mpv_handle, u64, *const c_char, c_int) -> c_int,
        mpv_request_log_messages: unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> c_int,
        mpv_wait_event: unsafe extern "C" fn(*mut mpv_handle, c_double) -> *mut mpv_event,
        mpv_error_string: unsafe extern "C" fn(c_int) -> *const c_char,
        mpv_render_context_create: unsafe extern "C" fn(
            *mut *mut mpv_render_context,
            *mut mpv_handle,
            *mut mpv_render_param,
        ) -> c_int,
        mpv_render_context_set_update_callback: unsafe extern "C" fn(
            *mut mpv_render_context,
            Option<unsafe extern "C" fn(*mut c_void)>,
            *mut c_void,
        ),
        mpv_render_context_update: unsafe extern "C" fn(*mut mpv_render_context) -> u64,
        mpv_render_context_render:
            unsafe extern "C" fn(*mut mpv_render_context, *mut mpv_render_param) -> c_int,
        mpv_render_context_report_swap: unsafe extern "C" fn(*mut mpv_render_context),
        mpv_render_context_get_info:
            unsafe extern "C" fn(*mut mpv_render_context, mpv_render_param) -> c_int,
        mpv_render_context_free: unsafe extern "C" fn(*mut mpv_render_context),
    }

    static LIB: OnceLock<Result<Lib, String>> = OnceLock::new();

    /// Loads libmpv.so.2 (the mpv package) once; every later call returns the first answer. The error
    /// names the library and the loader's reason, for the plate.
    pub fn load() -> Result<(), String> {
        LIB.get_or_init(open)
            .as_ref()
            .map(|_| ())
            .map_err(Clone::clone)
    }

    fn lib() -> &'static Lib {
        match LIB.get() {
            Some(Ok(l)) => l,
            _ => panic!("libmpv called before ffi::load() succeeded"),
        }
    }

    fn open() -> Result<Lib, String> {
        // SAFETY: a NUL-terminated name; the handle stays open for the life of the process
        let h = unsafe { libc::dlopen(c"libmpv.so.2".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        if h.is_null() {
            return Err(format!(
                "cannot load libmpv.so.2 (the mpv package): {}",
                dlerror()
            ));
        }
        Ok(Lib {
            mpv_create: sym(h, c"mpv_create")?,
            mpv_initialize: sym(h, c"mpv_initialize")?,
            mpv_terminate_destroy: sym(h, c"mpv_terminate_destroy")?,
            mpv_set_option_string: sym(h, c"mpv_set_option_string")?,
            mpv_get_property: sym(h, c"mpv_get_property")?,
            mpv_free_node_contents: sym(h, c"mpv_free_node_contents")?,
            mpv_set_property_string: sym(h, c"mpv_set_property_string")?,
            mpv_command: sym(h, c"mpv_command")?,
            mpv_command_async: sym(h, c"mpv_command_async")?,
            mpv_get_property_string: sym(h, c"mpv_get_property_string")?,
            mpv_get_property_osd_string: sym(h, c"mpv_get_property_osd_string")?,
            mpv_free: sym(h, c"mpv_free")?,
            mpv_observe_property: sym(h, c"mpv_observe_property")?,
            mpv_request_log_messages: sym(h, c"mpv_request_log_messages")?,
            mpv_wait_event: sym(h, c"mpv_wait_event")?,
            mpv_error_string: sym(h, c"mpv_error_string")?,
            mpv_render_context_create: sym(h, c"mpv_render_context_create")?,
            mpv_render_context_set_update_callback: sym(
                h,
                c"mpv_render_context_set_update_callback",
            )?,
            mpv_render_context_update: sym(h, c"mpv_render_context_update")?,
            mpv_render_context_render: sym(h, c"mpv_render_context_render")?,
            mpv_render_context_report_swap: sym(h, c"mpv_render_context_report_swap")?,
            mpv_render_context_get_info: sym(h, c"mpv_render_context_get_info")?,
            mpv_render_context_free: sym(h, c"mpv_render_context_free")?,
        })
    }

    /// One libmpv symbol as a function pointer of type `T`.
    fn sym<T: Copy>(h: *mut c_void, name: &CStr) -> Result<T, String> {
        assert_eq!(size_of::<T>(), size_of::<*mut c_void>());
        // SAFETY: a live handle from dlopen and a NUL-terminated name
        let p = unsafe { libc::dlsym(h, name.as_ptr()) };
        if p.is_null() {
            return Err(format!(
                "libmpv.so.2 has no {}: {}",
                name.to_string_lossy(),
                dlerror()
            ));
        }
        // SAFETY: T is the function pointer type client.h / render.h give this symbol (the fields above)
        Ok(unsafe { std::mem::transmute_copy::<*mut c_void, T>(&p) })
    }

    fn dlerror() -> String {
        // SAFETY: dlerror's text is NUL-terminated and valid until the next dl call on this thread
        let e = unsafe { libc::dlerror() };
        if e.is_null() {
            "no reason given".into()
        } else {
            // SAFETY: non-null and NUL-terminated (above)
            unsafe { CStr::from_ptr(e) }.to_string_lossy().into_owned()
        }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_create` (client.h, render.h).
    pub unsafe fn mpv_create() -> *mut mpv_handle {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_create)() }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_initialize` (client.h, render.h).
    pub unsafe fn mpv_initialize(ctx: *mut mpv_handle) -> c_int {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_initialize)(ctx) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_terminate_destroy` (client.h, render.h).
    pub unsafe fn mpv_terminate_destroy(ctx: *mut mpv_handle) {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_terminate_destroy)(ctx) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_set_option_string` (client.h, render.h).
    pub unsafe fn mpv_set_option_string(
        ctx: *mut mpv_handle,
        name: *const c_char,
        data: *const c_char,
    ) -> c_int {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_set_option_string)(ctx, name, data) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_get_property` (client.h, render.h).
    pub unsafe fn mpv_get_property(
        ctx: *mut mpv_handle,
        name: *const c_char,
        format: c_int,
        data: *mut c_void,
    ) -> c_int {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_get_property)(ctx, name, format, data) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_free_node_contents` (client.h, render.h).
    pub unsafe fn mpv_free_node_contents(node: *mut Node) {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_free_node_contents)(node) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_set_property_string` (client.h, render.h).
    pub unsafe fn mpv_set_property_string(
        ctx: *mut mpv_handle,
        name: *const c_char,
        data: *const c_char,
    ) -> c_int {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_set_property_string)(ctx, name, data) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_command` (client.h, render.h).
    pub unsafe fn mpv_command(ctx: *mut mpv_handle, args: *mut *const c_char) -> c_int {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_command)(ctx, args) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_command_async` (client.h, render.h).
    pub unsafe fn mpv_command_async(
        ctx: *mut mpv_handle,
        reply_userdata: u64,
        args: *mut *const c_char,
    ) -> c_int {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_command_async)(ctx, reply_userdata, args) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_get_property_string` (client.h, render.h).
    pub unsafe fn mpv_get_property_string(
        ctx: *mut mpv_handle,
        name: *const c_char,
    ) -> *mut c_char {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_get_property_string)(ctx, name) }
    }

    /// A property as mpv's own OSD prints it (`29.970`, `1830 kbps`); the caller frees it.
    /// # Safety: the caller keeps libmpv's contract for `mpv_get_property_osd_string` (client.h, render.h).
    pub unsafe fn mpv_get_property_osd_string(
        ctx: *mut mpv_handle,
        name: *const c_char,
    ) -> *mut c_char {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_get_property_osd_string)(ctx, name) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_free` (client.h, render.h).
    pub unsafe fn mpv_free(data: *mut c_void) {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_free)(data) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_observe_property` (client.h, render.h).
    pub unsafe fn mpv_observe_property(
        ctx: *mut mpv_handle,
        reply_userdata: u64,
        name: *const c_char,
        format: c_int,
    ) -> c_int {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_observe_property)(ctx, reply_userdata, name, format) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_request_log_messages` (client.h).
    pub unsafe fn mpv_request_log_messages(
        ctx: *mut mpv_handle,
        min_level: *const c_char,
    ) -> c_int {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_request_log_messages)(ctx, min_level) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_wait_event` (client.h, render.h).
    pub unsafe fn mpv_wait_event(ctx: *mut mpv_handle, timeout: c_double) -> *mut mpv_event {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_wait_event)(ctx, timeout) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_error_string` (client.h, render.h).
    pub unsafe fn mpv_error_string(error: c_int) -> *const c_char {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_error_string)(error) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_render_context_create` (client.h, render.h).
    pub unsafe fn mpv_render_context_create(
        res: *mut *mut mpv_render_context,
        mpv: *mut mpv_handle,
        params: *mut mpv_render_param,
    ) -> c_int {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_render_context_create)(res, mpv, params) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_render_context_set_update_callback` (client.h, render.h).
    pub unsafe fn mpv_render_context_set_update_callback(
        ctx: *mut mpv_render_context,
        callback: Option<unsafe extern "C" fn(*mut c_void)>,
        callback_ctx: *mut c_void,
    ) {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_render_context_set_update_callback)(ctx, callback, callback_ctx) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_render_context_update` (client.h, render.h).
    pub unsafe fn mpv_render_context_update(ctx: *mut mpv_render_context) -> u64 {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_render_context_update)(ctx) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_render_context_render` (client.h, render.h).
    pub unsafe fn mpv_render_context_render(
        ctx: *mut mpv_render_context,
        params: *mut mpv_render_param,
    ) -> c_int {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_render_context_render)(ctx, params) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_render_context_report_swap` (client.h, render.h).
    pub unsafe fn mpv_render_context_report_swap(ctx: *mut mpv_render_context) {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_render_context_report_swap)(ctx) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_render_context_get_info` (client.h, render.h).
    pub unsafe fn mpv_render_context_get_info(
        ctx: *mut mpv_render_context,
        param: mpv_render_param,
    ) -> c_int {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_render_context_get_info)(ctx, param) }
    }

    /// # Safety: the caller keeps libmpv's contract for `mpv_render_context_free` (client.h, render.h).
    pub unsafe fn mpv_render_context_free(ctx: *mut mpv_render_context) {
        // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
        unsafe { (lib().mpv_render_context_free)(ctx) }
    }
}

/// libmpv's error text for a negative return code (the IPC passes it on; a tile's flags say it).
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

/// mpv's Linux audio drivers in its own probe order (mpv 0.41 audio/out/ao.c), pipewire, openal
/// and sdl left out (D-329). With no PipeWire server every core walks the whole list, all at once
/// when several start together: mpv's openal output allows one instance per process ("Not
/// reentrant!"), and its sdl output checks `SDL_WasInit` before `SDL_InitSubSystem` with nothing
/// locked between them (ao_sdl.c), so two cores entered SDL3's global PipeWire start together and
/// one hung (1 of 200 three-core starts, with this list 0 of 1200). A name this libmpv was built
/// without is skipped: ao's list has no unknown-entry check (options/m_option.c), and a full list
/// with no trailing comma brings no other driver back.
const AO_WITHOUT_PIPEWIRE: &str = "pulse,alsa,oss,jack,sndio";

/// T-318 (D-326): true when no PipeWire server answers where a client looks for one. libmpv's
/// pipewire AO then fails to connect and stops its thread loop right after starting it, and
/// libpipewire 1.6's `pw_thread_loop_stop` can then wait forever on a loop thread asleep in its
/// poll (PipeWire issue 5581, fixed on master by 2aee8b43, not in 1.6.11; T-324): that hung one
/// core in about six when several cores of one blik started together (13 of 80 tile starts in
/// bench_kit's rig, 0 of 40 with pipewire out of the list), the core never drew. So
/// the cores leave pipewire out of their `ao` list there; an mpv.conf in blik's mpv folder still
/// sets its own. Asked once per process: one connect to each socket, closed at once.
fn pipewire_down() -> bool {
    static DOWN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DOWN
        .get_or_init(|| pipewire_sockets(|k| std::env::var_os(k)).is_some_and(|s| !any_answers(&s)))
}

/// Whether a server accepts a connection on one of `socks` (the connection is closed at once).
fn any_answers(socks: &[PathBuf]) -> bool {
    socks
        .iter()
        .any(|p| std::os::unix::net::UnixStream::connect(p).is_ok())
}

/// The sockets a PipeWire client tries, in its order (pipewire 1.6 local-socket.c): the name is
/// PIPEWIRE_REMOTE, or `pipewire-0` when it is unset or empty; a name from `/` is the path itself;
/// else the first of PIPEWIRE_RUNTIME_DIR, XDG_RUNTIME_DIR and USERPROFILE that is set (an empty
/// one counts, as getenv's), then /run/pipewire. None for an abstract name (`@...`) or a JSON list
/// (`[...]`): blik cannot tell those, and leaves mpv's list alone.
fn pipewire_sockets(env: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<Vec<PathBuf>> {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStrExt;
    let name = env("PIPEWIRE_REMOTE")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| OsString::from("pipewire-0"));
    match name.as_bytes().first() {
        Some(b'/') => return Some(vec![PathBuf::from(name)]),
        Some(b'@' | b'[') => return None,
        _ => {}
    }
    let join = |dir: OsString| {
        // pipewire's "%s/%s": an empty dir gives "/NAME"
        let mut p = dir;
        p.push("/");
        p.push(&name);
        PathBuf::from(p)
    };
    let mut socks = Vec::new();
    if let Some(dir) = ["PIPEWIRE_RUNTIME_DIR", "XDG_RUNTIME_DIR", "USERPROFILE"]
        .iter()
        .find_map(|k| env(k))
    {
        socks.push(join(dir));
    }
    socks.push(join(OsString::from("/run/pipewire")));
    Some(socks)
}

/// What eframe hands over at start that the core needs later, when the first video comes. Clone: a
/// view tile's core starts on the window's (T-208).
#[derive(Clone)]
pub struct GlSetup {
    pub gl: Arc<glow::Context>,
    pub get_proc_address: Arc<dyn Fn(&CStr) -> *const c_void + Send + Sync>,
    /// The window's `wl_display`, as an address (VA-API builds its display from it).
    pub wl_display: usize,
}

/// Where the mpv config comes from (D-180): blik's own folder by default, or a controller's
/// (`--mpv-config DIR --mpv-profile NAME`, the controller's uosc + thumbfast profile).
#[derive(Debug, Clone, Default)]
pub struct MpvConfig {
    pub dir: Option<PathBuf>,
    pub profile: Option<String>,
    /// `--log-file=PATH` (T-203, D-255): the viewer's core logs there, the window's tiles at
    /// PATH-tileN (`tile_log`).
    pub log_file: Option<PathBuf>,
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

/// How a core starts (T-161, D-226).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The viewer's one core: blik's end rule decides what follows a file (keep-open always, D-184).
    Viewer,
    /// The viewer's under `[video] single_ui = "blik"`, the default (T-495, D-419): no osc and no scripts, as a
    /// tile's.
    Strip,
    /// A video tile, an mpv of its own: mpv's playlist plays the tile's list through and holds the
    /// last file's last frame. Its sound (`[video] tile_sound`) is set after the start, so a config
    /// file read at `mpv_initialize` cannot undo it. No osc and no scripts (no uosc, no thumbfast;
    /// `load-scripts=no`, a profile's scripts not loaded): blik draws its controls (D-394, D-396).
    Tile,
    /// A collage cell (D-262): plays as a tile does, with the osc and the scripts of a single video.
    Cell,
}

/// The observe id of `video-params/aspect` (the layout's shape of a tile).
const ASPECT_ID: u64 = 1;
/// `seeking`'s observe id on the event thread (T-188).
const SEEKING_ID: u64 = 2;
/// The observe ids of the values the window thread reads every frame (T-192, `Mirror`).
const EOF_ID: u64 = 3;
const PLAYLIST_POS_ID: u64 = 4;
const PAUSE_ID: u64 = 5;
const TIME_POS_ID: u64 = 6;
/// `fullscreen` (T-196): mpv's f and double click set it; the viewer's window follows.
const FULLSCREEN_ID: u64 = 7;
/// `duration` (T-197): a key that seeks past it ends the video at once, as mpv without keep-open.
const DURATION_ID: u64 = 8;
/// `mute` (T-223): the user's own mute (m, a script's button) a tile keeps across focus moves.
const MUTE_ID: u64 = 9;
/// `frame-drop-count` (T-217, D-296): clip screens report each core's drops per op.
const DROPS_ID: u64 = 10;
/// `vo-configured` (T-267): a close takes the vo's frames until mpv has let its vo go.
const VO_ID: u64 = 11;
/// A close's `set vid no`, its reply the proof the core still runs its loop (D-328): the reply id of
/// a `mpv_command_async`, apart from the property ids above.
const CLOSE_ACK_ID: u64 = 12;
/// `volume` (T-369, D-394): a tile's volume control shows it.
const VOLUME_ID: u64 = 13;
/// The last of the options an HDR switch sets (T-526), a reply id as `CLOSE_ACK_ID`.
const HDR_ID: u64 = 14;
/// The properties a video's `i` overlay shows (T-211, D-274), observed from `INFO_BASE` on, in
/// this order. libmpv refuses an OSD-string observe (MPV_ERROR_PROPERTY_FORMAT), so they are
/// observed as plain strings (an event only when the value changes) and the event thread reads each
/// changed one again in mpv's OSD form (`29.970`, `1830 kbps`).
pub const INFO_PROPS: [&str; 11] = [
    "file-format",
    "video-format",
    "video-params/w",
    "video-params/h",
    "container-fps",
    "video-bitrate",
    "audio-codec-name",
    "audio-params/hr-channels",
    "hwdec-current",
    "video-params/gamma",
    "video-params/primaries",
];
const INFO_BASE: u64 = 20;
/// A socket observer's observe ids start here (T-192), one per property name.
const OBSERVE_BASE: u64 = 1000;
/// `playlist-pos` before libmpv's first event for it.
const POS_UNKNOWN: i64 = i64::MIN;
/// `pause` before libmpv's first event for it (or while unavailable); then 1 playing, 2 paused.
const PAUSE_UNKNOWN: u8 = 0;

/// What the event thread last heard of the core, for the window thread (T-192, D-243). The window
/// thread is libmpv's render thread, and libmpv's render.h forbids any wait there on the core:
/// during a seek the core waits for a render, and a synchronous read on the window thread waited
/// for the core, until libmpv's vo gave up after 200 ms (B-63, every seek). So the values the
/// window reads every frame come from libmpv's own property events, read on the event thread.
struct Mirror {
    /// `playlist-pos`, `POS_UNKNOWN` until the first event.
    playlist_pos: AtomicI64,
    /// `eof-reached` of the file loaded now (false again at each load and START_FILE).
    eof: AtomicBool,
    /// `pause`: `PAUSE_UNKNOWN`, 1 playing, 2 paused.
    pause: AtomicU8,
    /// `time-pos` as f64 bits, NaN while unknown.
    time_pos: AtomicU64,
    /// `seeking`, from the same event as the seek count (T-188): a socket's observer reads this one,
    /// never a second observe of it, whose event can come before or after the count's.
    seeking: AtomicBool,
    /// `fullscreen` (T-196), as `pause`: `PAUSE_UNKNOWN`, 1 off, 2 on.
    fullscreen: AtomicU8,
    /// `mute` (T-223), as `pause`: `PAUSE_UNKNOWN`, 1 off, 2 on.
    mute: AtomicU8,
    /// `duration` as f64 bits, NaN while unknown (T-197).
    duration: AtomicU64,
    /// `volume` as f64 bits, NaN while unknown (T-369).
    volume: AtomicU64,
    /// `frame-drop-count`, `POS_UNKNOWN` while unknown (T-217).
    drops: AtomicI64,
    /// Files loaded (`FILE_LOADED` events, T-217): a value read after a new count is the new file's.
    loads: AtomicU64,
    /// Screenshots the core wrote (its "Screenshot: 'PATH'" log line, T-409): a key, uosc's menu or a
    /// socket's command alike.
    screenshots: AtomicU64,
    /// What mpv's bindings say of its keys, read once on the calls thread from `input-bindings` (mpv's
    /// defaults and input.conf), never by the window thread.
    bound: std::sync::OnceLock<BoundKeys>,
    /// The `i` overlay's properties (T-211), as `INFO_PROPS`; None while unavailable.
    info: Mutex<[Option<String>; INFO_PROPS.len()]>,
    /// The properties a socket or blik's strip observes (T-192).
    observed: Mutex<Observed>,
    /// The file `Call::AddTrack` could not add (T-496), until the window says so.
    refused: Mutex<Option<String>>,
    /// A tile's list number (T-270): each `load_list` takes the next one before its `loadfile replace`,
    /// and the calls thread appends a list's files only while its number is the current one, holding
    /// the lock over each `loadfile`; mpv's replace clears its playlist, so an older list's files left
    /// in the queue would land in the new list.
    list_epoch: Mutex<u64>,
    /// `vo-configured` (T-267), as `pause`: `PAUSE_UNKNOWN`, 1 no, 2 yes.
    vo: AtomicU8,
    /// The core answered a close's `set vid no` (D-328, `CLOSE_ACK_ID`): it still runs its loop, so
    /// freeing the render context, which waits on that loop, returns.
    close_ack: AtomicBool,
    /// A count bumped by libmpv's update callback and by a `vo-configured` change, and the condition
    /// a close waits on between the frames it takes (T-267).
    nudges: Mutex<u64>,
    nudged: std::sync::Condvar,
    /// The paths of the core's `START_FILE`s since blik's own last load, at most `STARTS_KEPT`
    /// (T-353): a start after blik's own file's start is the core's own load (`stray_of`).
    starts: Mutex<Vec<String>>,
    /// T-399: when the core's last `START_FILE` came, for the event log's `video` line (the ms to
    /// that file's first drawn frame); taken by that line.
    started: Mutex<Option<Instant>>,
    /// T-486 (D-405): the core's last `START_FILE` in unix ms (0: none since the last first frame),
    /// a tile's `shown` line's `asked` for its list's next items.
    started_unix: AtomicU64,
    /// T-526: what mpv says the file is (`hdr::Kind::code`), unknown again at each load and START_FILE.
    kind: AtomicU8,
    /// T-526: the HDR switches the core has carried out.
    hdr_done: AtomicU64,
}

/// The keys blik knows the meaning of from mpv's own bindings (`bound_keys`).
#[derive(Debug, Default)]
struct BoundKeys {
    /// Seeks ahead by N seconds (T-197).
    ahead: std::collections::HashMap<String, f64>,
    /// Changes the volume (T-524).
    volume: std::collections::HashSet<String>,
}

/// A seek that starts within this of a key or a wheel turn is that key's.
const KEYS_SEEK: Duration = Duration::from_secs(1);

/// How many of the core's starts `Mirror::starts` keeps (T-353).
const STARTS_KEPT: usize = 8;

/// T-353: the file the core started by itself after blik's own `current`: uosc's prev / next on a
/// one-file playlist go through the folder (`loadfile PATH`, replace) when they come before blik's
/// neighbours are in. The last start after the last start of `current` that names another file;
/// starts before it (a riffle's older loads, heard late) are blik's own, never a stray.
fn stray_of<'a>(starts: &'a [String], current: &str) -> Option<&'a str> {
    let own = starts.iter().rposition(|s| s == current)?;
    starts[own + 1..]
        .iter()
        .rev()
        .find(|s| *s != current)
        .map(String::as_str)
}

/// T-409: mpv's line for a screenshot it wrote: "Screenshot: 'PATH'" under the prefix `cplayer` at
/// level info (probed on mpv 0.42.0 with a client's info logs); a failed one is "Taking screenshot
/// failed." at level error.
fn is_screenshot(prefix: &str, text: &str) -> bool {
    prefix == "cplayer" && text.starts_with("Screenshot: '")
}

/// T-465: the core's own load after blik's neighbours went into its playlist (`moved`'s inserts).
/// A start of a neighbour is uosc's prev / next on that playlist, which `moved` follows by the
/// core's position; a start of any other file is the core's own `loadfile`, which replaced the
/// playlist blik built.
fn late_stray<'a>(
    starts: &'a [String],
    current: &str,
    near: &(Option<String>, Option<String>),
) -> Option<&'a str> {
    stray_of(starts, current)
        .filter(|s| near.0.as_deref() != Some(*s) && near.1.as_deref() != Some(*s))
}

impl Mirror {
    fn new() -> Mirror {
        Mirror {
            playlist_pos: AtomicI64::new(POS_UNKNOWN),
            eof: AtomicBool::new(false),
            pause: AtomicU8::new(PAUSE_UNKNOWN),
            time_pos: AtomicU64::new(f64::NAN.to_bits()),
            seeking: AtomicBool::new(false),
            fullscreen: AtomicU8::new(PAUSE_UNKNOWN),
            mute: AtomicU8::new(PAUSE_UNKNOWN),
            duration: AtomicU64::new(f64::NAN.to_bits()),
            volume: AtomicU64::new(f64::NAN.to_bits()),
            drops: AtomicI64::new(POS_UNKNOWN),
            loads: AtomicU64::new(0),
            screenshots: AtomicU64::new(0),
            bound: std::sync::OnceLock::new(),
            info: Mutex::new(Default::default()),
            observed: Mutex::new(Observed::default()),
            refused: Mutex::new(None),
            list_epoch: Mutex::new(0),
            vo: AtomicU8::new(PAUSE_UNKNOWN),
            close_ack: AtomicBool::new(false),
            nudges: Mutex::new(0),
            nudged: std::sync::Condvar::new(),
            starts: Mutex::new(Vec::new()),
            started: Mutex::new(None),
            started_unix: AtomicU64::new(0),
            kind: AtomicU8::new(hdr::Kind::Unknown.code()),
            hdr_done: AtomicU64::new(0),
        }
    }

    /// A `START_FILE`'s path, on the event thread (T-353).
    fn note_start(&self, path: Option<String>) {
        let (Some(path), Ok(mut starts)) = (path, self.starts.lock()) else {
            return;
        };
        if starts.len() == STARTS_KEPT {
            starts.remove(0);
        }
        starts.push(path);
    }

    /// The `i` overlay's property `i` (an `INFO_PROPS` index) as mpv's OSD prints it (T-211).
    fn set_info(&self, i: usize, text: Option<String>) {
        if let Ok(mut info) = self.info.lock() {
            if let Some(slot) = info.get_mut(i) {
                *slot = text;
            }
        }
    }

    /// Wake a close waiting between the frames it takes (T-267).
    fn nudge(&self) {
        let mut n = self
            .nudges
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *n = n.wrapping_add(1);
        self.nudged.notify_all();
    }

    /// The nudge count now, read before the conditions a wait checks, so a nudge after it is seen.
    fn nudge_count(&self) -> u64 {
        *self
            .nudges
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Wait until a nudge after `seen` or `until`, whichever comes first.
    fn wait_nudge(&self, seen: u64, until: Instant) {
        let n = self
            .nudges
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let left = until.saturating_duration_since(Instant::now());
        #[expect(
            let_underscore_drop,
            reason = "the caller checks its conditions again either way"
        )]
        let _ = self
            .nudged
            .wait_timeout_while(n, left, |n| *n == seen)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
    }

    /// libmpv's event for one of the mirror's ids; an unavailable value (format NONE) is unknown.
    ///
    /// # Safety
    /// `prop` is the event's property, its data valid for its format until the next mpv_wait_event.
    unsafe fn store(&self, id: u64, prop: &ffi::mpv_event_property) {
        let have = |format| prop.format == format && !prop.data.is_null();
        match id {
            EOF_ID => {
                // SAFETY: a FLAG's data points at an int
                let eof =
                    have(ffi::FORMAT_FLAG_OBSERVE) && unsafe { *(prop.data as *const c_int) } != 0;
                self.eof.store(eof, Ordering::Release);
            }
            PLAYLIST_POS_ID | DROPS_ID => {
                let pos = if have(ffi::FORMAT_INT64_OBSERVE) {
                    // SAFETY: an INT64's data points at an int64
                    unsafe { *(prop.data as *const i64) }
                } else {
                    POS_UNKNOWN
                };
                let to = if id == DROPS_ID {
                    &self.drops
                } else {
                    &self.playlist_pos
                };
                to.store(pos, Ordering::Release);
            }
            PAUSE_ID | FULLSCREEN_ID | MUTE_ID | VO_ID => {
                let on = if have(ffi::FORMAT_FLAG_OBSERVE) {
                    // SAFETY: a FLAG's data points at an int
                    1 + u8::from(unsafe { *(prop.data as *const c_int) } != 0)
                } else {
                    PAUSE_UNKNOWN
                };
                let to = match id {
                    PAUSE_ID => &self.pause,
                    FULLSCREEN_ID => &self.fullscreen,
                    VO_ID => &self.vo,
                    _ => &self.mute,
                };
                to.store(on, Ordering::Release);
                if id == VO_ID {
                    self.nudge();
                }
            }
            TIME_POS_ID | DURATION_ID | VOLUME_ID => {
                let t = if have(ffi::FORMAT_DOUBLE_OBSERVE) {
                    // SAFETY: a DOUBLE's data points at a double
                    unsafe { *(prop.data as *const f64) }
                } else {
                    f64::NAN
                };
                let to = match id {
                    TIME_POS_ID => &self.time_pos,
                    DURATION_ID => &self.duration,
                    _ => &self.volume,
                };
                to.store(t.to_bits(), Ordering::Release);
            }
            _ => {}
        }
    }
}

/// A core's own mute under `tile_sound = "focused"` (T-223, D-269): what the user set while it had
/// the sound (m, a script's mute button), kept while blik mutes it for another tile's focus and given
/// back when the focus returns. The owner, 2026-11-10: "per-tile mute must work".
#[derive(Debug, Default)]
pub struct OwnMute {
    own: bool,
    /// blik's last set until libmpv's event says it took: the event thread's value lags a set.
    sent: Option<bool>,
}

impl OwnMute {
    /// While the core has the sound: libmpv's `mute` as heard is the user's own, once blik's own
    /// last set has been heard.
    pub fn follow(&mut self, heard: Option<bool>) {
        let Some(m) = heard else {
            return;
        };
        match self.sent {
            Some(s) if s != m => {}
            _ => {
                self.sent = None;
                self.own = m;
            }
        }
    }

    /// The mute blik sets now: on without the sound, the user's own with it.
    pub fn set(&mut self, has_sound: bool) -> bool {
        let m = !has_sound || self.own;
        self.sent = Some(m);
        m
    }

    /// The user's own mute, kept while blik mutes the core (T-340: `tile_sound` switched to "all"
    /// gives it back).
    pub fn own(&self) -> bool {
        self.own
    }

    /// The user's own mute cleared (T-488, D-406): a tile that takes the sound by its sound button
    /// is heard, whatever its own mute was.
    pub fn hear(&mut self) {
        self.own = false;
    }

    /// The core's mute as heard is the user's own from now (T-340: switched from "all", where blik
    /// set no mute, to "focused").
    pub fn take(&mut self, heard: Option<bool>) {
        if let Some(m) = heard {
            self.own = m;
        }
        self.sent = None;
    }
}

/// How the event thread wakes the window for an event (T-192).
enum Wake2 {
    /// `request_repaint`: this pass and egui's settle pass.
    Twice,
    /// One pass (T-126's `request_repaint_after`): a socket's observed property.
    Once,
    /// None: `time-pos` changes every frame, and each frame wakes the window already.
    No,
}

/// The properties a socket observes, by name: their observe ids and the last value libmpv sent
/// (T-192). A property asked for and not heard of yet has no value: an observer sends nothing for
/// it, never a null libmpv did not say.
#[derive(Default)]
struct Observed {
    ids: std::collections::HashMap<u64, String>,
    values: std::collections::HashMap<String, Option<serde_json::Value>>,
}

impl Observed {
    /// Start watching `name`: its new observe id, or None when it is watched already.
    fn ask(&mut self, name: &str) -> Option<u64> {
        if self.values.contains_key(name) {
            return None;
        }
        let id = OBSERVE_BASE + self.ids.len() as u64;
        self.ids.insert(id, name.to_owned());
        self.values.insert(name.to_owned(), None);
        Some(id)
    }

    /// libmpv's event for observe id `id`; an id not asked for is ignored.
    fn store(&mut self, id: u64, value: serde_json::Value) {
        if let Some(name) = self.ids.get(&id) {
            self.values.insert(name.clone(), Some(value));
        }
    }

    /// None: not watched; Some(None): watched, no event yet; Some(Some(v)): its last value.
    fn value(&self, name: &str) -> Option<Option<serde_json::Value>> {
        self.values.get(name).cloned()
    }
}

/// The core moved by itself, read from the `playlist-pos` the event thread last heard (`seen`,
/// T-129, T-192): -1 / +1 and `pos` follows it. Until the core has reported blik's own `pos` once
/// (`synced`), a value is stale (a file blik just inserted is not in it yet) and never a move.
fn moved_dir(seen: i64, pos: &mut i64, synced: &mut bool) -> Option<i64> {
    if seen < 0 {
        return None;
    }
    if !*synced {
        *synced = seen == *pos;
        return None;
    }
    if seen == *pos {
        return None;
    }
    let dir = (seen - *pos).signum();
    *pos = seen;
    Some(dir)
}

/// T-465: after blik's neighbours went in, a new position is a move only once the core started a
/// file other than blik's own. The core's own `loadfile` drops its playlist to that one file
/// (position 0) and the position can be heard before the file's start: read as uosc's prev, blik
/// would go to its previous item while the core plays the stray. Waiting a frame lets `strayed`
/// see the start first; uosc's prev / next start a neighbour, and `moved` follows them then.
fn move_waits(seen: i64, pos: i64, synced: bool, own_last: bool) -> bool {
    synced && seen >= 0 && seen != pos && own_last
}

/// A libmpv call the window thread hands over (T-192, D-243): it runs on `blik-mpv-calls`, which
/// may wait on the core, so the window thread never does.
enum Call {
    Command(Vec<String>),
    /// A tile's files after its first, `loadfile FILE MODE` each, in order, while list `epoch` is the
    /// current one (T-270): 50000 of them held the window thread 0.5 s.
    Append {
        files: Vec<String>,
        mode: &'static str,
        epoch: u64,
    },
    Observe(u64, String),
    /// An audio or a subtitle file, by mpv's command for it (T-496): a refusal is kept for the window.
    AddTrack(&'static str, String),
    /// A socket request libmpv answers (T-264), answered from the calls thread.
    #[cfg(feature = "ipc")]
    Ask(Ask, Answering),
}

/// A socket request that libmpv answers (T-264, D-310): `get_property`, `get_property_string`,
/// `set_property` and a command passed to the core. It runs on `blik-mpv-calls`, never on the window
/// thread: mpv's core holds a reply until its first frame after a load or seek is shown, and that
/// frame needs the window thread's render (D-243).
#[cfg(feature = "ipc")]
pub enum Ask {
    Get(String),
    GetString(String),
    Set(String, String),
    Command(Vec<String>),
}

/// libmpv's answer to an `Ask`, in the form of its call: a value, a string, a code.
#[cfg(feature = "ipc")]
pub enum Answer {
    Value(Option<serde_json::Value>),
    Text(Option<String>),
    Code(i32),
}

#[cfg(feature = "ipc")]
impl Ask {
    fn run(&self, h: *mut ffi::mpv_handle) -> Answer {
        match self {
            Ask::Get(name) => Answer::Value(get_json(h, name)),
            Ask::GetString(name) => Answer::Text(get(h, name)),
            Ask::Set(name, value) => Answer::Code(set(h, name, value)),
            Ask::Command(args) => {
                let a: Vec<&str> = args.iter().map(String::as_str).collect();
                Answer::Code(command(h, &a))
            }
        }
    }
}

/// Who takes an `Ask`'s answer: called exactly once, with libmpv's answer, or with `unanswered`
/// when the call is dropped before it ran (a core closed with calls queued, the calls thread gone),
/// so a socket client never waits for a reply that cannot come.
#[cfg(feature = "ipc")]
pub struct Answering {
    take: Option<Box<dyn FnOnce(Answer) + Send>>,
    unanswered: fn() -> Answer,
}

#[cfg(feature = "ipc")]
impl Answering {
    pub fn new(take: impl FnOnce(Answer) + Send + 'static) -> Answering {
        Answering {
            take: Some(Box::new(take)),
            unanswered: || Answer::Code(UNINITIALIZED),
        }
    }

    fn answer(mut self, a: Answer) {
        if let Some(t) = self.take.take() {
            t(a);
        }
    }
}

#[cfg(feature = "ipc")]
impl Drop for Answering {
    fn drop(&mut self) {
        if let Some(t) = self.take.take() {
            t((self.unanswered)());
        }
    }
}

/// A handle on a core's calls thread for socket requests (T-264): taken on the window thread while
/// the video is there, used without borrowing it.
#[cfg(feature = "ipc")]
pub struct Asker {
    calls: std::sync::mpsc::Sender<Call>,
    mirror: Arc<Mirror>,
}

#[cfg(feature = "ipc")]
impl Asker {
    /// Hand `ask` to the core; `answering` takes libmpv's answer on the calls thread. A `pause` set
    /// is known to the window thread at once, as `Video::set` makes it (T-192).
    pub fn ask(&self, ask: Ask, mut answering: Answering) {
        if let Ask::Set(name, value) = &ask {
            if name == "pause" {
                self.mirror
                    .pause
                    .store(if value == "yes" { 2 } else { 1 }, Ordering::Release);
            }
        }
        // the answer of a core that is gone: unavailable, or mpv's "uninitialized"
        answering.unanswered = match ask {
            Ask::Get(_) => || Answer::Value(None),
            Ask::GetString(_) => || Answer::Text(None),
            Ask::Set(..) | Ask::Command(_) => || Answer::Code(UNINITIALIZED),
        };
        // a closed channel hands the call back: dropped here, its `Answering` answers `unanswered`
        #[expect(
            let_underscore_drop,
            reason = "a call the gone thread cannot take is answered by its Answering's drop"
        )]
        let _ = self.calls.send(Call::Ask(ask, answering));
    }
}

/// Set by libmpv's update callback (which may not call back into mpv): a frame or a redraw is due.
struct Wake {
    pending: AtomicBool,
    ctx: egui::Context,
    /// T-267: each update nudges a close waiting between the frames it takes.
    mirror: Arc<Mirror>,
    /// T-264: under `--verbose` the first updates print when they came (the first frame's waits).
    verbose: bool,
    updates: AtomicU32,
}

/// T-264: how many updates and window passes after a load print their times under `--verbose`.
const START_LINES: u32 = 40;

/// # Safety
/// `data` is the leaked `Wake` given to `mpv_render_context_set_update_callback`; it lives for the
/// process.
unsafe extern "C" fn on_update(data: *mut c_void) {
    // SAFETY: `data` is the leaked `Wake` (this fn's contract above), never freed, only read
    let w = unsafe { &*(data as *const Wake) };
    w.pending.store(true, Ordering::Release);
    w.mirror.nudge();
    if w.verbose {
        let n = w.updates.fetch_add(1, Ordering::Relaxed);
        if n < START_LINES {
            println!("blik: vupdate unix_ms={} n={n}", crate::unix_ms_now());
        }
    }
    // One frame per mpv update (T-126): egui's `request_repaint()` asks for a second, "settle" frame
    // after each request (egui 0.36.2 context.rs, `outstanding = 1` for a zero delay), which drew
    // every video frame twice (120 frames a second on a 60 fps clip). Any delay under egui's
    // predicted frame time is an immediate repaint, so 1 ms is "now, once".
    w.ctx
        .request_repaint_after(std::time::Duration::from_millis(1));
}

type ProcFn<'a> = &'a (dyn Fn(&CStr) -> *const c_void + Send + Sync);

/// # Safety
/// libmpv's `get_proc_address` callback: `ctx` is the `ProcFn` `Video::new` passed in
/// `mpv_opengl_init_params`, `name` a NUL-terminated GL function name (render_gl.h).
unsafe extern "C" fn get_proc(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `ctx` points at the `ProcFn` on `Video::new`'s stack, alive through the create call
    let f = unsafe { &*(ctx as *const ProcFn<'_>) };
    // SAFETY: libmpv passes a NUL-terminated name that lives through this call (render_gl.h)
    f(unsafe { CStr::from_ptr(name) }) as *mut c_void
}

/// The tile's shape after mpv reports `video-params/aspect` (T-222, D-268): a new shape replaces the
/// held one; "unavailable" (`None`, or no positive finite value), which mpv reports between two files
/// and while a video starts again, keeps the held one. Before T-222 it went to 0, the layout gave the
/// tile 16:9 for that moment and reshaped every tile twice a file (H-116: a restarting tile swung
/// four tiles in step, dozens of times). 0 (none yet) stays 0 until the first shape.
fn held_aspect(held: f32, reported: Option<f64>) -> f32 {
    match reported {
        Some(a) if a.is_finite() && a > 0.0 => a as f32,
        _ => held,
    }
}

/// The share of an RGBA row's pixels (every 4th) with any colour channel over 12 (T-221).
fn lit_share(row: &[u8]) -> f32 {
    let (mut n, mut lit) = (0u32, 0u32);
    for px in row.as_chunks::<4>().0.iter().step_by(4) {
        n += 1;
        lit += u32::from(px[..3].iter().any(|&c| c > 12));
    }
    if n == 0 {
        0.0
    } else {
        lit as f32 / n as f32
    }
}

/// Clear our framebuffer `fbo` to opaque black, whatever egui's scissor and mask state is, and bind
/// eframe's own framebuffer back.
/// A core's texture given up: its framebuffer deleted, its storage one pixel. eframe 0.36.2 has no
/// call to free a registered texture, so only the name stays (a closed tile, T-161; a size before
/// libmpv's first frame, T-256).
fn retire(gl: &glow::Context, t: &Target) {
    // SAFETY: our own framebuffer and texture on the current context
    unsafe {
        gl.delete_framebuffer(t.fbo);
        gl.bind_texture(glow::TEXTURE_2D, Some(t.tex));
        gl.tex_image_2d(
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
        gl.bind_texture(glow::TEXTURE_2D, None);
    }
}

/// OpenGL as libmpv expects it when it draws (render_gl.h, "OpenGL state"): blending and the scissor test off.
/// egui leaves blending on, and sets both itself before it paints. With it on, mpv mixes each pass into what its
/// new float textures' memory held, and a pixel that is not a number there stays black for good (T-529).
fn standard_state(gl: &glow::Context) {
    // SAFETY: two switches of the current context
    unsafe {
        gl.disable(glow::BLEND);
        gl.disable(glow::SCISSOR_TEST);
    }
}

fn clear_black(gl: &glow::Context, fbo: glow::Framebuffer) {
    // SAFETY: our own framebuffer on the current context; the scissor test is put back as found
    unsafe {
        let scissor = gl.is_enabled(glow::SCISSOR_TEST);
        gl.disable(glow::SCISSOR_TEST);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.color_mask(true, true, true, true);
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        if scissor {
            gl.enable(glow::SCISSOR_TEST);
        }
    }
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
// SAFETY: as above; `mpv_wait_event`, the one call that is not, runs only on the event thread
unsafe impl Sync for Handle {}

/// The mpv core and its OpenGL renderer.
pub struct Video {
    h: Arc<Handle>,
    /// The mpv scripts this core left out under blik's strip (T-504), until they are said.
    idle_scripts: usize,
    rc: *mut ffi::mpv_render_context,
    gl: Arc<glow::Context>,
    wake: &'static Wake,
    target: Option<Target>,
    /// mpv shut itself down (its `quit` from a binding or a script): blik quits too.
    shutdown: Arc<AtomicBool>,
    /// The pointer was last handed to this core inside its area and no leave followed (T-343).
    mouse_in: AtomicBool,
    /// When a key or the wheel last asked for another volume (T-524).
    volume_key: std::cell::Cell<Option<Instant>>,
    /// The last key or wheel turn: the seeks started before it, and when.
    last_key: std::cell::Cell<Option<(u64, Instant)>>,
    /// T-448: the pixel last handed to the core (`mouse_place`), so a motion that moved no pixel
    /// sends nothing.
    mouse_at: AtomicU64,
    events: Option<std::thread::JoinHandle<()>>,
    /// The file loaded now, if any.
    current: Option<PathBuf>,
    /// The loaded file has started playing (its first playback-restart): only then is its
    /// `eof-reached` its own, not the file before's (T-124).
    started: Arc<AtomicBool>,
    /// The end of this load was acted on (D-184: once per load).
    end_taken: bool,
    /// It starts again from 0 (`again`): the next end is a new one.
    replays: bool,
    /// The core's screenshot count `take_screenshot` last read (T-409).
    screenshots_seen: u64,
    /// The current file's index in libmpv's playlist (1 with a previous item before it, T-129).
    pos: i64,
    /// blik's previous and next items, added to libmpv's playlist once the file plays (T-129).
    near: Option<(Option<String>, Option<String>)>,
    /// T-465: the neighbours `moved` put into libmpv's playlist around `current`, until the next
    /// load: a start after them that names another file is still the core's own load (`strayed`).
    inserted: Option<(Option<String>, Option<String>)>,
    /// The file the core loaded by itself (T-353, `strayed`): blik's next `load` of it takes what
    /// plays instead of loading it again.
    adopt: Option<PathBuf>,
    /// The video's display aspect (width / height) as f32 bits, 0 until mpv reports it (T-161); the
    /// last one reported is held between files (T-222, `held_aspect`).
    aspect: Arc<AtomicU32>,
    /// Seeks libmpv started (its `seeking` true events), counted on the event thread, so the socket
    /// can report a seek that began and ended between two of its polls (T-188); read by the socket.
    seeks: Arc<AtomicU64>,
    /// The values the window thread reads every frame, from the event thread (T-192).
    mirror: Arc<Mirror>,
    /// The core has reported `pos` since the last load or insert (`moved_dir`).
    pos_synced: bool,
    /// The calls the window thread hands over, and their thread (T-192).
    calls: Option<std::sync::mpsc::Sender<Call>>,
    caller: Option<std::thread::JoinHandle<()>>,
    verbose: bool,
    /// T-221: the share of the framebuffer that is lit 1 s and 5 s after each size change and each
    /// file's first frame; with a `--log-file` these and the size changes go into libmpv's own log
    /// (`print-text`), so a broken tile on the owner's screen leaves numbers in the log a controller
    /// keeps. T-285 (D-316): the samples run on every core, log or not, for the black watch.
    render_note: RenderNote,
    /// T-217: `frame` drew this core (a new frame, a resize, or a redraw asked) since `take_drawn`.
    drawn: bool,
    /// T-399: the event log's word for this core (`viewer`, `tile`, `cell`).
    event_kind: &'static str,
    /// T-418: the last file's first drawn frame: this core's `loads()` then and the unix ms.
    first_frame: Option<(u64, u128)>,
    /// T-486: the unix ms of the `START_FILE` before that frame, when the core said one.
    first_asked: Option<u128>,
    /// T-217: draw the current frame again at the next `frame`, new or not.
    redraw: bool,
    /// T-256: libmpv handed this core a video frame (drawn, or taken by `take_hidden_frame`). Until
    /// then a new size gets a new texture (`target_step`).
    had_frame: bool,
    /// T-264: `frame` calls since the last `load`; the first `START_LINES` print under `--verbose`.
    passes: u32,
    /// T-268: the seek count the `vpass` lines last started over at (under `--verbose`).
    passes_seek: u64,
    /// T-266 (D-308): a clip tile's kept frames; None elsewhere and with no budget.
    ring: Option<ring::Ring>,
    /// T-266 (D-311): the last render drew a new video frame (libmpv's next-frame info: present,
    /// not a redraw, not a repeat), since `take_new_frame`.
    new_frame_drawn: bool,
    /// T-277: a render drew a video frame into this core's texture, ever (libmpv's next-frame info,
    /// as `new_frame_drawn`). Until then the texture holds only black: mpv reports a position before
    /// its first frame, which under load comes a second later.
    video_drawn: bool,
    /// D-328: when this core's close began (`begin_close`), the clock of its `CLOSE_WAIT`.
    close_began: Option<Instant>,
    /// D-328: nothing to wait on for the reply to the close's `vid no`: the core quit by itself, or
    /// libmpv refused the submit.
    close_answered: bool,
    /// T-526: whether this core draws PQ for a window in HDR.
    hdr: hdr::Switch,
    /// `HDR_OPTS` as the config and the profile left them.
    sdr_opts: [String; HDR_OPTS.len()],
}

/// T-526 (S37): what makes mpv draw PQ. `target-peak` stays the user's own; at mpv's own no light is squeezed.
const HDR_OPTS: [(&str, &str); 3] = [
    ("tone-mapping", "bt.2390"),
    ("target-prim", "bt.2020"),
    ("target-trc", "pq"),
];

/// The value of an `HDR_OPTS` option: `pq` while the window is in HDR, else `sdr`, what it was before. A
/// `tone-mapping` of the user's own stays in HDR too; hable (D-384) darkens all of it under a `target-peak`,
/// where bt.2390 squeezes only what is above.
fn hdr_value<'a>(name: &str, pq: &'a str, sdr: &'a str, on: bool) -> &'a str {
    if on && (name != "tone-mapping" || sdr == "hable") {
        pq
    } else {
        sdr
    }
}

/// T-256: what a core's texture needs before libmpv draws into it at `size`.
#[derive(Debug, PartialEq, Eq)]
enum TargetStep {
    /// None yet: a texture and framebuffer are made.
    Create,
    /// The size it has.
    Keep,
    /// A new size after libmpv's first video frame: the same texture, its storage reallocated.
    Resize,
    /// A new size before libmpv's first video frame: a new texture and framebuffer. Reallocating the
    /// storage there left a plain tile's frames black for good on the rig: 49 of 49 runs that made
    /// two sizes before mpv's `VO:` line went dark, 86 of 86 with one or none were lit, and the same
    /// path with a new texture per size was lit 15 of 15 (journal 0316). View tiles that did it
    /// stayed lit, so the trigger is narrower than the reallocation alone; what else it needs, and
    /// why libmpv or the driver then draws black, is not pinned (T-258).
    Replace,
}

fn target_step(have: Option<(i32, i32)>, size: (i32, i32), had_frame: bool) -> TargetStep {
    match have {
        None => TargetStep::Create,
        Some(h) if h == size => TargetStep::Keep,
        Some(_) if had_frame => TargetStep::Resize,
        Some(_) => TargetStep::Replace,
    }
}

/// T-221: the last framebuffer size change, and which of its two lit samples are taken.
#[derive(Debug, Default)]
struct RenderNote {
    /// The core has a `--log-file`: the notes go into it as `print-text` lines.
    logged: bool,
    since: Option<(std::time::Instant, (i32, i32))>,
    taken: u8,
    /// T-253: the last sample read dark: the next render at that size is read again, once.
    again: bool,
    /// T-269: the samples after each file's first frame.
    file: FileNote,
    /// T-269: this core's last pass (`frame` or `take_hidden_frame`), for `render gap` lines.
    last_pass: Option<std::time::Instant>,
    /// T-285: lit samples in a row that read black (`black_read`), 0 after any other.
    black_row: u8,
    /// T-285, T-438 (D-391): where this core's black watch stands.
    heal: Heal,
}

/// T-285 (D-316): a sample reads black when each of its three rows is lit under this share.
const BLACK_LIT: f32 = 0.02;

/// T-285: whether a lit sample `lit` (three rows) reads black.
fn black_read(lit: [f32; 3]) -> bool {
    lit.iter().all(|&v| v < BLACK_LIT)
}

/// T-438 (D-391, amends D-316): the black watch of one core. libmpv's VA-API decoder gave black
/// frames in some cores (the first started after a close on radeonsi, T-265) while software
/// decoding in the same core drew the video; but a video that opens on black (a film's first
/// seconds) reads the same. So two black samples on hardware only start a check: software gets one
/// sample, and when that one is lit, hardware gets one more. Only hardware black on both sides of a
/// lit software sample keeps software decoding.
#[derive(Debug, Default, Clone, PartialEq)]
enum Heal {
    /// On the core's own decoder, watching for two black samples in a row on hardware.
    #[default]
    Watch,
    /// Switched to software at `at` after hardware read black; its first settled sample decides.
    /// `want` is the `hwdec` option to go back to, `name` the hardware decoder that read black.
    Software {
        want: String,
        name: String,
        at: std::time::Instant,
    },
    /// Back on hardware at `at` after software read lit; its first settled sample decides.
    Hardware {
        want: String,
        name: String,
        at: std::time::Instant,
    },
    /// The black was the video's own: no watch until the file `loads` changes.
    Dark { loads: u64 },
    /// Hardware read black where software drew the picture: software for the core's life.
    Healed,
}

/// T-438: a check's leg counts a sample this long after its switch, and only on the leg's own
/// decoder (`hwdec-current`), so a frame the old decoder drew before the switch took hold decides
/// nothing.
const LEG_SETTLE: std::time::Duration = std::time::Duration::from_millis(500);

/// T-438: what the black watch does after a sample.
#[derive(Debug, PartialEq)]
enum HealStep {
    Nothing,
    /// Decode in software, for a check.
    ToSoftware,
    /// Software read lit: hardware again, for its own check.
    ToHardware,
    /// The black was the video's: back to (or stay on) the core's own decoder until the next file.
    VideoDark,
    /// Hardware read black, software lit, hardware black: software from now on.
    KeepSoftware,
}

/// T-438 (D-391): the black watch's next step after a sample taken at `now` (`black`: it read
/// black, `black_row` black samples in a row with it), on decoder `hwdec` (mpv's `hwdec-current`),
/// at file `loads`. A watch starts its check on two black samples in a row while the core decodes
/// in hardware (a name other than `no`); a check's leg decides on its first settled sample
/// (`LEG_SETTLE`, on the leg's own decoder). After a dark verdict a new file is watched again.
fn heal_step(
    heal: &Heal,
    black: bool,
    black_row: u8,
    hwdec: Option<&str>,
    loads: u64,
    now: std::time::Instant,
) -> HealStep {
    let hardware = hwdec.is_some_and(|h| !h.is_empty() && h != "no");
    let settled = |at: &std::time::Instant| now.saturating_duration_since(*at) >= LEG_SETTLE;
    match heal {
        Heal::Watch => {
            if black_row >= 2 && hardware {
                HealStep::ToSoftware
            } else {
                HealStep::Nothing
            }
        }
        Heal::Software { at, .. } if !settled(at) || hwdec != Some("no") => HealStep::Nothing,
        Heal::Software { .. } if black => HealStep::VideoDark,
        Heal::Software { .. } => HealStep::ToHardware,
        Heal::Hardware { at, .. } if !settled(at) || !hardware => HealStep::Nothing,
        Heal::Hardware { .. } if black => HealStep::KeepSoftware,
        Heal::Hardware { .. } => HealStep::VideoDark,
        Heal::Dark { loads: at } if *at != loads => {
            heal_step(&Heal::Watch, black, black_row, hwdec, loads, now)
        }
        Heal::Dark { .. } | Heal::Healed => HealStep::Nothing,
    }
}

/// T-269: a core's passes more than this far apart while it plays are a `render gap` line: vo_libmpv
/// waits this long for a render of a frame it queued before it logs `not being called or stuck`.
const RENDER_GAP: std::time::Duration = std::time::Duration::from_millis(200);

/// T-269: the ms between a core's last pass and this one when they are `RENDER_GAP` or more apart
/// and its video plays (a paused video asks for no render), else None.
fn render_gap(
    last: Option<std::time::Instant>,
    now: std::time::Instant,
    playing: bool,
) -> Option<u128> {
    let gap = now.duration_since(last?);
    (playing && gap >= RENDER_GAP).then_some(gap.as_millis())
}

/// T-269: when the samples after a file's first frame are due: 1 s and 5 s (`LIT_AFTER`) after the
/// first new video frame drawn once libmpv reported the file loaded (its FILE_LOADED count, whoever
/// asked for the file: blik, a socket's `playlist-next`, mpv's own `>` key).
#[derive(Debug, Default)]
struct FileNote {
    /// FILE_LOADED events seen.
    loads: u64,
    /// The loaded file's first new video frame drawn; None until it is.
    since: Option<std::time::Instant>,
    /// Samples taken since it.
    taken: u8,
}

impl FileNote {
    /// After a render at `now` (`video_frame`: it drew a new video frame) with `loads` files loaded:
    /// the s since the file's first frame when a sample is due now, else None.
    fn step(&mut self, loads: u64, video_frame: bool, now: std::time::Instant) -> Option<f32> {
        if loads != self.loads {
            self.loads = loads;
            self.since = None;
            self.taken = 0;
        }
        let Some(at) = self.since else {
            if video_frame && loads > 0 {
                self.since = Some(now);
            }
            return None;
        };
        let after = now.duration_since(at).as_secs_f32();
        let due = LIT_AFTER.get(usize::from(self.taken))?;
        if after < *due {
            return None;
        }
        self.taken += 1;
        Some(after)
    }
}

/// The lit samples after a size change: seconds after it.
const LIT_AFTER: [f32; 2] = [1.0, 5.0];

impl Video {
    /// Start the core: options, config, the renderer on eframe's OpenGL context. Called inside a
    /// frame (the context is current) on the first video. `log`: libmpv's own log file for this
    /// core (mpv's `log-file`, D-255).
    pub fn new(
        setup: &GlSetup,
        ctx: &egui::Context,
        cfg: &MpvConfig,
        role: Role,
        log: Option<&Path>,
        verbose: bool,
    ) -> Result<Video, String> {
        ffi::load()?;
        let t_create = crate::unix_ms_now();
        // SAFETY: plain constructor; null on failure
        let h = unsafe { ffi::mpv_create() };
        if h.is_null() {
            return Err("libmpv: mpv_create failed".into());
        }
        let dir = cfg.dir.clone().or_else(MpvConfig::default_dir);
        let dir_s = dir.as_ref().map(|d| d.to_string_lossy().into_owned());
        // "always": the end holds even with blik's neighbours after it in the playlist (T-129);
        // D-184's end rule decides what comes next. A tile is an mpv: its playlist plays through and
        // the last file holds (T-161, D-226).
        let keep_open = match role {
            Role::Viewer | Role::Strip => "always",
            Role::Tile | Role::Cell => "yes",
        };
        let bare = matches!(role, Role::Tile | Role::Strip);
        let mut opts: Vec<(&str, &str)> = vec![
            ("vo", "libmpv"),
            ("hwdec", "auto-safe"),
            // no `gpu-hwdec-interop` pick (T-132): mpv 0.42 routes ffnvcodec's "Cannot load
            // libcuda.so.1" through its log (8e88661), so libmpv's default `auto` stays quiet (D-195)
            ("keep-open", keep_open),
            ("idle", "yes"),
            ("terminal", "no"),
            // libmpv's embedding profile switches these off; mpv's own controls back on (D-180), the
            // osc off on a tile (T-369, D-394)
            ("osc", if bare { "no" } else { "yes" }),
            ("input-default-bindings", "yes"),
        ];
        // T-369 (D-394): a tile's core auto-loads no script from the folder (uosc, thumbfast)
        if bare {
            opts.push(("load-scripts", "no"));
        }
        // T-318 (D-326): before the config, so an mpv.conf's own `ao` wins
        let ao = if pipewire_down() {
            opts.push(("ao", AO_WITHOUT_PIPEWIRE));
            AO_WITHOUT_PIPEWIRE
        } else {
            "mpv's"
        };
        // D-384 (T-404, B-91): HDR tone-mapped with hable, the gl_video curve closest to the owner's
        // gpu-next mpv; before the config, so an mpv.conf's own `tone-mapping` wins (a profile, applied
        // after the start, too). SDR is untouched: gl_video maps only a source brighter than the screen
        opts.push(("tone-mapping", "hable"));
        if let Some(d) = dir_s.as_deref() {
            opts.push(("config-dir", d));
            opts.push(("config", "yes"));
        }
        // D-254: thumbfast's names of its own for this core, before the scripts start (a config's own
        // `script-opts-append` of either key wins over these); D-369: uosc's resting bar a fill, as
        // blik's picture bar, unless the folder's uosc.conf picks its own style
        let mut own: Vec<String> =
            thumbfast_names(CORES.fetch_add(1, Ordering::Relaxed) + 1).into();
        if !uosc_conf_names(dir.as_deref(), "timeline_style") {
            own.push(UOSC_BAR.to_string());
        }
        let own_opts = own.join(",");
        opts.push(("script-opts", own_opts.as_str()));
        // D-255: mpv opens (and truncates) it in mpv_initialize, at least at -v -v; the args are UTF-8
        let log_s = log.map(|p| p.to_string_lossy().into_owned());
        if let Some(l) = log_s.as_deref() {
            opts.push(("log-file", l));
            if verbose {
                println!("blik: video log {l}");
            }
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
            // SAFETY: the handle mpv_create gave, no render context on it yet, not used after this
            unsafe { ffi::mpv_terminate_destroy(h) };
            return Err(format!("libmpv: initialize: {}", err(r)));
        }
        let handle = Arc::new(Handle(h));
        let partial = Partial(Arc::clone(&handle));
        if let Some(p) = cfg.profile.as_deref() {
            if let Err(e) = partial.apply_profile(p, &own, !bare, verbose) {
                partial.quit_and_destroy();
                return Err(e);
            }
        }
        // T-526: what an HDR switch puts back
        let sdr_opts = HDR_OPTS.map(|(k, _)| get(h, k).unwrap_or_else(|| "auto".into()));
        // T-504: what the folder and the profile would have loaded
        let idle_scripts = if role == Role::Strip {
            let named = get(handle.0, "scripts").unwrap_or_default();
            let n = new_scripts("", &named).len() + folder_scripts(dir.as_deref());
            if verbose && n > 0 {
                println!("blik: video strip leaves {n} mpv scripts out");
            }
            n
        } else {
            0
        };
        // T-369 (D-394): no osc on a tile whatever its mpv.conf or profile set (mpv loads and
        // unloads its own osc as the option changes)
        if bare {
            command(handle.0, &["set", "osc", "no"]);
        }
        // T-495, T-524: a seek or a volume by key shows on blik's strip, not on a second bar of mpv's
        if role == Role::Strip {
            command(handle.0, &["set", "osd-bar", "no"]);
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
        standard_state(&setup.gl);
        // SAFETY: valid handle and params; `gpa` outlives the call (libmpv loads its GL functions here)
        let r = unsafe { ffi::mpv_render_context_create(&mut rc, h, params.as_mut_ptr()) };
        if r < 0 {
            partial.quit_and_destroy();
            return Err(format!("libmpv: OpenGL renderer: {}", err(r)));
        }
        // T-192: the values the window thread reads every frame, heard here (`Mirror`)
        let mirror = Arc::new(Mirror::new());
        let wake: &'static Wake = Box::leak(Box::new(Wake {
            pending: AtomicBool::new(false),
            ctx: ctx.clone(),
            mirror: Arc::clone(&mirror),
            verbose,
            updates: AtomicU32::new(0),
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
        let started = Arc::new(AtomicBool::new(false));
        // the end of a file wakes the window (D-184): with keep-open mpv sends no end-file, only
        // this property change
        for (id, prop, format) in [
            (EOF_ID, "eof-reached", ffi::FORMAT_FLAG_OBSERVE),
            (PLAYLIST_POS_ID, "playlist-pos", ffi::FORMAT_INT64_OBSERVE),
            (PAUSE_ID, "pause", ffi::FORMAT_FLAG_OBSERVE),
            (TIME_POS_ID, "time-pos", ffi::FORMAT_DOUBLE_OBSERVE),
            (FULLSCREEN_ID, "fullscreen", ffi::FORMAT_FLAG_OBSERVE),
            (DURATION_ID, "duration", ffi::FORMAT_DOUBLE_OBSERVE),
            (VOLUME_ID, "volume", ffi::FORMAT_DOUBLE_OBSERVE),
            (MUTE_ID, "mute", ffi::FORMAT_FLAG_OBSERVE),
            (DROPS_ID, "frame-drop-count", ffi::FORMAT_INT64_OBSERVE),
            (VO_ID, "vo-configured", ffi::FORMAT_FLAG_OBSERVE),
        ]
        .into_iter()
        .chain(
            INFO_PROPS
                .iter()
                .enumerate()
                .map(|(i, p)| (INFO_BASE + i as u64, *p, ffi::FORMAT_STRING)),
        ) {
            let name = CString::new(prop).expect("no NUL");
            // SAFETY: valid handle, a NUL-terminated name
            let rc = unsafe { ffi::mpv_observe_property(handle.0, id, name.as_ptr(), format) };
            if rc < 0 {
                eprintln!("blik: libmpv refused to watch `{prop}`: {}", err(rc));
            }
        }
        // the tiles' layout takes each video's own shape (T-161): read on the event thread, never by
        // a blocking get on the window thread
        let aspect = Arc::new(AtomicU32::new(0));
        let name = CString::new("video-params/aspect").expect("no NUL");
        // SAFETY: valid handle, a NUL-terminated name
        unsafe {
            ffi::mpv_observe_property(
                handle.0,
                ASPECT_ID,
                name.as_ptr(),
                ffi::FORMAT_DOUBLE_OBSERVE,
            )
        };
        // a seek that starts and ends between two socket polls still reaches a controller (T-188)
        let seeks = Arc::new(AtomicU64::new(0));
        let name = CString::new("seeking").expect("no NUL");
        // SAFETY: valid handle, a NUL-terminated name
        unsafe {
            ffi::mpv_observe_property(
                handle.0,
                SEEKING_ID,
                name.as_ptr(),
                ffi::FORMAT_FLAG_OBSERVE,
            )
        };
        // T-409 (D-387): mpv's info lines, for its "Screenshot: 'PATH'" (`is_screenshot`), which a
        // key, uosc's menu and a socket's command all write; the other lines (a score a file) leave
        // the window asleep
        let level = CString::new("info").expect("no NUL");
        // SAFETY: valid handle, a NUL-terminated level name
        unsafe { ffi::mpv_request_log_messages(handle.0, level.as_ptr()) };
        let events = {
            let h = Arc::clone(&handle);
            let flag = Arc::clone(&shutdown);
            let playing = Arc::clone(&started);
            let shape = Arc::clone(&aspect);
            let seek_count = Arc::clone(&seeks);
            let heard = Arc::clone(&mirror);
            let ctx = ctx.clone();
            std::thread::Builder::new()
                .name("blik-mpv-events".into())
                .spawn(move || loop {
                    // SAFETY: the only thread that waits on this handle
                    let ev = unsafe { &*ffi::mpv_wait_event(h.0, -1.0) };
                    if ev.event_id == ffi::EVENT_SHUTDOWN {
                        flag.store(true, Ordering::Release);
                        // T-415: a close waiting on the vo (`vo_first`) learns the core is gone
                        heard.nudge();
                        ctx.request_repaint();
                        return;
                    }
                    // the window wakes for every event, twice (egui's settle frame), except
                    // `time-pos` (each frame: the frame wakes it already) and a socket's
                    // properties (once, T-126's way)
                    let mut wake = Wake2::Twice;
                    match ev.event_id {
                        ffi::EVENT_START_FILE => {
                            playing.store(false, Ordering::Release);
                            heard.eof.store(false, Ordering::Release);
                            heard
                                .kind
                                .store(hdr::Kind::Unknown.code(), Ordering::Release);
                            // T-486: when, before the path's read below calls into the core
                            let now = crate::unix_ms_now();
                            heard.started_unix.store(now as u64, Ordering::Release);
                            // T-353: which file started; this thread may call into the core
                            heard.note_start(get(h.0, "path"));
                            if let Ok(mut at) = heard.started.lock() {
                                *at = Some(Instant::now());
                            }
                        }
                        ffi::EVENT_FILE_LOADED => {
                            heard.loads.fetch_add(1, Ordering::AcqRel);
                        }
                        ffi::EVENT_LOG_MESSAGE => {
                            // SAFETY: a LOG_MESSAGE event's data is an mpv_event_log_message whose
                            // NUL-terminated strings stay valid until the next mpv_wait_event
                            let (prefix, text) = unsafe {
                                let m = &*(ev.data as *const ffi::mpv_event_log_message);
                                (CStr::from_ptr(m.prefix), CStr::from_ptr(m.text))
                            };
                            if is_screenshot(&prefix.to_string_lossy(), &text.to_string_lossy()) {
                                heard.screenshots.fetch_add(1, Ordering::AcqRel);
                            } else {
                                wake = Wake2::No;
                            }
                        }
                        // a script's message to its own clients: nothing of blik's
                        ffi::EVENT_CLIENT_MESSAGE => wake = Wake2::No,
                        // T-526: sent once the new file's video is set up, before its first frame
                        ffi::EVENT_VIDEO_RECONFIG => {
                            let kind = hdr::Kind::of(get(h.0, "video-params/gamma").as_deref());
                            heard.kind.store(kind.code(), Ordering::Release);
                        }
                        ffi::EVENT_COMMAND_REPLY if ev.reply_userdata == HDR_ID => {
                            heard.hdr_done.fetch_add(1, Ordering::AcqRel);
                        }
                        ffi::EVENT_PLAYBACK_RESTART => playing.store(true, Ordering::Release),
                        ffi::EVENT_COMMAND_REPLY if ev.reply_userdata == CLOSE_ACK_ID => {
                            heard.close_ack.store(true, Ordering::Release);
                            heard.nudge();
                        }
                        ffi::EVENT_PROPERTY_CHANGE
                            if matches!(
                                ev.reply_userdata,
                                EOF_ID
                                    | PLAYLIST_POS_ID
                                    | PAUSE_ID
                                    | TIME_POS_ID
                                    | FULLSCREEN_ID
                                    | DURATION_ID
                                    | VOLUME_ID
                                    | MUTE_ID
                                    | DROPS_ID
                                    | VO_ID
                            ) =>
                        {
                            // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                            let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                            // SAFETY: the format says what the data points at (NONE: unavailable)
                            unsafe { heard.store(ev.reply_userdata, prop) };
                            if matches!(ev.reply_userdata, TIME_POS_ID | DURATION_ID | DROPS_ID) {
                                wake = Wake2::No;
                            }
                        }
                        // the `i` overlay's values (T-211): the window reads them each frame it
                        // shows them, so none of them wakes it
                        ffi::EVENT_PROPERTY_CHANGE
                            if (INFO_BASE..INFO_BASE + INFO_PROPS.len() as u64)
                                .contains(&ev.reply_userdata) =>
                        {
                            // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                            let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                            // a changed value is read again as mpv's OSD prints it; NONE means
                            // unavailable now (this thread may call into the core, D-243 is the
                            // window's)
                            let text = (prop.format != ffi::FORMAT_NONE && !prop.name.is_null())
                                .then(|| {
                                    // SAFETY: valid handle; the event's name is NUL-terminated
                                    // and valid until the next mpv_wait_event
                                    let c =
                                        unsafe { ffi::mpv_get_property_osd_string(h.0, prop.name) };
                                    (!c.is_null()).then(|| {
                                        // SAFETY: libmpv's NUL-terminated string, ours to free
                                        let t = unsafe { CStr::from_ptr(c) }
                                            .to_string_lossy()
                                            .into_owned();
                                        // SAFETY: allocated by libmpv for this call
                                        unsafe { ffi::mpv_free(c.cast()) };
                                        t
                                    })
                                })
                                .flatten()
                                .filter(|t| !t.is_empty());
                            heard.set_info((ev.reply_userdata - INFO_BASE) as usize, text);
                            wake = Wake2::No;
                        }
                        ffi::EVENT_PROPERTY_CHANGE if ev.reply_userdata >= OBSERVE_BASE => {
                            // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                            let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                            let v = if prop.format == ffi::FORMAT_NODE && !prop.data.is_null() {
                                // SAFETY: a NODE's data points at an mpv_node, valid until the
                                // next mpv_wait_event
                                unsafe { node_json(&*(prop.data as *const ffi::Node)) }
                            } else {
                                serde_json::Value::Null
                            };
                            if let Ok(mut o) = heard.observed.lock() {
                                o.store(ev.reply_userdata, v);
                            }
                            wake = Wake2::Once;
                        }
                        ffi::EVENT_PROPERTY_CHANGE if ev.reply_userdata == ASPECT_ID => {
                            // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                            let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                            let reported = (prop.format == ffi::FORMAT_DOUBLE_OBSERVE
                                && !prop.data.is_null())
                            // SAFETY: a DOUBLE's data points at a double
                            .then(|| unsafe { *(prop.data as *const f64) });
                            // the only writer: a load and a store on this thread never race
                            let held = f32::from_bits(shape.load(Ordering::Acquire));
                            shape.store(held_aspect(held, reported).to_bits(), Ordering::Release);
                        }
                        ffi::EVENT_PROPERTY_CHANGE if ev.reply_userdata == SEEKING_ID => {
                            // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                            let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                            // SAFETY: a FLAG's data points at an int
                            let on = prop.format == ffi::FORMAT_FLAG_OBSERVE
                                && !prop.data.is_null()
                                && unsafe { *(prop.data as *const c_int) } != 0;
                            // T-192: the value before the count, so a reader that sees the count
                            // sees this value or a later one (`Video::seeking`)
                            heard.seeking.store(on, Ordering::Release);
                            if on {
                                seek_count.fetch_add(1, Ordering::AcqRel);
                            }
                        }
                        _ => {}
                    }
                    if ev.event_id != ffi::EVENT_NONE {
                        // a seek, a pause, the end: the OSC and the end-of-file check redraw
                        match wake {
                            Wake2::Twice => ctx.request_repaint(),
                            Wake2::Once => {
                                ctx.request_repaint_after(std::time::Duration::from_millis(1));
                            }
                            Wake2::No => {}
                        }
                    }
                })
                .map_err(|e| format!("libmpv: event thread: {e}"))?
        };
        let (calls, inbox) = std::sync::mpsc::channel::<Call>();
        let caller = {
            let h = Arc::clone(&handle);
            let m = Arc::clone(&mirror);
            let ask = ctx.clone();
            std::thread::Builder::new()
                .name("blik-mpv-calls".into())
                .spawn(move || {
                    // T-197, T-524: the keys that seek ahead or change the volume, from mpv's own bindings
                    // (its defaults and input.conf), read here once, off the window thread (D-243)
                    let bound = get_json(h.0, "input-bindings")
                        .map(|b| bound_keys(&b))
                        .unwrap_or_default();
                    if verbose {
                        println!("blik: video keys that seek ahead {}", bound.ahead.len());
                    }
                    #[expect(
                        let_underscore_drop,
                        reason = "set once per core: a second list keeps the first"
                    )]
                    let _ = m.bound.set(bound);
                    for call in inbox {
                        match call {
                            Call::Command(args) => {
                                let a: Vec<&str> = args.iter().map(String::as_str).collect();
                                let r = command(h.0, &a);
                                if verbose && r < 0 {
                                    println!(
                                        "blik: video call {}: {}",
                                        a.first().copied().unwrap_or(""),
                                        err(r)
                                    );
                                }
                            }
                            Call::AddTrack(cmd, path) => {
                                if command(h.0, &[cmd, &path]) < 0 {
                                    if let Ok(mut r) = m.refused.lock() {
                                        *r = Some(path);
                                    }
                                }
                                // the window reads the refusal, or the new track, in a frame of its own
                                ask.request_repaint();
                            }
                            Call::Append { files, mode, epoch } => {
                                let t0 = std::time::Instant::now();
                                let (added, refused) =
                                    append_files(&m.list_epoch, epoch, &files, |f| {
                                        command(h.0, &["loadfile", f, mode])
                                    });
                                if verbose {
                                    println!(
                                        "blik: tile list appended {added} ({mode}) in {} ms{}{}",
                                        t0.elapsed().as_millis(),
                                        if refused > 0 {
                                            format!(", {refused} refused")
                                        } else {
                                            String::new()
                                        },
                                        if added + refused < files.len() {
                                            ", the rest dropped: a later list replaced it"
                                        } else {
                                            ""
                                        }
                                    );
                                }
                            }
                            Call::Observe(id, name) => {
                                if let Ok(n) = CString::new(name) {
                                    // SAFETY: valid handle, a NUL-terminated name
                                    unsafe {
                                        ffi::mpv_observe_property(
                                            h.0,
                                            id,
                                            n.as_ptr(),
                                            ffi::FORMAT_NODE,
                                        )
                                    };
                                }
                            }
                            #[cfg(feature = "ipc")]
                            Call::Ask(ask, answering) => answering.answer(ask.run(h.0)),
                        }
                    }
                })
                .map_err(|e| format!("libmpv: calls thread: {e}"))?
        };
        if verbose {
            // T-264: libmpv's log counts from the process's first mpv_create, `create_ms` here
            println!(
                "blik: video core up (config {}, hwdec interop auto, ao {ao}) \
                 create_ms={t_create} unix_ms={}",
                dir_s.as_deref().unwrap_or("none"),
                crate::unix_ms_now()
            );
        }
        Ok(Video {
            h: handle,
            idle_scripts,
            rc,
            gl: Arc::clone(&setup.gl),
            wake,
            target: None,
            shutdown,
            mouse_in: AtomicBool::new(false),
            volume_key: std::cell::Cell::new(None),
            last_key: std::cell::Cell::new(None),
            mouse_at: AtomicU64::new(0),
            events: Some(events),
            current: None,
            started,
            end_taken: false,
            replays: false,
            screenshots_seen: 0,
            pos: 0,
            near: None,
            inserted: None,
            adopt: None,
            aspect,
            seeks,
            mirror,
            pos_synced: false,
            calls: Some(calls),
            caller: Some(caller),
            verbose,
            render_note: RenderNote {
                logged: log.is_some(),
                ..RenderNote::default()
            },
            drawn: false,
            event_kind: match role {
                Role::Viewer | Role::Strip => "viewer",
                Role::Tile | Role::Cell => "tile",
            },
            first_frame: None,
            first_asked: None,
            redraw: false,
            had_frame: false,
            passes: 0,
            passes_seek: 0,
            ring: None,
            new_frame_drawn: false,
            video_drawn: false,
            close_began: None,
            close_answered: false,
            hdr: hdr::Switch::default(),
            sdr_opts,
        })
    }

    /// Hand a command to the calls thread (T-192): the window thread never waits on libmpv's core.
    fn call(&self, args: &[&str]) {
        if let Some(c) = &self.calls {
            blik_core::besteffort::send(
                c,
                Call::Command(args.iter().map(|a| (*a).to_owned()).collect()),
            );
        }
    }

    /// A list's files to the calls thread, appended there in order (T-270), behind every call before.
    fn append_soon(&self, files: &[String], mode: &'static str, epoch: u64) {
        if let (Some(c), false) = (&self.calls, files.is_empty()) {
            blik_core::besteffort::send(
                c,
                Call::Append {
                    files: files.to_vec(),
                    mode,
                    epoch,
                },
            );
        }
    }

    /// A libmpv command without waiting (T-192), as a key's binding runs it.
    pub fn command_soon(&self, args: &[&str]) {
        self.call(args);
    }

    /// Add the audio or subtitle file `path` by mpv's `cmd` and select it (T-496), without waiting.
    pub fn add_track(&self, cmd: &'static str, path: &str) {
        if let Some(c) = &self.calls {
            blik_core::besteffort::send(c, Call::AddTrack(cmd, path.to_owned()));
        }
    }

    /// The file mpv could not add, once.
    pub fn refused_track(&self) -> Option<String> {
        self.mirror.refused.lock().ok()?.take()
    }

    /// Set a property without waiting (T-192): `pause` is known at once to the window thread.
    pub fn set_soon(&self, name: &str, value: &str) {
        if name == "pause" {
            self.mirror
                .pause
                .store(if value == "yes" { 2 } else { 1 }, Ordering::Release);
        }
        self.call(&["set", name, value]);
    }

    /// `pause` as the event thread last heard it (T-192); None until libmpv said.
    pub fn paused(&self) -> Option<bool> {
        match self.mirror.pause.load(Ordering::Acquire) {
            PAUSE_UNKNOWN => None,
            p => Some(p == 2),
        }
    }

    /// `fullscreen` as the event thread last heard it (T-196); None until libmpv said.
    pub fn fullscreen(&self) -> Option<bool> {
        match self.mirror.fullscreen.load(Ordering::Acquire) {
            PAUSE_UNKNOWN => None,
            f => Some(f == 2),
        }
    }

    /// `mute` as the event thread last heard it (T-223); None until libmpv said.
    pub fn muted(&self) -> Option<bool> {
        match self.mirror.mute.load(Ordering::Acquire) {
            PAUSE_UNKNOWN => None,
            m => Some(m == 2),
        }
    }

    /// The `i` overlay's properties (T-211), as `INFO_PROPS`, from libmpv's own events.
    pub fn info(&self) -> [Option<String>; INFO_PROPS.len()] {
        self.mirror
            .info
            .lock()
            .map(|i| i.clone())
            .unwrap_or_default()
    }

    /// The core's place in its own list (`playlist-pos`) as the event thread last heard it (T-231);
    /// None while unknown.
    pub fn playlist_index(&self) -> Option<usize> {
        usize::try_from(self.mirror.playlist_pos.load(Ordering::Acquire)).ok()
    }

    /// `duration` as the event thread last heard it (T-197); None while unknown.
    pub fn duration(&self) -> Option<f64> {
        let t = f64::from_bits(self.mirror.duration.load(Ordering::Acquire));
        t.is_finite().then_some(t)
    }

    /// `volume` as the event thread last heard it (T-369); None while unknown.
    pub fn volume(&self) -> Option<f64> {
        let v = f64::from_bits(self.mirror.volume.load(Ordering::Acquire));
        v.is_finite().then_some(v)
    }

    /// `time-pos` as the event thread last heard it (T-192); None while unknown.
    pub fn time_pos(&self) -> Option<f64> {
        let t = f64::from_bits(self.mirror.time_pos.load(Ordering::Acquire));
        t.is_finite().then_some(t)
    }

    /// A property a socket or blik's strip (T-495) observes, from libmpv's own events (T-192): the first read asks libmpv
    /// for them and returns None, as does every read until libmpv's first event; then the last
    /// value it sent (null while unavailable).
    pub fn observed(&self, name: &str) -> Option<serde_json::Value> {
        let mut o = self.mirror.observed.lock().ok()?;
        if let Some(id) = o.ask(name) {
            if let Some(c) = &self.calls {
                blik_core::besteffort::send(c, Call::Observe(id, name.to_owned()));
            }
            return None;
        }
        o.value(name).flatten()
    }

    /// The mpv scripts blik's strip left out (T-504), once.
    pub fn take_idle_scripts(&mut self) -> usize {
        std::mem::take(&mut self.idle_scripts)
    }

    /// How many seeks libmpv has started since this core came up (T-188).
    pub fn seek_starts(&self) -> u64 {
        self.seeks.load(Ordering::Acquire)
    }

    /// `frame-drop-count` as the event thread last heard it (T-217); None while unknown.
    pub fn drops(&self) -> Option<i64> {
        let d = self.mirror.drops.load(Ordering::Acquire);
        (d != POS_UNKNOWN).then_some(d)
    }

    /// Files this core has loaded (T-217): read before a load, a larger count later means the values
    /// read since belong to the new file.
    pub fn loads(&self) -> u64 {
        self.mirror.loads.load(Ordering::Acquire)
    }

    /// T-418: the last file's first drawn frame, as (`loads()` then, unix ms); a count above the one
    /// read when the file was asked for means the frame is that file's or a later one's.
    pub fn first_frame(&self) -> Option<(u64, u128)> {
        self.first_frame
    }

    /// T-486 (D-405): the unix ms of the core's `START_FILE` before `first_frame`'s frame, None when
    /// the core said none since the frame before (a seek's frame, a reload blik made).
    pub fn first_frame_asked(&self) -> Option<u128> {
        self.first_asked
    }

    /// `container-fps` (from the `i` overlay's values, T-211); None while unknown.
    pub fn fps(&self) -> Option<f64> {
        let i = INFO_PROPS.iter().position(|p| *p == "container-fps")?;
        self.info()[i]
            .as_deref()?
            .parse::<f64>()
            .ok()
            .filter(|f| *f > 0.0)
    }

    /// T-409 (D-387): whether the core wrote a screenshot since the last call (a key, uosc's menu or a
    /// socket's command). Under libmpv's render API mpv renders it in software, without HDR tone
    /// mapping, so an HDR video's file is brighter than the window (RESEARCH_libmpv section 2).
    pub fn take_screenshot(&mut self) -> bool {
        let n = self.mirror.screenshots.load(Ordering::Acquire);
        std::mem::replace(&mut self.screenshots_seen, n) != n
    }

    /// `video-params/gamma` (the transfer) as mpv's OSD prints it; None while unknown.
    pub fn transfer(&self) -> Option<String> {
        let i = INFO_PROPS.iter().position(|p| *p == "video-params/gamma")?;
        self.info()[i].clone()
    }

    /// The video's transfer is HDR (`video-params/gamma` pq or hlg; D-292); None while unknown.
    pub fn hdr(&self) -> Option<bool> {
        let i = INFO_PROPS.iter().position(|p| *p == "video-params/gamma")?;
        let g = self.info()[i].clone()?;
        Some(matches!(g.as_str(), "pq" | "hlg"))
    }

    /// `hwdec-current` as mpv's OSD prints it; None while unknown.
    pub fn hwdec_current(&self) -> Option<String> {
        let i = INFO_PROPS.iter().position(|p| *p == "hwdec-current")?;
        self.info()[i].clone()
    }

    /// T-217: whether `frame` drew since the last call (cleared by the read).
    pub fn take_drawn(&mut self) -> bool {
        std::mem::take(&mut self.drawn)
    }

    /// T-217: draw the current frame again at the next `frame`, new or not (a barrier makes sure the
    /// frame on screen is the one the position names).
    pub fn redraw(&mut self) {
        self.redraw = true;
    }

    /// T-266 (D-311): whether a render since the last call drew a new video frame.
    pub fn take_new_frame(&mut self) -> bool {
        std::mem::take(&mut self.new_frame_drawn)
    }

    /// T-277: whether this core's texture holds a video frame (a render drew one, ever); a texture
    /// shown before that is black.
    pub fn video_drawn(&self) -> bool {
        self.video_drawn
    }

    /// T-266 (D-308): keep this clip tile's share of `budget_mib` over `tiles` as frames at its
    /// target's size; a new share or size starts an empty ring, 0 frames none. On the GL context.
    pub fn ring_fit(&mut self, budget_mib: usize, tiles: usize) {
        let Some(size) = self.target.as_ref().map(|t| t.size) else {
            return;
        };
        let frames = blik_core::clip_screens::ring_frames(budget_mib, tiles, size.0, size.1);
        if self.ring.as_ref().is_some_and(|r| r.fits(frames, size)) {
            return;
        }
        if let Some(mut old) = self.ring.take() {
            if old.showing.is_some() {
                self.redraw = true;
            }
            old.free(&self.gl);
        }
        if self.verbose {
            println!(
                "blik: clip ring made: {frames} frames at {}x{} ({budget_mib} MiB over {tiles} tiles)",
                size.0, size.1
            );
        }
        self.ring = (frames > 0).then(|| ring::Ring::new(frames, size));
    }

    /// T-266 (D-311): copy the frame in the target now into the ring as `frame`.
    pub fn keep(&mut self, frame: i64) {
        if let (Some(r), Some(t)) = (self.ring.as_mut(), self.target.as_ref()) {
            if r.showing.is_none() {
                r.keep(&self.gl, t.fbo, frame);
            }
        }
    }

    /// The ring holds `frame`.
    pub fn kept(&self, frame: i64) -> bool {
        self.ring.as_ref().is_some_and(|r| r.has(frame))
    }

    /// Show the kept `frame` in place of the core's own (the core held from drawing over it until
    /// `show_live`); false when it is not kept.
    pub fn show_kept(&mut self, frame: i64) -> bool {
        match (self.ring.as_mut(), self.target.as_ref()) {
            (Some(r), Some(t)) => r.show(&self.gl, t.fbo, frame),
            _ => false,
        }
    }

    /// The core's own frame again, drawn at the next `frame`.
    pub fn show_live(&mut self) {
        if let Some(r) = self.ring.as_mut() {
            if r.showing.take().is_some() {
                self.redraw = true;
            }
        }
    }

    /// Nothing kept any longer (a zoom, a pan, a new file); the core's own frame shown.
    pub fn ring_clear(&mut self) {
        self.show_live();
        if let Some(r) = self.ring.as_mut() {
            r.clear();
        }
    }

    /// The kept frame shown in place of the core's own, if any.
    pub fn showing_kept(&self) -> Option<i64> {
        self.ring.as_ref().and_then(|r| r.showing)
    }

    /// The kept frames and the video memory their slots take.
    pub fn ring_use(&self) -> (usize, u64) {
        self.ring.as_ref().map_or((0, 0), |r| (r.kept(), r.bytes()))
    }

    /// `seeking` as the event thread heard it (T-192). Read after `seek_starts`: a count that went up
    /// with this still false means a seek began and ended between the two reads of a poll.
    pub fn seeking(&self) -> bool {
        self.mirror.seeking.load(Ordering::Acquire)
    }

    /// The video's display aspect (width / height), None until mpv first reports it (T-161); between
    /// two files and while a video starts again, the last one (T-222).
    pub fn aspect(&self) -> Option<f32> {
        let a = f32::from_bits(self.aspect.load(Ordering::Acquire));
        (a.is_finite() && a > 0.0).then_some(a)
    }

    /// A tile's list (T-161, D-226): the first file replaces what plays, the rest follow in mpv's own
    /// playlist, which plays them through as mpv does. False when mpv refused the first.
    pub fn load_list(&mut self, files: &[String]) -> bool {
        let Some(first) = files.first() else {
            return false;
        };
        // T-270: a new list number first, so an older list's files still queued are dropped (this
        // waits at most for the one `loadfile` the calls thread runs now)
        let epoch = {
            let mut e = self
                .mirror
                .list_epoch
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *e += 1;
            *e
        };
        if self.command(&["loadfile", first, "replace"]) < 0 {
            return false;
        }
        self.append_soon(&files[1..], "append", epoch);
        self.current = Some(PathBuf::from(first));
        self.end_taken = false;
        self.near = None;
        self.inserted = None;
        if self.verbose {
            println!("blik: tile list of {} loaded", files.len());
        }
        true
    }

    /// More files at the end of a tile's list (`loadlist` / `loadfile` append on its socket, T-169);
    /// `play` starts the first when nothing plays (mpv's `append-play`).
    #[cfg(feature = "ipc")]
    pub fn append_list(&mut self, files: &[String], play: bool) {
        let mode = if play { "append-play" } else { "append" };
        let epoch = *self
            .mirror
            .list_epoch
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.append_soon(files, mode, epoch);
        if self.verbose {
            println!("blik: tile list +{} ({mode})", files.len());
        }
    }

    /// Whether `path` is the file loaded now (a `load` of it would be a no-op).
    pub fn is_current(&self, path: &Path) -> bool {
        self.current.as_deref() == Some(path)
    }

    /// Play `path` (replacing what plays); a no-op when it is already loaded. True = a new load.
    /// blik's previous and next items stand around it in libmpv's playlist (T-129): uosc's prev /
    /// next / items act on a playlist, and blik follows the core's move (`moved`).
    pub fn load(&mut self, path: &Path, prev: Option<&str>, next: Option<&str>) -> bool {
        if self.current.as_deref() == Some(path) {
            return false;
        }
        let s = path.to_string_lossy();
        if self.adopt.take().as_deref() == Some(path) {
            // T-353: the core plays it already (its own load); blik's list followed it, so only
            // the neighbours are blik's to add, once it plays
            self.near = Some((prev.map(str::to_owned), next.map(str::to_owned)));
            self.inserted = None;
            self.pos = 0;
            self.pos_synced = false;
            self.passes = 0;
            self.end_taken = false;
            self.current = Some(path.to_path_buf());
            if self.verbose {
                println!("blik: video adopted {s} unix_ms={}", crate::unix_ms_now());
            }
            return true;
        }
        if let Ok(mut starts) = self.mirror.starts.lock() {
            starts.clear();
        }
        let r = self.command(&["loadfile", &s, "replace"]);
        // the neighbours join once the file plays (`moved`): inserted before the core picked its
        // entry, the one at index 0 played instead (seen in video-test's uosc part)
        self.near = Some((prev.map(str::to_owned), next.map(str::to_owned)));
        self.inserted = None;
        self.pos = 0;
        if self.verbose {
            println!("blik: video load {s} {r} unix_ms={}", crate::unix_ms_now());
        }
        self.passes = 0;
        self.current = Some(path.to_path_buf());
        self.started.store(false, Ordering::Release);
        self.mirror.eof.store(false, Ordering::Release);
        self.mirror
            .kind
            .store(hdr::Kind::Unknown.code(), Ordering::Release);
        self.hdr.new_file();
        // the last file's position and length are not this one's (T-197)
        self.mirror
            .time_pos
            .store(f64::NAN.to_bits(), Ordering::Release);
        self.mirror
            .duration
            .store(f64::NAN.to_bits(), Ordering::Release);
        self.pos_synced = false;
        self.end_taken = false;
        self.wake.pending.store(true, Ordering::Release);
        true
    }

    /// T-353: the file the core started by itself before blik's neighbours were in (uosc's prev /
    /// next on a one-file playlist go through the folder), once. blik's list goes to it and the next
    /// `load` of it adopts what plays; a file the list does not hold is `reload`ed over.
    /// T-465: after the neighbours went in, a start of any file but them is the core's own load
    /// too (`late_stray`); its `loadfile` replaced the playlist blik built, so blik loads afresh
    /// instead of adopting: the file blik's list moved to, or blik's own file again.
    pub fn strayed(&mut self) -> Option<PathBuf> {
        let before = self.near.is_some();
        if !before && self.inserted.is_none() {
            return None;
        }
        let current = self.current.as_ref()?.to_string_lossy().into_owned();
        let to = {
            let starts = self.mirror.starts.lock().ok()?;
            let to = match self.inserted.as_ref().filter(|_| !before) {
                Some(near) => late_stray(&starts, &current, near),
                None => stray_of(&starts, &current),
            };
            PathBuf::from(to?)
        };
        self.near = None;
        self.inserted = None;
        self.adopt = before.then(|| to.clone());
        Some(to)
    }

    /// The core plays a file blik's list does not hold (T-353): blik's own file again at the next
    /// `load`.
    pub fn reload(&mut self) {
        self.current = None;
        self.adopt = None;
    }

    /// The core moved to blik's previous (-1) or next (1) item by itself: uosc's prev / next or its
    /// playlist menu (T-129). blik moves its list the same way, and the next `load` replaces it.
    /// Once per move: the position it reports becomes the known one.
    pub fn moved(&mut self) -> Option<i64> {
        self.current.as_ref()?;
        if self.near.is_some() {
            if self.started.load(Ordering::Acquire) {
                let (prev, next) = self.near.take().unwrap_or_default();
                // through the calls thread (T-192): the file's first frames are when libmpv's vo
                // waits for a render
                if let Some(p) = prev.as_deref() {
                    self.call(&["loadfile", p, "insert-at", "0"]);
                }
                if let Some(n) = next.as_deref() {
                    self.call(&["loadfile", n, "append"]);
                }
                // the current file's index once both are in; `moved_dir` waits until the event
                // thread hears the core say it
                self.pos = i64::from(prev.is_some());
                self.pos_synced = false;
                self.inserted = Some((prev, next));
            }
            return None;
        }
        let seen = self.mirror.playlist_pos.load(Ordering::Acquire);
        if self.inserted.is_some() {
            let current = self.current.as_ref()?.to_string_lossy();
            let own_last = self
                .mirror
                .starts
                .lock()
                .ok()
                .is_some_and(|s| s.last().is_some_and(|l| l.as_str() == current.as_ref()));
            if move_waits(seen, self.pos, self.pos_synced, own_last) {
                return None;
            }
        }
        moved_dir(seen, &mut self.pos, &mut self.pos_synced)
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

    /// Run a synchronous libmpv call made on the window thread; under `--verbose` a call that waited
    /// over 5 ms prints `blik: mpv wait <what> <name> ms=<n> unix_ms=<its end>` (T-192: the window
    /// thread is libmpv's render thread, and a wait there on libmpv's core stalls the core's own
    /// wait for a render, D-243).
    fn timed<T>(&self, what: &str, name: &str, f: impl FnOnce() -> T) -> T {
        let t0 = std::time::Instant::now();
        let r = f();
        let ms = t0.elapsed().as_secs_f32() * 1000.0;
        if self.verbose && ms > 5.0 {
            println!(
                "blik: mpv wait {what} {name} ms={ms:.1} unix_ms={}",
                crate::unix_ms_now()
            );
        }
        r
    }

    /// A libmpv command; returns libmpv's code (negative = error).
    pub fn command(&self, args: &[&str]) -> i32 {
        // the command's name only: its arguments can be a path
        self.timed("command", args.first().copied().unwrap_or(""), || {
            command(self.h.0, args)
        })
    }

    /// A property as a string (`None` when it is unavailable now).
    pub fn get(&self, name: &str) -> Option<String> {
        self.timed("get", name, || get(self.h.0, name))
    }

    /// A property in its own type, as mpv's JSON IPC answers it (`None` when it is unavailable
    /// now): numbers stay numbers, strings strings, lists and maps (track-list, metadata) JSON.
    #[cfg(feature = "ipc")]
    pub fn get_json(&self, name: &str) -> Option<serde_json::Value> {
        self.timed("get_json", name, || get_json(self.h.0, name))
    }

    /// Set a property from its string form; libmpv's code.
    pub fn set(&self, name: &str, value: &str) -> i32 {
        if name == "pause" {
            // T-192: the window thread knows at once (`paused`), the event thread confirms
            self.mirror
                .pause
                .store(if value == "yes" { 2 } else { 1 }, Ordering::Release);
        }
        self.timed("set", name, || set(self.h.0, name, value))
    }

    /// The core's calls thread, for a socket request answered there (T-264); None once closed.
    #[cfg(feature = "ipc")]
    pub fn asker(&self) -> Option<Asker> {
        Some(Asker {
            calls: self.calls.clone()?,
            mirror: Arc::clone(&self.mirror),
        })
    }

    /// The video sits on its last frame (keep-open): Right moves on to the next file (D-180).
    pub fn at_end(&self) -> bool {
        // T-192: as the event thread heard it, never a wait on the core
        self.started.load(Ordering::Acquire) && self.mirror.eof.load(Ordering::Acquire)
    }

    /// mpv's binding of the key `name` (input.conf spelling) seeks past the end of the file playing
    /// now (T-197): mpv without keep-open ends there at once; under blik's keep-open the core first
    /// decodes its way to the last frame (0.3 to 2 s). From the event thread's values only.
    pub fn seek_past_end(&self, name: &str) -> bool {
        let Some(secs) = self.mirror.bound.get().and_then(|b| b.ahead.get(name)) else {
            return false;
        };
        let duration = f64::from_bits(self.mirror.duration.load(Ordering::Acquire));
        self.started.load(Ordering::Acquire)
            && duration.is_finite()
            && duration > 0.0
            && self.time_pos().is_some_and(|t| t + secs >= duration)
    }

    /// The end of this load, taken now by blik itself (T-197: a seek past the end): the core's own
    /// end afterwards is not a second one.
    pub fn end_now(&mut self) {
        self.end_taken = true;
    }

    /// The same file from its start, its end still to come (T-497: a list of one file looped).
    pub fn again(&mut self) {
        self.replays = true;
        if self.verbose {
            println!("blik: video again");
        }
        self.command_soon(&["seek", "0", "absolute"]);
    }

    /// The end of this load, once (D-184: `[video] at_end = "next"` moves on by itself).
    pub fn take_end(&mut self) -> bool {
        // played again: once it left its end, the next end counts
        if self.replays && !self.at_end() {
            self.replays = false;
            self.end_taken = false;
        }
        if self.end_taken || !self.at_end() {
            return false;
        }
        self.end_taken = true;
        true
    }

    /// Hand a key to mpv by its input.conf name (`keypress`): its bindings act on it.
    pub fn key(&self, name: &str) {
        let now = Instant::now();
        if (self.mirror.bound.get()).is_some_and(|b| b.volume.contains(name)) {
            self.volume_key.set(Some(now));
        }
        self.last_key.set(Some((self.seek_starts(), now)));
        self.call(&["keypress", name]);
        if self.verbose {
            println!("blik: video key {name}");
        }
    }

    /// When a key or the wheel last asked this core for another volume (T-524), at 0 and at the top too.
    pub fn volume_key(&self) -> Option<Instant> {
        self.volume_key.get()
    }

    /// Whether a seek started since the last key or wheel turn, said once per key (T-495).
    pub fn key_sought(&self) -> bool {
        let Some((before, at)) = self.last_key.get() else {
            return false;
        };
        let sought = self.seek_starts() > before;
        if sought || at.elapsed() > KEYS_SEEK {
            self.last_key.set(None);
        }
        sought
    }

    /// The pointer moved to (x, y) in the video area's pixels (mpv's OSD coordinates). T-448: a
    /// motion that moved no pixel (a sub-pixel step) sends nothing while the core has the pointer,
    /// so uosc's bar under a still pointer stays asleep; after a leave the same pixel enters again.
    pub fn mouse_move(&self, x: i32, y: i32) {
        let at = mouse_place(x, y);
        let was_in = self.mouse_in.swap(true, Ordering::Relaxed);
        let last = self.mouse_at.swap(at, Ordering::Relaxed);
        if !mouse_sends(was_in, last, at) {
            return;
        }
        self.call(&["mouse", &x.to_string(), &y.to_string()]);
    }

    /// The pointer left this core's area (another tile, out of the window; T-343): mpv's own leave key,
    /// as its VO sends it. mpv 0.41.0's `keypress` feeds the key with `force_mouse` (input.c
    /// `feed_key`), which clears `mouse-pos`'s `hover` and tells its observers, so uosc and mpv's OSC
    /// hide their bars there. Once per leave: the next `mouse` inside enters again (command.c
    /// `cmd_mouse`).
    pub fn mouse_leave(&self) {
        if self.mouse_in.swap(false, Ordering::Relaxed) {
            self.call(&["keypress", "MOUSE_LEAVE"]);
            if self.verbose {
                println!("blik: video mouse leave");
            }
        }
    }

    /// blik's pause for a click (`--keys=mpv`'s right click, D-337): mpv's `cycle pause`, off the
    /// window thread like every call.
    pub fn cycle_pause(&self) {
        self.call(&["cycle", "pause"]);
        if self.verbose {
            println!("blik: video mouse MBTN_RIGHT -> cycle pause (--keys=mpv)");
        }
    }

    /// A mouse button (MBTN_LEFT, MBTN_RIGHT ...) went down or up.
    pub fn button(&self, name: &str, down: bool) {
        self.call(&[if down { "keydown" } else { "keyup" }, name]);
        if self.verbose {
            println!(
                "blik: video mouse {name} {}",
                if down { "down" } else { "up" }
            );
        }
    }

    /// Draw the current frame into the framebuffer when libmpv has one, at `size` pixels, and return
    /// the texture egui shows. Called once per frame while a video is on screen, inside eframe's
    /// frame (its OpenGL context is current).
    /// T-256: a video frame libmpv has waiting, taken without drawing it, for a core that has no
    /// texture yet (a plain tile before mpv reports its video's shape). mpv's core thread waits for
    /// its first frame after a start to be shown (`vo_wait_frame`, player/video.c), and vo_libmpv
    /// waits up to 200 ms for the render (`flip_page`); the shape reaches blik only from the core
    /// thread, so a tile that waited for it before drawing waited out those 200 ms every time
    /// (journal 0316). The frame taken stays libmpv's current one: the texture made at the shape's
    /// size draws it. Returns whether one was taken.
    pub fn take_hidden_frame(&mut self) -> bool {
        self.note_pass();
        if !self.take_undrawn() {
            return false;
        }
        self.had_frame = true;
        if self.render_note.logged {
            self.call(&["print-text", "blik: first frame taken before the shape"]);
        }
        true
    }

    /// The video frame libmpv has waiting, taken without drawing it (`SKIP_RENDERING`): vo_libmpv's
    /// `flip_page` waits up to 200 ms for exactly this. False when none was waiting.
    fn take_undrawn(&self) -> bool {
        // SAFETY: valid render context
        if unsafe { ffi::mpv_render_context_update(self.rc) } & ffi::UPDATE_FRAME == 0 {
            return false;
        }
        // SAFETY: valid render context; as `frame`, each render call follows a reported swap
        unsafe { ffi::mpv_render_context_report_swap(self.rc) };
        let mut skip: c_int = 1;
        let mut block: c_int = 0;
        let mut rp = [
            ffi::mpv_render_param {
                type_: ffi::PARAM_SKIP_RENDERING,
                data: (&mut skip as *mut c_int).cast(),
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_BLOCK_FOR_TARGET_TIME,
                data: (&mut block as *mut c_int).cast(),
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];
        // SAFETY: valid render context, params alive through the call
        let r = unsafe { ffi::mpv_render_context_render(self.rc, rp.as_mut_ptr()) };
        if r < 0 {
            eprintln!("blik: video render: {}", err(r));
            return false;
        }
        true
    }

    /// T-267: mpv lets its vo go before the render context is freed, while this thread still takes
    /// the frames the vo queues. `mpv_render_context_free` stops the video and waits for the vo to
    /// go (v0.41.0 vo_libmpv.c:252-297), but a vo in `flip_page` waits up to 200 ms for a render of
    /// the frame it queued (vo_libmpv.c:504-521), and nothing renders while this thread sits in the
    /// free: every close with a frame queued waited out those 200 ms. `vid=no` (with
    /// `force-window=no`) makes the core drop its vo at once (player/playloop.c
    /// `handle_force_window`); meanwhile each queued frame is taken undrawn, until `vo-configured`
    /// says the vo is gone or `CLOSE_WAIT` passed (D-328; 500 ms before it). Then the free has no vo
    /// to wait for. Returns whether the core answered `vid no` (its reply, `CLOSE_ACK_ID`) and let
    /// its vo go: a core that never answers is stuck in libmpv, and the free, which stops the video
    /// through that core's loop, would wait on it for good (D-328), configured vo or not.
    fn vo_first(&mut self) -> bool {
        self.begin_close();
        let t0 = self.close_began.unwrap_or_else(Instant::now);
        let until = t0 + CLOSE_WAIT;
        let mut taken = 0u32;
        let gone = loop {
            let seen = self.mirror.nudge_count();
            // T-415: a core that quit by itself (mpv's `q` on a video): this core's event thread
            // ended at the shutdown event, so no `vo-configured` change is heard again and the wait
            // sat out all of CLOSE_WAIT behind a "starting the video" text (bug.md, 2026-12-04).
            // While it waits for its clients the core still serves its dispatch queue (mpv
            // player/client.c `mp_shutdown_clients` -> `mp_wait_events`), so the free's own
            // `kill_video_async` takes the vo down (vo_libmpv.c `mpv_render_context_free`)
            if self.shut_down() {
                break true;
            }
            let answered = self.close_answered || self.mirror.close_ack.load(Ordering::Acquire);
            if answered && self.mirror.vo.load(Ordering::Acquire) != 2 {
                break true;
            }
            if self.take_undrawn() {
                taken += 1;
            }
            if Instant::now() >= until {
                break false;
            }
            self.mirror.wait_nudge(seen, until);
        };
        if self.verbose {
            println!(
                "blik: video close vo {} in {} ms, {taken} frame(s) taken undrawn",
                if gone { "gone" } else { "still up" },
                t0.elapsed().as_millis()
            );
        }
        gone
    }

    /// T-526: whether the window can be in HDR for this core's video. The next `frame` acts on it.
    pub fn allow_hdr(&mut self, may: bool) {
        self.hdr.may = may;
    }

    /// The texture is PQ in BT.2020: the window that draws it needs the tag.
    pub fn in_hdr(&self) -> bool {
        self.hdr.on
    }

    /// T-526: ask mpv for the drawing the file and the window need (`hdr`). True: nothing new is drawn yet.
    fn hdr_hold(&mut self) -> bool {
        let kind = hdr::Kind::from_code(self.mirror.kind.load(Ordering::Acquire));
        let done = self.mirror.hdr_done.load(Ordering::Acquire);
        let was = self.hdr.on;
        let now = Instant::now();
        let step = self.hdr.step(kind, done, now);
        if let Some(on) = step.ask {
            let last = HDR_OPTS.len() - 1;
            for (i, ((name, pq), sdr)) in HDR_OPTS.iter().zip(&self.sdr_opts).enumerate() {
                let value = hdr_value(name, pq, sdr, on);
                let id = if i == last { HDR_ID } else { 0 };
                let r = command_async_id(self.h.0, id, &["set", name, value]);
                if r < 0 {
                    eprintln!("blik: libmpv refused {name}={value}: {}", err(r));
                }
            }
        }
        if step.hold {
            // taken, not drawn: mpv's core answers nothing while its frame waits (`take_hidden_frame`)
            if self.wake.pending.swap(false, Ordering::AcqRel) && self.take_undrawn() {
                (self.hdr.took, self.had_frame) = (true, true);
            }
            self.wake.ctx.request_repaint_after(self.hdr.left(now));
        }
        self.redraw |= step.redraw;
        if self.verbose && self.hdr.on != was {
            println!("blik: video drawn as {}", if was { "SDR" } else { "HDR" });
        }
        step.hold
    }

    pub fn frame(&mut self, frame: &mut eframe::Frame, size: (i32, i32)) -> egui::TextureId {
        self.note_pass();
        // SAFETY: valid render context; tells libmpv a frame was presented (its timing)
        unsafe { ffi::mpv_render_context_report_swap(self.rc) };
        let was = self.target.as_ref().map(|t| t.size);
        let (fbo, id, fresh) = {
            let (t, fresh) = self.target(frame, size);
            (t.fbo, t.id, fresh)
        };
        if fresh {
            self.note_size(was, size);
        }
        if self.hdr_hold() {
            // a new target is black until the draw after the wait
            self.redraw |= fresh;
            return id;
        }
        // a new or resized texture holds only black (cleared in `target`): draw mpv's current frame
        // into it now, since a resize is no new frame and mpv sets no UPDATE_FRAME for it; a picture
        // or a paused video would show black (before T-179 the GPU's leftovers) until its next frame
        let mut draw = fresh || std::mem::take(&mut self.redraw);
        // a frame taken while mpv was asked about HDR is drawn now, as new as it was then
        let took = std::mem::take(&mut self.hdr.took);
        let mut new_frame = took;
        if self.wake.pending.swap(false, Ordering::AcqRel) {
            // SAFETY: valid render context
            let flags = unsafe { ffi::mpv_render_context_update(self.rc) };
            new_frame |= flags & ffi::UPDATE_FRAME != 0;
        }
        draw |= new_frame;
        // T-266 (D-311): whether this render is a new video frame, not a redraw or a repeat
        let video_frame = took
            || new_frame && {
                let f = next_frame_flags(self.rc);
                f & ffi::FRAME_INFO_PRESENT != 0
                    && f & (ffi::FRAME_INFO_REDRAW | ffi::FRAME_INFO_REPEAT) == 0
            };
        if let Some(r) = self.ring.as_mut() {
            // a new size holds none of the kept copies; a new video frame is never hidden
            if fresh || video_frame {
                if let (Some(k), true) = (r.showing.take(), self.verbose) {
                    let why = if fresh {
                        "a new target"
                    } else {
                        "a new video frame"
                    };
                    println!("blik: clip ring let go of frame {k}: {why}");
                }
            }
            if r.showing.is_some() {
                // a kept frame is in the target: no draw over it (a redraw request never blocks
                // libmpv's vo, vo_libmpv.c:527-528)
                draw = false;
            }
        }
        // T-264: the first passes after a load, whether an update was pending and a render ran;
        // T-268: and after each seek (a seek's waits come 0.25-0.64 s after it, B-76)
        if self.verbose {
            let seeks = self.seeks.load(Ordering::Acquire);
            if seeks != self.passes_seek {
                self.passes_seek = seeks;
                self.passes = 0;
                self.wake.updates.store(0, Ordering::Relaxed);
                println!("blik: vpass seek {seeks} unix_ms={}", crate::unix_ms_now());
            }
        }
        if self.verbose && self.passes < START_LINES {
            println!(
                "blik: vpass unix_ms={} n={} new_frame={new_frame} draw={draw} fresh={fresh}",
                crate::unix_ms_now(),
                self.passes
            );
        }
        self.passes = self.passes.saturating_add(1);
        if draw {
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
            let t_render = std::time::Instant::now();
            standard_state(&self.gl);
            // SAFETY: valid render context, params alive through the call
            let r = unsafe { ffi::mpv_render_context_render(self.rc, rp.as_mut_ptr()) };
            if r >= 0 {
                self.note_lit(fbo, size);
                self.note_file(fbo, size, video_frame);
                self.drawn = true;
                self.had_frame |= new_frame;
                self.new_frame_drawn |= video_frame;
                self.video_drawn |= video_frame;
            }
            // SAFETY: back to eframe's own framebuffer
            unsafe { self.gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
            if r < 0 {
                eprintln!("blik: video render: {}", err(r));
            }
            // T-184: one line per video frame blik draws (when, and the render call's time), so a
            // bench run can place a stall: libmpv's frames arriving late or blik's frame taking long
            if self.verbose {
                println!(
                    "blik: vframe unix_ms={} render_ms={:.2}",
                    crate::unix_ms_now(),
                    t_render.elapsed().as_secs_f32() * 1000.0
                );
            }
        }
        id
    }

    /// T-221: a framebuffer size change: its lit samples are due again, and with a log file a line.
    fn note_size(&mut self, was: Option<(i32, i32)>, size: (i32, i32)) {
        let note = &mut self.render_note;
        let size = (size.0.max(1), size.1.max(1));
        note.since = Some((std::time::Instant::now(), size));
        note.taken = 0;
        note.again = false;
        if !note.logged {
            return;
        }
        let was = was.map_or("new".to_string(), |(w, h)| format!("was {w}x{h}"));
        self.call(&[
            "print-text",
            &format!("blik: render {}x{} ({was})", size.0, size.1),
        ]);
    }

    /// T-221: 1 s and 5 s after a size change, right after a render into `fbo`, the share of three
    /// rows (a quarter, half and three quarters down) with any channel over 12, into libmpv's log.
    /// One read of three rows per sample: two per size change, on every core (T-285). T-253: a
    /// sample under 0.9 reads the next render again (`lit ... again after`), and a sample names the
    /// OpenGL error and pixel-pack buffer it met, when there is one, so a dark line tells a black
    /// frame drawn by libmpv from a read that failed. T-285: every sample goes to the black watch.
    fn note_lit(&mut self, fbo: glow::Framebuffer, size: (i32, i32)) {
        let note = &mut self.render_note;
        let Some((at, noted)) = note.since else {
            return;
        };
        let k = usize::from(note.taken);
        let after = at.elapsed().as_secs_f32();
        let again = note.again;
        if noted != (size.0.max(1), size.1.max(1))
            || (!again && (k >= LIT_AFTER.len() || after < LIT_AFTER[k]))
        {
            return;
        }
        if again {
            note.again = false;
        } else {
            note.taken += 1;
        }
        let (w, h) = noted;
        let (lit, gl) = self.read_lit(fbo, w, h);
        if !again && lit.iter().any(|&v| v < 0.9) {
            self.render_note.again = true;
        }
        if self.render_note.logged {
            let line = format!(
                "blik: render {w}x{h} lit {:.2} {:.2} {:.2} {}after {after:.1} s{gl}",
                lit[0],
                lit[1],
                lit[2],
                if again { "again " } else { "" }
            );
            self.call(&["print-text", &line]);
        }
        self.watch_black(lit, noted);
    }

    /// T-285, T-438 (D-391): a lit sample `lit` at `size` into the black watch (`Heal`). Two black
    /// samples in a row on hardware start a check in software; a dark software sample, or a lit
    /// hardware one after a lit software one, ends it on the core's own decoder (the black was the
    /// video's, a film opening on black); hardware black on both sides of a lit software sample keeps
    /// software decoding for the core's life and says so on stderr. Each step restarts the samples,
    /// so the next one comes a second later; the steps before the verdict go to the log and, with
    /// `--verbose`, to stderr.
    fn watch_black(&mut self, lit: [f32; 3], size: (i32, i32)) {
        let black = black_read(lit);
        let note = &mut self.render_note;
        note.black_row = if black {
            note.black_row.saturating_add(1)
        } else {
            0
        };
        let loads = self.mirror.loads.load(Ordering::Acquire);
        let hw = self.hwdec_current();
        let now = std::time::Instant::now();
        let step = heal_step(
            &self.render_note.heal,
            black,
            self.render_note.black_row,
            hw.as_deref(),
            loads,
            now,
        );
        if step == HealStep::Nothing {
            if matches!(self.render_note.heal, Heal::Dark { loads: at } if at != loads) {
                self.render_note.heal = Heal::Watch;
            }
            return;
        }
        let was = std::mem::take(&mut self.render_note.heal);
        let (heal, line) = match (step, was) {
            (HealStep::ToSoftware, _) => {
                let name = hw.unwrap_or_default();
                let Some(want) = self.get("hwdec") else {
                    // the option to go back to is unknown: no check, and no switch for this file
                    eprintln!(
                        "blik: video: frames read black on hardware decoding ({name}), and the \
                         hwdec option could not be read, so no software check runs"
                    );
                    self.render_note.heal = Heal::Dark { loads };
                    return;
                };
                self.set_soon("hwdec", "no");
                let line = format!(
                    "blik: video: frames read black on hardware decoding ({name}); checking in software"
                );
                (
                    Heal::Software {
                        want,
                        name,
                        at: now,
                    },
                    line,
                )
            }
            (HealStep::ToHardware, Heal::Software { want, name, .. }) => {
                self.set_soon("hwdec", &want);
                let line = format!(
                    "blik: video: software decoding reads lit; checking hardware decoding ({name}) again"
                );
                (
                    Heal::Hardware {
                        want,
                        name,
                        at: now,
                    },
                    line,
                )
            }
            (HealStep::VideoDark, Heal::Software { want, .. }) => {
                self.set_soon("hwdec", &want);
                let line = format!(
                    "blik: video: software decoding reads black too: the video's own black, hwdec {want} again"
                );
                (Heal::Dark { loads }, line)
            }
            (HealStep::VideoDark, Heal::Hardware { name, .. }) => {
                let line = format!(
                    "blik: video: hardware decoding ({name}) reads lit: the black was the video's own"
                );
                (Heal::Dark { loads }, line)
            }
            (HealStep::KeepSoftware, Heal::Hardware { name, .. }) => {
                self.set_soon("hwdec", "no");
                let line = format!(
                    "blik: video: hardware decoding ({name}) drew black frames where software decoding \
                     drew the picture; this player decodes in software from now on"
                );
                // the verdict reaches the user, the steps before it only a log or --verbose
                eprintln!("{line}");
                (Heal::Healed, line)
            }
            (step, was) => {
                // heal_step gives a leg's steps only from that leg: a bug, said and left as it was
                eprintln!("blik: video: black watch step {step:?} from {was:?} (a bug)");
                self.render_note.heal = was;
                return;
            }
        };
        if self.verbose && heal != Heal::Healed {
            eprintln!("{line}");
        }
        let note = &mut self.render_note;
        note.heal = heal;
        note.black_row = 0;
        note.since = Some((now, size));
        note.taken = 0;
        note.again = false;
        if note.logged {
            self.call(&["print-text", &line]);
        }
    }

    /// T-269: a pass of this core (`frame` or `take_hidden_frame`) after none for `RENDER_GAP` or more
    /// while its video plays, into libmpv's log: whether blik's passes stopped (a window thread held,
    /// a window out of sight) when vo_libmpv logs `not being called or stuck`, or went on while the
    /// tile drew nothing. None without a log file.
    fn note_pass(&mut self) {
        let playing = self.mirror.pause.load(Ordering::Acquire) == 1;
        let note = &mut self.render_note;
        let now = std::time::Instant::now();
        let gap = render_gap(note.last_pass.replace(now), now, playing);
        if !note.logged {
            return;
        }
        if let Some(ms) = gap {
            self.call(&["print-text", &format!("blik: render gap {ms} ms")]);
        }
    }

    /// T-269: 1 s and 5 s after each file's first new video frame (`FileNote`), right after a render
    /// into `fbo`, the same three rows' lit share as `note_lit`'s, marked `file`: a next or previous
    /// at one size changes no size, so `note_lit` leaves no number for it. `video_frame`: this
    /// render drew a new video frame (libmpv's next-frame info). The line only with a log file; T-285:
    /// every sample goes to the black watch.
    fn note_file(&mut self, fbo: glow::Framebuffer, size: (i32, i32), video_frame: bool) {
        let loads = self.mirror.loads.load(Ordering::Acquire);
        let waiting = self.render_note.file.loads != loads || self.render_note.file.since.is_none();
        let due = self
            .render_note
            .file
            .step(loads, video_frame, std::time::Instant::now());
        if waiting && self.render_note.file.since.is_some() {
            self.note_first_frame();
        }
        let Some(after) = due else {
            return;
        };
        let (w, h) = (size.0.max(1), size.1.max(1));
        let (lit, gl) = self.read_lit(fbo, w, h);
        if self.render_note.logged {
            let line = format!(
                "blik: render {w}x{h} file lit {:.2} {:.2} {:.2} after {after:.1} s{gl}",
                lit[0], lit[1], lit[2]
            );
            self.call(&["print-text", &line]);
        }
        self.watch_black(lit, (w, h));
    }

    /// T-399 (DESIGN 43.2): the event log's `video` line at a file's first drawn frame: the ms since
    /// its `START_FILE`, the codec's word and the height class (numbers and blik's own words only).
    fn note_first_frame(&mut self) {
        let since = self.mirror.started.lock().ok().and_then(|mut at| at.take());
        // T-418: the viewer's `shown` line for a video (main.rs `note_ask`) reads it
        self.first_frame = Some((self.loads(), crate::unix_ms_now()));
        let asked = self.mirror.started_unix.swap(0, Ordering::AcqRel);
        self.first_asked = (asked > 0).then_some(u128::from(asked));
        if !blik_core::events::on() {
            return;
        }
        use blik_core::events::{codec_word, height_class, Event, Val};
        let info = self.info();
        let prop = |name: &str| {
            INFO_PROPS
                .iter()
                .position(|p| *p == name)
                .and_then(|i| info[i].clone())
        };
        let mut fields = vec![("kind", Val::Word(self.event_kind))];
        if let Some(at) = since {
            fields.push(("ms", Val::Int(at.elapsed().as_millis() as i64)));
        }
        fields.push((
            "codec",
            Val::Word(codec_word(prop("video-format").as_deref())),
        ));
        let h = prop("video-params/h").and_then(|h| h.trim().parse::<i64>().ok());
        fields.push(("h", Val::Int(height_class(h))));
        blik_core::events::emit(Event::Video, &fields);
    }

    /// T-399: this core's word in the event log (`cell` for a collage cell; `viewer` and `tile` come
    /// from its role).
    pub fn set_event_kind(&mut self, kind: &'static str) {
        self.event_kind = kind;
    }

    /// T-221: the share of three rows of `fbo` (a quarter, half and three quarters down, `w` x `h`)
    /// with any channel over 12, and, T-253, the OpenGL error and pixel-pack buffer the read met
    /// (empty when none), so a dark line tells a black frame drawn by libmpv from a read that failed.
    fn read_lit(&self, fbo: glow::Framebuffer, w: i32, h: i32) -> ([f32; 3], String) {
        let mut row = vec![0u8; w as usize * 4];
        let mut lit = [0.0; 3];
        // an error left by an earlier call (libmpv's, egui's) is not the read's own
        let mut earlier = 0;
        for _ in 0..8 {
            // SAFETY: a state query on the current context
            match unsafe { self.gl.get_error() } {
                glow::NO_ERROR => break,
                e => earlier = e,
            }
        }
        // SAFETY: a state query on the current context
        let pack = unsafe { self.gl.get_parameter_i32(glow::PIXEL_PACK_BUFFER_BINDING) };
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
        // SAFETY: a state query on the current context
        let read_err = unsafe { self.gl.get_error() };
        let gl = if read_err != glow::NO_ERROR || earlier != 0 || pack != 0 {
            format!(" (gl error {read_err:#x}, earlier {earlier:#x}, pack buffer {pack})")
        } else {
            String::new()
        };
        (lit, gl)
    }

    /// The framebuffer at `size`, and whether its storage is new (made or resized this call). New
    /// storage is cleared to black at once: `tex_image_2d` without data leaves it undefined, and on
    /// amdgpu that is VRAM the process used before (other tiles' pictures, noise), shown until mpv
    /// draws into it (T-179).
    fn target(&mut self, frame: &mut eframe::Frame, size: (i32, i32)) -> (&Target, bool) {
        let size = (size.0.max(1), size.1.max(1));
        let mut fresh = false;
        let step = target_step(self.target.as_ref().map(|t| t.size), size, self.had_frame);
        if step == TargetStep::Replace {
            if let Some(t) = self.target.take() {
                retire(&self.gl, &t);
                if self.render_note.logged {
                    self.call(&[
                        "print-text",
                        &format!(
                            "blik: render {}x{} new texture before the first frame",
                            size.0, size.1
                        ),
                    ]);
                }
            }
        }
        // eframe owns a registered texture and has no call to free one: a new size reallocates the
        // same texture's storage, so the TextureId stays
        if let Some(t) = self.target.as_mut().filter(|_| step == TargetStep::Resize) {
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
            clear_black(&self.gl, t.fbo);
            fresh = true;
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
            clear_black(gl, fbo);
            let id = frame.register_native_glow_texture(tex);
            self.target = Some(Target { fbo, tex, id, size });
            fresh = true;
        }
        (self.target.as_ref().expect("made above"), fresh)
    }

    /// D-328: a close's start: `vid no`, whose reply says the core still runs its loop, and the clock
    /// of its `CLOSE_WAIT`. A window closing several cores begins them all first, so their waits
    /// overlap: stuck cores cost the exit one `CLOSE_WAIT` in all, not one each. Once per core.
    pub fn begin_close(&mut self) {
        if self.close_began.is_some() || self.rc.is_null() {
            return;
        }
        self.close_began = Some(Instant::now());
        // a core that quit by itself has no loop to answer, and nothing to wait on; neither has a
        // submit libmpv refused
        self.close_answered = self.shut_down();
        if !self.close_answered {
            command_async(self.h.0, &["set", "force-window", "no"]);
            self.close_answered =
                command_async_id(self.h.0, CLOSE_ACK_ID, &["set", "vid", "no"]) < 0;
        }
    }

    /// Close the core NAME (the stuck line's name): the renderer first (on the current OpenGL
    /// context, eframe's `on_exit`), then mpv's `quit`, the event thread and the handle, on a closer
    /// thread (D-328): a core stuck inside libmpv holds neither the window nor the exit, which waits
    /// for the closes up to `CLOSE_WAIT` (`wait_closes`).
    pub fn close(&mut self, name: &str) {
        // T-399: the frames this core dropped, once it drew any
        if self.had_frame && blik_core::events::on() {
            use blik_core::events::{Event, Val};
            let mut fields = vec![("kind", Val::Word(self.event_kind))];
            if let Some(d) = self.drops() {
                fields.push(("drops", Val::Int(d)));
            }
            blik_core::events::emit(Event::VideoEnd, &fields);
        }
        if !self.rc.is_null() {
            if !self.vo_first() && !self.shut_down() {
                // D-328: the free would wait on the vo of a core that no longer runs its loop
                eprintln!("{}", stuck_line(name));
                self.leave_behind();
                return;
            }
            let t0 = Instant::now();
            // SAFETY: the render context is ours; freed once
            unsafe { ffi::mpv_render_context_free(self.rc) };
            self.rc = std::ptr::null_mut();
            if self.verbose {
                println!(
                    "blik: video render context freed in {} ms",
                    t0.elapsed().as_millis()
                );
            }
        }
        if let Some(mut r) = self.ring.take() {
            r.free(&self.gl);
        }
        if let Some(t) = self.target.take() {
            // our own framebuffer; the texture is eframe's since it was registered, and eframe
            // 0.36.2 has no call to free one: its storage shrinks to one pixel, so a closed tile
            // (T-161) keeps only the name
            retire(&self.gl, &t);
        }
        // the calls handed over run first (the render context is gone: none waits on a render)
        let calls = self.calls.take();
        let caller = self.caller.take();
        let events = self.events.take();
        let h = Arc::clone(&self.h);
        let shutdown = Arc::clone(&self.shutdown);
        close_detached(name, move || {
            drop(calls);
            if let Some(c) = caller {
                blik_core::besteffort::join(c, "video calls");
            }
            if let Some(ev) = events {
                if !shutdown.load(Ordering::Acquire) {
                    command(h.0, &["quit"]);
                }
                blik_core::besteffort::join(ev, "video events");
                // SAFETY: the event thread is gone, and `close` was the window's last use of the
                // handle: nothing else uses it
                unsafe { ffi::mpv_terminate_destroy(h.0) };
            }
        });
    }

    /// D-328: a core stuck in libmpv is never freed or destroyed (both would wait on it): blik's
    /// own OpenGL objects go, the render context and the handle stay as they are, its two threads
    /// are let go, and the exit does not wait for them.
    fn leave_behind(&mut self) {
        self.rc = std::ptr::null_mut();
        if let Some(mut r) = self.ring.take() {
            r.free(&self.gl);
        }
        if let Some(t) = self.target.take() {
            retire(&self.gl, &t);
        }
        self.calls = None;
        drop(self.caller.take());
        drop(self.events.take());
    }
}

/// D-328 (T-323): how long a video core's close may take before the core counts as stuck in libmpv
/// and is left behind (the owner's 2 s; a healthy close took about 55 ms, T-267).
const CLOSE_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// A close on its closer thread (D-328): its core's name, when it counts as stuck, and its end.
struct Closing {
    name: String,
    until: Instant,
    done: std::sync::mpsc::Receiver<()>,
}

/// The closes not yet seen to end, for `wait_closes` at the exit.
static CLOSING: Mutex<Vec<Closing>> = Mutex::new(Vec::new());

fn stuck_line(name: &str) -> String {
    format!(
        "blik: video core {name} stuck in libmpv, left behind after {} ms",
        CLOSE_WAIT.as_millis()
    )
}

/// D-328: a core's last libmpv calls (`quit`, the joins, `mpv_terminate_destroy`) on their own
/// thread, so a core stuck inside libmpv holds neither the window thread nor the exit. Each new
/// close first drops the closes that ended and reports the ones past their deadline.
fn close_detached(name: &str, last: impl FnOnce() + Send + 'static) {
    let (tx, done) = std::sync::mpsc::channel();
    let until = Instant::now() + CLOSE_WAIT;
    let spawned = std::thread::Builder::new()
        .name("blik video close".into())
        .spawn(move || {
            last();
            blik_core::besteffort::send(&tx, ());
        });
    match spawned {
        Ok(_) => {
            let mut list = CLOSING
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            reap(&mut list, Instant::now());
            list.push(Closing {
                name: name.to_string(),
                until,
                done,
            });
        }
        Err(e) => eprintln!("blik: video core {name}: no thread to close it ({e}): left behind"),
    }
}

/// Drops the closes that ended; one past its deadline is reported stuck (its line) and dropped, so
/// the exit no longer waits for it. Returns how many were stuck.
fn reap(list: &mut Vec<Closing>, now: Instant) -> usize {
    use std::sync::mpsc::TryRecvError;
    let mut stuck = 0;
    list.retain(|c| match c.done.try_recv() {
        Ok(()) | Err(TryRecvError::Disconnected) => false,
        Err(TryRecvError::Empty) if now >= c.until => {
            eprintln!("{}", stuck_line(&c.name));
            stuck += 1;
            false
        }
        Err(TryRecvError::Empty) => true,
    });
    stuck
}

/// At the exit (D-328): waits for each open close up to its own deadline, at most `CLOSE_WAIT` after
/// the last one began; one still running is named (its line) and left behind. Returns how many.
pub fn wait_closes() -> usize {
    let list = std::mem::take(
        &mut *CLOSING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    wait_list(list)
}

fn wait_list(list: Vec<Closing>) -> usize {
    use std::sync::mpsc::RecvTimeoutError;
    let mut stuck = 0;
    for c in list {
        // a closer that panicked dropped its sender: Rust printed the panic, nothing waits on it
        if let Err(RecvTimeoutError::Timeout) = c
            .done
            .recv_timeout(c.until.saturating_duration_since(Instant::now()))
        {
            eprintln!("{}", stuck_line(&c.name));
            stuck += 1;
        }
    }
    stuck
}

/// A core between `mpv_initialize` and the end of `Video::new`: its profile, and its cleanup when a
/// later step fails.
struct Partial(Arc<Handle>);

impl Partial {
    /// `apply-profile NAME`, then load the scripts the profile appended (mpv loads scripts at start
    /// only), unless `scripts` is false (a tile, T-369). A profile whose `script-opts=` dropped
    /// blik's own entries (thumbfast's names, D-254; uosc's bar, D-369) gets this core's back first,
    /// unless it names them itself.
    fn apply_profile(
        &self,
        name: &str,
        own: &[String],
        scripts: bool,
        verbose: bool,
    ) -> Result<(), String> {
        let before = get(self.0 .0, "scripts").unwrap_or_default();
        let r = command(self.0 .0, &["apply-profile", name]);
        if r < 0 {
            return Err(format!("libmpv: profile {name}: {}", err(r)));
        }
        let opts = get(self.0 .0, "script-opts").unwrap_or_default();
        for kv in missing_opts(&opts, own) {
            command(self.0 .0, &["change-list", "script-opts", "append", kv]);
        }
        let after = get(self.0 .0, "scripts").unwrap_or_default();
        // a tile (T-369, D-394) loads none of them
        let load = if scripts {
            new_scripts(&before, &after)
        } else {
            Vec::new()
        };
        for path in load {
            let r = command(self.0 .0, &["load-script", path]);
            if verbose {
                println!("blik: video profile {name} script {path} {r}");
            }
        }
        Ok(())
    }

    /// On the closer thread (D-328), as a started core's close: a core stuck in libmpv during its
    /// start holds neither the window nor the exit.
    fn quit_and_destroy(&self) {
        let h = Arc::clone(&self.0);
        close_detached("being started", move || {
            // SAFETY: no event thread exists yet; the handle is destroyed once, after its start
            // failed, and the window no longer uses it
            unsafe { ffi::mpv_terminate_destroy(h.0) };
        });
    }
}

/// How many scripts mpv would load from the folder's `scripts/`: a .lua, .js or .so file, a folder with a
/// `main` one (T-504).
fn folder_scripts(dir: Option<&Path>) -> usize {
    let kind = |p: &Path| {
        let e = p.extension().and_then(|e| e.to_str());
        matches!(e, Some("lua" | "js" | "so")) && p.is_file()
    };
    let Some(Ok(list)) = dir.map(|d| std::fs::read_dir(d.join("scripts"))) else {
        return 0;
    };
    let mains = ["main.lua", "main.js", "main.so"];
    list.flatten()
        .map(|e| e.path())
        .filter(|p| kind(p) || mains.iter().any(|m| kind(&p.join(m))))
        .count()
}

/// The entries of mpv's `scripts` path list (`:` between entries) that `after` adds to `before`.
fn new_scripts<'a>(before: &str, after: &'a str) -> Vec<&'a str> {
    let had: Vec<&str> = before.split(':').filter(|x| !x.is_empty()).collect();
    after
        .split(':')
        .filter(|x| !x.is_empty() && !had.contains(x))
        .collect()
}

/// The log of the window's tile `n` (D-255): `PATH-tileN` beside the window's `--log-file=PATH`.
pub fn tile_log(path: &Path, n: usize) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(format!("-tile{n}"));
    PathBuf::from(s)
}

/// The libmpv cores this process has started with the mpv folder (D-254).
static CORES: AtomicUsize = AtomicUsize::new(0);

/// thumbfast's `socket` and `thumbnail` for core `n` (D-254). mpv runs one core per process, and
/// thumbfast names its helper's socket and its thumbnail file by the pid (it appends it to these),
/// which every core of a blik shares: without these the tiles' helpers wrote one file, and one
/// rewrote it under another core's `overlay-add` (the controller's SIGBUS, journal 0261).
fn thumbfast_names(n: usize) -> [String; 2] {
    [
        format!("thumbfast-socket=/tmp/thumbfast-blik{n}-"),
        format!("thumbfast-thumbnail=/tmp/thumbfast.out-blik{n}-"),
    ]
}

/// uosc's resting progress as a fill from the left (D-369, DESIGN 41): one bar with blik's picture
/// slideshow bar. uosc's own default is `line` (a 20 px segment riding the track).
const UOSC_BAR: &str = "uosc-timeline_style=bar";

/// Whether the mpv folder's `script-opts/uosc.conf` sets `key` (a `key=value` line, comments and
/// blanks skipped). A script-opts entry wins over that file in mpv, so blik's own entry would
/// overrule the user's style; with the key there, blik leaves it out (D-369). No folder, no file or
/// an unreadable one: not set.
fn uosc_conf_names(dir: Option<&Path>, key: &str) -> bool {
    let Some(text) =
        dir.and_then(|d| std::fs::read_to_string(d.join("script-opts").join("uosc.conf")).ok())
    else {
        return false;
    };
    text.lines().any(|line| {
        let line = line.trim();
        !line.starts_with('#') && line.split_once('=').is_some_and(|(k, _)| k.trim() == key)
    })
}

/// The `key=value` entries of `want` whose key mpv's `script-opts` (`have`, `key=value` between
/// commas) does not hold.
fn missing_opts<'a>(have: &str, want: &'a [String]) -> Vec<&'a str> {
    let keys: Vec<&str> = have
        .split(',')
        .filter_map(|kv| kv.split_once('=').map(|(k, _)| k))
        .collect();
    want.iter()
        .map(String::as_str)
        .filter(|kv| kv.split_once('=').is_some_and(|(k, _)| !keys.contains(&k)))
        .collect()
}

/// libmpv's MPV_ERROR_INVALID_PARAMETER: a word with a NUL in it (from the IPC socket) never reaches
/// libmpv.
const INVALID_PARAMETER: c_int = -4;

/// libmpv's MPV_ERROR_UNINITIALIZED: the answer to a socket request whose core closed first (T-264).
#[cfg(feature = "ipc")]
const UNINITIALIZED: c_int = -3;

/// A libmpv command queued without waiting for it (`mpv_command_async`); its reply event is ignored.
fn command_async(h: *mut ffi::mpv_handle, args: &[&str]) -> i32 {
    command_async_id(h, 0, args)
}

/// `command_async` whose reply event carries `id` (`CLOSE_ACK_ID`: a close waits for it, D-328).
fn command_async_id(h: *mut ffi::mpv_handle, id: u64, args: &[&str]) -> i32 {
    let Ok(owned) = args
        .iter()
        .map(|a| CString::new(*a))
        .collect::<Result<Vec<CString>, _>>()
    else {
        return INVALID_PARAMETER;
    };
    let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    // SAFETY: valid handle; a NULL-terminated array of NUL-terminated strings, which libmpv copies
    // before it returns
    unsafe { ffi::mpv_command_async(h, id, ptrs.as_mut_ptr()) }
}

/// T-270: `files` through `add` in order while list `epoch` is the current one, the lock held over each
/// add, so a `load_list` that takes the next number waits at most for one add, and none of this list's
/// lands after its replace. Returns (added, refused); the rest were dropped.
fn append_files(
    current: &Mutex<u64>,
    epoch: u64,
    files: &[String],
    mut add: impl FnMut(&str) -> i32,
) -> (usize, usize) {
    let (mut added, mut refused) = (0, 0);
    for f in files {
        let now = current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *now != epoch {
            break;
        }
        if add(f) < 0 {
            refused += 1;
        } else {
            added += 1;
        }
        drop(now);
    }
    (added, refused)
}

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

/// libmpv's flags for the frame the renderer has next (`mpv_render_frame_info`), 0 on a failure.
fn next_frame_flags(rc: *mut ffi::mpv_render_context) -> u64 {
    let mut info = ffi::mpv_render_frame_info {
        flags: 0,
        target_time: 0,
    };
    let param = ffi::mpv_render_param {
        type_: ffi::PARAM_NEXT_FRAME_INFO,
        data: (&mut info as *mut ffi::mpv_render_frame_info).cast(),
    };
    // SAFETY: a live render context; `info` outlives the call
    let r = unsafe { ffi::mpv_render_context_get_info(rc, param) };
    if r < 0 {
        0
    } else {
        info.flags
    }
}

fn set(h: *mut ffi::mpv_handle, name: &str, value: &str) -> i32 {
    let (Ok(n), Ok(v)) = (CString::new(name), CString::new(value)) else {
        return INVALID_PARAMETER;
    };
    // SAFETY: valid handle, NUL-terminated strings
    unsafe { ffi::mpv_set_property_string(h, n.as_ptr(), v.as_ptr()) }
}

fn get(h: *mut ffi::mpv_handle, name: &str) -> Option<String> {
    let n = CString::new(name).ok()?;
    // SAFETY: valid handle; the returned string is ours to free
    let p = unsafe { ffi::mpv_get_property_string(h, n.as_ptr()) };
    if p.is_null() {
        return None;
    }
    // SAFETY: a non-null answer is a NUL-terminated string that lives until mpv_free
    let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    // SAFETY: libmpv's own allocation, freed once, not read after (copied into `s` above)
    unsafe { ffi::mpv_free(p.cast()) };
    Some(s)
}

/// A property in its own type, as mpv's JSON IPC answers it (`None` when it is unavailable now).
fn get_json(h: *mut ffi::mpv_handle, name: &str) -> Option<serde_json::Value> {
    let n = CString::new(name).ok()?;
    let mut node = std::mem::MaybeUninit::<ffi::Node>::uninit();
    // SAFETY: valid handle; libmpv fills the node on success and we free it once below
    let r =
        unsafe { ffi::mpv_get_property(h, n.as_ptr(), ffi::FORMAT_NODE, node.as_mut_ptr().cast()) };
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

/// What mpv's `input-bindings` (a list of `{key, cmd, priority, is_weak, section}`) says of the keys. Per key
/// the active binding wins (priority >= 0, the highest; a strong one, input.conf's, over mpv's weak
/// default); prefixes as `no-osd` do not count. It seeks ahead by N seconds (T-197) when its command is one
/// relative `seek N` with N > 0 (flags as `exact` allowed; `absolute` or a percent, a `;` list or any other
/// command never). It changes the volume (T-524) when one of its commands is an `add`, `set`, `multiply` or
/// `cycle` of `volume`.
fn bound_keys(bindings: &serde_json::Value) -> BoundKeys {
    let mut best: std::collections::HashMap<String, (i64, bool, String)> = Default::default();
    for b in bindings.as_array().into_iter().flatten() {
        let (Some(key), Some(cmd)) = (b["key"].as_str(), b["cmd"].as_str()) else {
            continue;
        };
        let priority = b["priority"].as_i64().unwrap_or(-1);
        if priority < 0 {
            continue; // an inactive section
        }
        let strong = !b["is_weak"].as_bool().unwrap_or(false);
        let better = best
            .get(key)
            .is_none_or(|(p, s, _)| (priority, strong) > (*p, *s));
        if better {
            best.insert(key.to_owned(), (priority, strong, cmd.to_owned()));
        }
    }
    const PREFIXES: [&str; 10] = [
        "no-osd",
        "osd-auto",
        "osd-bar",
        "osd-msg",
        "osd-msg-bar",
        "raw",
        "expand-properties",
        "repeatable",
        "async",
        "sync",
    ];
    let words_of = |cmd: &str| -> Vec<String> {
        let words = cmd.split_whitespace();
        words
            .skip_while(|w| PREFIXES.contains(w))
            .map(str::to_owned)
            .collect()
    };
    let mut out = BoundKeys::default();
    for (key, (_, _, cmd)) in best {
        let sets_volume = |one: &str| {
            let w = words_of(one);
            w.get(1).is_some_and(|x| x == "volume")
                && ["add", "set", "multiply", "cycle"].contains(&w[0].as_str())
        };
        if cmd.split(';').any(sets_volume) {
            out.volume.insert(key.clone());
        }
        if cmd.contains(';') {
            continue;
        }
        let words = words_of(&cmd);
        let mut words = words.iter().map(String::as_str);
        if words.next() != Some("seek") {
            continue;
        }
        let Some(secs) = words.next().and_then(|n| n.parse::<f64>().ok()) else {
            continue;
        };
        let flags = words.next().unwrap_or("relative");
        if secs > 0.0 && !flags.contains("absolute") && !flags.contains("percent") {
            out.ahead.insert(key, secs);
        }
    }
    out
}

/// An mpv_node as JSON, the way mpv's own IPC writes it.
///
/// # Safety
/// `node` is a node libmpv returned and has not freed yet.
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

/// T-448: a pixel (x, y) packed into one word, for `Video::mouse_at`.
fn mouse_place(x: i32, y: i32) -> u64 {
    (u64::from(x as u32) << 32) | u64::from(y as u32)
}

/// T-448 (loupe#1): whether a pointer place goes to the core as `mouse`: always when the core did
/// not have the pointer (`was_in` false, the first move or one after a leave), else only when the
/// pixel changed. A motion event at the last pixel (a sub-pixel step, a compositor's repeat) wakes
/// no script.
fn mouse_sends(was_in: bool, last: u64, at: u64) -> bool {
    !was_in || last != at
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

/// Longest side of a video sheet's frames, in pixels, and a grid frame's at the small tier (the
/// grid asks its tier per frame, T-307).
const THUMB_PX: f64 = 256.0;
/// The reply ids of the observed properties: the size, the length, the file's rotation flag.
const THUMB_DWIDTH: u64 = 1;
const THUMB_DHEIGHT: u64 = 2;
const THUMB_DURATION: u64 = 3;
const THUMB_ROTATION: u64 = 4;
/// How long one video may take to show its frame before the grid gives up on it.
const THUMB_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// A paused libmpv core with the software renderer that makes the grid's video frames (T-124,
/// D-186): no window, no GPU, no sound; one per grid worker thread, made on its first video.
struct ThumbCore {
    h: *mut ffi::mpv_handle,
    rc: *mut ffi::mpv_render_context,
    /// The video's display size, from observed-property events (0 while unavailable).
    dw: f64,
    dh: f64,
    /// Its length in seconds, the same way (a video sheet spaces its frames by it, T-120).
    dur: f64,
    /// The file's rotation flag in degrees clockwise (a phone's portrait clip: 90), the same way.
    rot: f64,
    /// The longest side its frames are fit into, in pixels: `THUMB_PX`, or the grid's tier
    /// (T-307, D-324).
    px: f64,
}

/// The options a core that gathers keyframes adds (D-201, spike S23: thumbfast's; 6 keyframes of a
/// 4K HEVC clip in 427 ms against 779 with the grid core's own).
const KEYFRAME_OPTIONS: [(&str, &str); 5] = [
    ("vd-lavc-skiploopfilter", "all"),
    ("vd-lavc-fast", "yes"),
    ("demuxer-readahead-secs", "0"),
    ("demuxer-max-bytes", "128KiB"),
    ("sws-scaler", "fast-bilinear"),
];

impl ThumbCore {
    fn new() -> Result<ThumbCore, String> {
        Self::with_options(&[])
    }

    /// A core with `extra` options set after the grid core's own.
    fn with_options(extra: &[(&str, &str)]) -> Result<ThumbCore, String> {
        ffi::load()?;
        // SAFETY: plain constructor; null on failure
        let h = unsafe { ffi::mpv_create() };
        if h.is_null() {
            return Err("libmpv: mpv_create failed".into());
        }
        let opts = [
            ("vo", "libmpv"),
            ("hwdec", "no"),
            ("aid", "no"),
            ("sid", "no"),
            ("ao", "null"),
            ("pause", "yes"),
            ("keep-open", "yes"),
            ("idle", "yes"),
            // the keyframe before 10 % of the duration: no decode up to an exact time
            ("start", "10%"),
            ("hr-seek", "no"),
            ("config", "no"),
            ("load-scripts", "no"),
            ("ytdl", "no"),
            ("osd-level", "0"),
            ("terminal", "no"),
            // libmpv 0.41's software renderer asserts on a turned frame (mp_image_crop in
            // mp_image.c) and takes the whole process down: frames come unturned and
            // `Self::frame` turns them by the file's flag
            ("video-rotate", "no"),
            // two decoder threads, not one per core (T-138, D-204): each thread holds its own
            // frames; on the S22 clips the grid's peak fell 2520 -> 1040 MB and a frame came sooner
            ("vd-lavc-threads", "2"),
        ];
        for &(k, v) in opts.iter().chain(extra) {
            let (kc, vc) = (CString::new(k).unwrap(), CString::new(v).unwrap());
            // SAFETY: valid handle, NUL-terminated strings
            let r = unsafe { ffi::mpv_set_option_string(h, kc.as_ptr(), vc.as_ptr()) };
            if r < 0 {
                // SAFETY: the handle mpv_create gave, no render context on it yet, not used after this
                unsafe { ffi::mpv_terminate_destroy(h) };
                return Err(format!("libmpv: option {k}={v}: {}", err(r)));
            }
        }
        // SAFETY: valid handle, options set
        let r = unsafe { ffi::mpv_initialize(h) };
        if r < 0 {
            // SAFETY: the handle mpv_create gave, no render context on it yet, not used after this
            unsafe { ffi::mpv_terminate_destroy(h) };
            return Err(format!("libmpv: initialize: {}", err(r)));
        }
        let api = CString::new("sw").unwrap();
        let mut params = [
            ffi::mpv_render_param {
                type_: ffi::PARAM_API_TYPE,
                data: api.as_ptr() as *mut c_void,
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];
        let mut rc: *mut ffi::mpv_render_context = std::ptr::null_mut();
        // SAFETY: valid handle; the params array ends with PARAM_INVALID and outlives the call
        let r = unsafe { ffi::mpv_render_context_create(&mut rc, h, params.as_mut_ptr()) };
        if r < 0 {
            // SAFETY: the handle mpv_create gave, no render context on it yet, not used after this
            unsafe { ffi::mpv_terminate_destroy(h) };
            return Err(format!("libmpv: software renderer: {}", err(r)));
        }
        // the size as events: a property read could wait on a core that waits on this thread
        for (id, name) in [
            (THUMB_DWIDTH, c"dwidth"),
            (THUMB_DHEIGHT, c"dheight"),
            (THUMB_DURATION, c"duration"),
            (THUMB_ROTATION, c"current-tracks/video/demux-rotation"),
        ] {
            // SAFETY: valid handle, a static NUL-terminated name
            unsafe { ffi::mpv_observe_property(h, id, name.as_ptr(), ffi::FORMAT_DOUBLE_OBSERVE) };
        }
        Ok(ThumbCore {
            h,
            rc,
            dw: 0.0,
            dh: 0.0,
            dur: 0.0,
            rot: 0.0,
            px: THUMB_PX,
        })
    }

    /// The frame at 10 % of `path` (the keyframe before it), or exactly at `at` seconds (a video
    /// sheet, T-120: per-file options for this load only), fit into `self.px`.
    fn frame(&mut self, path: &Path, at: Option<f64>) -> Result<blik_core::DecodedImage, String> {
        self.load(path, at.map(|t| format!("start={t:.3},hr-seek=yes")))?;
        self.take_frame(true)
    }

    /// `path` loaded at the keyframe before `percent` of its length, that frame fit into `self.px`
    /// (the first of a grid slideshow, T-139: no length needed up front).
    fn keyframe_first(
        &mut self,
        path: &Path,
        percent: f64,
    ) -> Result<blik_core::DecodedImage, String> {
        self.load(path, Some(format!("start={percent:.4}%")))?;
        self.take_frame(true)
    }

    /// The loaded file's keyframe before `percent` of its length (the next of a slideshow).
    fn keyframe_seek(&mut self, percent: f64) -> Result<blik_core::DecodedImage, String> {
        // a frame the core still holds out would block the seek's frame
        self.take_pending()?;
        let at = format!("{percent:.4}");
        let r = command(self.h, &["seek", &at, "absolute-percent+keyframes"]);
        if r < 0 {
            return Err(format!("seek: {}", err(r)));
        }
        self.take_frame(false)
    }

    /// `loadfile path replace` with per-file `opts` (mpv 0.38's fourth argument), if any.
    fn load(&mut self, path: &Path, opts: Option<String>) -> Result<(), String> {
        use std::os::unix::ffi::OsStrExt;
        let file = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| "a NUL in the path".to_string())?;
        // a frame the core still holds out (from the file before) would block the command below
        self.take_pending()?;
        let cmd = CString::new("loadfile").unwrap();
        let (flags, index) = (c"replace", c"-1");
        let opts = opts.map(|o| CString::new(o).unwrap());
        let mut args = match &opts {
            // loadfile <url> <flags> <index> <options> (mpv 0.38 on)
            Some(o) => [
                cmd.as_ptr(),
                file.as_ptr(),
                flags.as_ptr(),
                index.as_ptr(),
                o.as_ptr(),
                std::ptr::null(),
            ],
            None => [
                cmd.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
            ],
        };
        // SAFETY: valid handle; a NULL-terminated array of strings alive through the call
        let r = unsafe { ffi::mpv_command(self.h, args.as_mut_ptr()) };
        if r < 0 {
            return Err(format!("loadfile: {}", err(r)));
        }
        Ok(())
    }

    /// The next real frame, fit into 256 px at the video's aspect: after a load
    /// (`after_load`: only once this file's START_FILE came) or after a seek.
    fn take_frame(&mut self, after_load: bool) -> Result<blik_core::DecodedImage, String> {
        // Nothing here waits on the core: while a frame is out, the core thread waits in vo_libmpv's
        // flip_page until it is rendered (200 ms at most), so a property read would wait with it
        // (render.h, "Threading"). The size comes as observed-property events instead; this file's
        // START_FILE drops what is left of the one before; its first frame is the one asked for.
        let deadline = std::time::Instant::now() + THUMB_TIMEOUT;
        let (mut started, mut taken) = (!after_load, false);
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return Err(format!("no frame in {} s", THUMB_TIMEOUT.as_secs()));
            }
            // SAFETY: valid handle; only this thread waits on it; the event lives until the next wait
            let ev = unsafe { &*ffi::mpv_wait_event(self.h, left.as_secs_f64().min(0.005)) };
            match ev.event_id {
                ffi::EVENT_START_FILE => {
                    started = true;
                    self.take_pending()?;
                }
                ffi::EVENT_END_FILE if started => return Err("libmpv could not open it".into()),
                ffi::EVENT_PROPERTY_CHANGE => {
                    // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                    let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                    // a DOUBLE's data points at a double; anything else (unavailable) clears it
                    let v = if prop.format == ffi::FORMAT_DOUBLE_OBSERVE && !prop.data.is_null() {
                        // SAFETY: checked above
                        unsafe { *(prop.data as *const f64) }
                    } else {
                        0.0
                    };
                    match ev.reply_userdata {
                        THUMB_DWIDTH => self.dw = v,
                        THUMB_DHEIGHT => self.dh = v,
                        THUMB_DURATION => self.dur = v,
                        THUMB_ROTATION => self.rot = v,
                        _ => {}
                    }
                }
                _ => {}
            }
            // this file's first real frame (not a redraw), taken at once so the core goes on
            if started && !taken && self.has_frame() {
                if self.next_is_redraw() {
                    self.take_pending()?;
                } else {
                    self.render(self.px as usize, self.px as usize)?;
                    // SAFETY: the render context is ours; flip_page's second wait is for this report
                    unsafe { ffi::mpv_render_context_report_swap(self.rc) };
                    taken = true;
                }
            }
            if taken && self.dw >= 1.0 && self.dh >= 1.0 {
                break;
            }
        }
        // the held frame drawn again at its own aspect (a redraw of the current frame)
        let s = (self.px / f64::max(self.dw, self.dh)).min(1.0);
        let (w, hgt) = (
            ((self.dw * s).round() as usize).max(1),
            ((self.dh * s).round() as usize).max(1),
        );
        let (buf, off, stride) = self.render(w, hgt)?;
        // packed RGBA with an opaque alpha (rgb0 leaves the fourth byte as padding)
        let mut rgba = vec![0u8; w * hgt * 4];
        for y in 0..hgt {
            let row = &mut rgba[y * w * 4..(y + 1) * w * 4];
            row.copy_from_slice(&buf[off + y * stride..off + y * stride + w * 4]);
            for px in row.as_chunks_mut::<4>().0 {
                px[3] = 255;
            }
        }
        let img = blik_core::DecodedImage {
            width: w as u32,
            height: hgt as u32,
            rgba,
        };
        // the file's flag as an EXIF orientation: 90 / 180 / 270 degrees clockwise
        Ok(match (self.rot.round() as i64).rem_euclid(360) {
            90 => blik_core::exif::apply_orientation(img, 6),
            180 => blik_core::exif::apply_orientation(img, 3),
            270 => blik_core::exif::apply_orientation(img, 8),
            _ => img,
        })
    }

    /// The length of the file [`Self::frame`] just loaded: its observed-property event may come
    /// after the frame, so this waits for it a little (2 s at most).
    fn wait_duration(&mut self) -> Option<f64> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while self.dur <= 0.0 {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return None;
            }
            // SAFETY: valid handle; only this thread waits on it; the event lives until the next wait
            let ev = unsafe { &*ffi::mpv_wait_event(self.h, left.as_secs_f64().min(0.05)) };
            if ev.event_id == ffi::EVENT_PROPERTY_CHANGE && ev.reply_userdata == THUMB_DURATION {
                // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                if prop.format == ffi::FORMAT_DOUBLE_OBSERVE && !prop.data.is_null() {
                    // SAFETY: checked above
                    self.dur = unsafe { *(prop.data as *const f64) };
                }
            }
        }
        Some(self.dur)
    }

    /// The renderer has a new frame from the core.
    fn has_frame(&self) -> bool {
        // SAFETY: the render context is ours; called on its own thread
        let flags = unsafe { ffi::mpv_render_context_update(self.rc) };
        flags & ffi::UPDATE_FRAME != 0
    }

    /// The frame the renderer has next is a redraw request, not a new video frame.
    fn next_is_redraw(&self) -> bool {
        let mut info = ffi::mpv_render_frame_info {
            flags: 0,
            target_time: 0,
        };
        let param = ffi::mpv_render_param {
            type_: ffi::PARAM_NEXT_FRAME_INFO,
            data: (&mut info as *mut ffi::mpv_render_frame_info).cast(),
        };
        // SAFETY: the render context is ours; info outlives the call
        let r = unsafe { ffi::mpv_render_context_get_info(self.rc, param) };
        r >= 0 && info.flags & ffi::FRAME_INFO_REDRAW != 0
    }

    /// Take a frame the core holds out, unused, so the core goes on at once.
    fn take_pending(&self) -> Result<(), String> {
        if self.has_frame() {
            self.render(16, 16)?;
            // SAFETY: the render context is ours
            unsafe { ffi::mpv_render_context_report_swap(self.rc) };
        }
        Ok(())
    }

    /// One software render of the current frame at `w` x `hgt`: rgb0 rows, `stride` apart, from
    /// `off` in the returned buffer.
    fn render(&self, w: usize, hgt: usize) -> Result<(Vec<u8>, usize, usize), String> {
        // render.h's fast paths want a 64-byte-aligned start and stride
        let stride = (w * 4).div_ceil(64) * 64;
        let mut buf = vec![0u8; stride * hgt + 64];
        // from the address, not `align_offset`: std lets that return usize::MAX, and the SAFETY
        // note below needs off < 64 (T-294)
        let off = (64 - buf.as_ptr().addr() % 64) % 64;
        let fmt = CString::new("rgb0").unwrap();
        let mut size: [c_int; 2] = [w as c_int, hgt as c_int];
        let mut stride_v: usize = stride;
        let mut block: c_int = 0;
        let mut rp = [
            ffi::mpv_render_param {
                type_: ffi::PARAM_BLOCK_FOR_TARGET_TIME,
                data: (&mut block as *mut c_int).cast(),
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_SW_SIZE,
                data: size.as_mut_ptr().cast(),
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_SW_FORMAT,
                data: fmt.as_ptr() as *mut c_void,
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_SW_STRIDE,
                data: (&mut stride_v as *mut usize).cast(),
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_SW_POINTER,
                // SAFETY: off < 64 and the buffer holds stride * hgt bytes past it
                data: unsafe { buf.as_mut_ptr().add(off) }.cast(),
            },
            ffi::mpv_render_param {
                type_: ffi::PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];
        // SAFETY: every pointer in rp is alive through the call; the buffer fits size x stride
        let r = unsafe { ffi::mpv_render_context_render(self.rc, rp.as_mut_ptr()) };
        if r < 0 {
            return Err(format!("render: {}", err(r)));
        }
        Ok((buf, off, stride))
    }
}

impl Drop for ThumbCore {
    fn drop(&mut self) {
        // SAFETY: the render context goes before its core (render.h); both are ours
        unsafe {
            ffi::mpv_render_context_free(self.rc);
            ffi::mpv_terminate_destroy(self.h);
        }
    }
}

thread_local! {
    static THUMB_CORE: std::cell::RefCell<Option<ThumbCore>> = const { std::cell::RefCell::new(None) };
}

/// A video's contact-sheet cells (T-120, D-197): frames through libmpv's software render (the
/// grid's core and colours), evenly spaced or one every `every` seconds, each labelled with its
/// time. A frame that does not come is an empty cell; the core is made again after it.
/// `on_frame(done, of)` follows each frame (the chooser's progress, T-133).
pub fn sheet_cells(
    path: &Path,
    every: Option<f64>,
    verbose: bool,
    on_frame: &mut dyn FnMut(usize, usize),
) -> Result<Vec<(Option<blik_core::DecodedImage>, String)>, String> {
    use blik_core::videotools;
    let mut core = ThumbCore::new()?;
    core.frame(path, None)
        .map_err(|e| format!("cannot open it: {e}"))?;
    let dur = core.wait_duration().ok_or("libmpv reported no duration")?;
    let times = videotools::sheet_times(dur, videotools::SHEET_FRAMES, every);
    if times.len() > videotools::SHEET_MAX_FRAMES {
        return Err(format!(
            "{} frames for a {dur:.0} s video - at most {} (a longer --every)",
            times.len(),
            videotools::SHEET_MAX_FRAMES
        ));
    }
    let labels = videotools::time_labels(&times);
    let of = times.len();
    let mut cells = Vec::with_capacity(of);
    for (t, label) in times.into_iter().zip(labels) {
        let img = match core.frame(path, Some(t)) {
            Ok(img) => Some(img),
            Err(e) => {
                if verbose {
                    println!("blik: sheet frame at {t:.1} s failed: {e}");
                }
                // a core that timed out may still answer late; the next frame gets a fresh one
                core = ThumbCore::new()?;
                None
            }
        };
        cells.push((img, label));
        on_frame(cells.len(), of);
    }
    Ok(cells)
}

/// Write a video's contact sheet to `dest` as a JPEG, never over a file (D-019): 4 frames a row,
/// the grid's 256 px box. Returns (frames, empty cells); `on_frame` as [`sheet_cells`].
pub fn write_sheet(
    path: &Path,
    dest: &Path,
    every: Option<f64>,
    theme: blik_core::sheet::Theme,
    quality: u8,
    verbose: bool,
    on_frame: &mut dyn FnMut(usize, usize),
) -> Result<(usize, usize), String> {
    use blik_core::sheet::{self, Layout};
    let cells = sheet_cells(path, every, verbose, on_frame)?;
    let n = cells.len().max(1);
    let cols = n.min(4) as u32;
    let layout = Layout {
        cols,
        rows: (n as u32).div_ceil(cols),
        size: THUMB_PX as u32,
        labels: true,
        theme,
    };
    let (img, empty) = sheet::render_labelled(&cells, &layout);
    let settings = blik_core::encode::Settings {
        quality,
        avif_speed: 10,
        webp_lossless: false,
    };
    let jpeg = blik_core::encode::encode(&img, blik_core::encode::Format::Jpeg, settings, None)?;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dest)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                format!("{} exists - not written over", dest.display())
            } else {
                format!("write {}: {e}", dest.display())
            }
        })?;
    if let Err(e) = std::io::Write::write_all(&mut f, &jpeg.bytes) {
        // the half-written file is this call's own
        drop(f);
        std::fs::remove_file(dest).ok();
        return Err(format!("write {}: {e}", dest.display()));
    }
    Ok((cells.len(), empty))
}

/// A video's grid frame (T-124, D-186): the keyframe before 10 % of its duration, fit into `px`
/// (the grid's tier, T-307), through this thread's software core. A timeout drops the core, so a
/// late event never answers the next file.
pub fn grid_frame(
    path: &Path,
    px: u32,
    verbose: bool,
) -> Result<blik_core::DecodedImage, DecodeError> {
    let t = std::time::Instant::now();
    let mut core_ms = None;
    // an EDL blik refuses never reaches libmpv here either (T-157, D-211); it fails as any cell does
    let refused = if blik_core::edl::is_edl(path) {
        blik_core::edl::check(path).err()
    } else {
        None
    };
    let result = refused.map_or_else(
        || {
            THUMB_CORE.with(|cell| {
                let mut slot = cell.borrow_mut();
                if slot.is_none() {
                    *slot = Some(ThumbCore::new()?);
                    core_ms = Some(t.elapsed().as_secs_f64() * 1000.0);
                }
                let core = slot.as_mut().unwrap();
                core.px = f64::from(px);
                let result = core.frame(path, None);
                if result.is_err() {
                    *slot = None;
                }
                result
            })
        },
        Err,
    );
    if verbose {
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        match &result {
            // the mean level (0-255) tells a real frame from a black one in a headless check
            Ok(img) => println!(
                "blik: video thumb {ms:.1} ms {}x{} level {:.0}{}",
                img.width,
                img.height,
                img.rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|px| f64::from(px[0]) + f64::from(px[1]) + f64::from(px[2]))
                    .sum::<f64>()
                    / (img.rgba.len() / 4 * 3).max(1) as f64,
                core_ms.map_or(String::new(), |c| format!(" (a new core {c:.1} ms)"))
            ),
            Err(e) => println!("blik: video thumb {ms:.1} ms failed: {e}"),
        }
    }
    result.map_err(|e| DecodeError::Format(format!("video frame: {e}")))
}

/// Where a grid cell's slideshow takes its keyframes (T-139, D-224), in percent of the clip: the
/// keyframes before 3, 5, 7, 9, 11 and 1 twelfths. The grid frame is the keyframe before 10 %, so
/// the cycle starts at 25 % and the cell changes at once.
pub const SLIDESHOW_POINTS: [f64; 6] = [
    300.0 / 12.0,
    500.0 / 12.0,
    700.0 / 12.0,
    900.0 / 12.0,
    1100.0 / 12.0,
    100.0 / 12.0,
];
/// How long each keyframe of a grid slideshow shows.
pub const SLIDESHOW_STEP: std::time::Duration = std::time::Duration::from_millis(700);

/// One grid cell's keyframe gatherer (T-139): a worker thread with its own software core
/// (D-201's options) that sends each keyframe as it lands and ends after the last one, its core
/// with it. Dropping this asks the worker to stop before its next keyframe; it is never joined
/// (a keyframe can take up to `THUMB_TIMEOUT`, the window thread never waits for it).
struct Slideshow {
    stop: Arc<AtomicBool>,
    rx: std::sync::mpsc::Receiver<blik_core::DecodedImage>,
}

impl Slideshow {
    fn start(
        path: PathBuf,
        px: u32,
        ctx: egui::Context,
        verbose: bool,
    ) -> Result<Slideshow, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        let flag = Arc::clone(&stop);
        std::thread::Builder::new()
            .name("blik-slideshow".into())
            .spawn(move || {
                let t0 = std::time::Instant::now();
                let gathered = (|| -> Result<usize, String> {
                    let mut core = ThumbCore::with_options(&KEYFRAME_OPTIONS)?;
                    core.px = f64::from(px);
                    for (n, &p) in SLIDESHOW_POINTS.iter().enumerate() {
                        if flag.load(Ordering::Acquire) {
                            return Ok(n);
                        }
                        let img = if n == 0 {
                            core.keyframe_first(&path, p)?
                        } else {
                            core.keyframe_seek(p)?
                        };
                        if verbose {
                            println!(
                                "blik: slideshow frame {} at {p:.0} % {:.1} ms",
                                n + 1,
                                t0.elapsed().as_secs_f64() * 1000.0
                            );
                        }
                        if tx.send(img).is_err() {
                            return Ok(n + 1);
                        }
                        // one frame per keyframe (the GUI KB: a waker asks 1 ms, never a bare repaint)
                        ctx.request_repaint_after(std::time::Duration::from_millis(1));
                    }
                    Ok(SLIDESHOW_POINTS.len())
                })();
                // the core is gone here (it lived inside the closure)
                if verbose {
                    match gathered {
                        Ok(n) => {
                            println!("blik: slideshow worker done, {n} keyframes, core closed")
                        }
                        Err(e) => println!("blik: slideshow worker failed: {e}"),
                    }
                }
            })
            .map_err(|e| format!("slideshow thread: {e}"))?;
        Ok(Slideshow { stop, rx })
    }
}

impl Drop for Slideshow {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// The video's frames under the pointer on its strip's band (T-498, B-102): a worker thread with a software
/// core of its own, made at the first place asked for, that sends the keyframe before each place. The
/// newest place wins, so a sweep ends with the last place's frame. Dropping this ends the worker after its
/// current frame; it is never joined.
pub struct PlaceFrames {
    path: PathBuf,
    ask: std::sync::mpsc::Sender<f64>,
    rx: std::sync::mpsc::Receiver<Option<blik_core::DecodedImage>>,
    /// The place asked for last, in percent of the video.
    asked: Option<f64>,
    /// The last frame that came; it stays until the next one is there.
    tex: Option<egui::TextureHandle>,
    /// The last answer had none.
    failed: bool,
}

impl PlaceFrames {
    /// A worker for `path`, its frames fit into `px` a side.
    pub fn start(path: &Path, px: f64, ctx: &egui::Context, verbose: bool) -> Result<Self, String> {
        let (ask, asks) = std::sync::mpsc::channel::<f64>();
        let (tell, rx) = std::sync::mpsc::channel();
        let (file, ctx) = (path.to_path_buf(), ctx.clone());
        std::thread::Builder::new()
            .name("blik-place-frames".into())
            .spawn(move || {
                let mut core: Option<ThumbCore> = None;
                while let Ok(mut place) = asks.recv() {
                    while let Ok(newer) = asks.try_recv() {
                        place = newer;
                    }
                    let t = std::time::Instant::now();
                    let made = match core.as_mut() {
                        Some(c) => c.keyframe_seek(place),
                        None => ThumbCore::with_options(&KEYFRAME_OPTIONS).and_then(|mut c| {
                            c.px = px;
                            let first = c.keyframe_first(&file, place);
                            core = Some(c);
                            first
                        }),
                    };
                    if verbose {
                        let ms = t.elapsed().as_secs_f64() * 1000.0;
                        match &made {
                            Ok(i) => println!(
                                "blik: video strip frame before {place:.1} % in {ms:.1} ms, {}x{}",
                                i.width, i.height
                            ),
                            Err(e) => println!("blik: video strip frame at {place:.1} %: {e}"),
                        }
                    }
                    if made.is_err() {
                        // it may still answer late: the next place gets a fresh one
                        core = None;
                    }
                    if tell.send(made.ok()).is_err() {
                        break;
                    }
                    // one frame per answer (the GUI KB: a waker asks 1 ms, never a bare repaint)
                    ctx.request_repaint_after(std::time::Duration::from_millis(1));
                }
            })
            .map_err(|e| format!("place frames thread: {e}"))?;
        Ok(PlaceFrames {
            path: path.to_path_buf(),
            ask,
            rx,
            asked: None,
            tex: None,
            failed: false,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The frame to draw for the place `percent`: the newest that came, asking for this one's when the
    /// place is new. Err: the last answer had no frame.
    pub fn at(
        &mut self,
        percent: f64,
        ctx: &egui::Context,
    ) -> Result<Option<&egui::TextureHandle>, ()> {
        if self.asked != Some(percent) && self.ask.send(percent).is_ok() {
            self.asked = Some(percent);
        }
        while let Ok(got) = self.rx.try_recv() {
            self.failed = got.is_none();
            if let Some(mut img) = got {
                let size = [img.width as usize, img.height as usize];
                // the frame is SDR; the window may be in HDR for the video under it (T-526)
                crate::wide_colour::space().from_srgb(&mut img.rgba);
                let color = egui::ColorImage::from_rgba_unmultiplied(size, &img.rgba);
                let how = egui::TextureOptions::LINEAR;
                match &mut self.tex {
                    Some(t) => t.set(color, how),
                    None => self.tex = Some(ctx.load_texture("strip-frame", color, how)),
                }
            }
        }
        if self.failed {
            return Err(());
        }
        Ok(self.tex.as_ref())
    }
}

/// One active grid cell: its worker and the keyframes it sent, as textures.
struct GridShow {
    id: blik_core::ItemId,
    show: Slideshow,
    frames: Vec<egui::TextureHandle>,
    /// When the first keyframe showed; the cycle runs from here.
    since: Option<std::time::Instant>,
}

/// The grid's keyframe slideshows (T-139, D-224): at most one per active video cell (the
/// cursor's, the pointer's). No active cell = no worker, no core and no repaint.
#[derive(Default)]
pub struct GridShows {
    cells: Vec<GridShow>,
}

impl GridShows {
    /// Upload the keyframes that landed since the last frame (before the cells paint, so a
    /// keyframe shows on the frame its worker woke).
    pub fn take(&mut self, ctx: &egui::Context) {
        let now = std::time::Instant::now();
        for c in &mut self.cells {
            while let Ok(img) = c.show.rx.try_recv() {
                let color = egui::ColorImage::from_rgba_unmultiplied(
                    [img.width as usize, img.height as usize],
                    &img.rgba,
                );
                let n = c.frames.len();
                c.frames.push(ctx.load_texture(
                    format!("slideshow{}-{n}", c.id),
                    color,
                    egui::TextureOptions::LINEAR,
                ));
                c.since.get_or_insert(now);
            }
        }
    }

    /// Keep a slideshow for exactly the `want` cells (id, file): start the new ones at the grid's
    /// tier `px` (a running one keeps its own), drop the others, and ask one repaint for the next
    /// switch of a cell that has two keyframes or more.
    pub fn sync(
        &mut self,
        want: &[(blik_core::ItemId, PathBuf)],
        px: u32,
        ctx: &egui::Context,
        verbose: bool,
    ) {
        self.cells.retain(|c| {
            let keep = want.iter().any(|(id, _)| *id == c.id);
            if !keep && verbose {
                println!("blik: slideshow stop {}", c.id);
            }
            keep
        });
        for (id, path) in want {
            if self.cells.iter().any(|c| c.id == *id) {
                continue;
            }
            match Slideshow::start(path.clone(), px, ctx.clone(), verbose) {
                Ok(show) => {
                    if verbose {
                        println!("blik: slideshow start {id}");
                    }
                    self.cells.push(GridShow {
                        id: *id,
                        show,
                        frames: Vec::new(),
                        since: None,
                    });
                }
                Err(e) => eprintln!("blik: {e}"),
            }
        }
        let now = std::time::Instant::now();
        // egui wakes a delayed repaint one predicted frame early (0.36.2 context.rs: `delay
        // .saturating_sub(predicted_frame_time)`); a timer that lands before the switch draws the
        // old keyframe and asks again, ~10 frames a switch. The frame time plus 2 ms lands after it.
        let lead = f64::from(ctx.input(|i| i.predicted_dt)) + 0.002;
        for c in &self.cells {
            if let (Some(since), true) = (c.since, c.frames.len() > 1) {
                let step = SLIDESHOW_STEP.as_secs_f64();
                let into = now.duration_since(since).as_secs_f64() % step;
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(step - into + lead));
            }
        }
    }

    /// The keyframe `id`'s cell shows now, if it has a slideshow with one.
    pub fn texture(&self, id: blik_core::ItemId) -> Option<&egui::TextureHandle> {
        let c = self.cells.iter().find(|c| c.id == id)?;
        let since = c.since?;
        let i = cycle_index(since.elapsed(), c.frames.len());
        c.frames.get(i)
    }

    /// Leaving the grid: every slideshow stops.
    pub fn clear(&mut self, verbose: bool) {
        if verbose {
            for c in &self.cells {
                println!("blik: slideshow stop {}", c.id);
            }
        }
        self.cells.clear();
    }
}

/// Which of `len` keyframes shows `elapsed` after the first one did: one per `SLIDESHOW_STEP`,
/// round and round.
fn cycle_index(elapsed: std::time::Duration, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    (elapsed.as_millis() / SLIDESHOW_STEP.as_millis()) as usize % len
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdr_takes_blik_s_curve_and_leaves_the_users() {
        assert_eq!(
            hdr_value("tone-mapping", "bt.2390", "hable", true),
            "bt.2390"
        );
        assert_eq!(
            hdr_value("tone-mapping", "bt.2390", "mobius", true),
            "mobius"
        );
        assert_eq!(hdr_value("target-trc", "pq", "auto", true), "pq");
        assert_eq!(hdr_value("target-trc", "pq", "srgb", false), "srgb");
    }

    #[test]
    fn a_motion_at_the_last_pixel_sends_no_mouse_until_a_leave() {
        let (a, b) = (mouse_place(1223, 706), mouse_place(1224, 706));
        assert!(mouse_sends(false, 0, a), "the first move enters");
        assert!(!mouse_sends(true, a, a), "the same pixel again: nothing");
        assert!(mouse_sends(true, a, b), "a pixel on: sent");
        assert!(
            mouse_sends(false, a, a),
            "after a leave the same pixel enters again"
        );
        assert_ne!(
            mouse_place(-1, 0),
            mouse_place(0, -1),
            "negative places stay apart"
        );
    }

    /// A PipeWire environment from a list of (name, value); every other name is unset.
    fn pw_env(
        vars: &'static [(&'static str, &'static str)],
    ) -> impl Fn(&str) -> Option<std::ffi::OsString> {
        move |k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| (*v).into())
    }

    #[test]
    fn pipewire_sockets_follow_the_clients_own_order() {
        let p = |s: &str| PathBuf::from(s);
        // the default name in XDG_RUNTIME_DIR, then the system dir
        assert_eq!(
            pipewire_sockets(pw_env(&[("XDG_RUNTIME_DIR", "/run/user/7")])),
            Some(vec![
                p("/run/user/7/pipewire-0"),
                p("/run/pipewire/pipewire-0")
            ])
        );
        // PIPEWIRE_RUNTIME_DIR first; an empty PIPEWIRE_REMOTE is the default name
        assert_eq!(
            pipewire_sockets(pw_env(&[
                ("PIPEWIRE_REMOTE", ""),
                ("PIPEWIRE_RUNTIME_DIR", "/pw"),
                ("XDG_RUNTIME_DIR", "/run/user/7"),
            ])),
            Some(vec![p("/pw/pipewire-0"), p("/run/pipewire/pipewire-0")])
        );
        // a set but empty dir counts, as getenv's: "%s/%s" gives "/NAME"
        assert_eq!(
            pipewire_sockets(pw_env(&[
                ("PIPEWIRE_RUNTIME_DIR", ""),
                ("XDG_RUNTIME_DIR", "/x")
            ])),
            Some(vec![p("/pipewire-0"), p("/run/pipewire/pipewire-0")])
        );
        // USERPROFILE last; no dir at all: the system dir alone
        assert_eq!(
            pipewire_sockets(pw_env(&[
                ("USERPROFILE", "/u"),
                ("PIPEWIRE_REMOTE", "other")
            ])),
            Some(vec![p("/u/other"), p("/run/pipewire/other")])
        );
        assert_eq!(
            pipewire_sockets(pw_env(&[])),
            Some(vec![p("/run/pipewire/pipewire-0")])
        );
        // a path is itself; an abstract name or a JSON list: blik cannot tell
        assert_eq!(
            pipewire_sockets(pw_env(&[
                ("PIPEWIRE_REMOTE", "/s/pw"),
                ("XDG_RUNTIME_DIR", "/x")
            ])),
            Some(vec![p("/s/pw")])
        );
        assert_eq!(
            pipewire_sockets(pw_env(&[("PIPEWIRE_REMOTE", "@pw")])),
            None
        );
        assert_eq!(
            pipewire_sockets(pw_env(&[("PIPEWIRE_REMOTE", "[\"a\", \"b\"]")])),
            None
        );
    }

    #[test]
    fn a_socket_answers_only_while_a_server_listens_on_it() {
        let dir = std::env::temp_dir().join(format!("blik-t318-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("pipewire-0");
        if sock.exists() {
            // an earlier run of this test that panicked midway
            std::fs::remove_file(&sock).unwrap();
        }
        let absent = vec![dir.join("none"), sock.clone()];
        assert!(!any_answers(&absent), "no socket file: no server");
        let listener = std::os::unix::net::UnixListener::bind(&sock).unwrap();
        assert!(any_answers(&absent), "a listening socket answers");
        drop(listener);
        // the file stays after its server is gone (a crashed server's): it no longer answers
        assert!(sock.exists());
        assert!(!any_answers(&absent), "a stale socket file: no server");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_audio_list_without_pipewire_keeps_mpvs_order_and_brings_nothing_back() {
        let names: Vec<&str> = AO_WITHOUT_PIPEWIRE.split(',').collect();
        assert!(!names.contains(&"pipewire"));
        // D-329: one instance per process (openal), an unlocked global init (sdl)
        assert!(!names.contains(&"openal") && !names.contains(&"sdl"));
        // no trailing comma: mpv would add the drivers not named, pipewire among them
        assert!(names.iter().all(|n| !n.is_empty()));
        assert_eq!(names, ["pulse", "alsa", "oss", "jack", "sndio"]);
    }

    /// An `Answering` that sends what it was given on a channel, so a test can read it.
    #[cfg(feature = "ipc")]
    fn answering() -> (Answering, std::sync::mpsc::Receiver<Answer>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let a = Answering::new(move |a| {
            tx.send(a).unwrap();
        });
        (a, rx)
    }

    /// D-328: a close whose libmpv call never returns, held on a channel nobody sends on.
    fn held_close(until: Instant) -> (Closing, std::sync::mpsc::Sender<()>) {
        let (hold, held) = std::sync::mpsc::channel::<()>();
        let (tx, done) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = held.recv(); // returns once `hold` is dropped: the test's own end
            let _ = tx.send(());
        });
        let c = Closing {
            name: "tile 2".into(),
            until,
            done,
        };
        (c, hold)
    }

    #[test]
    fn a_close_that_never_returns_is_left_behind_at_its_deadline() {
        let t0 = Instant::now();
        let (stuck, hold) = held_close(t0 + std::time::Duration::from_millis(150));
        let (tx, done) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(());
        });
        let ended = Closing {
            name: "tile 1".into(),
            until: t0 + std::time::Duration::from_secs(5),
            done,
        };
        assert_eq!(
            wait_list(vec![ended, stuck]),
            1,
            "only the held close is stuck"
        );
        let waited = t0.elapsed();
        assert!(
            waited >= std::time::Duration::from_millis(150),
            "{waited:?}"
        );
        assert!(
            waited < std::time::Duration::from_secs(2),
            "the ended close did not wait: {waited:?}"
        );
        drop(hold);
    }

    #[test]
    fn reap_keeps_a_running_close_until_its_deadline_then_reports_it_once() {
        let t0 = Instant::now();
        let (c, hold) = held_close(t0 + std::time::Duration::from_secs(1));
        let mut list = vec![c];
        assert_eq!(reap(&mut list, t0), 0);
        assert_eq!(
            list.len(),
            1,
            "before its deadline it stays for the exit's wait"
        );
        assert_eq!(reap(&mut list, t0 + std::time::Duration::from_secs(2)), 1);
        assert!(
            list.is_empty(),
            "past it, reported and dropped: the exit no longer waits"
        );
        drop(hold);
        assert_eq!(
            stuck_line("tile 2"),
            "blik: video core tile 2 stuck in libmpv, left behind after 2000 ms"
        );
    }

    #[cfg(feature = "ipc")]
    #[test]
    fn a_socket_request_is_answered_once_even_when_its_core_is_gone() {
        // the calls thread is gone before the ask: the get is unavailable, the set uninitialized
        let (calls, inbox) = std::sync::mpsc::channel::<Call>();
        drop(inbox);
        let asker = Asker {
            calls,
            mirror: Arc::new(Mirror::new()),
        };
        let (a, rx) = answering();
        asker.ask(Ask::Get("time-pos".into()), a);
        assert!(matches!(rx.try_recv(), Ok(Answer::Value(None))));
        assert!(rx.try_recv().is_err(), "answered once");
        let (a, rx) = answering();
        asker.ask(Ask::Set("pause".into(), "yes".into()), a);
        assert!(matches!(rx.try_recv(), Ok(Answer::Code(UNINITIALIZED))));
        // the pause is known to the window thread at once, as `Video::set` makes it
        assert_eq!(asker.mirror.pause.load(Ordering::Acquire), 2);

        // queued, then the thread ends without running it: the queue's drop answers
        let (calls, inbox) = std::sync::mpsc::channel::<Call>();
        let asker = Asker {
            calls,
            mirror: Arc::new(Mirror::new()),
        };
        let (a, rx) = answering();
        asker.ask(Ask::GetString("path".into()), a);
        assert!(rx.try_recv().is_err(), "not answered while queued");
        drop(inbox);
        assert!(matches!(rx.try_recv(), Ok(Answer::Text(None))));

        // answered by the calls thread: the drop after it adds nothing
        let (a, rx) = answering();
        a.answer(Answer::Code(0));
        assert!(matches!(rx.try_recv(), Ok(Answer::Code(0))));
        assert!(rx.try_recv().is_err(), "answered once");
    }

    /// T-285, T-438 (D-391): the watch starts a check on its second black sample in a row, only while
    /// the core decodes in hardware; one black sample, software decoding or an unknown decoder never
    /// start one.
    #[test]
    fn heal_check_starts_on_two_black_samples_in_hardware() {
        let now = std::time::Instant::now();
        let step = |row: u8, hw: Option<&str>| heal_step(&Heal::Watch, row > 0, row, hw, 1, now);
        assert_eq!(step(2, Some("vaapi")), HealStep::ToSoftware);
        assert_eq!(step(3, Some("vaapi-copy")), HealStep::ToSoftware);
        assert_eq!(step(2, Some("nvdec")), HealStep::ToSoftware);
        assert_eq!(
            step(1, Some("vaapi")),
            HealStep::Nothing,
            "one black sample"
        );
        assert_eq!(step(0, Some("vaapi")), HealStep::Nothing);
        assert_eq!(step(2, Some("no")), HealStep::Nothing, "software already");
        assert_eq!(step(2, Some("")), HealStep::Nothing);
        assert_eq!(
            step(2, None),
            HealStep::Nothing,
            "the decoder not known yet"
        );
        assert_eq!(
            heal_step(&Heal::Healed, true, 2, Some("vaapi"), 1, now),
            HealStep::Nothing
        );
    }

    /// T-438 (D-391): a film that opens on black (the owner's, 2.52 s of it, 2026-12-18) reads
    /// black in software too, and goes back to hardware; a video that turns lit between the legs
    /// reads lit on hardware again and does too. Only hardware black, software lit, hardware black
    /// keeps software. A leg decides only after `LEG_SETTLE` on its own decoder.
    #[test]
    fn heal_check_tells_a_dark_video_from_a_black_decoder() {
        let at = std::time::Instant::now();
        let later = at + LEG_SETTLE;
        let soft = Heal::Software {
            want: "auto-safe".into(),
            name: "vaapi".into(),
            at,
        };
        let hard = Heal::Hardware {
            want: "auto-safe".into(),
            name: "vaapi".into(),
            at,
        };
        // the software leg
        assert_eq!(
            heal_step(&soft, true, 1, Some("no"), 1, later),
            HealStep::VideoDark
        );
        assert_eq!(
            heal_step(&soft, false, 0, Some("no"), 1, later),
            HealStep::ToHardware
        );
        assert_eq!(
            heal_step(&soft, false, 0, Some("vaapi"), 1, later),
            HealStep::Nothing,
            "the switch has not taken hold"
        );
        assert_eq!(
            heal_step(&soft, true, 1, Some("no"), 1, at),
            HealStep::Nothing,
            "not settled"
        );
        // the hardware leg
        assert_eq!(
            heal_step(&hard, true, 1, Some("vaapi"), 1, later),
            HealStep::KeepSoftware
        );
        assert_eq!(
            heal_step(&hard, false, 0, Some("vaapi"), 1, later),
            HealStep::VideoDark
        );
        assert_eq!(
            heal_step(&hard, true, 1, Some("no"), 1, later),
            HealStep::Nothing
        );
        // a dark verdict holds for its file; the next file is watched again
        let dark = Heal::Dark { loads: 1 };
        assert_eq!(
            heal_step(&dark, true, 5, Some("vaapi"), 1, later),
            HealStep::Nothing
        );
        assert_eq!(
            heal_step(&dark, true, 2, Some("vaapi"), 2, later),
            HealStep::ToSoftware
        );
        assert_eq!(
            heal_step(&dark, false, 0, Some("vaapi"), 2, later),
            HealStep::Nothing
        );
    }

    /// T-285: a sample reads black when each of its three rows is lit under 0.02, never when one is.
    #[test]
    fn black_read_needs_all_three_rows_dark() {
        assert!(black_read([0.0, 0.0, 0.0]));
        assert!(black_read([0.019, 0.0, 0.01]));
        assert!(!black_read([0.0, 0.02, 0.0]));
        assert!(!black_read([1.0, 1.0, 1.0]));
    }

    /// T-221: the lit share reads every 4th pixel's colour, never its alpha.
    #[test]
    fn lit_share_counts_coloured_pixels_not_alpha() {
        let px = |r: u8, a: u8| [r, 0, 0, a];
        // 8 pixels: every 4th read (0 and 4); pixel 0 dark with full alpha, pixel 4 lit
        let mut row = Vec::new();
        for k in 0..8 {
            row.extend_from_slice(&if k == 4 { px(200, 255) } else { px(5, 255) });
        }
        assert!((lit_share(&row) - 0.5).abs() < 1e-6);
        assert_eq!(lit_share(&[0, 0, 0, 255]), 0.0);
        assert_eq!(lit_share(&[]), 0.0);
        assert_eq!(lit_share(&[13, 0, 0, 0]), 1.0);
    }

    /// T-269: a file's samples count from its first new video frame, 1 s and 5 s, and start again
    /// with the next file loaded; no file loaded, no samples.
    #[test]
    fn file_samples_follow_each_file_first_frame() {
        let t0 = std::time::Instant::now();
        let at = |ms: u64| t0 + std::time::Duration::from_millis(ms);
        let mut n = FileNote::default();
        // frames before any file loaded: nothing
        assert_eq!(n.step(0, true, at(0)), None);
        assert_eq!(n.step(0, true, at(2000)), None);
        // a file loaded: redraws do not start it, its first new video frame does (at 100 ms)
        assert_eq!(n.step(1, false, at(50)), None);
        assert_eq!(n.step(1, true, at(100)), None);
        assert_eq!(n.step(1, true, at(900)), None);
        let s = n.step(1, false, at(1150)).unwrap();
        assert!((s - 1.05).abs() < 1e-3, "{s}");
        // once per due time: the next render is no sample
        assert_eq!(n.step(1, true, at(1200)), None);
        assert_eq!(n.step(1, true, at(5000)), None);
        let s = n.step(1, true, at(5100)).unwrap();
        assert!((s - 5.0).abs() < 1e-3, "{s}");
        // both taken: nothing more for this file
        assert_eq!(n.step(1, true, at(20_000)), None);
        // the next file (two loads seen at once count as one new file): its own first frame
        assert_eq!(n.step(3, false, at(20_100)), None);
        assert_eq!(n.step(3, true, at(20_200)), None);
        assert!(n.step(3, true, at(21_200)).is_some());
        // a file loaded before its first sample: the count starts again at the new file's frame
        assert_eq!(n.step(4, true, at(21_300)), None);
        assert_eq!(n.step(4, true, at(21_900)), None);
        assert!(n.step(4, true, at(22_300)).is_some());
    }

    /// T-267: a close's wait between frames ends at the next nudge (an update, the vo's change), a
    /// nudge it would have missed included, and at its deadline without one.
    #[test]
    fn a_close_wait_ends_at_a_nudge_or_its_deadline() {
        let m = Arc::new(Mirror::new());
        // a nudge between the count's read and the wait: no wait at all
        let seen = m.nudge_count();
        m.nudge();
        let t0 = Instant::now();
        m.wait_nudge(seen, t0 + std::time::Duration::from_secs(5));
        assert!(t0.elapsed() < std::time::Duration::from_secs(1));
        // a nudge from another thread during the wait ends it
        let seen = m.nudge_count();
        let other = Arc::clone(&m);
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let h = std::thread::spawn(move || {
            rx.recv().unwrap();
            other.nudge();
        });
        let t0 = Instant::now();
        tx.send(()).unwrap();
        m.wait_nudge(seen, t0 + std::time::Duration::from_secs(5));
        assert!(t0.elapsed() < std::time::Duration::from_secs(1));
        h.join().unwrap();
        // none: the deadline
        let seen = m.nudge_count();
        let t0 = Instant::now();
        m.wait_nudge(seen, t0 + std::time::Duration::from_millis(30));
        assert!(t0.elapsed() >= std::time::Duration::from_millis(30));
    }

    /// T-270: a list's files after its first, appended off the window thread.
    #[test]
    fn a_lists_files_append_in_order_only_while_it_is_the_current_list() {
        // T-270: the calls thread appends list 3's files while list 3 is the current one
        let current = Mutex::new(3);
        let files: Vec<String> = ["b", "c", "d"].map(String::from).to_vec();
        let mut seen = Vec::new();
        let got = append_files(&current, 3, &files, |f| {
            seen.push(f.to_owned());
            if f == "c" {
                -4
            } else {
                0
            }
        });
        assert_eq!(got, (2, 1), "c refused, b and d added");
        assert_eq!(seen, files, "in the list's order");
        // a later load_list took number 4 before its replace: list 3's files still queued are dropped
        *current.lock().unwrap() = 4;
        let mut late = 0;
        assert_eq!(
            append_files(&current, 3, &files, |_| {
                late += 1;
                0
            }),
            (0, 0)
        );
        assert_eq!(late, 0, "nothing of the replaced list reaches mpv");
    }

    /// T-269: a gap is logged only while the video plays and only from `RENDER_GAP` on.
    #[test]
    fn a_render_gap_counts_only_while_playing_and_past_vo_libmpvs_wait() {
        let t0 = std::time::Instant::now();
        let at = |ms: u64| t0 + std::time::Duration::from_millis(ms);
        assert_eq!(
            render_gap(None, at(5000), true),
            None,
            "the first pass has no gap"
        );
        assert_eq!(render_gap(Some(t0), at(16), true), None);
        assert_eq!(render_gap(Some(t0), at(199), true), None);
        assert_eq!(render_gap(Some(t0), at(200), true), Some(200));
        assert_eq!(render_gap(Some(t0), at(3500), true), Some(3500));
        assert_eq!(
            render_gap(Some(t0), at(3500), false),
            None,
            "paused: no render is asked"
        );
    }

    /// T-223: a tile's own mute holds through a focus move and libmpv's lagging events.
    #[test]
    fn own_mute_survives_a_focus_move_and_a_lagging_event() {
        // the window follows libmpv's value every frame while the tile has the sound
        let mut o = OwnMute::default();
        // focused: blik gives the sound, libmpv's event says so, then the user's m
        assert!(!o.set(true));
        o.follow(Some(false));
        o.follow(Some(true));
        // the focus leaves: muted; it returns before the leave's "yes" was heard: the user's mute
        assert!(o.set(false));
        assert!(o.set(true));
        o.follow(Some(true));
        // m again while focused: the sound back, and kept through the next leave and return
        o.follow(Some(false));
        assert!(o.set(false));
        assert!(!o.set(true));
        // a stale "yes" heard after blik's "no" is blik's own leave, not the user's: ignored
        o.follow(Some(true));
        o.follow(None);
        o.follow(Some(false));
        assert!(!o.set(true));
    }

    /// T-222: a reported shape replaces the held one; "unavailable" between files keeps it.
    #[test]
    fn held_aspect_keeps_the_last_shape_through_a_file_change() {
        // none yet: stays none (the layout's 16:9 guess) until the first shape
        assert_eq!(held_aspect(0.0, None), 0.0);
        let four_three = held_aspect(0.0, Some(4.0 / 3.0));
        assert!((four_three - 4.0 / 3.0).abs() < 1e-6);
        // the file ends, the next starts: unavailable, then the same shape again
        assert_eq!(held_aspect(four_three, None), four_three);
        assert_eq!(held_aspect(four_three, Some(0.0)), four_three);
        assert_eq!(held_aspect(four_three, Some(f64::NAN)), four_three);
        assert_eq!(held_aspect(four_three, Some(-1.0)), four_three);
        // a new shape replaces it
        assert!((held_aspect(four_three, Some(9.0 / 16.0)) - 9.0 / 16.0).abs() < 1e-6);
    }

    /// D-255: the window's tiles log beside its own path.
    #[test]
    fn tile_logs_sit_beside_the_window_log() {
        assert_eq!(
            tile_log(Path::new("/l/blik.log"), 3),
            PathBuf::from("/l/blik.log-tile3")
        );
    }

    /// D-254: each core its own thumbfast names; a profile that names a key keeps its own value.
    #[test]
    fn thumbfast_names_differ_per_core_and_yield_to_the_profile() {
        let (a, b) = (thumbfast_names(1), thumbfast_names(2));
        assert_ne!(a, b);
        assert_eq!(a[0], "thumbfast-socket=/tmp/thumbfast-blik1-");
        assert_eq!(a[1], "thumbfast-thumbnail=/tmp/thumbfast.out-blik1-");
        // the profile's `script-opts=` dropped both: both come back
        assert_eq!(
            missing_opts("osc-layout=box", &a),
            vec![a[0].as_str(), a[1].as_str()]
        );
        assert_eq!(missing_opts("", &a).len(), 2);
        // still there, or the profile names the socket itself: only the rest
        assert!(missing_opts(&a.join(","), &a).is_empty());
        assert_eq!(
            missing_opts("x=1,thumbfast-socket=/run/mine", &a),
            vec![a[1].as_str()]
        );
        // a key that merely starts the same is another key
        assert_eq!(missing_opts("thumbfast-socket2=x", &a).len(), 2);
    }

    /// D-369: blik's uosc bar stays out when the folder's uosc.conf picks a style itself.
    #[test]
    fn uosc_conf_names_reads_the_folders_uosc_conf() {
        let d = std::env::temp_dir().join(format!("blik-uosc-conf-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&d));
        // no folder, or a folder without the file: not set, blik's bar goes in
        assert!(!uosc_conf_names(None, "timeline_style"));
        assert!(!uosc_conf_names(Some(&d), "timeline_style"));
        std::fs::create_dir_all(d.join("script-opts")).unwrap();
        let conf = d.join("script-opts").join("uosc.conf");
        std::fs::write(&conf, "# timeline_style=line\nprogress=always\n").unwrap();
        assert!(
            !uosc_conf_names(Some(&d), "timeline_style"),
            "a comment sets nothing"
        );
        assert!(uosc_conf_names(Some(&d), "progress"));
        std::fs::write(&conf, "timeline_size=40\n  timeline_style = line\n").unwrap();
        assert!(uosc_conf_names(Some(&d), "timeline_style"));
        // a key that merely starts the same is another key
        assert!(!uosc_conf_names(Some(&d), "timeline"));
        drop(std::fs::remove_dir_all(&d));
        // the entry blik adds, kept by a profile's `script-opts=` as thumbfast's are
        let own = vec![UOSC_BAR.to_string()];
        assert_eq!(missing_opts("osc-layout=box", &own), vec![UOSC_BAR]);
        assert!(missing_opts("uosc-timeline_style=line", &own).is_empty());
    }

    /// T-197: the keys that seek ahead, as mpv 0.41's `input-bindings` lists them; an input.conf
    /// binding (strong) wins over mpv's weak default, an inactive section never counts.
    #[test]
    fn bound_keys_reads_mpv_bindings() {
        let b = serde_json::json!([
            {"key": "RIGHT", "cmd": "seek  5", "is_weak": true, "priority": 0, "section": "default"},
            {"key": "LEFT", "cmd": "seek -5", "is_weak": true, "priority": 0, "section": "default"},
            {"key": "UP", "cmd": "seek  60", "is_weak": true, "priority": 0, "section": "default"},
            {"key": "Shift+RIGHT", "cmd": "no-osd seek  1 exact", "is_weak": true, "priority": 0,
             "section": "default"},
            {"key": "HOME", "cmd": "seek 0 absolute", "is_weak": true, "priority": 0, "section": "default"},
            {"key": "PGUP", "cmd": "add chapter 1", "is_weak": true, "priority": 0, "section": "default"},
            {"key": "KP6", "cmd": "seek 50 absolute-percent", "is_weak": false, "priority": 0,
             "section": "default"},
            {"key": "x", "cmd": "seek 10; show-text hi", "is_weak": false, "priority": 0,
             "section": "default"},
            // input.conf rebinds UP to a frame step: no longer a seek
            {"key": "UP", "cmd": "frame-step", "is_weak": false, "priority": 0, "section": "default"},
            // an inactive section (the OSC's, priority -1) never counts
            {"key": "DOWN", "cmd": "seek 30", "is_weak": false, "priority": -1, "section": "input"},
        ]);
        let f = bound_keys(&b).ahead;
        assert_eq!(f.get("RIGHT"), Some(&5.0));
        assert_eq!(f.get("Shift+RIGHT"), Some(&1.0));
        for k in ["LEFT", "UP", "HOME", "PGUP", "KP6", "x", "DOWN"] {
            assert_eq!(f.get(k), None, "{k}");
        }
        assert_eq!(f.len(), 2);
        assert!(bound_keys(&serde_json::json!(null)).ahead.is_empty());
    }

    /// T-524: the keys that change the volume: mpv's own, one inside a list of commands, not mute and not a
    /// key input.conf gave another meaning.
    #[test]
    fn bound_keys_names_the_volumes_keys() {
        let line = |key: &str, cmd: &str, weak: bool| serde_json::json!({"key": key, "cmd": cmd, "is_weak": weak, "priority": 0, "section": "default"});
        let b = serde_json::Value::Array(vec![
            line("WHEEL_UP", "add volume 2", true),
            line("WHEEL_DOWN", "add volume -2", true),
            line("9", "add volume -2", true),
            line("0", "add volume 2", true),
            line("m", "cycle mute", true),
            line("v", "no-osd set volume 30; show-text quiet", false),
            // input.conf seeks with the wheel
            line("WHEEL_DOWN", "seek -5", false),
            line("x", "show-text volume", false),
        ]);
        let mut got: Vec<String> = bound_keys(&b).volume.into_iter().collect();
        got.sort();
        assert_eq!(got, ["0", "9", "WHEEL_UP", "v"]);
    }

    /// T-409: only mpv's line for a screenshot it wrote counts, not a failed one or another line.
    #[test]
    fn a_screenshot_is_mpv_s_written_line_only() {
        assert!(is_screenshot(
            "cplayer",
            "Screenshot: '/tmp/x/mpv-shot0001.jpg'\n"
        ));
        assert!(!is_screenshot("cplayer", "Taking screenshot failed.\n"));
        assert!(!is_screenshot(
            "screenshot",
            "Screenshot: '/tmp/x/mpv-shot0001.jpg'\n"
        ));
        assert!(!is_screenshot(
            "cplayer",
            "VO: [libmpv] 3840x2160 yuv420p10\n"
        ));
    }

    /// T-192: the core's `playlist-pos` is a move only once it has reported blik's own position.
    #[test]
    fn a_start_after_blik_s_own_is_the_core_s_own_load() {
        let s = |v: &[&str]| v.iter().map(|x| (*x).to_string()).collect::<Vec<_>>();
        // uosc's next before blik's neighbours: blik's b, then the folder's bb
        assert_eq!(
            stray_of(&s(&["/v/b.mkv", "/v/bb.mkv"]), "/v/b.mkv"),
            Some("/v/bb.mkv")
        );
        // a riffle's older load heard late comes before blik's own start: never a stray
        assert_eq!(stray_of(&s(&["/v/a.mkv", "/v/b.mkv"]), "/v/b.mkv"), None);
        // nothing of blik's own started yet, or only it (a loop restarts it)
        assert_eq!(stray_of(&s(&["/v/a.mkv"]), "/v/b.mkv"), None);
        assert_eq!(stray_of(&s(&["/v/b.mkv", "/v/b.mkv"]), "/v/b.mkv"), None);
        // two of the core's own after blik's: the last one plays
        assert_eq!(
            stray_of(&s(&["/v/b.mkv", "/v/c.mkv", "/v/d.mkv"]), "/v/b.mkv"),
            Some("/v/d.mkv")
        );
    }

    #[test]
    fn a_start_after_the_inserts_is_a_stray_unless_it_is_a_neighbour() {
        let s = |v: &[&str]| v.iter().map(|x| (*x).to_string()).collect::<Vec<_>>();
        let near = (Some("/v/a.jpg".to_string()), Some("/v/bb.mkv".to_string()));
        // T-465: the core's own load of a file outside the three, heard after the inserts
        assert_eq!(
            late_stray(&s(&["/v/b.mkv", "/v/x.mkv"]), "/v/b.mkv", &near),
            Some("/v/x.mkv")
        );
        // uosc's next and prev on the playlist blik built: `moved` follows them, never a stray
        assert_eq!(
            late_stray(&s(&["/v/b.mkv", "/v/bb.mkv"]), "/v/b.mkv", &near),
            None
        );
        assert_eq!(
            late_stray(&s(&["/v/b.mkv", "/v/a.jpg"]), "/v/b.mkv", &near),
            None
        );
        // back on blik's own file, or only it started (a loop restarts it)
        assert_eq!(
            late_stray(
                &s(&["/v/b.mkv", "/v/bb.mkv", "/v/b.mkv"]),
                "/v/b.mkv",
                &near
            ),
            None
        );
        assert_eq!(late_stray(&s(&["/v/b.mkv"]), "/v/b.mkv", &near), None);
        // with no neighbours (the list's only item) every other file is a stray
        assert_eq!(
            late_stray(&s(&["/v/b.mkv", "/v/bb.mkv"]), "/v/b.mkv", &(None, None)),
            Some("/v/bb.mkv")
        );
    }

    #[test]
    fn a_new_position_waits_for_its_start_after_the_inserts() {
        // the core's own loadfile: position 0 heard while its last start is still blik's file
        assert!(move_waits(0, 1, true, true));
        // uosc's prev once the neighbour started: a move
        assert!(!move_waits(0, 1, true, false));
        // no new position, the core not caught up with the inserts, or no position known
        assert!(!move_waits(1, 1, true, true));
        assert!(!move_waits(0, 1, false, true));
        assert!(!move_waits(-1, 1, true, true));
    }

    #[test]
    fn moved_dir_waits_for_the_core() {
        let (mut pos, mut synced) = (1, false);
        // the core has not heard of the insert yet (it still says 0): no move
        assert_eq!(moved_dir(0, &mut pos, &mut synced), None);
        assert!(!synced);
        assert_eq!(moved_dir(POS_UNKNOWN, &mut pos, &mut synced), None);
        // the insert is in: synced, still no move
        assert_eq!(moved_dir(1, &mut pos, &mut synced), None);
        assert!(synced);
        assert_eq!(moved_dir(1, &mut pos, &mut synced), None);
        // uosc's next, then its prev
        assert_eq!(moved_dir(2, &mut pos, &mut synced), Some(1));
        assert_eq!(pos, 2);
        assert_eq!(moved_dir(2, &mut pos, &mut synced), None);
        assert_eq!(moved_dir(1, &mut pos, &mut synced), Some(-1));
        // the idle core (-1) is never a move
        assert_eq!(moved_dir(-1, &mut pos, &mut synced), None);
        assert_eq!(pos, 1);
    }

    /// T-256: a new size before libmpv's first video frame gets a new texture, after it the same
    /// texture's storage; the size it has keeps it.
    #[test]
    fn target_step_replaces_before_the_first_frame() {
        assert_eq!(target_step(None, (10, 10), false), TargetStep::Create);
        assert_eq!(target_step(None, (10, 10), true), TargetStep::Create);
        assert_eq!(
            target_step(Some((10, 10)), (10, 10), false),
            TargetStep::Keep
        );
        assert_eq!(
            target_step(Some((10, 10)), (10, 10), true),
            TargetStep::Keep
        );
        assert_eq!(
            target_step(Some((16, 9)), (9, 16), false),
            TargetStep::Replace
        );
        assert_eq!(
            target_step(Some((16, 9)), (9, 16), true),
            TargetStep::Resize
        );
    }

    /// T-192: a socket's property is pending until libmpv's first event; then its last value.
    #[cfg(feature = "ipc")]
    #[test]
    fn observed_pending_then_value() {
        let mut o = Observed::default();
        assert_eq!(o.value("volume"), None);
        let id = o.ask("volume").expect("a new id");
        assert_eq!(o.ask("volume"), None, "asked once");
        assert_eq!(o.value("volume"), Some(None), "pending");
        o.store(id + 7, serde_json::json!(1));
        assert_eq!(o.value("volume"), Some(None), "another id is ignored");
        o.store(id, serde_json::Value::Null);
        assert_eq!(
            o.value("volume"),
            Some(Some(serde_json::Value::Null)),
            "unavailable"
        );
        o.store(id, serde_json::json!(80.0));
        assert_eq!(o.value("volume"), Some(Some(serde_json::json!(80.0))));
        let id2 = o.ask("mute").expect("a second id");
        assert_ne!(id, id2);
        o.store(id2, serde_json::json!(true));
        assert_eq!(o.value("mute"), Some(Some(serde_json::json!(true))));
        assert_eq!(o.value("volume"), Some(Some(serde_json::json!(80.0))));
    }

    #[test]
    fn the_slideshow_takes_the_odd_twelfths_from_a_quarter_on() {
        let mut p = SLIDESHOW_POINTS.to_vec();
        assert_eq!(
            p[0], 25.0,
            "the cycle starts at 25 %, past the grid frame's 10 %"
        );
        p.sort_by(f64::total_cmp);
        let want: Vec<f64> = (0..6)
            .map(|k| f64::from(2 * k + 1) * 100.0 / 12.0)
            .collect();
        assert_eq!(p, want);
    }

    #[test]
    fn the_cycle_moves_one_keyframe_per_step_and_wraps() {
        let ms = std::time::Duration::from_millis;
        assert_eq!(cycle_index(ms(0), 6), 0);
        assert_eq!(cycle_index(ms(699), 6), 0);
        assert_eq!(cycle_index(ms(700), 6), 1);
        assert_eq!(cycle_index(ms(5 * 700 + 10), 6), 5);
        assert_eq!(cycle_index(ms(6 * 700), 6), 0, "wraps");
        assert_eq!(cycle_index(ms(1400), 1), 0, "one keyframe stays");
        assert_eq!(cycle_index(ms(1400), 0), 0, "none yet");
    }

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
    fn the_folders_scripts_are_counted_as_mpv_loads_them() {
        assert_eq!(folder_scripts(None), 0);
        let dir = std::env::temp_dir().join(format!("blik-scripts-{}", std::process::id()));
        assert_eq!(folder_scripts(Some(&dir)), 0, "no folder");
        let s = dir.join("scripts");
        std::fs::create_dir_all(s.join("uosc")).unwrap();
        std::fs::create_dir_all(s.join("notes")).unwrap();
        for f in [
            "a.lua",
            "b.js",
            "readme.txt",
            "uosc/main.lua",
            "notes/x.lua",
        ] {
            std::fs::write(s.join(f), "").unwrap();
        }
        assert_eq!(folder_scripts(Some(&dir)), 3, "a.lua, b.js, uosc");
        std::fs::remove_dir_all(&dir).unwrap();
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
