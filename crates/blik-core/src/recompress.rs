//! `blik recompress` (T-040, D-100): a JPEG stored as a JPEG XL that holds the JPEG's own bytes
//! (`cjxl --lossless_jpeg=1`, about 20 % smaller), and `--restore` back to the identical JPEG.
//!
//! The forward step is the first argv hook of D-014: libjxl's `cjxl`, run directly (no shell) into
//! a temporary file that blik reads back; blik writes the result itself (never replacing, D-019).
//! The restore step needs no tool: jxl-oxide rebuilds the JPEG from the reconstruction data. The
//! forward step runs that restore too and refuses to write a JPEG XL that does not give the
//! source back byte for byte.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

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
    if restore {
        Ok(())
    } else {
        tool_available()
    }
}

/// Whether `cjxl` runs; `Err` = why not.
pub fn tool_available() -> Result<(), String> {
    match Command::new(CJXL).arg("--version").output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(format!("'{CJXL} --version' failed ({})", o.status)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(format!(
            "'{CJXL}' not found - install libjxl (pacman -S libjxl) to recompress"
        )),
        Err(e) => Err(format!("cannot run '{CJXL}': {e}")),
    }
}

/// A temporary path for one tool run, removed when dropped.
struct TempFile(PathBuf);

impl TempFile {
    fn new() -> TempFile {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        TempFile(
            std::env::temp_dir().join(format!("blik-recompress-{}-{n}.jxl", std::process::id())),
        )
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `src` (a JPEG) as a JPEG XL with its reconstruction data, checked to restore `jpeg` exactly.
pub fn to_jxl(src: &Path, jpeg: &[u8]) -> Result<Vec<u8>, String> {
    let tmp = TempFile::new();
    let out = Command::new(CJXL)
        .arg("--lossless_jpeg=1")
        .arg("--quiet")
        .arg(src)
        .arg(&tmp.0)
        .output()
        .map_err(|e| format!("run {CJXL}: {e}"))?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{CJXL} failed ({}): {}", out.status, msg.trim()));
    }
    let jxl = std::fs::read(&tmp.0).map_err(|e| format!("read {CJXL}'s output: {e}"))?;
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
    use jxl_oxide::{JpegReconstructionStatus, JxlImage};
    let image = JxlImage::builder()
        .read(jxl)
        .map_err(|e| format!("jxl: {e}"))?;
    match image.jpeg_reconstruction_status() {
        JpegReconstructionStatus::Available => {}
        JpegReconstructionStatus::Unavailable => return Ok(None),
        s => return Err(format!("jxl: JPEG reconstruction data {s:?}")),
    }
    let mut jpeg = Vec::new();
    image
        .reconstruct_jpeg(&mut jpeg)
        .map_err(|e| format!("jxl: {e}"))?;
    Ok(Some(jpeg))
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
