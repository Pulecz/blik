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

use crate::decode::{check_and_hold, max_mb, rgba_bytes, DecodeError};
use crate::DecodedImage;
use blik_jxl_abi as abi;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The package's place for the module, where a system has packages of blik. macOS has none: `/usr/local/lib` belongs to
/// whoever installed Homebrew, so the module counts beside blik alone.
const INSTALLED: Option<&str> = if cfg!(any(windows, target_os = "macos")) {
    None
} else {
    Some("/usr/lib/blik/libblik_jxl.so")
};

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
    if cfg!(windows) {
        return format!("JPEG XL needs the lib folder beside blik.exe: {why}");
    }
    format!("JPEG XL paused: {why} (a blik rebuild brings it back)")
}

/// Whether the module `beside` the binary `exe` came with it (T-575): it is the same user's, and nobody else can put a
/// file there. In `/tmp`, say, everybody can, and its sticky bit keeps the binary itself from being replaced. A group that
/// may write to the folder can replace blik itself; one that may write to this file alone could not (T-580).
#[cfg(unix)]
fn ours_beside(exe: &Path, beside: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let open_to = |m: &std::fs::Metadata, whom: u32| m.mode() & whom != 0;
    let (Ok(exe), Ok(it), Some(Ok(dir))) = (
        exe.symlink_metadata(),
        beside.symlink_metadata(),
        beside.parent().map(Path::metadata),
    ) else {
        return false;
    };
    it.is_file() && it.uid() == exe.uid() && !open_to(&it, 0o022) && !open_to(&dir, 0o002)
}

#[cfg(not(unix))]
fn ours_beside(_exe: &Path, beside: &Path) -> bool {
    beside.is_file()
}

/// Where the module is looked for, in order (the module doc).
fn candidates(exe: Option<&Path>) -> Vec<PathBuf> {
    if cfg!(windows) {
        // the lib folder beside blik.exe (DESIGN 47)
        let dir = exe.and_then(Path::parent).unwrap_or(Path::new(""));
        return vec![dir.join("lib").join(abi::FILE_NAME)];
    }
    let mut out = Vec::new();
    if let Some(dir) = exe
        .filter(|e| *e != Path::new("/usr/bin/blik"))
        .and_then(Path::parent)
    {
        let beside = dir.join(abi::FILE_NAME);
        if exe.is_some_and(|e| ours_beside(e, &beside)) {
            out.push(beside);
        }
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
    out.extend(INSTALLED.map(PathBuf::from));
    out
}

fn open() -> Result<&'static abi::Vtable, String> {
    let exe = std::env::current_exe().ok();
    // macOS names the link blik was started by, where Linux names blik
    #[cfg(target_os = "macos")]
    let exe = exe.map(|e| e.canonicalize().unwrap_or(e));
    let path = candidates(exe.as_deref())
        .into_iter()
        .find(|p| p.exists())
        .ok_or_else(|| {
            let name = INSTALLED.unwrap_or(abi::FILE_NAME);
            paused(&format!("{name} is missing"))
        })?;
    let m = crate::module::open(&path).map_err(|e| paused(&e))?;
    // SAFETY: the module exports ENTRY as abi::EntryFn (crates/blik-jxl, one build with this binary)
    let entry: abi::EntryFn = unsafe { m.function(abi::ENTRY) }
        .map_err(|e| paused(&format!("{}: {e}", path.display())))?;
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

/// What libjxl may take for itself: the ceiling again. A lossless picture needs up to three times its RGBA there, a
/// lossy one is decoded piece by piece.
fn most(max_mb: usize) -> u64 {
    max_mb as u64 * 1024 * 1024
}

/// `decode`'s context for the module's call of `alloc_rgba`.
struct Out {
    max_mb: usize,
    rgba: Vec<u8>,
    refused: Option<DecodeError>,
}

/// abi::AllocFn: blik's ceiling first (`check_and_hold`, before any pixel buffer exists, T-149), then the
/// picture's one buffer (D-206), zeroed by the allocator's calloc path, never touched twice.
///
/// # Safety
/// `ctx` is the `Out` that `decode` passes with this function, alive for the module's call.
unsafe extern "C" fn alloc_rgba(ctx: *mut c_void, width: u32, height: u32, size: usize) -> *mut u8 {
    // SAFETY: `ctx` is the `Out` `decode` passes for this call, alive and not otherwise borrowed
    let out = unsafe { &mut *ctx.cast::<Out>() };
    let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // libjxl's own share is counted beside the other decodes under way (T-566), and is no reason to refuse
        let rgba = rgba_bytes(width, height);
        let all = rgba.saturating_mul(4);
        if let Err(e) = check_and_hold((width, height), rgba, all, out.max_mb) {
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
    let vt = module().map_err(DecodeError::Unable)?;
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
            most(max_mb),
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
    let rc = unsafe { (vt.profile)(bytes.as_ptr(), bytes.len(), most(max_mb()), &mut out) };
    let icc = take(vt, &mut out);
    (rc == abi::OK && !icc.is_empty()).then_some(icc)
}

/// The JPEG a `cjxl --lossless_jpeg=1` file holds, `None` for pixels only (T-040).
pub(crate) fn restore(bytes: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let vt = module()?;
    let (mut out, mut msg) = (abi::Buf::EMPTY, abi::Buf::EMPTY);
    // SAFETY: `bytes` live for the call, `out` and `msg` live locals
    let rc = unsafe {
        (vt.restore)(
            bytes.as_ptr(),
            bytes.len(),
            most(max_mb()),
            &mut out,
            &mut msg,
        )
    };
    let jpeg = take(vt, &mut out);
    let why = text(vt, &mut msg);
    match rc {
        abi::OK => Ok(Some(jpeg)),
        abi::NONE => Ok(None),
        abi::REFUSED => Err(format!(
            "jxl: the JPEG in it needs more than the {} MB limit ([perf] decode_max_mb)",
            max_mb()
        )),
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
                    .join(abi::FILE_NAME)
            })
            .to_vec()
    }

    /// T-575: a module beside the binary counts when it came with it, not when anybody could have put it there.
    #[cfg(unix)]
    #[test]
    fn a_dev_binary_looks_beside_itself_then_in_the_package() {
        use std::os::unix::fs::DirBuilderExt;
        let d = crate::testutil::Scratch::new("jxl", "beside");
        for (name, mode, taken) in [("own", 0o755, true), ("open", 0o1777, false)] {
            let dir = d.join(name);
            std::fs::DirBuilder::new().mode(mode).create(&dir).unwrap();
            let (exe, module) = (dir.join("blik"), dir.join(abi::FILE_NAME));
            std::fs::write(&exe, b"").unwrap();
            let mut want = test_builds();
            want.extend(INSTALLED.map(PathBuf::from));
            assert_eq!(candidates(Some(&exe)), want, "none there");
            crate::testutil::file_with_mode(&module, 0o755, b"");
            if taken {
                want.insert(0, module);
            }
            let made = std::fs::metadata(&dir).unwrap();
            if name == "open" && std::os::unix::fs::MetadataExt::mode(&made) & 0o002 == 0 {
                continue; // the umask took the bit, and a test changes no rights
            }
            assert_eq!(candidates(Some(&exe)), want, "{name}");
        }
    }

    #[test]
    fn the_package_binary_takes_only_the_packaged_module() {
        let mut want = test_builds();
        want.extend(INSTALLED.map(PathBuf::from));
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

    /// auditer b5e25523 (T-580): a module that a group may write to was loaded.
    #[cfg(unix)]
    #[test]
    fn a_module_others_can_write_to_is_not_loaded() {
        use crate::testutil::{file_with_mode, Scratch};
        let d = Scratch::new("jxl", "beside");
        file_with_mode(&d.join("blik"), 0o755, b"x");
        for (mode, ours) in [(0o755, true), (0o644, true), (0o664, false), (0o646, false)] {
            let module = d.join(format!("{mode:o}.so"));
            file_with_mode(&module, mode, b"x");
            assert_eq!(ours_beside(&d.join("blik"), &module), ours, "{mode:o}");
        }
        assert!(!ours_beside(&d.join("blik"), &d.join("gone.so")));
    }

    /// T-566 (auditer 62c67476, 5b3cf937, aa8fc3ad): libjxl keeps to its budget, and a JPEG inside is refused by size.
    #[test]
    fn libjxl_stops_at_its_budget() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
        let read = |name: &str| std::fs::read(dir.join(name)).unwrap();
        let vt = module().unwrap();
        let bytes = read("jxl-rot6.jxl");
        let run = |most: u64| {
            let (mut out, mut msg) = (abi::Buf::EMPTY, abi::Buf::EMPTY);
            // SAFETY: as in `restore`
            let rc = unsafe { (vt.restore)(bytes.as_ptr(), bytes.len(), most, &mut out, &mut msg) };
            (rc, take(vt, &mut out), text(vt, &mut msg))
        };
        let (rc, jpeg, why) = run(u64::MAX);
        assert_eq!(rc, abi::OK, "{why}");
        assert!(jpeg.starts_with(&[0xFF, 0xD8]) && jpeg.ends_with(&[0xFF, 0xD9]));
        let (rc, _, why) = run(100_000);
        assert!(
            rc == abi::ERROR && why.contains("libjxl needs more than"),
            "{rc} {why}"
        );
        // 4096 x 4096 of pixels: refused at the header when even its JPEG would not fit, else no JPEG in it
        let big = read("jxl-big-solid.jxl");
        let of = |most: u64| {
            let (mut out, mut msg) = (abi::Buf::EMPTY, abi::Buf::EMPTY);
            // SAFETY: as above
            let rc = unsafe { (vt.restore)(big.as_ptr(), big.len(), most, &mut out, &mut msg) };
            take(vt, &mut out);
            text(vt, &mut msg);
            rc
        };
        assert_eq!(of(50 << 20), abi::REFUSED);
        assert_eq!(of(200 << 20), abi::NONE);
        let mut out = Out {
            max_mb: 64,
            rgba: Vec::new(),
            refused: None,
        };
        let (mut size, mut msg) = (
            abi::Size {
                width: 0,
                height: 0,
            },
            abi::Buf::EMPTY,
        );
        let at = std::ptr::from_mut(&mut out).cast();
        // SAFETY: as in `decode`
        let rc = unsafe {
            (vt.decode)(
                big.as_ptr(),
                big.len(),
                1 << 20,
                at,
                alloc_rgba,
                &mut size,
                &mut msg,
            )
        };
        assert_eq!(rc, abi::ERROR, "1 MB for a picture of 16 MP");
        text(vt, &mut msg);
    }
}
