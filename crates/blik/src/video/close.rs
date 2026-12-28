//! How a player ends: on a thread of its own, and left behind when libmpv does not come back in time.

use super::calls::{command, command_async, command_async_id};
use super::mirror::CLOSE_ACK_ID;
use super::render::retire;
use super::{ffi, Video};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;

impl Video {
    /// mpv shut itself down (its `quit`): blik follows.
    pub fn shut_down(&self) -> bool {
        self.shutdown.load(Ordering::Acquire)
    }

    /// D-328: a close's start: `vid no`, whose reply says the core still runs its loop, and the clock
    /// of its `CLOSE_WAIT`. A window closing several cores begins them all first, so their waits
    /// overlap: stuck cores cost the exit one `CLOSE_WAIT` in all, not one each. Once per core.
    pub fn begin_close(&mut self) {
        // it draws with the render context by itself
        #[cfg(target_os = "macos")]
        drop(self.layer.take());
        if self.close_began.is_some() || self.rc.is_null() {
            return;
        }
        self.close_began = Some(Instant::now());
        // a core that quit by itself has no loop to answer, and nothing to wait on; neither has a
        // submit libmpv refused
        self.close_answered = self.shut_down();
        if !self.close_answered {
            command_async(self.h.0, &["set", "force-window", "no"]);
            self.close_answered =
                command_async_id(self.h.0, CLOSE_ACK_ID, &["set", "vid", "no"]) < 0;
        }
    }

    /// Close the core NAME (the stuck line's name): the renderer first (on the current OpenGL
    /// context, eframe's `on_exit`), then mpv's `quit`, the event thread and the handle, on a closer
    /// thread (D-328): a core stuck inside libmpv holds neither the window nor the exit, which waits
    /// for the closes up to `CLOSE_WAIT` (`wait_closes`).
    pub fn close(&mut self, name: &str) {
        // T-399: the frames this core dropped, once it drew any
        if self.had_frame && blik_core::events::on() {
            use blik_core::events::{Event, Val};
            let mut fields = vec![("kind", Val::Word(self.event_kind))];
            if let Some(d) = self.drops() {
                fields.push(("drops", Val::Int(d)));
            }
            blik_core::events::emit(Event::VideoEnd, &fields);
        }
        if !self.rc.is_null() {
            if !self.vo_first() && !self.shut_down() {
                // D-328: the free would wait on the vo of a core that no longer runs its loop
                eprintln!("{}", stuck_line(name));
                self.leave_behind();
                return;
            }
            let t0 = Instant::now();
            // SAFETY: the render context is ours; freed once
            unsafe { ffi::mpv_render_context_free(self.rc) };
            self.rc = std::ptr::null_mut();
            if self.verbose {
                println!(
                    "blik: video render context freed in {} ms",
                    t0.elapsed().as_millis()
                );
            }
        }
        if let Some(mut r) = self.ring.take() {
            r.free(&self.gl);
        }
        if let Some(t) = self.target.take() {
            // our own framebuffer; the texture is eframe's since it was registered, and eframe
            // 0.36.2 has no call to free one: its storage shrinks to one pixel, so a closed tile
            // (T-161) keeps only the name
            retire(&self.gl, &t);
        }
        // the calls handed over run first (the render context is gone: none waits on a render)
        let calls = self.calls.take();
        let caller = self.caller.take();
        let events = self.events.take();
        let h = Arc::clone(&self.h);
        let shutdown = Arc::clone(&self.shutdown);
        close_detached(name, move || {
            drop(calls);
            if let Some(c) = caller {
                blik_core::besteffort::join(c, "video calls");
            }
            if let Some(ev) = events {
                if !shutdown.load(Ordering::Acquire) {
                    command(h.0, &["quit"]);
                }
                blik_core::besteffort::join(ev, "video events");
                // SAFETY: the event thread is gone, and `close` was the window's last use of the
                // handle: nothing else uses it
                unsafe { ffi::mpv_terminate_destroy(h.0) };
            }
        });
    }

    /// D-328: a core stuck in libmpv is never freed or destroyed (both would wait on it): blik's
    /// own OpenGL objects go, the render context and the handle stay as they are, its two threads
    /// are let go, and the exit does not wait for them.
    fn leave_behind(&mut self) {
        self.rc = std::ptr::null_mut();
        if let Some(mut r) = self.ring.take() {
            r.free(&self.gl);
        }
        if let Some(t) = self.target.take() {
            retire(&self.gl, &t);
        }
        self.calls = None;
        drop(self.caller.take());
        drop(self.events.take());
    }
}

/// D-328 (T-323): how long a video core's close may take before the core counts as stuck in libmpv
/// and is left behind (the owner's 2 s; a healthy close took about 55 ms, T-267).
pub(crate) const CLOSE_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// A close on its closer thread (D-328): its core's name, when it counts as stuck, and its end.
struct Closing {
    name: String,
    until: Instant,
    done: std::sync::mpsc::Receiver<()>,
}

/// The closes not yet seen to end, for `wait_closes` at the exit.
static CLOSING: Mutex<Vec<Closing>> = Mutex::new(Vec::new());

fn stuck_line(name: &str) -> String {
    format!(
        "blik: video core {name} stuck in libmpv, left behind after {} ms",
        CLOSE_WAIT.as_millis()
    )
}

/// D-328: a core's last libmpv calls (`quit`, the joins, `mpv_terminate_destroy`) on their own
/// thread, so a core stuck inside libmpv holds neither the window thread nor the exit. Each new
/// close first drops the closes that ended and reports the ones past their deadline.
pub(crate) fn close_detached(name: &str, last: impl FnOnce() + Send + 'static) {
    let (tx, done) = std::sync::mpsc::channel();
    let until = Instant::now() + CLOSE_WAIT;
    let spawned = std::thread::Builder::new()
        .name("blik video close".into())
        .spawn(move || {
            last();
            blik_core::besteffort::send(&tx, ());
        });
    match spawned {
        Ok(_) => {
            let mut list = CLOSING
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            reap(&mut list, Instant::now());
            list.push(Closing {
                name: name.to_string(),
                until,
                done,
            });
        }
        Err(e) => eprintln!("blik: video core {name}: no thread to close it ({e}): left behind"),
    }
}

/// Drops the closes that ended; one past its deadline is reported stuck (its line) and dropped, so
/// the exit no longer waits for it. Returns how many were stuck.
fn reap(list: &mut Vec<Closing>, now: Instant) -> usize {
    use std::sync::mpsc::TryRecvError;
    let mut stuck = 0;
    list.retain(|c| match c.done.try_recv() {
        Ok(()) | Err(TryRecvError::Disconnected) => false,
        Err(TryRecvError::Empty) if now >= c.until => {
            eprintln!("{}", stuck_line(&c.name));
            stuck += 1;
            false
        }
        Err(TryRecvError::Empty) => true,
    });
    stuck
}

/// At the exit (D-328): waits for each open close up to its own deadline, at most `CLOSE_WAIT` after
/// the last one began; one still running is named (its line) and left behind. Returns how many.
pub fn wait_closes() -> usize {
    let list = std::mem::take(
        &mut *CLOSING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    wait_list(list)
}

fn wait_list(list: Vec<Closing>) -> usize {
    use std::sync::mpsc::RecvTimeoutError;
    let mut stuck = 0;
    for c in list {
        // a closer that panicked dropped its sender: Rust printed the panic, nothing waits on it
        if let Err(RecvTimeoutError::Timeout) = c
            .done
            .recv_timeout(c.until.saturating_duration_since(Instant::now()))
        {
            eprintln!("{}", stuck_line(&c.name));
            stuck += 1;
        }
    }
    stuck
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D-328: a close whose libmpv call never returns, held on a channel nobody sends on.
    fn held_close(until: Instant) -> (Closing, std::sync::mpsc::Sender<()>) {
        let (hold, held) = std::sync::mpsc::channel::<()>();
        let (tx, done) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = held.recv(); // returns once `hold` is dropped: the test's own end
            let _ = tx.send(());
        });
        let c = Closing {
            name: "tile 2".into(),
            until,
            done,
        };
        (c, hold)
    }

    #[test]
    fn a_close_that_never_returns_is_left_behind_at_its_deadline() {
        let t0 = Instant::now();
        let (stuck, hold) = held_close(t0 + std::time::Duration::from_millis(150));
        let (tx, done) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(());
        });
        let ended = Closing {
            name: "tile 1".into(),
            until: t0 + std::time::Duration::from_secs(120),
            done,
        };
        assert_eq!(
            wait_list(vec![ended, stuck]),
            1,
            "only the held close is stuck"
        );
        let waited = t0.elapsed();
        assert!(
            waited >= std::time::Duration::from_millis(150),
            "{waited:?}"
        );
        assert!(
            waited < std::time::Duration::from_secs(60),
            "the ended close did not wait: {waited:?}"
        );
        drop(hold);
    }

    #[test]
    fn reap_keeps_a_running_close_until_its_deadline_then_reports_it_once() {
        let t0 = Instant::now();
        let (c, hold) = held_close(t0 + std::time::Duration::from_secs(1));
        let mut list = vec![c];
        assert_eq!(reap(&mut list, t0), 0);
        assert_eq!(
            list.len(),
            1,
            "before its deadline it stays for the exit's wait"
        );
        assert_eq!(reap(&mut list, t0 + std::time::Duration::from_secs(2)), 1);
        assert!(
            list.is_empty(),
            "past it, reported and dropped: the exit no longer waits"
        );
        drop(hold);
        assert_eq!(
            stuck_line("tile 2"),
            "blik: video core tile 2 stuck in libmpv, left behind after 2000 ms"
        );
    }
}
