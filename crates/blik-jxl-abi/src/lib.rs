//! The C ABI between blik (blik-core's `jxl` module, the host) and `libblik_jxl.so` (crates/blik-jxl,
//! the module) - T-347, D-338, DESIGN 37. Plain `repr(C)` types only; no Rust type crosses it.
//!
//! Memory never crosses allocators (DESIGN 37.1, spike S35): the picture's RGBA is written by libjxl
//! into a buffer the HOST allocates in [`AllocFn`], so a picture costs its RGBA once (D-206); the small
//! results (an ICC profile, a restored JPEG, an error text) are the module's [`Buf`]s, which the host
//! copies and hands back through [`Vtable::free`].

use std::ffi::{c_void, CStr};

/// Bumped on any change below; the module returns null from [`ENTRY`] for another value. Module and
/// binary come from one build, so a mismatch means a stray module from another blik.
pub const ABI: u32 = 2;

/// The one symbol the module exports: `extern "C" fn(abi: u32) -> *const Vtable`.
pub const ENTRY: &CStr = c"blik_jxl_vtable";

/// The function `ENTRY` names.
pub type EntryFn = unsafe extern "C" fn(abi: u32) -> *const Vtable;

/// The call worked; for [`ProfileFn`] / [`RestoreFn`], `out` holds the result.
pub const OK: i32 = 0;
/// libjxl refused the input; `msg` says why.
pub const ERROR: i32 = 1;
/// A panic inside the module, caught before the C boundary; `msg` holds its text.
pub const PANIC: i32 = 2;
/// The host's [`AllocFn`] refused the buffer (blik's decode ceiling), or a JPEG needs more than `most`.
pub const REFUSED: i32 = 3;
/// Nothing to give: no ICC profile, no JPEG reconstruction data.
pub const NONE: i32 = 4;

/// Bytes the module allocated, as its `Vec<u8>`'s parts; given back only through [`Vtable::free`].
#[repr(C)]
pub struct Buf {
    pub ptr: *mut u8,
    pub len: usize,
    pub cap: usize,
}

impl Buf {
    /// No bytes: what the host passes in and what `free` leaves.
    pub const EMPTY: Buf = Buf {
        ptr: std::ptr::null_mut(),
        len: 0,
        cap: 0,
    };
}

/// A decoded picture's size, upright (libjxl applies the header's orientation).
#[repr(C)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

/// The host's buffer for the RGBA8 of a `width` x `height` picture, `size` bytes; null refuses it.
/// Called at most once per [`DecodeFn`] call, at the file's header, before libjxl makes any frame.
pub type AllocFn =
    unsafe extern "C" fn(ctx: *mut c_void, width: u32, height: u32, size: usize) -> *mut u8;

/// Decodes `len` bytes at `data` to RGBA8 (the last frame) into the buffer `alloc(ctx, ...)` gives;
/// fills `size`. libjxl takes at most `most` bytes for itself, here and below. On `ERROR` / `PANIC`,
/// `msg` holds the reason (the host frees it).
pub type DecodeFn = unsafe extern "C" fn(
    data: *const u8,
    len: usize,
    most: u64,
    ctx: *mut c_void,
    alloc: AllocFn,
    size: *mut Size,
    msg: *mut Buf,
) -> i32;

/// The ICC profile of the pixel data the decode returns: `OK` with `out`, or `NONE`.
pub type ProfileFn =
    unsafe extern "C" fn(data: *const u8, len: usize, most: u64, out: *mut Buf) -> i32;

/// The JPEG a `cjxl --lossless_jpeg=1` file holds: `OK` with `out`, `NONE` (pixels only), or
/// `ERROR` / `PANIC` with `msg`.
pub type RestoreFn = unsafe extern "C" fn(
    data: *const u8,
    len: usize,
    most: u64,
    out: *mut Buf,
    msg: *mut Buf,
) -> i32;

/// Gives a [`Buf`] back to the module's allocator; leaves it [`Buf::EMPTY`].
pub type FreeFn = unsafe extern "C" fn(buf: *mut Buf);

/// What [`ENTRY`] returns: static, never freed.
#[repr(C)]
pub struct Vtable {
    pub abi: u32,
    pub decode: DecodeFn,
    pub profile: ProfileFn,
    pub restore: RestoreFn,
    pub free: FreeFn,
}

/// The module's file name, as cargo names a cdylib `blik_jxl`.
pub const FILE_NAME: &str = if cfg!(windows) {
    "blik_jxl.dll"
} else if cfg!(target_os = "macos") {
    "libblik_jxl.dylib"
} else {
    "libblik_jxl.so"
};
