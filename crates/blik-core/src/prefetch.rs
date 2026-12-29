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
//! - GENERATION GATE (the load-bearing bet, D-010): `set_want` bumps a generation counter and wakes the
//!   worker ONLY when the wanted id-sequence actually changed. Identical ids -> no wake -> the worker stays
//!   blocked -> ~0% idle CPU. The cull spike proved a naive re-notify/re-scan span the worker at 99.9%.
//! - The UI reads the cache with [`Prefetcher::get`] each frame - a brief lock, NEVER a blocking decode on
//!   the UI thread. A landed decode calls `wake` (a repaint), so idle is ~0% with a repaint exactly when a
//!   new image is ready.
//!
//! Memory is bounded by a decoded-byte budget (a viewer, not a DAM; `[perf] cache_mb`): images outside the
//! window are evicted first, then full-resolution entries that are not the center, then the farthest inside
//! it; the visible image (the window center) never.
//!
//! DECODE-TO-FIT (v0.4.2, DESIGN O-8 / O-14): with [`Limits`] set, a still image larger than the draw
//! region is cached at FIT size (a 16 MP frame becomes ~19 MB instead of 63 on a 3440x1416 region), so the
//! same budget holds many more neighbours and the radius grows. The center is published at full size FIRST
//! (the UI uploads that; open never pays the scale) and then replaced by its fit copy. Zooming past fit on
//! an entry that only has a fit copy asks for [`Prefetcher::want_full`]: the worker decodes that one id
//! at full size ahead of everything else. Animated images are never scaled. "Full" always means clamped
//! to the GPU's maximum texture dimension (`Limits::max_dim`), so the UI thread never has to scale.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use crate::colour::{Reach, Space};
use crate::decode::DecodeError;
use crate::playlist::ItemId;
use crate::source::Source;
use crate::{fit_dims, scale_to, Frames};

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
#[derive(Default)]
struct Want {
    gen: u64,
    items: Vec<(ItemId, Source)>,
    dirty: bool,
    stop: bool,
    limits: Limits,
    /// One id the UI needs at full size (zoomed past its fit copy); served before the window.
    full_id: Option<ItemId>,
}

/// Record a full-size request for `id`; `false` when that request is still pending (the worker
/// has not taken it yet), so the generation is bumped once per request, not per frame.
fn request_full(w: &mut Want, id: ItemId) -> bool {
    if w.full_id == Some(id) {
        return false;
    }
    w.full_id = Some(id);
    w.gen = w.gen.wrapping_add(1);
    true
}

/// A decoded entry plus how it was made: the observability the `--verbose` stamps and the headless
/// `--selftest` print (DESIGN O-13: measure before tuning). `decode_ms` is the wall time of `decode()` on
/// the worker thread; `scale_ms` the fit-scale (or max-dimension clamp) step.
#[derive(Clone, Debug)]
pub struct Ready {
    pub frames: Arc<Frames>,
    /// Size of the ORIGINAL image (frame 0): what the view's fit / 1:1 math uses. `frames` may be smaller.
    pub full_dims: (u32, u32),
    /// True when `frames` holds every pixel the GPU can take (full resolution, or clamped to
    /// `Limits::max_dim`); false for a fit-size copy.
    pub is_full: bool,
    pub decode_ms: f32,
    /// T-371: the part of `decode_ms` spent reading the file (or fetching the URL); 0 for bytes kept
    /// from an earlier read. On a network mount it is the open's whole wait (B-89).
    pub read_ms: f32,
    pub scale_ms: f32,
    /// T-297: a URL picture's encoded bytes, kept with its entry so a refit or the full-size decode
    /// reads no second time (each read of a URL is a GET); `None` for a file, whose re-read comes from
    /// the page cache. Counted in the cache budget, dropped with the entry.
    pub source: Option<Arc<[u8]>>,
}

impl Ready {
    /// What the entry holds in memory: its decoded frames and the kept source bytes.
    fn bytes(&self) -> usize {
        self.frames.bytes() + self.source.as_ref().map_or(0, |b| b.len())
    }

    /// The space its pixels are in; past sRGB only for a window tagged so.
    pub fn space(&self) -> Space {
        let colour = self.frames.colour.as_ref();
        colour.map_or(Space::Srgb, crate::colour::Colour::space)
    }

    /// Whether a decode for `reach` would give other pixels.
    fn other_colours(&self, reach: Reach) -> bool {
        let colour = self.frames.colour.as_ref();
        colour.is_some_and(|c| c.differs_for(reach))
    }

    /// Pixel size of the cached frame 0 (what is uploaded).
    pub fn cached_dims(&self) -> (u32, u32) {
        self.frames
            .frames
            .first()
            .map(|f| (f.image.width, f.image.height))
            .unwrap_or((0, 0))
    }
}

/// What the worker sizes cache entries against. `fit` = the draw region in physical pixels (0 x 0 = do not
/// scale to fit, cache full frames); `max_dim` = the GPU's maximum texture dimension (0 = no clamp).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Limits {
    pub fit: (u32, u32),
    pub max_dim: u32,
    /// JPEGs decode through libjpeg-turbo's DCT scaling when their fit copy is at most half their
    /// size: the collage's cells (T-065) and, since T-081 (DESIGN 19), the viewer, whose zoom past
    /// the fit copy asks for the full decode (`Prefetcher::want_full`).
    pub scaled_jpeg: bool,
    /// The strip view (T-085, D-177): a tall strip (`view::is_strip`) is kept at the viewport's WIDTH,
    /// at its full height (T-115: taller than `max_dim` it is drawn in tiles, D-178), instead of the fit
    /// copy (a sliver). Off in the collage.
    pub strips: bool,
    /// What the window can show past sRGB now (T-460, T-526): a picture that holds it is decoded for it. An
    /// entry decoded for the other answer is decoded again; it stays until then, so the caller asks
    /// [`Ready::space`] before it draws one.
    pub reach: Reach,
}

impl Ready {
    /// Every frame with `turn` on it, and the sizes with them.
    fn turned(mut self, turn: crate::edit::Orient) -> Ready {
        if turn == crate::edit::Orient::IDENTITY {
            return self;
        }
        let frames = Arc::unwrap_or_clone(self.frames);
        self.frames = Arc::new(Frames {
            frames: (frames.frames.into_iter())
                .map(|f| crate::Frame {
                    image: crate::exif::apply_orientation(f.image, turn.exif()),
                    ..f
                })
                .collect(),
            ..frames
        });
        if turn.swaps_axes() {
            self.full_dims = (self.full_dims.1, self.full_dims.0);
        }
        self
    }
}

impl Limits {
    /// The size the cached copy of a `w` x `h` still must have: fit-size under `fit`, else the max-dim clamp.
    /// The app compares a zoom against it: only a view past this size needs the full decode (T-166).
    pub fn wanted(&self, w: u32, h: u32) -> (u32, u32) {
        if self.strips && crate::view::is_strip(w, h) {
            // the full-size request (no fit bound) keeps a strip whole too, its width within max_dim
            let width = if self.fit.0 > 0 {
                self.fit.0.min(self.max_dim)
            } else {
                self.max_dim
            };
            fit_dims(w, h, width, 0)
        } else if self.fit.0 > 0 && self.fit.1 > 0 {
            fit_dims(w, h, self.fit.0, self.fit.1)
        } else {
            fit_dims(w, h, self.max_dim, self.max_dim)
        }
    }
    /// Whether `entry` already serves these limits: full, or at least as large as the fit copy would be.
    fn satisfied_by(&self, entry: &Ready) -> bool {
        if entry.other_colours(self.reach) {
            return false;
        }
        if entry.is_full {
            return true;
        }
        let (w, h) = entry.full_dims;
        let (nw, nh) = self.wanted(w, h);
        let (cw, ch) = entry.cached_dims();
        cw >= nw && ch >= nh
    }
}

#[derive(Default)]
struct Cache {
    ready: HashMap<ItemId, Ready>,
    failed: HashMap<ItemId, DecodeError>,
    /// Shown from a smaller decode, refused at full size: not asked for again on every frame (T-566).
    no_full: HashSet<ItemId>,
    /// T-313: URL items whose bytes are in and whose decode runs, so the window says "decoding" and
    /// no longer "fetching"; an id leaves when its result is published (or forgotten, or cleared).
    fetched: HashSet<ItemId>,
    /// What the worker works on, and whether it was forgotten since: what comes of it is dropped then (T-624).
    at_work: Option<ItemId>,
    outdated: bool,
}

impl Cache {
    /// The worker begins with `id`, before it reads a byte of it, a kept one's too.
    fn begin(&mut self, id: ItemId) {
        (self.at_work, self.outdated) = (Some(id), false);
    }
}

struct Shared {
    want: Mutex<Want>,
    cache: Mutex<Cache>,
    cv: Condvar,
    /// Cap on retained decoded pixels (`[perf] cache_mb`); the centre entry is kept even above it.
    cache_bytes: AtomicUsize,
    /// Runs on the worker after each decode lands (`set_on_landed`).
    on_landed: Mutex<Option<OnLanded>>,
}

/// One decode that landed in the cache, for the `--verbose` stamps (T-156): which id, whether it was the
/// window's centre (the picture on screen) or a read-ahead, whether it decoded, and its decode time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landed {
    pub id: ItemId,
    pub center: bool,
    pub ok: bool,
    pub decode_ms: f32,
}

type OnLanded = Arc<dyn Fn(Landed) + Send + Sync>;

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
            cache_bytes: AtomicUsize::new(cache_bytes),
            want: Mutex::new(Want::default()),
            cache: Mutex::new(Cache::default()),
            cv: Condvar::new(),
            on_landed: Mutex::new(None),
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

    /// Another cap from the next decode on (`[perf] cache_mb` changed while blik runs).
    pub fn set_cache_bytes(&self, cache_bytes: usize) {
        let cap = &self.shared.cache_bytes;
        cap.store(cache_bytes, Ordering::Relaxed);
    }

    pub fn cache_bytes(&self) -> usize {
        self.shared.cache_bytes.load(Ordering::Relaxed)
    }

    /// `f` runs on the worker thread after each decode lands, before the wake (T-156: `--verbose` stamps
    /// which read-ahead decodes finished before a bench's peak-memory read).
    pub fn set_on_landed(&self, f: impl Fn(Landed) + Send + Sync + 'static) {
        *self.shared.on_landed.lock().unwrap() = Some(Arc::new(f));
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

    /// Tell the worker how large cache entries must be (the draw region in physical pixels + the GPU
    /// texture limit). Cheap to call every frame: nothing happens unless a bound GREW (the next
    /// [`set_want`](Self::set_want) re-decodes the entries that are now too small) or a fit bound APPEARED
    /// where there was none (the entries decoded before it - the app's first window goes out before its
    /// first frame sizes the draw region - are full-size, and the worker's next pass shrinks them to their
    /// fit copies from the cached frame, no re-decode). A bound shrinking never wakes anything. `wide`
    /// changing decodes the pictures again that hold colours past sRGB, and only those.
    ///
    /// Returns `true` when the window was marked dirty: the caller then calls `set_want` so the worker
    /// re-fits now (T-166: a grown window waited for a key or a zoom's full decode, and the full frame then
    /// stayed the entry).
    pub fn set_limits(&self, limits: Limits) -> bool {
        let mut w = self.shared.want.lock().unwrap();
        if w.limits == limits {
            return false;
        }
        let old = w.limits;
        let grew = |new: u32, old: u32| old != 0 && new > old;
        let fit_grew = grew(limits.fit.0, old.fit.0) || grew(limits.fit.1, old.fit.1);
        let fit_appeared = old.fit == (0, 0) && limits.fit != (0, 0);
        // A max_dim appearing or growing can only matter when no fit is set (then full = clamped).
        let clamp_grew = old.fit == (0, 0) && limits.fit == (0, 0) && limits.max_dim > old.max_dim;
        w.limits = limits;
        let dirty = fit_grew || fit_appeared || clamp_grew || limits.reach != old.reach;
        if dirty {
            w.dirty = true;
        }
        dirty
    }

    /// Ask for `id` at full size (the view draws more pixels than its fit copy holds). A no-op when the
    /// entry is already full or the request is already pending; otherwise wakes the worker, which serves
    /// it before the window. The full entry replaces the fit copy in place.
    pub fn want_full(&self, id: ItemId) {
        {
            let c = self.shared.cache.lock().unwrap();
            if c.ready.get(&id).map(|r| r.is_full).unwrap_or(false) || c.no_full.contains(&id) {
                return;
            }
        }
        let mut w = self.shared.want.lock().unwrap();
        if request_full(&mut w, id) {
            drop(w);
            self.shared.cv.notify_one();
        }
    }

    /// Drop any decoded OR failed entry for `id`: its bytes on disk changed identity (an undo restored the
    /// file, a source path changed), so a cached decode - or a cached FAILURE, which would otherwise pin a
    /// "read error" on a file that now exists - is stale. If the id is inside the current window the window
    /// is marked dirty, so the app's next `set_want` (issued after every list mutation anyway) wakes the
    /// worker to re-decode it: no extra wakeup of its own. A decode of it that runs right now is dropped.
    pub fn forget(&self, id: ItemId) {
        self.forget_all(&HashSet::from([id]));
    }

    /// [`forget`](Self::forget) for many.
    pub fn forget_all(&self, ids: &HashSet<ItemId>) {
        {
            let mut c = self.shared.cache.lock().unwrap();
            for id in ids {
                c.ready.remove(id);
                c.failed.remove(id);
                c.no_full.remove(id);
                c.fetched.remove(id);
            }
            c.outdated |= c.at_work.is_some_and(|id| ids.contains(&id));
        }
        let mut w = self.shared.want.lock().unwrap();
        w.dirty |= w.items.iter().any(|(id, _)| ids.contains(id));
    }

    /// Drop EVERY cached entry and the pending window (a folder change replaced the whole list, v0.5):
    /// the old folder's bytes go now, not at the next budget eviction. Ids never restart (`Playlist::
    /// replace` mints fresh ones), so this is about memory, not correctness. The window is marked dirty so
    /// the app's next `set_want` wakes the worker for the new ids; a decode still in flight for an old id
    /// lands in the cache as an out-of-window entry and is the first thing the budget evicts.
    pub fn clear(&self) {
        {
            let mut c = self.shared.cache.lock().unwrap();
            c.ready.clear();
            c.failed.clear();
            c.no_full.clear();
            c.fetched.clear();
        }
        let mut w = self.shared.want.lock().unwrap();
        w.items.clear();
        w.full_id = None;
        w.dirty = true;
    }

    /// The decoded entry for `id`, if ready. Cheap - clones an `Arc` + two floats, holds the lock only
    /// briefly.
    pub fn get(&self, id: ItemId) -> Option<Ready> {
        self.shared.cache.lock().unwrap().ready.get(&id).cloned()
    }

    /// T-313: whether `id` is a URL picture whose bytes are in and whose decode runs; until then the
    /// window says it is fetching. False again once its decode is published.
    pub fn fetched(&self, id: ItemId) -> bool {
        self.shared.cache.lock().unwrap().fetched.contains(&id)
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
    // the picture on screen never waits for the thumbnails (T-566)
    crate::share::never_waits();
    let mut seen: u64 = 0;
    loop {
        // Block until the wanted window changes (gen advances) or we are told to stop. ~0% idle here.
        let (gen, items, limits, full_id) = {
            let mut w = shared.want.lock().unwrap();
            while w.gen == seen && !w.stop {
                w = shared.cv.wait(w).unwrap();
            }
            if w.stop {
                return;
            }
            seen = w.gen;
            (w.gen, w.items.clone(), w.limits, w.full_id.take())
        };
        let want_ids: Vec<ItemId> = items.iter().map(|(id, _)| *id).collect();
        let center = want_ids.first().copied();

        // A full-size request is served first: one id, no fit scaling, replaces its fit copy in place.
        if let Some(fid) = full_id {
            if let Some((_, source)) = items.iter().find(|(id, _)| *id == fid) {
                let already_full = {
                    let mut c = shared.cache.lock().unwrap();
                    c.begin(fid);
                    c.ready
                        .get(&fid)
                        .is_some_and(|r| r.is_full && !r.other_colours(limits.reach))
                };
                if !already_full {
                    let kept = kept_source(&shared, fid);
                    let full_only = Limits {
                        fit: (0, 0),
                        max_dim: limits.max_dim,
                        scaled_jpeg: false,
                        strips: limits.strips,
                        reach: limits.reach,
                    };
                    let read = || mark_fetched(&shared, fid, &wake);
                    let (entry, _) = decode_entry(source, full_only, false, kept, &read);
                    publish(&shared, fid, entry, &want_ids, center);
                    wake();
                }
            }
        }

        // Decode the window nearest-first, bailing to re-read the instant a newer window arrives.
        for (i, (id, source)) in items.iter().enumerate() {
            {
                let w = shared.want.lock().unwrap();
                if w.stop || w.gen != gen {
                    break;
                }
            }
            shared.cache.lock().unwrap().begin(*id);
            // A full-size entry under a fit bound (decoded before the bound existed) shrinks to its fit copy
            // from the cached frame: a 6-8 ms scale, no re-decode. The frame just served for `full_id` is
            // left alone this pass so the app gets a frame to upload it; the fit copy stays a later pass's
            // job (the app keeps the full texture it uploaded, so nothing is lost on screen).
            if Some(*id) != full_id {
                let full = {
                    let c = shared.cache.lock().unwrap();
                    c.ready.get(id).cloned()
                };
                let full = full.filter(|r| !r.other_colours(limits.reach));
                if let Some(fit) = full.as_ref().and_then(|r| shrink_to_fit(r, limits)) {
                    publish(&shared, *id, Ok(fit), &want_ids, center);
                    // T-165: the app re-derives the read-ahead radius from the centre's size on a frame
                    wake();
                    continue;
                }
            }
            // Skip anything already decoded large enough for these limits, or already known-bad.
            {
                let c = shared.cache.lock().unwrap();
                if c.failed.contains_key(id)
                    || c.ready
                        .get(id)
                        .map(|r| limits.satisfied_by(r))
                        .unwrap_or(false)
                {
                    continue;
                }
            }
            // The center is published at full size first so the UI can upload it without waiting for
            // the scale step; its fit copy then replaces it (the UI keeps the full texture it already has).
            let kept = kept_source(&shared, *id);
            let read = || mark_fetched(&shared, *id, &wake);
            let (entry, fit_copy) = decode_entry(source, limits, i == 0, kept, &read);
            publish(&shared, *id, entry, &want_ids, center);
            wake();
            if let Some(fit) = fit_copy {
                publish(&shared, *id, Ok(fit), &want_ids, center);
                // T-165: without a frame the app keeps the radius it took from the full frame (1 at
                // 70 MB) until the next key, and the pictures past the next one wait for that key
                wake();
            }
        }
    }
}

/// T-313: `id`'s URL bytes are in, its decode starts: mark it and wake the window to say so.
fn mark_fetched(shared: &Shared, id: ItemId, wake: &impl Fn()) {
    shared.cache.lock().unwrap().fetched.insert(id);
    wake();
}

/// Decode `source` and size it for `limits`. Returns the entry to publish and, when `full_first` asked for
/// the full frame to go out first, the fit copy to publish right after it. Animated images are never
/// scaled (their frames stay as decoded, `is_full`). `on_read` runs once a URL's bytes were fetched,
/// before the decode (T-313); never for a file or for bytes kept from an earlier fetch.
fn decode_entry(
    source: &Source,
    limits: Limits,
    full_first: bool,
    kept: Option<Arc<[u8]>>,
    on_read: &dyn Fn(),
) -> (Result<Ready, DecodeError>, Option<Ready>) {
    let t_decode = std::time::Instant::now();
    // the list's turn (T-553) is put on last, so the room to fill is turned for the decode
    let turn = source.turn();
    let limits = if turn.swaps_axes() {
        Limits {
            fit: (limits.fit.1, limits.fit.0),
            ..limits
        }
    } else {
        limits
    };
    // One read: the decode and the colour profile (T-052) take the same bytes. A URL's bytes kept
    // from its first decode are read again from memory, never fetched again (T-297). A URL's body
    // moves into the kept copy before the decode (T-378): the read buffer is gone by then, so a body
    // near `[http] max_mb` is held once through the decode, not twice; `read` stays empty for it.
    let read: Vec<u8>;
    let kept_read = kept.is_some();
    let keep: Option<Arc<[u8]>> = match kept {
        Some(b) => {
            read = Vec::new();
            Some(b)
        }
        None => {
            let b = match source.read_bytes() {
                Ok(b) => b,
                Err(e) => return (Err(DecodeError::Io(e.to_string())), None),
            };
            if matches!(source.plain(), Source::Url { .. }) {
                on_read();
                read = Vec::new();
                Some(Arc::from(b))
            } else {
                read = b;
                None
            }
        }
    };
    let read_ms = if kept_read {
        0.0
    } else {
        t_decode.elapsed().as_secs_f32() * 1000.0
    };
    let bytes: &[u8] = keep.as_deref().unwrap_or(&read);
    // Guarded whole (T-468, auditer 10cf6630c9338730): the RAW walk, the scaled JPEG decode and
    // colour management read the file's bytes too, and a panic in any of them would end this
    // worker, after which no picture decodes again in the session.
    let (entry, fit_copy) = crate::decode::guarded(|| {
        let (entry, fit_copy) = decode_read(source.ext(), bytes, limits, full_first, t_decode);
        Ok((
            entry.map(|r| r.turned(turn)),
            fit_copy.map(|r| r.turned(turn)),
        ))
    })
    .unwrap_or_else(|e| (Err(e), None));
    let with = |mut r: Ready| {
        r.source = keep.clone();
        r.read_ms = read_ms;
        r
    };
    (entry.map(with), fit_copy.map(with))
}

/// The decode of [`decode_entry`] once its bytes are read.
fn decode_read(
    mut ext: Option<String>,
    bytes: &[u8],
    limits: Limits,
    full_first: bool,
    t_decode: std::time::Instant,
) -> (Result<Ready, DecodeError>, Option<Ready>) {
    #[cfg(test)]
    crate::decode::planted(bytes);
    // A RAW is its preview JPEG from here on (T-053, D-288): the scaled first paint, the turn and
    // colour management take it as any JPEG.
    let bytes: std::borrow::Cow<'_, [u8]> = match crate::raw::preview_jpeg(ext.as_deref(), bytes) {
        Some((jpeg, _)) => {
            ext = Some("jpg".into());
            jpeg.into()
        }
        None => bytes.into(),
    };
    if limits.scaled_jpeg && limits.fit != (0, 0) {
        // the scaled decode, or the full decode of the same bytes when it cannot help
        if let Some((img, full_dims)) = crate::jpeg_thumb::scaled_cover(&bytes, limits.fit) {
            let t_scale = std::time::Instant::now();
            let wanted = limits.wanted(full_dims.0, full_dims.1);
            let mut img = scale_to(&img, wanted.0, wanted.1);
            let scale_ms = t_scale.elapsed().as_secs_f32() * 1000.0;
            // the fit copy's pixels, not the file's: a conversion of a few MP
            let colour =
                crate::colour::manage_image(&mut img, ext.as_deref(), &bytes, limits.reach);
            let decode_ms = t_decode.elapsed().as_secs_f32() * 1000.0 - scale_ms;
            let entry = Ready {
                frames: Arc::new(Frames {
                    damage: crate::check::jpeg_damage(&bytes),
                    colour: Some(colour),
                    ..Frames::still(img)
                }),
                full_dims,
                is_full: false,
                decode_ms,
                read_ms: 0.0,
                scale_ms,
                source: None,
            };
            return (Ok(entry), None);
        }
    }
    let mut frames = match crate::decode::decode_bytes(ext.as_deref(), &bytes) {
        Ok(f) => f,
        Err(e) => return (Err(e), None),
    };
    // the full picture: every copy sized from it (the fit copy, a zoom's) is in sRGB already
    crate::colour::manage(&mut frames, ext.as_deref(), &bytes, limits.reach);
    sized_entry(frames, limits, full_first, t_decode)
}

/// A decoded image sized for `limits` (the rest of [`decode_entry`]).
fn sized_entry(
    frames: Frames,
    limits: Limits,
    full_first: bool,
    t_decode: std::time::Instant,
) -> (Result<Ready, DecodeError>, Option<Ready>) {
    let decode_ms = t_decode.elapsed().as_secs_f32() * 1000.0;
    let full_dims = frames
        .frames
        .first()
        .map(|f| (f.image.width, f.image.height))
        .unwrap_or((0, 0));
    let (w, h) = full_dims;
    let wanted = limits.wanted(w, h);
    let is_still = frames.frames.len() == 1;
    if !is_still || wanted == (w, h) {
        // Nothing to scale: the frame already fits (or is animated). "Full" as decoded.
        let entry = Ready {
            frames: Arc::new(frames),
            full_dims,
            is_full: true,
            decode_ms,
            read_ms: 0.0,
            scale_ms: 0.0,
            source: None,
        };
        return (Ok(entry), None);
    }
    let t_scale = std::time::Instant::now();
    let scaled = scale_to(&frames.frames[0].image, wanted.0, wanted.1);
    let scale_ms = t_scale.elapsed().as_secs_f32() * 1000.0;
    let clamped_only = limits.fit == (0, 0);
    let fit_entry = Ready {
        frames: Arc::new(Frames {
            damage: frames.damage.clone(),
            colour: frames.colour.clone(),
            ..Frames::still(scaled)
        }),
        full_dims,
        // With no fit bound the scaled copy IS the largest the GPU takes: that counts as full.
        is_full: clamped_only,
        decode_ms,
        read_ms: 0.0,
        scale_ms,
        source: None,
    };
    if full_first && !clamped_only && (w <= limits.max_dim || limits.max_dim == 0) {
        let full_entry = Ready {
            frames: Arc::new(frames),
            full_dims,
            is_full: true,
            decode_ms,
            read_ms: 0.0,
            scale_ms,
            source: None,
        };
        return (Ok(full_entry), Some(fit_entry));
    }
    (Ok(fit_entry), None)
}

/// The fit copy of a full-size still entry that `limits` wants smaller, scaled from the cached frame -
/// `None` when the entry already fits (or is animated, never scaled, or has no fit bound to meet).
fn shrink_to_fit(entry: &Ready, limits: Limits) -> Option<Ready> {
    if limits.fit == (0, 0) || !entry.is_full || entry.frames.frames.len() != 1 {
        return None;
    }
    let (w, h) = entry.cached_dims();
    let wanted = limits.wanted(w, h);
    if wanted == (w, h) {
        return None;
    }
    let t_scale = std::time::Instant::now();
    let scaled = scale_to(&entry.frames.frames[0].image, wanted.0, wanted.1);
    Some(Ready {
        frames: Arc::new(Frames {
            damage: entry.frames.damage.clone(),
            colour: entry.frames.colour.clone(),
            ..Frames::still(scaled)
        }),
        full_dims: entry.full_dims,
        is_full: false,
        decode_ms: entry.decode_ms,
        read_ms: entry.read_ms,
        scale_ms: t_scale.elapsed().as_secs_f32() * 1000.0,
        source: entry.source.clone(),
    })
}

/// The source bytes `id`'s cached entry kept (a URL's, T-297), for its next decode.
fn kept_source(shared: &Shared, id: ItemId) -> Option<Arc<[u8]>> {
    let c = shared.cache.lock().unwrap();
    c.ready.get(&id).and_then(|r| r.source.clone())
}

/// Insert a decode result for `id` and re-apply the budget; nothing of a file that changed meanwhile.
fn publish(
    shared: &Shared,
    id: ItemId,
    result: Result<Ready, DecodeError>,
    want_ids: &[ItemId],
    center: Option<ItemId>,
) {
    let landed = Landed {
        id,
        center: center == Some(id),
        ok: result.is_ok(),
        decode_ms: result.as_ref().map_or(0.0, |r| r.decode_ms),
    };
    {
        let mut c = shared.cache.lock().unwrap();
        if c.outdated && c.at_work == Some(id) {
            return;
        }
        c.fetched.remove(&id);
        match result {
            Ok(entry) => {
                c.failed.remove(&id);
                c.ready.insert(id, entry);
            }
            Err(e) => {
                if c.ready.contains_key(&id) {
                    c.no_full.insert(id);
                }
                c.failed.insert(id, e);
            }
        }
        let most = shared.cache_bytes.load(Ordering::Relaxed);
        evict_to_budget(&mut c, want_ids, center, most);
    }
    let hook = shared.on_landed.lock().unwrap().clone();
    if let Some(f) = hook {
        f(landed);
    }
}

/// Drop decoded images until the retained bytes fit `cap`: images OUTSIDE the window go first, then
/// full-size entries that are not the `center` (a zoomed-in copy the user has left behind), then the
/// farthest inside the window (by nearest-first position), never the `center`. Failed entries are pruned
/// to the window (cheap strings, bounded to what is on screen).
fn evict_to_budget(cache: &mut Cache, want_ids: &[ItemId], center: Option<ItemId>, cap: usize) {
    let mut total: usize = cache.ready.values().map(Ready::bytes).sum();
    if total > cap {
        // Rank by nearest-first position in the window; out-of-window ids get usize::MAX (evicted first).
        let rank = |id: &ItemId| want_ids.iter().position(|w| w == id).unwrap_or(usize::MAX);
        let mut ids: Vec<ItemId> = cache.ready.keys().copied().collect();
        ids.sort_by_key(|id| {
            let r = rank(id);
            let full_not_center = cache.ready.get(id).map(|e| e.is_full).unwrap_or(false)
                && Some(*id) != center
                && r != usize::MAX;
            (r == usize::MAX, full_not_center, r)
        });
        // Evict from the back (highest rank = out-of-window / farthest).
        while total > cap {
            match ids.pop() {
                Some(id) => {
                    if Some(id) == center {
                        continue;
                    }
                    if let Some(r) = cache.ready.remove(&id) {
                        total -= r.bytes();
                    }
                }
                None => break,
            }
        }
    }
    let win: HashSet<ItemId> = want_ids.iter().copied().collect();
    cache.failed.retain(|id, _| win.contains(id));
    cache.no_full.retain(|id| win.contains(id));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::poll_some;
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
            full_dims: (px as u32, 1),
            is_full: true,
            decode_ms: 0.0,
            read_ms: 0.0,
            scale_ms: 0.0,
            source: None,
        }
    }

    #[test]
    fn clear_drops_every_entry_and_dirties_the_window() {
        let p = Prefetcher::new(|| {}, 1 << 20);
        p.set_want(vec![(1, Source::File(PathBuf::from("/nope/a.png")))]);
        p.shared
            .cache
            .lock()
            .unwrap()
            .ready
            .insert(1, frames_of(100));
        assert!(p.get(1).is_some());
        p.clear();
        assert!(p.get(1).is_none());
        let w = p.shared.want.lock().unwrap();
        assert!(w.items.is_empty());
        assert!(w.dirty, "the next set_want must wake the worker");
        assert_eq!(w.full_id, None);
    }

    #[test]
    fn evict_drops_full_non_center_before_farther_fit_entries() {
        let mut c = Cache::default();
        // Window [1 (center), 2, 3]; 2 is a FULL copy, 3 a fit copy of the same size.
        c.ready.insert(1, frames_of(100));
        c.ready.insert(2, frames_of(100));
        let mut fit = frames_of(100);
        fit.is_full = false;
        c.ready.insert(3, fit);
        evict_to_budget(&mut c, &[1, 2, 3], Some(1), 250);
        assert!(c.ready.contains_key(&1), "center kept");
        assert!(
            !c.ready.contains_key(&2),
            "the full non-center copy goes first"
        );
        assert!(c.ready.contains_key(&3), "the farther fit copy stays");
    }

    /// T-468 (auditer 10cf6630c9338730): a panic in the per-item decode is that file's error,
    /// returned to the worker loop instead of unwinding through it; the next file decodes.
    #[test]
    fn a_decoder_panic_is_the_file_s_error() {
        let dir = std::env::temp_dir().join(format!("blik_prefetch_panic_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let planted = dir.join("planted.jpg");
        std::fs::write(&planted, crate::decode::PLANTED_PANIC).expect("write the planted file");
        let (entry, fit) = decode_entry(
            &Source::File(planted),
            Limits::default(),
            false,
            None,
            &|| {},
        );
        match entry {
            Err(DecodeError::Format(m)) => assert!(m.contains("crashed"), "{m}"),
            other => panic!("{:?}", other.map(|r| r.full_dims)),
        }
        assert!(fit.is_none());
        let png = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/colour-p3.png");
        let (entry, _) = decode_entry(&Source::File(png), Limits::default(), false, None, &|| {});
        assert!(entry.is_ok(), "the next file decodes");
        crate::testutil::remove_tree(&dir);
    }

    /// T-553: the list's turn comes after the file's own, on both of the viewer's paths, and the fit copy fills the
    /// room as it is seen.
    #[test]
    fn a_turned_picture_fills_its_room_as_it_is_seen() {
        use crate::edit::Orient;
        let dir = std::env::temp_dir().join(format!("blik_prefetch_turned_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        // 640 x 320 as stored, its left half red; the camera says a quarter turn: red on top, 320 x 640
        let img = DecodedImage {
            width: 640,
            height: 320,
            rgba: (0..640 * 320)
                .flat_map(|i| {
                    if i % 640 < 320 {
                        [255, 0, 0, 255]
                    } else {
                        [0, 0, 255, 255]
                    }
                })
                .collect(),
        };
        let settings = crate::encode::Settings {
            quality: 95,
            avif_speed: 10,
            webp_lossless: false,
        };
        let jpeg = crate::encode::encode(&img, crate::encode::Format::Jpeg, settings, None);
        let mut bytes = jpeg.unwrap().bytes;
        bytes.splice(2..2, crate::raw::orientation_app1(6));
        let path = dir.join("a.jpg");
        std::fs::write(&path, bytes).unwrap();
        let turn = Orient {
            flip: true,
            quarters: 1,
        };
        for scaled_jpeg in [true, false] {
            let limits = Limits {
                fit: (160, 1000),
                max_dim: 4096,
                scaled_jpeg,
                ..Limits::default()
            };
            let src = Source::File(path.clone()).turned(turn);
            let (entry, _) = decode_entry(&src, limits, false, None, &|| {});
            let r = entry.unwrap();
            assert_eq!(
                r.full_dims,
                (640, 320),
                "upright 320 x 640, then a quarter turn"
            );
            assert_eq!(r.cached_dims(), (160, 80), "scaled {scaled_jpeg}");
            // red on top, mirrored, turned right: red at the right
            let at = |x: usize| r.frames.frames[0].image.rgba[(40 * 160 + x) * 4];
            assert!(at(10) < 40 && at(150) > 200, "{} {}", at(10), at(150));
        }
        crate::testutil::remove_tree(&dir);
    }

    /// The viewer's decode brings a Display P3 picture to sRGB on both of its paths: the full
    /// decode (a PNG fixture) and the scaled JPEG fit copy (T-052, D-285).
    #[test]
    fn a_wide_window_decodes_only_the_wide_pictures_again() {
        use crate::colour::Colour;
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata");
        let limits = |wide| Limits {
            reach: Reach { wide, hdr: wide },
            ..Limits::default()
        };
        let p3 = Source::File(dir.join("colour-p3.png"));
        let (srgb, _) = decode_entry(&p3, limits(false), false, None, &|| {});
        let srgb = srgb.unwrap();
        assert!(srgb.space() == Space::Srgb && limits(false).satisfied_by(&srgb));
        assert!(
            !limits(true).satisfied_by(&srgb),
            "decoded again for a wide window"
        );
        let (wide, _) = decode_entry(&p3, limits(true), false, None, &|| {});
        let wide = wide.unwrap();
        assert!(wide.space() == Space::Wide && limits(true).satisfied_by(&wide));
        assert!(
            !limits(false).satisfied_by(&wide),
            "and again for a plain one"
        );
        let mut plain = srgb.clone();
        for c in [
            Colour::NoProfile,
            Colour::Srgb("sRGB".into()),
            Colour::Converted("grey".into()),
        ] {
            plain.frames = Arc::new(Frames {
                colour: Some(c),
                ..Frames::still(srgb.frames.frames[0].image.clone())
            });
            assert!(limits(true).satisfied_by(&plain) && limits(false).satisfied_by(&plain));
        }
        // the switch wakes the worker's next window, once
        let pf = Prefetcher::new(|| {}, usize::MAX);
        assert!(pf.set_limits(limits(true)));
        assert!(!pf.set_limits(limits(true)));
    }

    #[test]
    fn the_viewer_shows_a_p3_picture_in_srgb() {
        use crate::colour::Colour;
        // S13's lcms2 reference for P3 (200, 100, 0)
        let near = |px: &[u8], tolerance: u8| {
            px.iter()
                .zip([215u8, 93, 0])
                .all(|(a, b)| a.abs_diff(b) <= tolerance)
        };
        let png = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/colour-p3.png");
        let (entry, _) = decode_entry(&Source::File(png), Limits::default(), false, None, &|| {});
        let entry = entry.unwrap();
        assert!(
            matches!(entry.frames.colour, Some(Colour::Clipped(_))),
            "{:?}",
            entry.frames.colour
        );
        let px = &entry.frames.frames[0].image.rgba[..3];
        assert!(near(px, 1), "{px:?}");

        let img = DecodedImage {
            width: 256,
            height: 256,
            rgba: [200u8, 100, 0, 255].repeat(256 * 256),
        };
        let meta = crate::encode::Meta {
            icc: Some(moxcms::ColorProfile::new_display_p3().encode().unwrap()),
            ..Default::default()
        };
        let s = crate::encode::Settings {
            quality: 98,
            avif_speed: 10,
            webp_lossless: false,
        };
        let jpg = std::env::temp_dir().join(format!("blik_colour_{}.jpg", std::process::id()));
        let bytes =
            crate::encode::encode(&img, crate::encode::Format::Jpeg, s, Some(&meta)).unwrap();
        std::fs::write(&jpg, bytes.bytes).unwrap();
        let fit = Limits {
            fit: (64, 64),
            max_dim: 8192,
            scaled_jpeg: true,
            strips: false,
            reach: Reach::default(),
        };
        let (entry, _) = decode_entry(&Source::File(jpg.clone()), fit, false, None, &|| {});
        std::fs::remove_file(&jpg).ok();
        let entry = entry.unwrap();
        assert!(!entry.is_full, "the scaled fit copy");
        assert!(
            matches!(entry.frames.colour, Some(Colour::Clipped(_))),
            "{:?}",
            entry.frames.colour
        );
        let px = &entry.frames.frames[0].image.rgba[..3];
        assert!(near(px, 3), "{px:?}");
    }

    #[test]
    fn limits_wanted_and_satisfied() {
        let fit = Limits {
            fit: (3440, 1416),
            max_dim: 8192,
            scaled_jpeg: false,
            strips: false,
            reach: Reach::default(),
        };
        assert_eq!(fit.wanted(4592, 3448), (1886, 1416));
        assert_eq!(fit.wanted(1000, 800), (1000, 800), "never enlarged");
        let clamp = Limits {
            fit: (0, 0),
            max_dim: 8192,
            scaled_jpeg: false,
            strips: false,
            reach: Reach::default(),
        };
        assert_eq!(clamp.wanted(1342, 11035), (996, 8192));
        assert_eq!(Limits::default().wanted(1342, 11035), (1342, 11035));
        // A fit copy satisfies equal-or-smaller limits, not a larger region; a full entry always does.
        let mut entry = frames_of(1886 * 1416 * 4);
        entry.frames = Arc::new(Frames::still(DecodedImage {
            width: 1886,
            height: 1416,
            rgba: vec![0u8; 1886 * 1416 * 4],
        }));
        entry.full_dims = (4592, 3448);
        entry.is_full = false;
        assert!(fit.satisfied_by(&entry));
        assert!(Limits {
            fit: (1920, 1080),
            max_dim: 8192,
            scaled_jpeg: false,
            strips: false,
            reach: Reach::default(),
        }
        .satisfied_by(&entry));
        assert!(!Limits {
            fit: (3840, 2160),
            max_dim: 8192,
            scaled_jpeg: false,
            strips: false,
            reach: Reach::default(),
        }
        .satisfied_by(&entry));
        entry.is_full = true;
        assert!(Limits {
            fit: (3840, 2160),
            max_dim: 8192,
            scaled_jpeg: false,
            strips: false,
            reach: Reach::default(),
        }
        .satisfied_by(&entry));
    }

    #[test]
    fn every_landed_decode_reaches_the_hook_with_the_centre_marked() {
        let pf = Prefetcher::new(|| {}, 1 << 20);
        let got: Arc<Mutex<Vec<Landed>>> = Arc::default();
        let sink = Arc::clone(&got);
        pf.set_on_landed(move |l| sink.lock().unwrap().push(l));
        let src = |n: u64| (n, Source::File(PathBuf::from(format!("no_such_{n}.png"))));
        pf.set_want(vec![src(1), src(2)]);
        let end = std::time::Instant::now() + crate::testutil::PATIENCE;
        while got.lock().unwrap().len() < 2 && std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let got = got.lock().unwrap();
        assert_eq!(got.len(), 2, "one call per landed decode: {got:?}");
        assert!(got.iter().all(|l| !l.ok), "missing files land as failures");
        assert_eq!(
            got.iter().map(|l| (l.id, l.center)).collect::<Vec<_>>(),
            vec![(1, true), (2, false)],
            "the centre first, the read-ahead after it"
        );
    }

    #[test]
    fn set_limits_dirties_when_a_fit_bound_appears_or_grows() {
        let pf = Prefetcher::new(|| {}, 1 << 20);
        let src = |n: u64| (n, Source::File(PathBuf::from(format!("no_such_{n}.png"))));
        pf.set_want(vec![src(1)]);
        let g = pf.generation();
        assert!(pf.set_limits(Limits {
            fit: (1920, 1080),
            max_dim: 8192,
            scaled_jpeg: false,
            strips: false,
            reach: Reach::default(),
        }));
        pf.set_want(vec![src(1)]);
        assert_eq!(
            pf.generation(),
            g + 1,
            "a fit bound appearing dirties the window: full entries decoded before it get shrunk"
        );
        assert!(!pf.set_limits(Limits {
            fit: (1280, 720),
            max_dim: 8192,
            scaled_jpeg: false,
            strips: false,
            reach: Reach::default(),
        }));
        pf.set_want(vec![src(1)]);
        assert_eq!(pf.generation(), g + 1, "shrinking never wakes");
        assert!(pf.set_limits(Limits {
            fit: (3440, 1416),
            max_dim: 8192,
            scaled_jpeg: false,
            strips: false,
            reach: Reach::default(),
        }));
        pf.set_want(vec![src(1)]);
        assert_eq!(
            pf.generation(),
            g + 2,
            "a grown fit bound dirties the window once"
        );
        pf.set_want(vec![src(1)]);
        assert_eq!(pf.generation(), g + 2, "an unchanged window never wakes");
    }

    #[test]
    fn shrink_to_fit_scales_full_entries_from_the_cached_frame() {
        let fit = Limits {
            fit: (3440, 1416),
            max_dim: 8192,
            scaled_jpeg: false,
            strips: false,
            reach: Reach::default(),
        };
        let mut full = frames_of(4);
        full.frames = Arc::new(Frames::still(DecodedImage {
            width: 4592,
            height: 3448,
            rgba: vec![0u8; 4592 * 3448 * 4],
        }));
        full.full_dims = (4592, 3448);
        let fit_copy = shrink_to_fit(&full, fit).expect("a full 16 MP entry shrinks");
        assert_eq!(fit_copy.cached_dims(), (1886, 1416));
        assert_eq!(fit_copy.full_dims, (4592, 3448));
        assert!(!fit_copy.is_full);
        assert!(
            shrink_to_fit(&fit_copy, fit).is_none(),
            "a fit copy is left alone"
        );
        assert!(
            shrink_to_fit(&full, Limits::default()).is_none(),
            "no fit bound: full entries stay"
        );
        let small = frames_of(100 * 4);
        assert!(
            shrink_to_fit(&small, fit).is_none(),
            "an entry already inside the bound is not touched"
        );
    }

    /// On the shared state itself: the old version went through a live Prefetcher, whose worker can
    /// take the request between the two calls (then a re-issue is right) - it failed once in a
    /// `make test` run on 2026-10-07 and passed on every rerun.
    #[test]
    fn want_full_bumps_once_per_pending_request() {
        let mut w = Want::default();
        assert!(request_full(&mut w, 1));
        assert_eq!((w.gen, w.full_id), (1, Some(1)));
        assert!(
            !request_full(&mut w, 1),
            "a pending request is not re-issued"
        );
        assert_eq!(w.gen, 1);
        w.full_id.take(); // the worker took it
        assert!(
            request_full(&mut w, 1),
            "a taken request can be asked again"
        );
        assert_eq!(w.gen, 2);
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

    /// T-165: the centre goes out full size first, then as its fit copy; each publish wakes the app, so
    /// it sees the fit copy (and re-derives the read-ahead radius from it) without waiting for input.
    #[test]
    fn the_centres_fit_copy_wakes_the_app() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&wakes);
        let pf = Prefetcher::new(
            move || {
                counter.fetch_add(1, Ordering::SeqCst);
            },
            1 << 20,
        );
        pf.set_limits(Limits {
            fit: (8, 6),
            max_dim: 8192,
            scaled_jpeg: false,
            strips: false,
            reach: Reach::default(),
        });
        let png = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/jxl-deep.png");
        pf.set_want(vec![(1, Source::File(png))]);
        let fit = poll_some(|| pf.get(1).filter(|r| !r.is_full));
        assert_eq!(
            fit.map(|r| (
                r.frames.frames[0].image.width,
                r.frames.frames[0].image.height
            )),
            Some((8, 6)),
            "the fit copy replaces the full frame"
        );
        assert!(
            poll_some(|| (wakes.load(Ordering::SeqCst) >= 2).then_some(())).is_some(),
            "one wake for the full frame, one for its fit copy: {}",
            wakes.load(Ordering::SeqCst)
        );
    }

    /// T-297: one URL picture decoded at a fit size, again after the window grew, then at full size
    /// (a zoom) is fetched once; before, each decode was a GET of its own.
    #[cfg(feature = "http")]
    #[test]
    fn a_url_picture_is_fetched_once_for_its_refit_and_full_decode() {
        use std::io::{BufRead, BufReader, Write};
        use std::sync::atomic::{AtomicUsize, Ordering};
        let jpg = std::fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/cc0-camera-01.jpg"),
        )
        .unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let gets = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&gets);
        // the server outlives the test's asserts; it ends with the test process
        std::thread::spawn(move || {
            for conn in listener.incoming() {
                let mut conn = conn.unwrap();
                let mut reader = BufReader::new(conn.try_clone().unwrap());
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                }
                counted.fetch_add(1, Ordering::SeqCst);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    jpg.len()
                );
                conn.write_all(head.as_bytes()).unwrap();
                conn.write_all(&jpg).unwrap();
            }
        });
        let url = format!("http://127.0.0.1:{port}/cc0-camera-01.jpg");
        let src = Source::from_arg(&url, &Default::default());
        let pf = Prefetcher::new(|| {}, 256 << 20);
        let limits = |fit| Limits {
            fit,
            max_dim: 8192,
            scaled_jpeg: true,
            strips: false,
            reach: Reach::default(),
        };
        pf.set_limits(limits((8, 6)));
        pf.set_want(vec![(1, src.clone())]);
        let small = poll_some(|| pf.get(1)).expect("the fit decode lands");
        assert!(!small.is_full);
        assert!(small.source.is_some(), "a URL's bytes stay with its entry");
        // the window grows: the app's set_want after a dirty set_limits re-fits the centre
        assert!(pf.set_limits(limits((64, 48))));
        pf.set_want(vec![(1, src)]);
        let grown = poll_some(|| {
            pf.get(1)
                .filter(|r| r.cached_dims().0 > small.cached_dims().0)
        })
        .expect("the refit lands");
        assert!(!grown.is_full);
        pf.want_full(1);
        let full = poll_some(|| pf.get(1).filter(|r| r.is_full)).expect("the full decode lands");
        assert_eq!(full.cached_dims(), full.full_dims);
        assert_eq!(gets.load(Ordering::SeqCst), 1, "one GET for three decodes");
    }

    /// T-313: a URL picture is marked fetched (with a wake) once its bytes are in and before its decode
    /// lands, so the window can say "decoding" instead of "fetching"; the mark goes with the publish,
    /// and a refit from the kept bytes sets it never again. A file is never marked.
    #[cfg(feature = "http")]
    #[test]
    fn a_url_picture_is_marked_fetched_between_its_bytes_and_its_decode() {
        use std::io::{BufRead, BufReader, Write};
        use std::sync::OnceLock;
        let jpg = std::fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/cc0-camera-01.jpg"),
        )
        .unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        // the server outlives the test's asserts; it ends with the test process
        std::thread::spawn(move || {
            for conn in listener.incoming() {
                let mut conn = conn.unwrap();
                let mut reader = BufReader::new(conn.try_clone().unwrap());
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                }
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    jpg.len()
                );
                conn.write_all(head.as_bytes()).unwrap();
                conn.write_all(&jpg).unwrap();
            }
        });
        // each wake records (marked fetched, decoded) for id 1 as the worker sees them at that wake
        let shared: Arc<OnceLock<Arc<Shared>>> = Arc::new(OnceLock::new());
        let seen: Arc<Mutex<Vec<(bool, bool)>>> = Arc::new(Mutex::new(Vec::new()));
        let (sh, sn) = (Arc::clone(&shared), Arc::clone(&seen));
        let pf = Prefetcher::new(
            move || {
                if let Some(s) = sh.get() {
                    let c = s.cache.lock().unwrap();
                    let state = (c.fetched.contains(&1), c.ready.contains_key(&1));
                    sn.lock().unwrap().push(state);
                }
            },
            256 << 20,
        );
        shared.set(Arc::clone(&pf.shared)).ok().unwrap();
        let limits = |fit| Limits {
            fit,
            max_dim: 8192,
            scaled_jpeg: true,
            strips: false,
            reach: Reach::default(),
        };
        let url = format!("http://127.0.0.1:{port}/cc0-camera-01.jpg");
        let src = Source::from_arg(&url, &Default::default());
        assert!(!pf.fetched(1), "nothing fetched before the want");
        pf.set_limits(limits((8, 6)));
        pf.set_want(vec![(1, src.clone())]);
        let small = poll_some(|| pf.get(1)).expect("the fit decode lands");
        assert!(!pf.fetched(1), "the mark goes with the publish");
        let first = seen.lock().unwrap().clone();
        assert_eq!(
            first.first(),
            Some(&(true, false)),
            "the first wake: bytes in, not decoded yet: {first:?}"
        );
        // a refit decodes the kept bytes: no fetch, no mark
        assert!(pf.set_limits(limits((64, 48))));
        pf.set_want(vec![(1, src)]);
        poll_some(|| {
            pf.get(1)
                .filter(|r| r.cached_dims().0 > small.cached_dims().0)
        })
        .expect("the refit lands");
        let all = seen.lock().unwrap().clone();
        assert_eq!(
            all.iter().filter(|(f, _)| *f).count(),
            1,
            "one fetched wake for one GET: {all:?}"
        );
        // a file is never marked
        let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/cc0-camera-01.jpg");
        pf.set_want(vec![(2, Source::File(file))]);
        poll_some(|| pf.get(2)).expect("the file decode lands");
        assert!(!pf.fetched(2));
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

    /// T-624: u right after a turn. The decode of the turned file was at work, its result came after the file was put back,
    /// and the screen stayed turned. The picture on screen comes twice, whole and then fitted: neither may stay.
    #[test]
    fn what_was_forgotten_while_it_was_decoded_does_not_come_back() {
        let d = crate::testutil::Scratch::new("prefetch", "outdated");
        let file = d.join("a.png");
        let grey = |file: &std::path::Path, shade: u8| {
            let px = image::Rgba([shade, shade, shade, 255]);
            image::RgbaImage::from_pixel(64, 48, px).save(file).unwrap();
        };
        grey(&file, 20);
        let pf = Arc::new(Prefetcher::new(|| {}, 1 << 20));
        pf.set_limits(Limits {
            fit: (16, 12),
            max_dim: 8192,
            ..Limits::default()
        });
        // between the two results, on the worker itself: the file changes, and the window says so
        let (landed, first) = std::sync::mpsc::channel();
        let (again, rewritten) = (Arc::downgrade(&pf), file.clone());
        let once = std::sync::Once::new();
        pf.set_on_landed(move |_| {
            let Some(pf) = again.upgrade() else { return };
            let shade = pf.get(1).map(|r| r.frames.frames[0].image.rgba[0]);
            once.call_once(|| {
                grey(&rewritten, 200);
                pf.forget(1);
            });
            crate::besteffort::send(&landed, shade);
        });
        let want = vec![(1, Source::File(file.clone())), (2, Source::File(file))];
        pf.set_want(want.clone());
        assert_eq!(first.recv().unwrap(), Some(20));
        // the second picture of the window is there: the worker is done with the first
        poll_some(|| pf.get(2)).expect("the second lands");
        assert!(pf.get(1).is_none(), "the old picture came back");
        pf.set_want(want);
        let now = poll_some(|| pf.get(1)).expect("it is decoded again");
        assert_eq!(now.frames.frames[0].image.rgba[0], 200);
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

    /// T-085: with `strips`, a tall strip is kept at the window's width (T-115: at its full height, past
    /// max_dim too), not as the fit sliver; other pictures and the strips-off limits keep the fit copy.
    #[test]
    fn strips_are_kept_at_the_window_width() {
        let on = Limits {
            fit: (3440, 1416),
            max_dim: 8192,
            scaled_jpeg: false,
            strips: true,
            reach: Reach::default(),
        };
        assert_eq!(
            on.wanted(1600, 6160),
            (1600, 6160),
            "under the limits: full size"
        );
        assert_eq!(
            on.wanted(1600, 12360),
            (1600, 12360),
            "past max_dim: full height, drawn in tiles"
        );
        let narrow = Limits {
            fit: (800, 600),
            ..on
        };
        assert_eq!(
            narrow.wanted(1600, 32000),
            (800, 16000),
            "the window's width"
        );
        // the full-size request (zoomed past the fit copy) keeps a strip whole, not clamped to max_dim
        let full_only = Limits { fit: (0, 0), ..on };
        assert_eq!(full_only.wanted(1600, 32000), (1600, 32000));
        assert_eq!(
            full_only.wanted(9000, 40000),
            (8192, 36409),
            "width within max_dim"
        );
        assert_eq!(
            full_only.wanted(4864, 3648),
            crate::fit_dims(4864, 3648, 8192, 8192)
        );
        assert_eq!(
            on.wanted(4864, 3648),
            crate::fit_dims(4864, 3648, 3440, 1416)
        );
        let off = Limits {
            strips: false,
            reach: Reach::default(),
            ..on
        };
        assert_eq!(
            off.wanted(1600, 6160),
            crate::fit_dims(1600, 6160, 3440, 1416)
        );
    }

    /// T-566: a picture shown from a smaller decode and refused at full size was decoded again on every frame.
    #[test]
    fn a_refused_full_decode_is_not_asked_for_again() {
        let pf = Prefetcher::new(|| {}, 1 << 20);
        {
            let mut c = pf.shared.cache.lock().unwrap();
            let mut small = frames_of(100);
            small.is_full = false;
            c.ready.insert(1, small);
        }
        let full = Err(DecodeError::Format("over the limit".into()));
        publish(&pf.shared, 1, full, &[1], Some(1));
        let before = pf.shared.want.lock().unwrap().gen;
        pf.want_full(1);
        assert_eq!(pf.shared.want.lock().unwrap().gen, before);
        pf.forget(1);
        pf.want_full(1);
        assert_ne!(pf.shared.want.lock().unwrap().gen, before);
    }
}
