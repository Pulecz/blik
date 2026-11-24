//! JPEG XL through the module `libblik_jxl.so` (T-347, D-338, DESIGN 37). blik links no libjxl: the
//! module does, and it is opened at the first JPEG XL decode, profile or restore (`--version` opens it
//! too, for `jxl-paused`), with `RTLD_NOW | RTLD_LOCAL`, once, the handle never closed, as archive.rs
//! opens libarchive (D-214's way for libmpv). When the module or libjxl is missing, every JPEG XL
//! gives the paused line and blik keeps running: a libjxl upgrade that moves its soname no longer
//! stops blik before its first line (POSTMORTEM 2026-11-20).
//!
//! Where: beside the binary first when the binary is not /usr/bin/blik (a dev build's
//! target/<profile>/), then /usr/lib/blik/ (the package). blik-core's own test binary (cargo puts it
//! under target/<profile>/build/) also looks in the workspace's target/debug/ and target/release/,
//! where `just test` builds the module; never a parent folder of the binary, which in a shared folder
//! (/tmp) could hold a planted module.

use crate::decode::{check_size, DecodeError};
use crate::DecodedImage;
use blik_jxl_abi as abi;
use std::ffi::{c_void, CStr, CString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The package's place for the module.
pub const INSTALLED: &str = "/usr/lib/blik/libblik_jxl.so";

static MODULE: OnceLock<Result<&'static abi::Vtable, String>> = OnceLock::new();

/// `Ok` when JPEG XL works; `Err` = the paused line (`--version`'s `jxl-paused`, `blik recompress`).
pub fn status() -> Result<(), String> {
    module().map(|_| ())
}

fn module() -> Result<&'static abi::Vtable, String> {
    MODULE
        .get_or_init(open)
        .as_ref()
        .copied()
        .map_err(Clone::clone)
}

/// The line every JPEG XL shows while the module cannot be used (DESIGN 37.1).
fn paused(why: &str) -> String {
    format!("JPEG XL paused: {why} (a blik rebuild brings it back)")
}

/// Where the module is looked for, in order (the module doc).
fn candidates(exe: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = exe
        .filter(|e| *e != Path::new("/usr/bin/blik"))
        .and_then(Path::parent)
    {
        out.push(dir.join(abi::FILE_NAME));
    }
    #[cfg(test)]
    for profile in ["debug", "release"] {
        out.push(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target")
                .join(profile)
                .join(abi::FILE_NAME),
        );
    }
    out.push(PathBuf::from(INSTALLED));
    out
}

fn open() -> Result<&'static abi::Vtable, String> {
    let exe = std::env::current_exe().ok();
    let path = candidates(exe.as_deref())
        .into_iter()
        .find(|p| p.exists())
        .ok_or_else(|| paused(&format!("{INSTALLED} is missing")))?;
    let c = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| paused("a module path with a NUL"))?;
    // SAFETY: a NUL-terminated path; the handle stays open for the life of the process, so every
    // pointer into the module stays valid
    let h = unsafe { libc::dlopen(c.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if h.is_null() {
        return Err(paused(&dlerror()));
    }
    // SAFETY: a live handle and a NUL-terminated name
    let sym = unsafe { libc::dlsym(h, abi::ENTRY.as_ptr()) };
    if sym.is_null() {
        return Err(paused(&format!(
            "{} has no {}",
            path.display(),
            abi::ENTRY.to_string_lossy()
        )));
    }
    // SAFETY: the module exports ENTRY as abi::EntryFn (crates/blik-jxl, one build with this binary)
    let entry: abi::EntryFn = unsafe { std::mem::transmute::<*mut c_void, abi::EntryFn>(sym) };
    // SAFETY: the module's own entry point; it returns a static vtable or null
    let vt = unsafe { entry(abi::ABI) };
    if vt.is_null() {
        return Err(paused(&format!(
            "{} speaks another ABI than {}",
            path.display(),
            abi::ABI
        )));
    }
    // SAFETY: non-null and static inside a module that is never closed
    Ok(unsafe { &*vt })
}

fn dlerror() -> String {
    // SAFETY: dlerror's text is NUL-terminated and valid until the next dl call on this thread
    let e = unsafe { libc::dlerror() };
    if e.is_null() {
        "no reason given".into()
    } else {
        // SAFETY: non-null, NUL-terminated (above)
        unsafe { CStr::from_ptr(e) }.to_string_lossy().into_owned()
    }
}

/// A module `Buf` copied into blik's own bytes, then given back to the module.
fn take(vt: &abi::Vtable, buf: &mut abi::Buf) -> Vec<u8> {
    let bytes = if buf.ptr.is_null() {
        Vec::new()
    } else {
        // SAFETY: the module filled `buf` with a live allocation of `len` bytes
        unsafe { std::slice::from_raw_parts(buf.ptr, buf.len) }.to_vec()
    };
    // SAFETY: a `Buf` the module filled (or EMPTY), given back once
    unsafe { (vt.free)(buf) };
    bytes
}

fn text(vt: &abi::Vtable, buf: &mut abi::Buf) -> String {
    String::from_utf8_lossy(&take(vt, buf)).into_owned()
}

/// `decode`'s context for the module's call of `alloc_rgba`.
struct Out {
    max_mb: usize,
    rgba: Vec<u8>,
    refused: Option<DecodeError>,
}

/// abi::AllocFn: blik's ceiling first (`check_size`, before any pixel buffer exists, T-149), then the
/// picture's one buffer (D-206), zeroed by the allocator's calloc path, never touched twice.
///
/// # Safety
/// `ctx` is the `Out` that `decode` passes with this function, alive for the module's call.
unsafe extern "C" fn alloc_rgba(ctx: *mut c_void, width: u32, height: u32, size: usize) -> *mut u8 {
    // SAFETY: `ctx` is the `Out` `decode` passes for this call, alive and not otherwise borrowed
    let out = unsafe { &mut *ctx.cast::<Out>() };
    let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if let Err(e) = check_size(width, height, out.max_mb) {
            out.refused = Some(e);
            return std::ptr::null_mut();
        }
        if size as u64 != u64::from(width) * u64::from(height) * 4 {
            out.refused = Some(DecodeError::Format(format!(
                "jxl: {size} bytes for {width}x{height}"
            )));
            return std::ptr::null_mut();
        }
        out.rgba = vec![0u8; size];
        out.rgba.as_mut_ptr()
    }));
    made.unwrap_or(std::ptr::null_mut())
}

/// The picture: RGBA8 at 8 bits per channel, upright, the last frame, in the file's own colour space
/// (the viewer brings it to sRGB from `profile`, T-052).
pub(crate) fn decode(bytes: &[u8], max_mb: usize) -> Result<DecodedImage, DecodeError> {
    let vt = module().map_err(DecodeError::Format)?;
    let mut out = Out {
        max_mb,
        rgba: Vec::new(),
        refused: None,
    };
    let mut size = abi::Size {
        width: 0,
        height: 0,
    };
    let mut msg = abi::Buf::EMPTY;
    // SAFETY: `bytes` is live for the call; `out`, `size` and `msg` are live locals the module writes
    // only through the ABI's promises; `alloc_rgba` takes `out` as its context
    let rc = unsafe {
        (vt.decode)(
            bytes.as_ptr(),
            bytes.len(),
            std::ptr::from_mut(&mut out).cast(),
            alloc_rgba,
            &mut size,
            &mut msg,
        )
    };
    let why = text(vt, &mut msg);
    match rc {
        abi::OK if out.rgba.len() == size.width as usize * size.height as usize * 4 => {
            Ok(DecodedImage {
                width: size.width,
                height: size.height,
                rgba: out.rgba,
            })
        }
        abi::OK => Err(DecodeError::Format(format!(
            "jxl: {} bytes for {}x{}",
            out.rgba.len(),
            size.width,
            size.height
        ))),
        abi::REFUSED => Err(out
            .refused
            .unwrap_or_else(|| DecodeError::Format("jxl: the buffer was refused".into()))),
        _ => Err(DecodeError::Format(why)),
    }
}

/// The ICC profile of the pixel data `decode` returns (T-052); `None` without one or while paused.
pub(crate) fn profile(bytes: &[u8]) -> Option<Vec<u8>> {
    let vt = module().ok()?;
    let mut out = abi::Buf::EMPTY;
    // SAFETY: `bytes` live for the call, `out` a live local
    let rc = unsafe { (vt.profile)(bytes.as_ptr(), bytes.len(), &mut out) };
    let icc = take(vt, &mut out);
    (rc == abi::OK && !icc.is_empty()).then_some(icc)
}

/// The JPEG a `cjxl --lossless_jpeg=1` file holds, `None` for pixels only (T-040).
pub(crate) fn restore(bytes: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let vt = module()?;
    let (mut out, mut msg) = (abi::Buf::EMPTY, abi::Buf::EMPTY);
    // SAFETY: `bytes` live for the call, `out` and `msg` live locals
    let rc = unsafe { (vt.restore)(bytes.as_ptr(), bytes.len(), &mut out, &mut msg) };
    let jpeg = take(vt, &mut out);
    let why = text(vt, &mut msg);
    match rc {
        abi::OK => Ok(Some(jpeg)),
        abi::NONE => Ok(None),
        _ => Err(why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test binary's own extra places (the workspace's target/debug and target/release).
    fn test_builds() -> Vec<PathBuf> {
        ["debug", "release"]
            .map(|p| {
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../target")
                    .join(p)
                    .join("libblik_jxl.so")
            })
            .to_vec()
    }

    #[test]
    fn a_dev_binary_looks_beside_itself_then_in_the_package() {
        let mut want = vec![PathBuf::from("/src/target/release/libblik_jxl.so")];
        want.extend(test_builds());
        want.push(PathBuf::from(INSTALLED));
        assert_eq!(
            candidates(Some(Path::new("/src/target/release/blik"))),
            want
        );
    }

    #[test]
    fn the_package_binary_takes_only_the_packaged_module() {
        let mut want = test_builds();
        want.push(PathBuf::from(INSTALLED));
        assert_eq!(candidates(Some(Path::new("/usr/bin/blik"))), want);
        assert_eq!(candidates(None), want);
    }

    #[test]
    fn the_test_build_reaches_the_module() {
        // `just test` builds crates/blik-jxl first; without it every JPEG XL test below would read
        // "JPEG XL paused", so say so at once
        assert_eq!(
            status(),
            Ok(()),
            "build the module first: cargo build -p blik-jxl"
        );
    }
}
