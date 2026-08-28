//! Destructive file operations for cull (DESIGN.md section 5 + R-8). Toolkit-agnostic primitives; the app
//! layer pairs these with the `Playlist` for auto-advance + single-level undo.
//!
//! Safety model (R-8): Delete = XDG TRASH (recoverable) via the `trash` crate; permanent delete is a
//! separate, explicit call. Move handles the two cases DESIGN originally omitted - a name COLLISION in the
//! target (rename to ` (n)`) and a CROSS-FILESYSTEM move (rename returns EXDEV -> copy then delete). All
//! native ops; no shell. Validated in spikes/cull (this is a fresh rewrite, not promoted spike code).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Send `path` to the XDG trash (recoverable).
pub fn trash(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|e| format!("trash {}: {e}", path.display()))
}

/// Restore the most-recently-trashed item whose original path is `original` (undo of [`trash`]).
///
/// Note: this scans the whole trash (`os_limited::list`), which is O(trash size). A caller that trashes and
/// may undo should prefer to keep the specific trash handle; this path-match restore is the simple form.
pub fn untrash(original: &Path) -> Result<(), String> {
    let items = trash::os_limited::list().map_err(|e| format!("trash list: {e}"))?;
    let mut matches: Vec<trash::TrashItem> = items
        .into_iter()
        .filter(|it| it.original_path() == original)
        .collect();
    matches.sort_by_key(|it| it.time_deleted);
    match matches.pop() {
        Some(it) => trash::os_limited::restore_all([it]).map_err(|e| format!("restore: {e}")),
        None => Err(format!("not found in trash: {}", original.display())),
    }
}

/// Permanently delete `path` (NOT recoverable - the only such op; gated behind Shift+Delete in the keymap).
pub fn permanent_delete(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|e| format!("delete {}: {e}", path.display()))
}

/// A destination in `dir` for a file named `name` that does not collide: `foo.png`, else `foo (1).png`,
/// `foo (2).png`, ...
pub fn unique_dest(dir: &Path, name: &OsStr) -> PathBuf {
    let dest = dir.join(name);
    if !dest.exists() {
        return dest;
    }
    let p = Path::new(name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = p.extension().and_then(|s| s.to_str());
    for n in 1.. {
        let cand = match ext {
            Some(e) => format!("{stem} ({n}).{e}"),
            None => format!("{stem} ({n})"),
        };
        let dest = dir.join(cand);
        if !dest.exists() {
            return dest;
        }
    }
    unreachable!("the collision counter is unbounded")
}

/// Move `from` into directory `dir`, returning the final destination path. Renames on name collision; on a
/// cross-filesystem move (rename returns EXDEV) falls back to copy + delete.
pub fn move_into(from: &Path, dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    let name = from
        .file_name()
        .ok_or_else(|| format!("no file name: {}", from.display()))?;
    let dest = unique_dest(dir, name);
    match std::fs::rename(from, &dest) {
        Ok(()) => Ok(dest),
        // EXDEV (18 on Linux): rename cannot cross filesystems -> copy then remove the source.
        Err(e) if e.raw_os_error() == Some(EXDEV) => {
            std::fs::copy(from, &dest).map_err(|e| format!("copy {}: {e}", from.display()))?;
            std::fs::remove_file(from)
                .map_err(|e| format!("rm after copy {}: {e}", from.display()))?;
            Ok(dest)
        }
        Err(e) => Err(format!(
            "move {} -> {}: {e}",
            from.display(),
            dest.display()
        )),
    }
}

/// Copy `from` into directory `dir`, returning the final destination path. Renames on name collision.
/// Unlike [`move_into`] the source is LEFT in place - cull "copy" tags an image into a bin without removing
/// it from the inbox. Undo of a copy is deleting the made copy (see [`permanent_delete`]).
pub fn copy_into(from: &Path, dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    let name = from
        .file_name()
        .ok_or_else(|| format!("no file name: {}", from.display()))?;
    let dest = unique_dest(dir, name);
    std::fs::copy(from, &dest)
        .map_err(|e| format!("copy {} -> {}: {e}", from.display(), dest.display()))?;
    Ok(dest)
}

/// Move `from` back to the exact path `to` (undo of a move). `to` was vacated by the original move.
pub fn move_back(from: &Path, to: &Path) -> Result<(), String> {
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(e) if e.raw_os_error() == Some(EXDEV) => {
            std::fs::copy(from, to).map_err(|e| format!("copy back: {e}"))?;
            std::fs::remove_file(from).map_err(|e| format!("rm after copy back: {e}"))?;
            Ok(())
        }
        Err(e) => Err(format!("move back -> {}: {e}", to.display())),
    }
}

/// `EXDEV` errno on Linux (cross-device link). blik targets Linux (DESIGN).
const EXDEV: i32 = 18;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    /// A unique empty scratch dir under the system temp dir (no tempfile crate). Removed by the caller.
    fn scratch() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("blik-fileops-{}-{}", std::process::id(), n));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(p: &Path) {
        std::fs::write(p, b"x").unwrap();
    }

    #[test]
    fn unique_dest_renames_on_collision() {
        let d = scratch();
        assert_eq!(unique_dest(&d, OsStr::new("foo.png")), d.join("foo.png"));
        touch(&d.join("foo.png"));
        assert_eq!(
            unique_dest(&d, OsStr::new("foo.png")),
            d.join("foo (1).png")
        );
        touch(&d.join("foo (1).png"));
        assert_eq!(
            unique_dest(&d, OsStr::new("foo.png")),
            d.join("foo (2).png")
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn move_into_moves_and_renames() {
        let src = scratch();
        let dst = scratch();
        let f = src.join("img.png");
        touch(&f);
        // seed a collision in the target
        touch(&dst.join("img.png"));
        let landed = move_into(&f, &dst).unwrap();
        assert_eq!(landed, dst.join("img (1).png"));
        assert!(!f.exists());
        assert!(landed.exists());
        // move back to the original path
        move_back(&landed, &f).unwrap();
        assert!(f.exists() && !landed.exists());
        std::fs::remove_dir_all(&src).unwrap();
        std::fs::remove_dir_all(&dst).unwrap();
    }

    #[test]
    fn copy_into_leaves_source_and_renames_on_collision() {
        let src = scratch();
        let dst = scratch();
        let f = src.join("pic.png");
        touch(&f);
        touch(&dst.join("pic.png")); // force a collision
        let made = copy_into(&f, &dst).unwrap();
        assert_eq!(made, dst.join("pic (1).png"));
        assert!(f.exists(), "copy leaves the source in place");
        assert!(made.exists());
        // undo-of-copy = delete the made copy
        permanent_delete(&made).unwrap();
        assert!(!made.exists());
        std::fs::remove_dir_all(&src).unwrap();
        std::fs::remove_dir_all(&dst).unwrap();
    }

    #[test]
    fn permanent_delete_removes() {
        let d = scratch();
        let f = d.join("gone.png");
        touch(&f);
        permanent_delete(&f).unwrap();
        assert!(!f.exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
