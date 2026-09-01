//! Background prefetch window: a worker thread decodes the current image and its neighbors AHEAD of the
//! user, so next/prev is instant. This is the seam v0.1 exists to validate (DESIGN.md section 5,
//! "open-to-pixels fast path" + in-flight handoff).
//!
//! Model (v0.2: id-keyed + generation-gated, for the mutable `Playlist`):
//! - The UI computes the desired window (nearest-first `(ItemId, Source)` pairs) and calls
//!   [`Prefetcher::set_want`] whenever the cursor moves or the list mutates.
//! - The cache is keyed by STABLE `ItemId`, not by list position: a cull removal in the middle shifts every
//!   later index but never mis-keys an already-decoded image.
//! - The worker decodes the window nearest-first, bailing to re-center the instant a newer window arrives
//!   (in-flight handoff: the image crate cannot be cancelled mid-decode, so the newest want wins after at
//!   most the one decode already running). It then BLOCKS on a condvar until the window changes again.
//! - GENERATION GATE (the load-bearing bet, D-5b): `set_want` bumps a generation counter and wakes the
//!   worker ONLY when the wanted id-sequence actually changed. Identical ids -> no wake -> the worker stays
//!   blocked -> ~0% idle CPU. The cull spike proved a naive re-notify/re-scan span the worker at 99.9%.
//! - The UI reads the cache with [`Prefetcher::get`] each frame - a brief lock, NEVER a blocking decode on
//!   the UI thread. A landed decode calls `wake` (a repaint), so idle is ~0% with a repaint exactly when a
//!   new image is ready.
//!
//! Memory is bounded by a decoded-byte budget (a viewer, not a DAM): images outside the window are evicted
//! first, then the farthest inside it; the visible image (the window center) never.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use crate::decode::{decode, DecodeError};
use crate::playlist::ItemId;
use crate::source::Source;
use crate::Frames;

/// Widest prefetch radius [`prefetch_radius`] derives: beyond eight neighbours a side the worker is decoding
/// images the user will not reach before the next cursor move re-centres it anyway.
pub const MAX_PREFETCH_RADIUS: usize = 8;

/// How many neighbours on EACH side of the cursor fit the decoded-pixel budget `cache_bytes` when one
/// entry costs `frame_bytes`: the centre plus `2 * radius` neighbours must fit, at least 1, at most
/// [`MAX_PREFETCH_RADIUS`]. `frame_bytes` is the CURRENT entry's size when known (so a folder of
/// screenshots reads far ahead and a folder of 16 MP photos does not), else a conservative estimate.
/// DESIGN O-14: the radius follows `[perf] cache_mb`, never a hard-coded constant.
pub fn prefetch_radius(cache_bytes: usize, frame_bytes: usize) -> usize {
    let frames = cache_bytes / frame_bytes.max(1);
    (frames.saturating_sub(1) / 2).clamp(1, MAX_PREFETCH_RADIUS)
}

/// The frame size [`prefetch_radius`] assumes before the first image is decoded: a 16 MP RGBA frame.
pub const FRAME_BYTES_ESTIMATE: usize = 4592 * 3448 * 4;

/// The window the UI wants decoded: nearest-first `(id, source)`; `items[0]` is the center (never evicted).
/// `gen` advances every time the id-sequence changes; the worker blocks until it does. `dirty` is set by
/// [`Prefetcher::forget`] for an id inside the window, so the NEXT `set_want` bumps `gen` even when the ids
/// are unchanged (the worker must revisit that id). `stop` ends the worker.
struct Want {
    gen: u64,
    items: Vec<(ItemId, Source)>,
    dirty: bool,
    stop: bool,
}

/// A decoded entry plus how it was made: the observability the `--verbose` stamps and the headless
/// `--selftest` print (DESIGN O-13: measure before tuning). `decode_ms` is the wall time of `decode()` on
/// the worker thread; `scale_ms` is the fit-scale step (0 until decode-to-fit lands, O-8).
#[derive(Clone, Debug)]
pub struct Ready {
    pub frames: Arc<Frames>,
    pub decode_ms: f32,
    pub scale_ms: f32,
}

#[derive(Default)]
struct Cache {
    ready: HashMap<ItemId, Ready>,
    failed: HashMap<ItemId, DecodeError>,
}

struct Shared {
    want: Mutex<Want>,
    cache: Mutex<Cache>,
    cv: Condvar,
    /// Cap on retained decoded pixels (`[perf] cache_mb`); the centre entry is kept even above it.
    cache_bytes: usize,
}

/// A handle to the background prefetch worker. Dropping it tells the worker to stop; the thread is DETACHED
/// (never joined), so quitting is never blocked by the one decode that may still be in flight - it exits on
/// its own right after. (The `Thumbnailer` pool joins instead: its workers are many and short.)
pub struct Prefetcher {
    shared: Arc<Shared>,
    _worker: JoinHandle<()>,
}

impl Prefetcher {
    /// Spawn the worker. `wake` is called after each decode lands - a front-end passes a repaint request.
    /// `cache_bytes` caps the retained decoded pixels (`[perf] cache_mb`). The window is empty until the
    /// first [`set_want`](Self::set_want).
    pub fn new(wake: impl Fn() + Send + 'static, cache_bytes: usize) -> Self {
        let shared = Arc::new(Shared {
            cache_bytes,
            want: Mutex::new(Want {
                gen: 0,
                items: Vec::new(),
                dirty: false,
                stop: false,
            }),
            cache: Mutex::new(Cache::default()),
            cv: Condvar::new(),
        });
        let worker_shared = Arc::clone(&shared);
        let worker = std::thread::Builder::new()
            .name("blik-prefetch".into())
            .spawn(move || worker_loop(worker_shared, wake))
            .expect("spawn blik-prefetch thread");
        Prefetcher {
            shared,
            _worker: worker,
        }
    }

    /// Set the desired prefetch window (nearest-first; `items[0]` is the center, never evicted). Always
    /// refreshes the stored `Source`s, but wakes the worker ONLY when the id-sequence changed (or a
    /// [`forget`](Self::forget) marked the window dirty) - that gate is what holds idle CPU at ~0 (the cull
    /// spike measured a naive always-wake spinning the worker at 99.9%). Note the worker skips ids it
    /// already has as ready or failed, so a refreshed `Source` alone never re-decodes an id: a path change
    /// must go through `forget`.
    pub fn set_want(&self, items: Vec<(ItemId, Source)>) {
        let mut w = self.shared.want.lock().unwrap();
        let changed = w.dirty || {
            let old = w.items.iter().map(|(id, _)| *id);
            let new = items.iter().map(|(id, _)| *id);
            old.ne(new)
        };
        w.items = items;
        w.dirty = false;
        if changed {
            w.gen = w.gen.wrapping_add(1);
            drop(w);
            self.shared.cv.notify_one();
        }
    }

    /// Drop any decoded OR failed entry for `id`: its bytes on disk changed identity (an undo restored the
    /// file, a source path changed), so a cached decode - or a cached FAILURE, which would otherwise pin a
    /// "read error" on a file that now exists - is stale. If the id is inside the current window the window
    /// is marked dirty, so the app's next `set_want` (issued after every list mutation anyway) wakes the
    /// worker to re-decode it: no extra wakeup of its own.
    pub fn forget(&self, id: ItemId) {
        {
            let mut c = self.shared.cache.lock().unwrap();
            c.ready.remove(&id);
            c.failed.remove(&id);
        }
        let mut w = self.shared.want.lock().unwrap();
        if w.items.iter().any(|(i, _)| *i == id) {
            w.dirty = true;
        }
    }

    /// The decoded entry for `id`, if ready. Cheap - clones an `Arc` + two floats, holds the lock only
    /// briefly.
    pub fn get(&self, id: ItemId) -> Option<Ready> {
        self.shared.cache.lock().unwrap().ready.get(&id).cloned()
    }

    /// A decode error recorded for `id`, if the file failed (so the UI can show it and not spin).
    pub fn error(&self, id: ItemId) -> Option<String> {
        self.shared
            .cache
            .lock()
            .unwrap()
            .failed
            .get(&id)
            .map(|e| e.to_string())
    }

    #[cfg(test)]
    fn generation(&self) -> u64 {
        self.shared.want.lock().unwrap().gen
    }
}

impl Drop for Prefetcher {
    fn drop(&mut self) {
        {
            let mut w = self.shared.want.lock().unwrap();
            w.stop = true;
        }
        self.shared.cv.notify_one();
    }
}

fn worker_loop(shared: Arc<Shared>, wake: impl Fn()) {
    let mut seen: u64 = 0;
    loop {
        // Block until the wanted window changes (gen advances) or we are told to stop. ~0% idle here.
        let (gen, items) = {
            let mut w = shared.want.lock().unwrap();
            while w.gen == seen && !w.stop {
                w = shared.cv.wait(w).unwrap();
            }
            if w.stop {
                return;
            }
            seen = w.gen;
            (w.gen, w.items.clone())
        };
        let want_ids: Vec<ItemId> = items.iter().map(|(id, _)| *id).collect();
        let center = want_ids.first().copied();

        // Decode the window nearest-first, bailing to re-read the instant a newer window arrives.
        for (id, source) in &items {
            {
                let w = shared.want.lock().unwrap();
                if w.stop || w.gen != gen {
                    break;
                }
            }
            // Skip anything already decoded or already known-bad.
            {
                let c = shared.cache.lock().unwrap();
                if c.ready.contains_key(id) || c.failed.contains_key(id) {
                    continue;
                }
            }
            let t_decode = std::time::Instant::now();
            let result = decode(source);
            let decode_ms = t_decode.elapsed().as_secs_f32() * 1000.0;
            {
                let mut c = shared.cache.lock().unwrap();
                match result {
                    Ok(img) => {
                        c.ready.insert(
                            *id,
                            Ready {
                                frames: Arc::new(img),
                                decode_ms,
                                scale_ms: 0.0,
                            },
                        );
                    }
                    Err(e) => {
                        c.failed.insert(*id, e);
                    }
                }
                evict_to_budget(&mut c, &want_ids, center, shared.cache_bytes);
            }
            wake();
        }
    }
}

/// Drop decoded images until the retained bytes fit `cap`: images OUTSIDE the window go first, then the
/// farthest inside it (by nearest-first position), never the `center`. Failed entries are pruned to the
/// window (cheap strings, bounded to what is on screen).
fn evict_to_budget(cache: &mut Cache, want_ids: &[ItemId], center: Option<ItemId>, cap: usize) {
    let mut total: usize = cache.ready.values().map(|r| r.frames.bytes()).sum();
    if total > cap {
        // Rank by nearest-first position in the window; out-of-window ids get usize::MAX (evicted first).
        let rank = |id: &ItemId| want_ids.iter().position(|w| w == id).unwrap_or(usize::MAX);
        let mut ids: Vec<ItemId> = cache.ready.keys().copied().collect();
        ids.sort_by_key(|id| rank(id));
        // Evict from the back (highest rank = out-of-window / farthest).
        while total > cap {
            match ids.pop() {
                Some(id) => {
                    if Some(id) == center {
                        continue;
                    }
                    if let Some(r) = cache.ready.remove(&id) {
                        total -= r.frames.bytes();
                    }
                }
                None => break,
            }
        }
    }
    let win: HashSet<ItemId> = want_ids.iter().copied().collect();
    cache.failed.retain(|id, _| win.contains(id));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DecodedImage, Frames};
    use std::path::PathBuf;

    /// A ready entry of a chosen decoded-byte size (a 1-row RGBA image of `bytes/4` pixels).
    fn frames_of(bytes: usize) -> Ready {
        let px = (bytes / 4).max(1);
        let img = DecodedImage {
            width: px as u32,
            height: 1,
            rgba: vec![0u8; px * 4],
        };
        Ready {
            frames: Arc::new(Frames::still(img)),
            decode_ms: 0.0,
            scale_ms: 0.0,
        }
    }

    #[test]
    fn evict_drops_out_of_window_first_and_keeps_center() {
        let mut c = Cache::default();
        for id in [10u64, 11, 12, 13] {
            c.ready.insert(id, frames_of(100));
        }
        // Window is [12 (center), 13]; cap fits only 2 of the 4 images.
        evict_to_budget(&mut c, &[12, 13], Some(12), 250);
        assert!(c.ready.contains_key(&12), "center kept");
        assert!(c.ready.contains_key(&13), "in-window kept");
        assert!(!c.ready.contains_key(&10), "out-of-window evicted");
        assert!(!c.ready.contains_key(&11), "out-of-window evicted");
    }

    #[test]
    fn evict_never_drops_center_even_when_over_budget() {
        let mut c = Cache::default();
        c.ready.insert(7, frames_of(1000));
        // Cap far below the single image, but the center must survive.
        evict_to_budget(&mut c, &[7], Some(7), 10);
        assert!(c.ready.contains_key(&7));
    }

    #[test]
    fn radius_follows_the_budget() {
        let mib = 1024 * 1024;
        // 256 MiB of 63 MiB frames: 4 fit -> centre + 1 each side.
        assert_eq!(prefetch_radius(256 * mib, FRAME_BYTES_ESTIMATE), 1);
        // 256 MiB of 19 MiB fit-size frames: 13 fit -> 6 each side.
        assert_eq!(prefetch_radius(256 * mib, 3440 * 1416 * 4), 6);
        // Tiny frames hit the cap; a frame bigger than the budget still gets radius 1.
        assert_eq!(prefetch_radius(256 * mib, 1000), MAX_PREFETCH_RADIUS);
        assert_eq!(prefetch_radius(32 * mib, FRAME_BYTES_ESTIMATE), 1);
        assert_eq!(prefetch_radius(0, 0), 1);
    }

    #[test]
    fn set_want_bumps_generation_only_on_id_change() {
        let pf = Prefetcher::new(|| {}, 1 << 20);
        let src = |n: u64| (n, Source::File(PathBuf::from(format!("no_such_{n}.png"))));
        assert_eq!(pf.generation(), 0);
        pf.set_want(vec![src(1), src(2)]);
        let g1 = pf.generation();
        assert_eq!(g1, 1, "first non-empty want bumps gen");
        // Same id-sequence -> NO bump (this is the anti-spin gate).
        pf.set_want(vec![src(1), src(2)]);
        assert_eq!(pf.generation(), g1, "identical ids do not bump gen");
        // Different id-sequence -> bump.
        pf.set_want(vec![src(2), src(1)]);
        assert_eq!(pf.generation(), 2, "reordered ids bump gen");
        pf.set_want(vec![src(3)]);
        assert_eq!(pf.generation(), 3, "changed ids bump gen");
    }

    /// Poll `f` up to ~2s for a `Some`, so the worker has time to run off-thread.
    fn poll_some<T>(mut f: impl FnMut() -> Option<T>) -> Option<T> {
        for _ in 0..200 {
            if let Some(v) = f() {
                return Some(v);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        None
    }

    #[test]
    fn forget_drops_failed_entry_and_dirties_window() {
        let pf = Prefetcher::new(|| {}, 1 << 20);
        let missing = (
            1u64,
            Source::File(PathBuf::from("/nonexistent/blik_forget_test.png")),
        );
        pf.set_want(vec![missing.clone()]);
        assert!(
            poll_some(|| pf.error(1)).is_some(),
            "the missing file lands as failed"
        );
        let gen_before = pf.generation();
        pf.forget(1);
        assert!(pf.error(1).is_none(), "the failure is forgotten");
        // The SAME window now bumps the generation (dirty), so the worker revisits the id.
        pf.set_want(vec![missing.clone()]);
        assert_eq!(
            pf.generation(),
            gen_before + 1,
            "dirty window wakes the worker once"
        );
        // ...and only once: dirty is consumed.
        pf.set_want(vec![missing]);
        assert_eq!(pf.generation(), gen_before + 1);
    }

    #[test]
    fn forget_of_id_outside_window_does_not_bump() {
        let pf = Prefetcher::new(|| {}, 1 << 20);
        let src = |n: u64| (n, Source::File(PathBuf::from(format!("no_such_{n}.png"))));
        pf.set_want(vec![src(1)]);
        let g = pf.generation();
        pf.forget(42);
        pf.set_want(vec![src(1)]);
        assert_eq!(
            pf.generation(),
            g,
            "an id outside the window does not dirty it"
        );
    }
}
