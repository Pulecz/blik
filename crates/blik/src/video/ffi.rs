//! The libmpv calls blik makes, from /usr/include/mpv/{client,render,render_gl}.h (mpv 0.41,
//! libmpv.so.2; D-182).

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
    pub get_proc_address: Option<unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void>,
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
pub const PARAM_DEPTH: c_int = 5;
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
pub const EVENT_HOOK: c_int = 25;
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
pub struct mpv_event_hook {
    pub name: *const c_char,
    pub id: u64,
}
/// Which entry of the playlist begins.
#[repr(C)]
pub struct mpv_event_start_file {
    pub playlist_entry_id: i64,
}
/// The first fields of libmpv's struct, all that blik reads.
#[repr(C)]
pub struct mpv_event_end_file {
    pub reason: c_int,
    /// Why, when `reason` is `END_FILE_ERROR`.
    pub error: c_int,
    pub playlist_entry_id: i64,
}
pub const END_FILE_ERROR: c_int = 4;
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
    mpv_command_ret: unsafe extern "C" fn(*mut mpv_handle, *mut *const c_char, *mut Node) -> c_int,
    mpv_command_async: unsafe extern "C" fn(*mut mpv_handle, u64, *mut *const c_char) -> c_int,
    mpv_get_property_string: unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> *mut c_char,
    mpv_get_property_osd_string:
        unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> *mut c_char,
    mpv_free: unsafe extern "C" fn(*mut c_void),
    mpv_observe_property: unsafe extern "C" fn(*mut mpv_handle, u64, *const c_char, c_int) -> c_int,
    mpv_request_log_messages: unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> c_int,
    mpv_hook_add: unsafe extern "C" fn(*mut mpv_handle, u64, *const c_char, c_int) -> c_int,
    mpv_hook_continue: unsafe extern "C" fn(*mut mpv_handle, u64) -> c_int,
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

/// Loads libmpv (the mpv package's libmpv.so.2; on macOS libmpv.2.dylib, on Windows the one beside blik.exe) once; every later call returns the first answer. The error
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
    #[cfg(target_os = "macos")]
    let h = blik_core::module::system("libmpv.2.dylib")
        .map_err(|e| format!("cannot load libmpv.2.dylib (mpv from Homebrew or MacPorts): {e}"))?;
    #[cfg(all(unix, not(target_os = "macos")))]
    let h = blik_core::module::system("libmpv.so.2")
        .map_err(|e| format!("cannot load libmpv.so.2 (the mpv package): {e}"))?;
    #[cfg(windows)]
    let h = blik_core::module::beside("libmpv-2.dll")
        .and_then(|p| blik_core::module::open(&p))
        .map_err(|e| format!("videos need the lib folder beside blik.exe: {e}"))?;
    Ok(Lib {
        mpv_create: sym(h, c"mpv_create")?,
        mpv_initialize: sym(h, c"mpv_initialize")?,
        mpv_terminate_destroy: sym(h, c"mpv_terminate_destroy")?,
        mpv_set_option_string: sym(h, c"mpv_set_option_string")?,
        mpv_get_property: sym(h, c"mpv_get_property")?,
        mpv_free_node_contents: sym(h, c"mpv_free_node_contents")?,
        mpv_set_property_string: sym(h, c"mpv_set_property_string")?,
        mpv_command: sym(h, c"mpv_command")?,
        mpv_command_ret: sym(h, c"mpv_command_ret")?,
        mpv_command_async: sym(h, c"mpv_command_async")?,
        mpv_get_property_string: sym(h, c"mpv_get_property_string")?,
        mpv_get_property_osd_string: sym(h, c"mpv_get_property_osd_string")?,
        mpv_free: sym(h, c"mpv_free")?,
        mpv_observe_property: sym(h, c"mpv_observe_property")?,
        mpv_request_log_messages: sym(h, c"mpv_request_log_messages")?,
        mpv_hook_add: sym(h, c"mpv_hook_add")?,
        mpv_hook_continue: sym(h, c"mpv_hook_continue")?,
        mpv_wait_event: sym(h, c"mpv_wait_event")?,
        mpv_error_string: sym(h, c"mpv_error_string")?,
        mpv_render_context_create: sym(h, c"mpv_render_context_create")?,
        mpv_render_context_set_update_callback: sym(h, c"mpv_render_context_set_update_callback")?,
        mpv_render_context_update: sym(h, c"mpv_render_context_update")?,
        mpv_render_context_render: sym(h, c"mpv_render_context_render")?,
        mpv_render_context_report_swap: sym(h, c"mpv_render_context_report_swap")?,
        mpv_render_context_get_info: sym(h, c"mpv_render_context_get_info")?,
        mpv_render_context_free: sym(h, c"mpv_render_context_free")?,
    })
}

/// One libmpv symbol as a function pointer of type `T`.
fn sym<T: Copy>(h: blik_core::module::Module, name: &CStr) -> Result<T, String> {
    // SAFETY: T is the function pointer type client.h / render.h give this symbol (the fields above)
    unsafe { h.function(name) }.map_err(|e| format!("libmpv: {e}"))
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

/// # Safety: the caller keeps libmpv's contract for `mpv_command_ret` (client.h, render.h).
pub unsafe fn mpv_command_ret(
    ctx: *mut mpv_handle,
    args: *mut *const c_char,
    result: *mut Node,
) -> c_int {
    // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
    unsafe { (lib().mpv_command_ret)(ctx, args, result) }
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
pub unsafe fn mpv_get_property_string(ctx: *mut mpv_handle, name: *const c_char) -> *mut c_char {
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

/// # Safety: the caller keeps libmpv's contract for `mpv_hook_add` (client.h).
pub unsafe fn mpv_hook_add(
    ctx: *mut mpv_handle,
    reply_userdata: u64,
    name: *const c_char,
    priority: c_int,
) -> c_int {
    // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
    unsafe { (lib().mpv_hook_add)(ctx, reply_userdata, name, priority) }
}

/// # Safety: the caller keeps libmpv's contract for `mpv_hook_continue` (client.h): once for each event.
pub unsafe fn mpv_hook_continue(ctx: *mut mpv_handle, id: u64) -> c_int {
    // SAFETY: the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol
    unsafe { (lib().mpv_hook_continue)(ctx, id) }
}

/// # Safety: the caller keeps libmpv's contract for `mpv_request_log_messages` (client.h).
pub unsafe fn mpv_request_log_messages(ctx: *mut mpv_handle, min_level: *const c_char) -> c_int {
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
