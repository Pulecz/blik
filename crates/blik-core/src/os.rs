//! What Linux and Windows do differently, in one place (T-541, DESIGN 47). blik is written for Linux; its Windows
//! version is one to try. What a system cannot answer is said to be unknown here, never made up.

use std::ffi::{OsStr, OsString};
use std::fs::{Metadata, OpenOptions};
use std::path::PathBuf;

/// The user's home folder: `HOME`, on Windows `USERPROFILE`.
pub fn home() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// A name's bytes. On Linux a name is any bytes; on Windows this is its UTF-8, half a surrogate pair included.
pub fn bytes(name: &OsStr) -> &[u8] {
    name.as_encoded_bytes()
}

/// A name from bytes somebody wrote (a list of paths, a mount table). On Windows bytes that are no UTF-8 name nothing.
#[cfg(unix)]
pub fn name_of(bytes: Vec<u8>) -> Option<OsString> {
    Some(std::os::unix::ffi::OsStringExt::from_vec(bytes))
}

/// A name from bytes somebody wrote (a list of paths, a mount table). On Windows bytes that are no UTF-8 name nothing.
#[cfg(windows)]
pub fn name_of(bytes: Vec<u8>) -> Option<OsString> {
    String::from_utf8(bytes).ok().map(OsString::from)
}

/// Whether a folder keeps this entry out of sight: its name starts with a dot.
#[cfg(unix)]
pub fn hidden(_entry: &std::fs::DirEntry, name: &str) -> bool {
    name.starts_with('.')
}

/// Whether a folder keeps this entry out of sight: its attribute says so, or its name starts with a dot.
#[cfg(windows)]
pub fn hidden(entry: &std::fs::DirEntry, name: &str) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 0x2;
    name.starts_with('.')
        || entry
            .metadata()
            .is_ok_and(|m| m.file_attributes() & HIDDEN != 0)
}

/// Whether two looks at a file saw the same one.
#[cfg(unix)]
pub fn same_file(a: &Metadata, b: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    a.ino() == b.ino() && a.dev() == b.dev()
}

/// Whether two looks at a file saw the same one. Windows gives a file's number only through its handle, so this
/// compares its birth and its size; a file written between the two looks counts as another one.
#[cfg(windows)]
pub fn same_file(a: &Metadata, b: &Metadata) -> bool {
    a.len() == b.len() && a.created().is_ok_and(|t| b.created().is_ok_and(|u| t == u))
}

/// A new file only its user can read. On Windows the folder decides, and the user's own are closed to others.
pub fn private(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(options, 0o600);
    options
}

/// Opening never waits: a FIFO named like a picture's sidecar would. Windows keeps its pipes out of folders.
pub fn never_waits(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(options, libc::O_NONBLOCK);
    options
}

/// Make `dir` and what is missing above it, for its user alone (Windows: as [`private`]).
pub fn private_dir(dir: &std::path::Path) -> std::io::Result<()> {
    let mut make = std::fs::DirBuilder::new();
    make.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    make.create(dir)
}

/// The computer's drives as folders (`C:\\`), read from the system's table; none is looked at, since a network drive
/// whose server is gone would hold the caller. Linux has one root and no drives.
#[cfg(windows)]
pub fn drives() -> Vec<PathBuf> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLogicalDrives() -> u32;
    }
    // SAFETY: GetLogicalDrives takes nothing and returns a bit per letter, 0 on an error
    let bits = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| bits & (1 << i) != 0)
        .map(|i| PathBuf::from(format!("{}:\\", char::from(b'A' + i))))
        .collect()
}

/// Text goes to the terminal blik was started from. A Windows program without a terminal window of its own is not
/// connected to one; started by a double click there is none, and the text goes nowhere.
#[cfg(windows)]
pub fn join_terminal() {
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process: u32) -> i32;
    }
    const PARENT: u32 = u32::MAX;
    // SAFETY: AttachConsole takes a number; a failure means there is no terminal to join and changes nothing
    unsafe { AttachConsole(PARENT) };
}

/// A small window with `text`, for a start that fails before blik has one: a double click has no terminal to read.
#[cfg(windows)]
pub fn say_in_window(text: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            owner: *mut core::ffi::c_void,
            text: *const u16,
            title: *const u16,
            kind: u32,
        ) -> i32;
    }
    const ERROR_ICON: u32 = 0x10;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("blik"));
    // SAFETY: both texts end in a zero and live through the call; no owner window is allowed
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            ERROR_ICON,
        )
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_itself_and_no_other() {
        let d = crate::testutil::Scratch::new("os-t", "same");
        std::fs::write(d.join("a"), b"one").unwrap();
        std::fs::write(d.join("b"), b"another").unwrap();
        let look = |n: &str| std::fs::metadata(d.join(n)).unwrap();
        assert!(same_file(&look("a"), &look("a")));
        assert!(!same_file(&look("a"), &look("b")));
    }

    #[cfg(unix)]
    #[test]
    fn a_name_keeps_bytes_that_are_no_text() {
        let odd = vec![b'a', 0xff, b'z'];
        assert_eq!(bytes(&name_of(odd.clone()).unwrap()), odd);
    }

    #[cfg(unix)]
    #[test]
    fn a_private_file_and_folder_are_the_users_alone() {
        use std::os::unix::fs::PermissionsExt;
        let d = crate::testutil::Scratch::new("os-t", "private");
        let mode = |n: &str| std::fs::metadata(d.join(n)).unwrap().permissions().mode() & 0o777;
        private(OpenOptions::new().write(true).create_new(true))
            .open(d.join("f"))
            .unwrap();
        private_dir(&d.join("p/q")).unwrap();
        assert_eq!((mode("f"), mode("p"), mode("p/q")), (0o600, 0o700, 0o700));
    }
}
