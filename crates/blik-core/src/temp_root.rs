//! One folder of its own for a test program in the shared temp folder (T-639): made new, for this user alone, under a name that
//! nobody can guess. So no other user of the computer has a file or a link waiting where a test will write. Each test has its own
//! folder in it. The test programs of both crates take this file in.

use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static ROOT: OnceLock<PathBuf> = OnceLock::new();

pub fn temp_root() -> &'static Path {
    ROOT.get_or_init(|| {
        let odd = std::hash::RandomState::new().build_hasher().finish();
        // short: the path of a socket has room for about a hundred letters
        let dir = std::env::temp_dir().join(format!("blik-{:010x}", odd & 0xff_ffff_ffff));
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut make = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
        make.create(&dir)
            .unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        // SAFETY: a function of this program, which only takes an empty folder away
        #[cfg(unix)]
        unsafe {
            libc::atexit(tidy)
        };
        dir
    })
}

/// At the end of the program. What a failed test keeps stays, and this folder with it.
#[cfg(unix)]
extern "C" fn tidy() {
    if let Some(dir) = ROOT.get() {
        drop(std::fs::remove_dir(dir));
    }
}
