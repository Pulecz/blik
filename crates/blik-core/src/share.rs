//! The memory every decode of the process may take at one time (T-566, D-464). `[perf] decode_max_mb` holds one
//! picture; six thumbnail workers with one such picture each took six times that. So a worker says what its picture
//! needs before the decoder starts, and waits while the others hold too much.

use std::cell::Cell;
use std::sync::{Condvar, Mutex, PoisonError};

/// What the decodes under way hold together, in bytes.
struct Pool {
    used: Mutex<u64>,
    freed: Condvar,
}

static POOL: Pool = Pool::new();

impl Pool {
    const fn new() -> Pool {
        Pool {
            used: Mutex::new(0),
            freed: Condvar::new(),
        }
    }

    /// Counts `more` bytes in. A picture that `waits` does so until it fits under `most` beside the others, or is
    /// the only one: one picture alone was held to the ceiling already.
    fn take(&self, more: u64, most: u64, waits: bool) {
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        while waits && *used > 0 && used.saturating_add(more) > most {
            used = self
                .freed
                .wait(used)
                .unwrap_or_else(PoisonError::into_inner);
        }
        *used = used.saturating_add(more);
    }

    /// Counts `more` bytes in for a picture that holds `held` already, if they fit beside the others. It never waits
    /// here: two such pictures could wait for each other.
    fn grow(&self, held: u64, more: u64, most: u64) -> bool {
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        let fits = *used <= held || used.saturating_add(more) <= most;
        if fits {
            *used = used.saturating_add(more);
        }
        fits
    }

    fn give(&self, bytes: u64) {
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        *used = used.saturating_sub(bytes);
        self.freed.notify_all();
    }
}

thread_local! {
    /// The scopes open on this thread, and what the picture in them holds.
    static DEPTH: Cell<usize> = const { Cell::new(0) };
    static HELD: Cell<u64> = const { Cell::new(0) };
    static WAITS: Cell<bool> = const { Cell::new(true) };
}

/// One picture's work on this thread: what [`hold`] counted in is given back when the outermost one ends.
pub(crate) struct Scope {
    _here: std::marker::PhantomData<*const ()>,
}

impl Scope {
    pub(crate) fn enter() -> Scope {
        DEPTH.set(DEPTH.get() + 1);
        Scope {
            _here: std::marker::PhantomData,
        }
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        DEPTH.set(DEPTH.get() - 1);
        if DEPTH.get() == 0 {
            let_go();
        }
    }
}

/// This thread decodes the picture on screen: it is counted, and never waits for a thumbnail.
pub(crate) fn never_waits() {
    WAITS.set(false);
}

/// The picture of this thread's [`Scope`] needs `need` bytes in all, before the decoder asks for them. What an earlier
/// try took is freed by now: where more of it does not fit, it is given back, and the wait is for the whole.
pub(crate) fn hold(need: u64, most: u64) {
    if !grow(need, most) {
        let_go();
        let counted = grow(need, most);
        debug_assert!(counted, "a first claim waits");
    }
}

/// [`hold`] for a picture that keeps what it has and needs more, `need` in all. False when that does not fit beside the
/// others (T-579): the caller frees what it has and starts again with the whole.
#[must_use]
pub(crate) fn grow(need: u64, most: u64) -> bool {
    let held = HELD.get();
    if DEPTH.get() == 0 || need <= held {
        return true;
    }
    if held == 0 || !WAITS.get() {
        POOL.take(need - held, most, WAITS.get());
    } else if !POOL.grow(held, need - held, most) {
        return false;
    }
    HELD.set(need);
    true
}

/// What this thread's picture holds.
#[cfg(all(test, any(feature = "heif", target_os = "linux")))]
pub(crate) fn held() -> u64 {
    HELD.get()
}

/// Gives back what this thread's picture holds.
fn let_go() {
    let held = HELD.replace(0);
    if held > 0 {
        POOL.give(held);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn six_workers_never_hold_more_than_the_ceiling() {
        let (pool, now, peak) = (Pool::new(), AtomicU64::new(0), AtomicU64::new(0));
        std::thread::scope(|s| {
            for _ in 0..6 {
                s.spawn(|| {
                    for need in [60, 30, 100, 10] {
                        pool.take(need, 100, true);
                        let at = now.fetch_add(need, Ordering::SeqCst) + need;
                        peak.fetch_max(at, Ordering::SeqCst);
                        std::thread::yield_now();
                        now.fetch_sub(need, Ordering::SeqCst);
                        pool.give(need);
                    }
                });
            }
        });
        assert!(peak.load(Ordering::SeqCst) <= 100);
        assert_eq!(*pool.used.lock().unwrap(), 0);
    }

    #[test]
    fn a_picture_over_the_ceiling_goes_alone_and_the_one_on_screen_at_once() {
        let pool = Pool::new();
        pool.take(500, 100, true);
        pool.take(50, 100, false);
        assert_eq!(*pool.used.lock().unwrap(), 550);
    }

    /// auditer e619fc5b (T-579): two animations with room for one, each a frame further at a time.
    #[test]
    fn a_picture_that_grows_past_the_others_is_refused() {
        let pool = Pool::new();
        pool.take(40, 100, true);
        pool.take(40, 100, true);
        assert!(pool.grow(40, 20, 100));
        assert!(!pool.grow(40, 1, 100));
        assert_eq!(*pool.used.lock().unwrap(), 100, "a refusal takes nothing");
        // alone it was held to the ceiling before
        pool.give(40);
        assert!(pool.grow(60, 1000, 100));
    }

    #[test]
    fn a_scope_gives_back_what_its_picture_held() {
        let outer = Scope::enter();
        {
            let _inner = Scope::enter();
            hold(5, u64::MAX);
            hold(3, u64::MAX);
        }
        assert_eq!(HELD.get(), 5, "an inner scope keeps it");
        hold(9, u64::MAX);
        assert_eq!(HELD.get(), 9);
        drop(outer);
        assert_eq!(HELD.get(), 0);
        hold(7, u64::MAX);
        assert_eq!(HELD.get(), 0, "nobody would give it back");
    }
}
