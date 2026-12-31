//! A shared library opened while blik runs (D-214, T-543): libmpv at the first video, libarchive at the first book, blik's
//! own JPEG XL module at the first of those. None of them is there at the start, so one that is missing stops only what
//! needs it. It stays open for the life of the process, so what it gave stays valid.

use std::ffi::{c_void, CStr};
use std::path::Path;

/// An open library. Never closed.
#[derive(Clone, Copy)]
pub struct Module(*mut c_void);

/// Where a library that comes with blik lies on Windows: `lib` beside `blik.exe`. Never looked for by its bare name
/// there: Windows would also take one from the folder a picture was opened in.
#[cfg(windows)]
pub fn beside(file: &str) -> Result<std::path::PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("where blik.exe is: {e}"))?;
    let dir = exe.parent().unwrap_or(Path::new(""));
    let path = dir.join("lib").join(file);
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!("{file} is missing"))
    }
}

/// Opens the library: a path, or on Linux a name the system's loader finds. The error is the loader's own reason.
#[cfg(unix)]
pub fn open(file: &Path) -> Result<Module, String> {
    let name = std::ffi::CString::new(crate::os::bytes(file.as_os_str()))
        .map_err(|_| "a NUL in its path".to_string())?;
    // SAFETY: a NUL-terminated name that lives for the call
    let h = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if h.is_null() {
        Err(why())
    } else {
        Ok(Module(h))
    }
}

/// Opens a library that the system or its package manager brings, by its file's name.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn system(name: &str) -> Result<Module, String> {
    open(Path::new(name))
}

/// Opens a library that macOS brings, by its whole path, or one of Homebrew or MacPorts, by its file's name. The loader
/// never gets a bare name: it looks in none of their folders, but in the one blik was started in (D-528).
#[cfg(target_os = "macos")]
pub fn system(name: &str) -> Result<Module, String> {
    const DIRS: [&str; 3] = ["/opt/homebrew/lib", "/opt/local/lib", "/usr/local/lib"];
    if Path::new(name).is_absolute() {
        return open(Path::new(name));
    }
    let places = DIRS.iter().map(|d| Path::new(d).join(name));
    match places.into_iter().find(|f| f.is_file()) {
        Some(file) => open(&file),
        None => Err(format!("not in {}", DIRS.join(", "))),
    }
}

/// Opens the library at a whole path; what it needs itself comes from its own folder and from Windows'.
#[cfg(windows)]
pub fn open(file: &Path) -> Result<Module, String> {
    use std::os::windows::ffi::OsStrExt;
    const ITS_FOLDER: u32 = 0x100;
    const SYSTEM32: u32 = 0x800;
    let wide: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a zero-terminated path that lives for the call; the second argument must be null
    let h =
        unsafe { win::LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), ITS_FOLDER | SYSTEM32) };
    if h.is_null() {
        Err(format!("{}: {}", file.display(), why()))
    } else {
        Ok(Module(h))
    }
}

impl Module {
    /// The function called `name`, as a `T`.
    ///
    /// # Safety
    /// `T` is the function pointer type the library gives that name.
    pub unsafe fn function<T: Copy>(self, name: &CStr) -> Result<T, String> {
        assert_eq!(size_of::<T>(), size_of::<*mut c_void>());
        #[cfg(unix)]
        // SAFETY: an open library and a NUL-terminated name
        let p = unsafe { libc::dlsym(self.0, name.as_ptr()) };
        #[cfg(windows)]
        // SAFETY: an open library and a NUL-terminated name
        let p = unsafe { win::GetProcAddress(self.0, name.as_ptr()) };
        if p.is_null() {
            return Err(format!("it has no {}: {}", name.to_string_lossy(), why()));
        }
        // SAFETY: the caller says that this is T; the size was looked at above
        Ok(unsafe { std::mem::transmute_copy::<*mut c_void, T>(&p) })
    }
}

/// The loader's reason for the last refusal.
#[cfg(unix)]
fn why() -> String {
    // SAFETY: the text is NUL-terminated and valid until this thread asks the loader again
    let e = unsafe { libc::dlerror() };
    if e.is_null() {
        "no reason given".into()
    } else {
        // SAFETY: not null, NUL-terminated (above)
        unsafe { CStr::from_ptr(e) }.to_string_lossy().into_owned()
    }
}

/// The loader's reason for the last refusal.
#[cfg(windows)]
fn why() -> String {
    std::io::Error::last_os_error().to_string()
}

#[cfg(windows)]
mod win {
    use std::ffi::{c_char, c_void};
    #[link(name = "kernel32")]
    extern "system" {
        pub fn LoadLibraryExW(name: *const u16, none: *mut c_void, flags: u32) -> *mut c_void;
        pub fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_library_opens_and_gives_its_function() {
        let libc = if cfg!(target_os = "macos") {
            "/usr/lib/libSystem.B.dylib"
        } else {
            "libc.so.6"
        };
        let m = system(libc).unwrap();
        // SAFETY: getpid takes nothing and returns the pid, an int
        let pid = unsafe { m.function::<unsafe extern "C" fn() -> i32>(c"getpid") }.unwrap();
        // SAFETY: getpid has no arguments and cannot fail
        assert_eq!(u32::try_from(unsafe { pid() }).unwrap(), std::process::id());
        // SAFETY: never called: there is no such function
        let e = unsafe { m.function::<unsafe extern "C" fn()>(c"blik_has_none") }.unwrap_err();
        assert!(e.starts_with("it has no blik_has_none"), "{e}");
    }

    /// D-528: a library is taken from the folders it belongs in, never from the one blik was started in.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_library_that_is_not_installed_is_not_looked_for_elsewhere() {
        let e = system("libblik-has-none.2.dylib").err().unwrap();
        assert!(e.starts_with("not in /opt/homebrew/lib"), "{e}");
    }

    #[test]
    fn a_missing_library_says_which() {
        let e = open(Path::new("libblik-has-none.so.9")).err().unwrap();
        assert!(e.contains("libblik-has-none.so.9"), "{e}");
    }
}
