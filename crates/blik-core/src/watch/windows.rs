//! The watch itself on Windows: ReadDirectoryChangesW on the open folder (T-544). What its events mean for the list is in
//! `news.rs`; the rules both systems follow are in `watch.rs`.

use std::ffi::c_void;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Instant;

use super::news::{events, News};
use super::{Change, Unwatched};

type Handle = *mut c_void;

/// minwinbase.h's OVERLAPPED.
#[repr(C)]
struct Overlapped {
    internal: usize,
    internal_high: usize,
    offset: u64,
    event: Handle,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateEventW(security: *const c_void, manual: i32, set: i32, name: *const u16) -> Handle;
    fn SetEvent(event: Handle) -> i32;
    fn WaitForMultipleObjects(count: u32, of: *const Handle, all: i32, ms: u32) -> u32;
    #[rustfmt::skip]
    fn ReadDirectoryChangesW(
        dir: Handle,
        buf: *mut c_void,
        len: u32,
        below: i32,
        what: u32,
        got: *mut u32,
        o: *mut Overlapped,
        done: *const c_void,
    ) -> i32;
    fn GetOverlappedResult(dir: Handle, o: *mut Overlapped, got: *mut u32, wait: i32) -> i32;
    fn CancelIoEx(dir: Handle, o: *mut Overlapped) -> i32;
}

/// A watch on a folder; dropping it stops the thread.
pub struct FolderWatch {
    rx: mpsc::Receiver<Change>,
    ready: mpsc::Receiver<usize>,
    stop: OwnedHandle,
    thread: Option<JoinHandle<()>>,
}

fn event() -> Result<OwnedHandle, Unwatched> {
    // SAFETY: no security attributes and no name; a manual event, not set. Null is an error, looked at below
    let h = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
    if h.is_null() {
        return Err(Unwatched::Error(
            std::io::Error::last_os_error().to_string(),
        ));
    }
    // SAFETY: a new handle that nobody else owns
    Ok(unsafe { OwnedHandle::from_raw_handle(h) })
}

impl FolderWatch {
    /// Watch `root` (and what is below it with `recursive`); `wake` runs after each batch is sent.
    pub fn start(
        root: &Path,
        recursive: bool,
        wake: impl Fn() + Send + 'static,
    ) -> Result<FolderWatch, Unwatched> {
        const LIST_DIRECTORY: u32 = 0x1;
        const BACKUP_SEMANTICS: u32 = 0x0200_0000; // what opens a folder
        const OVERLAPPED: u32 = 0x4000_0000;
        // shared in every way (the default of `share_mode`): the folder can still be renamed and deleted
        let dir = std::fs::OpenOptions::new()
            .access_mode(LIST_DIRECTORY)
            .custom_flags(BACKUP_SEMANTICS | OVERLAPPED)
            .open(root)
            .map_err(|e| Unwatched::Error(e.to_string()))?;
        let (stop, told) = (event()?, event()?);
        let stopped = stop
            .try_clone()
            .map_err(|e| Unwatched::Error(e.to_string()))?;
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready) = mpsc::channel();
        let root = root.to_path_buf();
        let thread = std::thread::Builder::new()
            .name("blik-watch".into())
            .spawn(move || {
                let mut w = Watching {
                    dir,
                    told,
                    root,
                    recursive,
                    buf: vec![0; 16 * 1024],
                };
                let ready = || {
                    let _ = ready_tx.send(1);
                };
                w.run(&stopped, &tx, ready, &wake);
            })
            .map_err(|e| Unwatched::Error(e.to_string()))?;
        Ok(FolderWatch {
            rx,
            ready,
            stop,
            thread: Some(thread),
        })
    }

    /// The next batch, if one came.
    pub fn try_next(&self) -> Option<Change> {
        self.rx.try_recv().ok()
    }

    /// 1 once the folder is watched (Windows watches what is below it with it); `None` until then and afterwards.
    pub fn try_ready(&self) -> Option<usize> {
        self.ready.try_recv().ok()
    }
}

impl Drop for FolderWatch {
    fn drop(&mut self) {
        // SAFETY: an event of our own, open until this struct is gone
        unsafe { SetEvent(self.stop.as_raw_handle()) };
        if let Some(t) = self.thread.take() {
            drop(t.join());
        }
    }
}

struct Watching {
    dir: std::fs::File,
    /// Set by Windows when the buffer holds events.
    told: OwnedHandle,
    root: PathBuf,
    recursive: bool,
    /// u32: the events in it start at multiples of four bytes. 64 KiB, the most a network folder takes.
    buf: Vec<u32>,
}

impl Watching {
    fn run(
        &mut self,
        stop: &OwnedHandle,
        tx: &mpsc::Sender<Change>,
        ready: impl FnOnce(),
        wake: &dyn Fn(),
    ) {
        const TOLD: u32 = 1; // the second handle waited for
        const TIMEOUT: u32 = 258;
        let mut ready = Some(ready);
        let mut news = News::new(self.root.clone(), self.recursive);
        loop {
            let mut o = Overlapped {
                internal: 0,
                internal_high: 0,
                offset: 0,
                event: self.told.as_raw_handle(),
            };
            if !self.ask(&mut o) {
                // the folder is gone, or the system refuses
                news.lost(std::io::Error::last_os_error());
                send(&mut news, tx, wake);
                return;
            }
            if let Some(ready) = ready.take() {
                ready();
                wake();
            }
            let handles = [stop.as_raw_handle(), self.told.as_raw_handle()];
            loop {
                let ms = news
                    .due_in(Instant::now())
                    .map_or(u32::MAX, |d| d.as_millis().min(60_000) as u32);
                // SAFETY: two open handles, their count passed with them
                match unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, ms) } {
                    TIMEOUT => {
                        if news.is_due(Instant::now()) && !send(&mut news, tx, wake) {
                            self.cancel(&mut o);
                            return;
                        }
                    }
                    TOLD => break,
                    _ => {
                        // the FolderWatch was dropped
                        self.cancel(&mut o);
                        return;
                    }
                }
            }
            let mut got = 0;
            // SAFETY: the folder's handle and the request made with it, which is done: its event was set
            if unsafe { GetOverlappedResult(self.dir.as_raw_handle(), &mut o, &mut got, 0) } == 0 {
                news.lost(std::io::Error::last_os_error());
                send(&mut news, tx, wake);
                return;
            }
            if got == 0 {
                // more happened than the buffer holds
                news.overflow(Instant::now());
            } else {
                // SAFETY: Windows wrote `got` bytes of the buffer, and nothing writes into it now; any byte is a u8
                let raw = unsafe {
                    std::slice::from_raw_parts(self.buf.as_ptr().cast::<u8>(), got as usize)
                };
                for (what, name) in events(raw) {
                    news.take(what, &name, Instant::now());
                }
            }
        }
    }

    /// Asks for the folder's next events; `o` and the buffer must stay where they are until they came or were cancelled.
    fn ask(&mut self, o: &mut Overlapped) -> bool {
        const FILE_NAME: u32 = 0x1;
        const DIR_NAME: u32 = 0x2;
        const SIZE: u32 = 0x8;
        const LAST_WRITE: u32 = 0x10;
        let len = (self.buf.len() * 4) as u32;
        // SAFETY: an open folder; a buffer of `len` bytes and a request that both outlive the wait (`run` waits for the
        // event or cancels before either goes away)
        unsafe {
            ReadDirectoryChangesW(
                self.dir.as_raw_handle(),
                self.buf.as_mut_ptr().cast(),
                len,
                i32::from(self.recursive),
                FILE_NAME | DIR_NAME | SIZE | LAST_WRITE,
                std::ptr::null_mut(),
                o,
                std::ptr::null(),
            ) != 0
        }
    }

    /// Takes the open request back and waits until Windows has let go of the buffer.
    fn cancel(&self, o: &mut Overlapped) {
        let mut got = 0;
        // SAFETY: the folder's handle and its one open request
        unsafe {
            CancelIoEx(self.dir.as_raw_handle(), o);
            GetOverlappedResult(self.dir.as_raw_handle(), o, &mut got, 1);
        }
    }
}

/// Whether nobody writes `path` any more: a program that holds it open for writing keeps others from opening it like this.
fn written(path: &Path) -> bool {
    const SHARE_READ_AND_DELETE: u32 = 0x1 | 0x4;
    const SHARING_VIOLATION: i32 = 32;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ_AND_DELETE)
        .open(path);
    // any other refusal is the list's to show
    !file.is_err_and(|e| e.raw_os_error() == Some(SHARING_VIOLATION))
}

/// The batch goes to the window; false when nobody listens any more.
fn send(news: &mut News, tx: &mpsc::Sender<Change>, wake: &dyn Fn()) -> bool {
    let change = news.batch(Instant::now(), written);
    if change.is_empty() {
        return true;
    }
    let heard = tx.send(change).is_ok();
    if heard {
        wake();
    }
    heard
}
