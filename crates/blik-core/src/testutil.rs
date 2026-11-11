//! Helpers for the unit tests (T-112).

use std::path::Path;

/// Remove a test's scratch tree. A tree that is not there is fine; any other failure is printed, not
/// failed: a worker thread of the test may still be writing into it, and a leftover scratch folder
/// is harmless.
pub fn remove_tree(dir: &Path) {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => eprintln!("test: cannot remove {}: {e}", dir.display()),
    }
}

/// Remove one scratch file, by the same rule as [`remove_tree`].
pub fn remove_file(path: &Path) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => eprintln!("test: cannot remove {}: {e}", path.display()),
    }
}
