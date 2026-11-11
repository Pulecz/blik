//! Best-effort steps (T-112): a step whose failure must not fail the work around it, and is still
//! never silent. Each helper states its rule once, so a call site reads as the decision it is.

use std::path::Path;

/// Remove a file left behind: a temp file after a failed write, a socket at exit, a cache entry, a
/// record no longer wanted. A file already gone is fine; any other failure is printed and the
/// caller goes on (the work it was cleaning up after reports its own error).
pub fn remove_file(path: &Path) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => eprintln!("blik: cannot remove {}: {e}", path.display()),
    }
}

/// Wait for a worker thread at shutdown. A worker that panicked printed its panic already; this
/// names which one did, since the panic message does not.
pub fn join(handle: std::thread::JoinHandle<()>, what: &str) {
    if handle.join().is_err() {
        eprintln!("blik: the {what} thread had panicked");
    }
}

/// Send to a receiver that may be gone: a window that closed, a job the window dropped, a client
/// that hung up. Then nobody wants the message and it is dropped. Returns whether it was delivered.
pub fn send<T>(tx: &std::sync::mpsc::Sender<T>, msg: T) -> bool {
    tx.send(msg).is_ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn remove_file_takes_a_missing_file_and_removes_a_present_one() {
        let dir = std::env::temp_dir().join(format!("blik-besteffort-{}", std::process::id()));
        crate::testutil::remove_tree(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a");
        super::remove_file(&f);
        std::fs::write(&f, b"x").unwrap();
        super::remove_file(&f);
        assert!(!f.exists());
        crate::testutil::remove_tree(&dir);
    }

    #[test]
    fn send_says_whether_the_receiver_took_it() {
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(super::send(&tx, 1));
        drop(rx);
        assert!(!super::send(&tx, 2));
    }
}
