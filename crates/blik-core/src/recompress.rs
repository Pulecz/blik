//! `blik recompress` (T-040, D-100): a JPEG stored as a JPEG XL that holds the JPEG's own bytes
//! (`cjxl --lossless_jpeg=1`, about 20 % smaller), and `--restore` back to the identical JPEG.
//!
//! The forward step is the first argv hook of D-014: libjxl's `cjxl`, run directly (no shell) into
//! a temporary file that blik reads back; blik writes the result itself (never replacing, D-019).
//! The restore step needs no tool: libjxl (T-105) rebuilds the JPEG from the reconstruction data. The
//! forward step runs that restore too and refuses to write a JPEG XL that does not give the
//! source back byte for byte.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The encoder program, found on PATH (PKGBUILD optdepends libjxl).
pub const CJXL: &str = "cjxl";

/// Whether a run can work at all; `Err` = the message the CLI refuses with before touching a file.
/// Both directions need the decoder (restore, and the forward step's check); forward needs `cjxl`.
pub fn ready(restore: bool) -> Result<(), String> {
    if !cfg!(feature = "jxl") {
        return Err("JPEG XL support not compiled in (rebuild with --features jxl)".into());
    }
    // the module and its libjxl (T-347, D-338): a missing one refuses before any file is touched
    #[cfg(feature = "jxl")]
    crate::jxl::status()?;
    if restore {
        Ok(())
    } else {
        tool_available()
    }
}

/// Whether `cjxl` runs; `Err` = why not.
pub fn tool_available() -> Result<(), String> {
    match crate::os::tool(CJXL).arg("--version").output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(format!("'{CJXL} --version' failed ({})", o.status)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(format!(
            "'{CJXL}' not found - {} to recompress",
            crate::os::install("libjxl's programs")
        )),
        Err(e) => Err(format!("cannot run '{CJXL}': {e}")),
    }
}

/// A temporary path for one tool run, removed when dropped.
struct TempFile(PathBuf);

impl TempFile {
    fn new() -> Result<TempFile, String> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("recompress-{}-{n}.jxl", std::process::id());
        crate::os::run_dir()
            .map(|d| TempFile(d.join(name)))
            .map_err(|e| format!("a place for {CJXL}'s output: {e}"))
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        crate::besteffort::remove_file(&self.0);
    }
}

/// `cjxl` for one file, by its whole path: `-x.jpg` alone would be an option, and `-` its standard input (T-584).
fn command(src: &Path, to: &Path) -> std::io::Result<Command> {
    let mut cjxl = crate::os::tool(CJXL);
    cjxl.args(["--lossless_jpeg=1", "--quiet"])
        .arg(std::path::absolute(src)?)
        .arg(to);
    Ok(cjxl)
}

/// `src` (a JPEG) as a JPEG XL with its reconstruction data, checked to restore `jpeg` exactly.
pub fn to_jxl(src: &Path, jpeg: &[u8]) -> Result<Vec<u8>, String> {
    let tmp = TempFile::new()?;
    let out = command(src, &tmp.0)
        .and_then(|mut c| c.output())
        .map_err(|e| format!("run {CJXL}: {e}"))?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{CJXL} failed ({}): {}", out.status, msg.trim()));
    }
    let jxl = crate::os::read_file(&tmp.0).map_err(|e| format!("read {CJXL}'s output: {e}"))?;
    match restore_jpeg(&jxl)? {
        Some(back) if back == jpeg => Ok(jxl),
        Some(_) => Err("the JPEG XL does not restore the identical JPEG; not written".into()),
        None => Err(format!("{CJXL} wrote no JPEG reconstruction data")),
    }
}

/// The JPEG stored in a JPEG XL; `None` when it holds pixels only (restoring would be a new, lossy
/// JPEG, not the original).
#[cfg(feature = "jxl")]
pub fn restore_jpeg(jxl: &[u8]) -> Result<Option<Vec<u8>>, String> {
    crate::jxl::restore(jxl)
}

/// Without the decoder nothing can be restored or verified.
#[cfg(not(feature = "jxl"))]
pub fn restore_jpeg(_jxl: &[u8]) -> Result<Option<Vec<u8>>, String> {
    Err("JPEG XL support not compiled in (rebuild with --features jxl)".into())
}

#[cfg(all(test, feature = "jxl"))]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("testdata")
            .join(name)
    }

    /// auditer 4ca79831
    #[test]
    fn a_name_is_never_an_option_of_cjxl() {
        for name in ["-d.jpg", "-", "--help"] {
            let cjxl = command(Path::new(name), Path::new("/out.jxl")).unwrap();
            let args: Vec<_> = cjxl.get_args().map(Path::new).collect();
            assert!(args[2].is_absolute() && args[2].ends_with(name), "{args:?}");
        }
    }

    #[test]
    fn the_stored_jpeg_comes_back_byte_for_byte() {
        let jpeg = std::fs::read(fixture("jxl-rot6.jpg")).unwrap();
        let jxl = std::fs::read(fixture("jxl-rot6.jxl")).unwrap();
        assert_eq!(restore_jpeg(&jxl).unwrap().as_deref(), Some(&jpeg[..]));
        let pixels_only = std::fs::read(fixture("jxl-lossless.jxl")).unwrap();
        assert_eq!(restore_jpeg(&pixels_only).unwrap(), None);
    }

    #[test]
    fn cjxl_round_trip_when_installed() {
        if tool_available().is_err() {
            eprintln!("SKIP cjxl_round_trip_when_installed: {CJXL} is not installed");
            return;
        }
        let src = fixture("jxl-rot6.jpg");
        let jpeg = std::fs::read(&src).unwrap();
        let jxl = to_jxl(&src, &jpeg).unwrap();
        assert!(crate::decode::looks_like_jxl(&jxl));
        assert_eq!(restore_jpeg(&jxl).unwrap().unwrap(), jpeg);
        let png = fixture("jxl-src.png");
        assert!(to_jxl(&png, &std::fs::read(&png).unwrap()).is_err());
    }
}
