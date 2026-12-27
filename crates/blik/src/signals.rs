//! SIGTERM, SIGINT and SIGHUP end blik the way q does (T-204), as mpv quits on them. A signal's default
//! action ends the process at once: libmpv's cores never shut down, a script's `shutdown` never runs,
//! and thumbfast's helper mpvs outlived a 2-tile run (journal 0261). Here the handler only writes the
//! signal's number to a pipe (`write` is async-signal-safe); a thread reads it, keeps it for the window
//! and wakes the window, whose next frame quits through q's path (`App::signal_quit`).
//! No signal mask is set, so the processes blik starts inherit nothing from this.

use std::fs::File;
use std::io::{self, Read};
use std::os::fd::FromRawFd;
use std::sync::atomic::{AtomicI32, Ordering};

/// The pipe's write end for the handler; -1 until `install`.
static WRITE_FD: AtomicI32 = AtomicI32::new(-1);
/// The last signal that came and the window has not taken yet; 0 = none.
static PENDING: AtomicI32 = AtomicI32::new(0);

const SIGNALS: [libc::c_int; 3] = [libc::SIGTERM, libc::SIGINT, libc::SIGHUP];

extern "C" fn on_signal(sig: libc::c_int) {
    let fd = WRITE_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        let b = sig as u8;
        // SAFETY: write(2) on a valid fd from a stack byte is async-signal-safe; the write end is
        // non-blocking, so a full pipe drops the byte instead of hanging the handler.
        unsafe {
            libc::write(fd, (&raw const b).cast(), 1);
        }
    }
}

/// Catch the three signals; `wake` runs on the reader thread after each one (it asks the window for a
/// frame). A SIGHUP means the terminal went away: stdout and stderr then point at /dev/null, since a
/// print to the dead terminal fails and Rust's `println!` panics on that (rust_lesson_learned
/// os-services.md).
pub fn install(wake: impl Fn() + Send + 'static) -> io::Result<()> {
    let mut fds = [0 as libc::c_int; 2];
    // SAFETY: pipe2 fills the two-element array it is given.
    #[cfg(not(target_os = "macos"))]
    let made = unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) };
    // macOS has no pipe2: a program started between these calls would keep the pipe, and nothing is started this early
    // SAFETY: pipe fills the two-element array it is given; fcntl on the fds it just made.
    #[cfg(target_os = "macos")]
    let made = unsafe {
        libc::pipe(fds.as_mut_ptr())
            | libc::fcntl(fds[0], libc::F_SETFD, libc::FD_CLOEXEC)
            | libc::fcntl(fds[1], libc::F_SETFD, libc::FD_CLOEXEC)
    };
    if made != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: fcntl on the fd just made.
    if unsafe { libc::fcntl(fds[1], libc::F_SETFL, libc::O_NONBLOCK) } != 0 {
        return Err(io::Error::last_os_error());
    }
    WRITE_FD.store(fds[1], Ordering::Relaxed);
    // SAFETY: the read end is ours alone from here on; File closes it if the thread ends.
    let mut read = unsafe { File::from_raw_fd(fds[0]) };
    std::thread::Builder::new()
        .name("blik-signals".to_string())
        .spawn(move || {
            let mut b = [0u8; 1];
            loop {
                match read.read(&mut b) {
                    Ok(1) => {
                        let sig = i32::from(b[0]);
                        if sig == libc::SIGHUP {
                            to_dev_null();
                        }
                        PENDING.store(sig, Ordering::Relaxed);
                        wake();
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    _ => break,
                }
            }
        })?;
    for sig in SIGNALS {
        // SAFETY: a zeroed sigaction is a valid start; the handler is a plain extern "C" fn that only
        // writes to the pipe.
        unsafe {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = on_signal as *const () as libc::sighandler_t;
            sa.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&raw mut sa.sa_mask);
            if libc::sigaction(sig, &raw const sa, std::ptr::null_mut()) != 0 {
                return Err(io::Error::last_os_error());
            }
        }
    }
    Ok(())
}

/// The signal that came since the last call, if any (the window's frame takes it).
pub fn take() -> Option<i32> {
    match PENDING.swap(0, Ordering::Relaxed) {
        0 => None,
        s => Some(s),
    }
}

/// A signal's name for the verbose line.
pub fn name(sig: i32) -> &'static str {
    match sig {
        libc::SIGTERM => "SIGTERM",
        libc::SIGINT => "SIGINT",
        libc::SIGHUP => "SIGHUP",
        _ => "a signal",
    }
}

/// Point stdout and stderr at /dev/null (after SIGHUP: the terminal is gone).
fn to_dev_null() {
    if let Ok(null) = std::fs::OpenOptions::new().write(true).open("/dev/null") {
        use std::os::fd::AsRawFd;
        // SAFETY: dup2 onto the standard fds from a file we hold open for the call.
        unsafe {
            libc::dup2(null.as_raw_fd(), 1);
            libc::dup2(null.as_raw_fd(), 2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn a_sigterm_reaches_the_window_as_a_pending_signal() {
        let (tx, rx) = mpsc::channel();
        install(move || {
            let _ = tx.send(());
        })
        .expect("the handlers install");
        // SAFETY: raise(2) to this test process, whose handler only writes to the pipe.
        unsafe {
            libc::raise(libc::SIGTERM);
        }
        rx.recv_timeout(Duration::from_secs(120))
            .expect("the reader thread woke the window");
        assert_eq!(take(), Some(libc::SIGTERM));
        assert_eq!(take(), None);
        assert_eq!(name(libc::SIGINT), "SIGINT");
        // the test binary gets its default actions back, so Ctrl+C still ends `cargo test`
        for sig in SIGNALS {
            // SAFETY: signal(2) back to the default action.
            unsafe {
                libc::signal(sig, libc::SIG_DFL);
            }
        }
    }
}
