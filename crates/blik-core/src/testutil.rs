//! Helpers for the unit tests (T-112).

pub use crate::temp_root::temp_root;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long a test waits for something that has to come (T-562). The wait ends with the event, so this is
/// only what a hang costs; a package build with 16 other compilers beside it needs far more than 10 s.
pub const PATIENCE: Duration = Duration::from_secs(120);

/// The processor time this thread has had: a full or slow machine stretches the clock and not this. Off Linux the clock.
pub fn worked() -> Duration {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let start = START.get_or_init(std::time::Instant::now);
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|s| s.split(' ').next()?.parse().ok())
        .map_or_else(|| start.elapsed(), Duration::from_nanos)
}

/// Look every 2 ms until `f` gives something, [`PATIENCE`] at most.
pub fn poll_some<T>(mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let t = Instant::now();
    while t.elapsed() < PATIENCE {
        if let Some(v) = f() {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    None
}

/// A FIFO: whoever opens it the plain way waits for a writer that never comes.
#[cfg(unix)]
pub fn fifo(path: &Path) {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
    // SAFETY: a NUL-terminated path that outlives the call; mkfifo touches nothing else
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
}

/// A folder of this name counts as a disk that keeps one time for a file, as a camera's card does (T-649).
pub const CARD: &str = "a-card";

/// What a program does that saves as many bytes and sets the old time again; gives what it saved. Done over until the clock of
/// the disk shows it, which goes in steps of some milliseconds; where no time shows it, once is enough.
pub fn save_under_the_old_time(path: &Path) -> Vec<u8> {
    let was = path.symlink_metadata().unwrap();
    let work = vec![b'w'; was.len() as usize];
    poll_some(|| {
        std::fs::write(path, &work).unwrap();
        filetime::set_file_mtime(path, filetime::FileTime::from_last_modification_time(&was))
            .unwrap();
        #[cfg(unix)]
        let shows = crate::written::keeps_two_times(path);
        #[cfg(windows)]
        let shows = false;
        (!shows || !crate::os::unchanged(path, &was)).then_some(())
    })
    .expect("the disk keeps no time of the last change");
    work
}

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

/// A test's own empty folder in the temp folder, removed when the test ends (T-489). A test that
/// fails keeps its folder and names it: what it wrote is the evidence.
pub struct Scratch(PathBuf);

impl Scratch {
    /// `<area>-<n>-<name>` in [`temp_root`]. The number keeps two tests of one name apart: one emptied the other's folder in
    /// every fourth run.
    pub fn new(area: &str, name: &str) -> Scratch {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let n = MADE.fetch_add(1, Ordering::Relaxed);
        let d = temp_root().join(format!("{area}-{n}-{name}"));
        std::fs::create_dir(&d).unwrap();
        Scratch(d)
    }
}

impl Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("test: its folder is kept: {}", self.0.display());
        } else {
            remove_tree(&self.0);
        }
    }
}

/// A new file of these rights, whatever the umask takes from a plain one.
#[cfg(unix)]
pub fn file_with_mode(path: &Path, mode: u32, bytes: &[u8]) {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mut open = std::fs::OpenOptions::new();
    let mut f = open
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)
        .unwrap();
    f.write_all(bytes).unwrap();
    f.set_permissions(std::fs::Permissions::from_mode(mode))
        .unwrap();
}

/// The rights of `path`, setuid and its kin included.
#[cfg(unix)]
pub fn mode_of(path: &Path) -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).unwrap().mode() & 0o7777
}

/// How many tests write into the test binary's thumbnail cache now.
static CACHE_USERS: Mutex<usize> = Mutex::new(0);

/// Held by a test that stores a thumbnail in the cache of the test binary (`thumb_cache::root`, one
/// folder for all of them): the last one to end removes it.
pub struct CacheUser(());

impl CacheUser {
    pub fn new() -> CacheUser {
        *CACHE_USERS.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        CacheUser(())
    }
}

impl Drop for CacheUser {
    fn drop(&mut self) {
        let mut n = CACHE_USERS.lock().unwrap_or_else(PoisonError::into_inner);
        *n -= 1;
        if *n == 0 {
            // under the lock: a test that starts now waits until the folder is gone
            if let Some(root) = crate::thumb_cache::root() {
                remove_tree(&root);
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_s_folder_goes_with_the_test_and_stays_when_it_fails() {
        let kept = {
            let d = Scratch::new("testutil", "goes");
            std::fs::create_dir(d.join("sub")).unwrap();
            std::fs::write(d.join("sub/file"), b"x").unwrap();
            d.to_path_buf()
        };
        assert!(!kept.exists(), "{} is still there", kept.display());

        let (tx, rx) = std::sync::mpsc::channel();
        let failed = std::thread::spawn(move || {
            let d = Scratch::new("testutil", "stays");
            tx.send(d.to_path_buf()).unwrap();
            panic!("a failing test, on purpose");
        });
        assert!(failed.join().is_err());
        let kept = rx.recv().unwrap();
        assert!(kept.is_dir());
        remove_tree(&kept);
    }
}

/// auditer 0450be2c (T-639): some fifty tests wrote below the shared temp folder under a name with the program's number in it,
/// which another user of the computer can guess and lay a link under.
#[test]
fn no_test_writes_where_others_can_wait() {
    // blik's own run folder, asked who it belongs to; a self-test that stops at a folder which is there; one that writes nothing
    let known = ["temp_root.rs", "os.rs", "selftests.rs", "no_home.rs"];
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let (mut dirs, mut read, mut found) = (vec![crates.to_path_buf()], 0, Vec::new());
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            let name = entry.file_name().unwrap().to_string_lossy().into_owned();
            if entry.is_dir() {
                dirs.push(entry);
            } else if name.ends_with(".rs") {
                read += 1;
                let text = std::fs::read_to_string(&entry).unwrap();
                if text.contains(concat!("temp_", "dir()")) && !known.contains(&&*name) {
                    found.push(entry);
                }
            }
        }
    }
    assert!(read > 100, "the source is not there: {read} files");
    assert!(found.is_empty(), "temp_root() instead: {found:?}");
}
