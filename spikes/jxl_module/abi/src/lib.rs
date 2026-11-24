//! The C ABI between the host and the module: plain `repr(C)` structs, no Rust types across it.

/// Bumped on any change to `Vtable` or `Image`; the module returns null for another value.
pub const ABI: u32 = 1;

/// The symbol the host looks up, NUL-terminated for dlsym.
pub const ENTRY: &[u8] = b"blik_jxl_vtable\0";

/// A decoded picture. The module owns both buffers; the host gives them back through `free`.
#[repr(C)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: *mut u8,
    pub rgba_len: usize,
    pub rgba_cap: usize,
    pub icc: *mut u8,
    pub icc_len: usize,
    pub icc_cap: usize,
}

impl Image {
    pub const EMPTY: Image = Image {
        width: 0,
        height: 0,
        rgba: std::ptr::null_mut(),
        rgba_len: 0,
        rgba_cap: 0,
        icc: std::ptr::null_mut(),
        icc_len: 0,
        icc_cap: 0,
    };
}

/// Return codes of `decode`.
pub const OK: i32 = 0;
pub const ERROR: i32 = 1;
pub const PANIC: i32 = 2;

pub type DecodeFn = unsafe extern "C" fn(
    data: *const u8,
    len: usize,
    max_mb: usize,
    out: *mut Image,
    err: *mut u8,
    err_cap: usize,
) -> i32;
pub type FreeFn = unsafe extern "C" fn(image: *mut Image);

#[repr(C)]
pub struct Vtable {
    pub abi: u32,
    pub decode: DecodeFn,
    pub free: FreeFn,
}

/// The test input that makes the module panic inside `decode` (the boundary check).
pub const PANIC_PROBE: &[u8] = b"s35-panic-probe";
