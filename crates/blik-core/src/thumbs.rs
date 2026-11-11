//! Background thumbnail worker-POOL for the grid overview (DESIGN.md section 5, "Grid"; v0.3 G2).
//!
//! The viewer's [`Prefetcher`](crate::Prefetcher) is a SINGLE worker decoding a handful of full-size images
//! around the cursor. The grid is different: it shows hundreds of small thumbnails at once and scrolls a
//! 150k-image folder, so it needs PARALLEL decode throughput. This is a pool of N worker threads sharing one
//! work queue.
//!
//! Model (mirrors the prefetch patterns: id-keyed cache, byte-budget eviction, reactive wake, ~0% idle):
//! - The UI computes the visible-plus-read-ahead window each frame and calls [`Thumbnailer::set_want`] with
//!   the `(ItemId, Source)` list in priority order (nearest the viewport first).
//! - The cache is keyed by STABLE `ItemId`, never a grid position: a cull removal shifts every later cell but
//!   never mis-keys a decoded thumb.
//! - `set_want` refills the work queue and wakes the pool ONLY when the id-window actually changed. An
//!   unchanged window touches nothing and wakes no one, so a still grid holds ~0% idle CPU (the D-010 bet; the
//!   S1 grid spike measured idle/occluded 0.0%). Workers BLOCK on a condvar when the queue drains.
//! - CANCELLATION: a worker skips any popped id no longer in the wanted window (the viewport scrolled past it
//!   before its decode began), bounding wasted decodes on a fast scroll (the S1 pattern).
//! - Memory is bounded by a decoded-byte budget: thumbs OUTSIDE the window are evicted first, then the
//!   farthest inside it, never the center. This is the CPU-side RSS bound the S1 spike deliberately omitted
//!   (its thumb cache was unbounded throwaway); the GPU-texture bound lives in the front-end (visible-window
//!   load/unload).
//! - The UI reads a decoded thumb with [`Thumbnailer::get`] each frame - a brief lock, never a blocking
//!   decode on the UI thread. A landed decode calls `wake` (a repaint).

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

use crate::decode::DecodeError;
use crate::jpeg_thumb::Served;
use crate::playlist::ItemId;
use crate::source::Source;
use crate::{downscale_to_fit, DecodedImage};

/// A video's grid frame (T-124, D-186): the front-end that plays videos makes it (blik: libmpv in
/// software); the pool never reads a video's bytes itself.
pub type VideoFrameFn =
    Arc<dyn Fn(&std::path::Path) -> Result<DecodedImage, DecodeError> + Send + Sync>;

/// Longest side of a decoded thumbnail, in pixels (aspect preserved). A 256px RGBA thumb is ~256 KiB.
const THUMB_PX: u32 = 256;

/// Cap on retained decoded thumbnail bytes. ~256 KiB per thumb, so this keeps roughly a thousand warm - far
/// more than any visible window plus read-ahead, small enough to stay flat on a full-folder scroll.
const THUMB_BYTES_CAP: usize = 256 * 1024 * 1024;

/// The window the UI wants decoded. `queue` is the pending work in priority order (nearest first); `wanted`
/// is the same ids as a membership set (O(1) cancellation check); `order` is the ids in priority order for
/// eviction ranking (`order[0]` is the center, never evicted). `dirty` is set by [`Thumbnailer::forget`] for
/// an id inside the window, so the NEXT `set_want` refills the queue even when the ids are unchanged. `stop`
/// ends every worker.
///
/// `in_flight` is the ids a worker is decoding right now. `set_want` refills the queue with the whole
/// window on every scroll step, so without it a second worker would decode an id the first is still on -
/// on a fast scroll over slow files several workers piled onto the same photo (2411 decodes for 2000
/// images on the T-050 sandbox). `stale` is an in-flight id that [`Thumbnailer::forget`] dropped: its
/// result is thrown away when it lands, and the window is marked dirty so it is decoded again.
///
/// Lock order: `want` before `cache`, never the other way.
#[derive(Default)]
struct Want {
    queue: VecDeque<(ItemId, Source)>,
    wanted: HashSet<ItemId>,
    order: Vec<ItemId>,
    in_flight: HashSet<ItemId>,
    stale: HashSet<ItemId>,
    dirty: bool,
    stop: bool,
}

#[derive(Default)]
struct Cache {
    ready: HashMap<ItemId, Arc<DecodedImage>>,
    failed: HashMap<ItemId, DecodeError>,
}

struct Shared {
    want: Mutex<Want>,
    cache: Mutex<Cache>,
    cv: Condvar,
    /// Total thumbnails successfully decoded over the pool's life (observability; drives the headless bench).
    decoded: AtomicUsize,
    /// Where the workers' time went (`--selftest-thumbs`' pool line, T-050).
    stats: Stats,
    /// Read and write the freedesktop disk cache (`[perf] thumb_cache`, T-015).
    disk_cache: bool,
    /// Who makes a video's frame (set once by [`Thumbnailer::set_video`]); without one a video fails
    /// at once.
    video: std::sync::OnceLock<VideoFrameFn>,
}

/// Running totals over the pool's life: time in the file read and in the decode, and which source
/// made each thumbnail.
#[derive(Default)]
struct Stats {
    read_ns: AtomicU64,
    decode_ns: AtomicU64,
    preview: AtomicUsize,
    scaled: AtomicUsize,
    full: AtomicUsize,
    failed: AtomicUsize,
    /// Queue entries skipped because another worker was decoding that id already.
    in_flight: AtomicUsize,
    /// The disk cache: time in lookups that hit, lookups that missed and stores; their counts.
    cache_hit_ns: AtomicU64,
    cache_miss_ns: AtomicU64,
    cache_store_ns: AtomicU64,
    cache_hits: AtomicUsize,
    cache_misses: AtomicUsize,
    cache_stored: AtomicUsize,
    cache_errors: AtomicUsize,
}

/// A snapshot of [`Stats`] (`Thumbnailer::stats`): milliseconds summed over every worker.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PoolStats {
    pub read_ms: f64,
    pub decode_ms: f64,
    pub preview: usize,
    pub scaled: usize,
    pub full: usize,
    pub failed: usize,
    pub in_flight: usize,
    pub cache_hit_ms: f64,
    pub cache_miss_ms: f64,
    pub cache_store_ms: f64,
    pub cache_hits: usize,
    pub cache_misses: usize,
    pub cache_stored: usize,
    pub cache_errors: usize,
}

/// A handle to the background thumbnail worker-pool. Dropping it stops and joins every worker.
pub struct Thumbnailer {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
}

impl Thumbnailer {
    /// Spawn the worker pool with `workers` decode threads (clamped to at least 1). The width is a deliberate
    /// tunable, not `available_parallelism`: each worker holds a full-size decode, so a wide pool on a folder
    /// of very large images can hold gigabytes of transient buffers. The caller passes the configured value
    /// (`[perf] thumb_workers`, default `config::DEFAULT_THUMB_WORKERS`). `wake` is called after each thumb
    /// lands - a front-end passes a repaint request. `disk_cache` reads and writes the freedesktop cache
    /// (`[perf] thumb_cache`, T-015). The window is empty until the first [`set_want`](Self::set_want).
    pub fn new(wake: impl Fn() + Send + Clone + 'static, workers: usize, disk_cache: bool) -> Self {
        let shared = Arc::new(Shared {
            want: Mutex::new(Want::default()),
            cache: Mutex::new(Cache::default()),
            cv: Condvar::new(),
            decoded: AtomicUsize::new(0),
            stats: Stats::default(),
            disk_cache,
            video: std::sync::OnceLock::new(),
        });
        let n = workers.max(1);
        let mut workers = Vec::with_capacity(n);
        for i in 0..n {
            let worker_shared = Arc::clone(&shared);
            let worker_wake = wake.clone();
            let handle = std::thread::Builder::new()
                .name(format!("blik-thumb-{i}"))
                .spawn(move || worker_loop(worker_shared, worker_wake))
                .expect("spawn blik-thumb thread");
            workers.push(handle);
        }
        Thumbnailer { shared, workers }
    }

    /// Videos get their grid frame from `f` (T-124, D-186). Set once, before the first video is
    /// wanted; a second call is ignored.
    pub fn set_video(&self, f: VideoFrameFn) {
        #[expect(
            let_underscore_drop,
            reason = "set once: a second call keeps the first function"
        )]
        let _ = self.shared.video.set(f);
    }

    /// Set the desired thumbnail window (priority order; `items[0]` is the center, never evicted). Refills
    /// the work queue and wakes the pool ONLY when the id-window changed - an unchanged window is a no-op, so
    /// a still grid holds idle CPU at ~0.
    pub fn set_want(&self, items: Vec<(ItemId, Source)>) {
        let ids: Vec<ItemId> = items.iter().map(|(id, _)| *id).collect();
        let mut w = self.shared.want.lock().unwrap();
        if !w.dirty && w.order == ids {
            return; // window unchanged: do not touch the queue, do not wake - this is the anti-spin gate
        }
        w.dirty = false;
        w.wanted = ids.iter().copied().collect();
        w.order = ids;
        w.queue.clear();
        w.queue.extend(items);
        drop(w);
        self.shared.cv.notify_all();
    }

    /// Drop any decoded OR failed thumbnail for `id` (its file changed identity: an undo restored it, a path
    /// changed). Marks the window dirty if the id is in it, so the grid's next per-frame `set_want` refills
    /// the queue and a worker re-decodes it - no extra wakeup of its own.
    pub fn forget(&self, id: ItemId) {
        let mut w = self.shared.want.lock().unwrap();
        if w.in_flight.contains(&id) {
            w.stale.insert(id);
        }
        if w.wanted.contains(&id) {
            w.dirty = true;
        }
        let mut c = self.shared.cache.lock().unwrap();
        c.ready.remove(&id);
        c.failed.remove(&id);
    }

    /// Drop EVERY cached thumbnail and the pending window (a folder change replaced the whole list,
    /// v0.5). Ids never restart, so this frees memory rather than fixing aliasing; the window is marked
    /// dirty so the grid's next per-frame `set_want` refills the queue for the new ids.
    pub fn clear(&self) {
        {
            let mut c = self.shared.cache.lock().unwrap();
            c.ready.clear();
            c.failed.clear();
        }
        let mut w = self.shared.want.lock().unwrap();
        w.queue.clear();
        w.wanted.clear();
        w.order.clear();
        w.dirty = true;
    }

    /// The decoded thumbnail for `id`, if ready. Cheap - clones an `Arc`, holds the lock only briefly.
    pub fn get(&self, id: ItemId) -> Option<Arc<DecodedImage>> {
        self.shared.cache.lock().unwrap().ready.get(&id).cloned()
    }

    /// A decode error recorded for `id`, if the file failed (so the UI can mark the cell and not spin).
    pub fn error(&self, id: ItemId) -> Option<String> {
        self.shared
            .cache
            .lock()
            .unwrap()
            .failed
            .get(&id)
            .map(|e| e.to_string())
    }

    /// Total thumbnails successfully decoded over this pool's life (observability / bench).
    pub fn decoded_count(&self) -> usize {
        self.shared.decoded.load(Ordering::Relaxed)
    }

    /// Where the workers' time went so far, and which source made each thumbnail (bench).
    pub fn stats(&self) -> PoolStats {
        let s = &self.shared.stats;
        let ms = |a: &AtomicU64| a.load(Ordering::Relaxed) as f64 / 1e6;
        let n = |a: &AtomicUsize| a.load(Ordering::Relaxed);
        PoolStats {
            read_ms: ms(&s.read_ns),
            decode_ms: ms(&s.decode_ns),
            preview: n(&s.preview),
            scaled: n(&s.scaled),
            full: n(&s.full),
            failed: n(&s.failed),
            in_flight: n(&s.in_flight),
            cache_hit_ms: ms(&s.cache_hit_ns),
            cache_miss_ms: ms(&s.cache_miss_ns),
            cache_store_ms: ms(&s.cache_store_ns),
            cache_hits: n(&s.cache_hits),
            cache_misses: n(&s.cache_misses),
            cache_stored: n(&s.cache_stored),
            cache_errors: n(&s.cache_errors),
        }
    }

    /// Bytes of decoded thumbnails currently retained (the byte-budget-capped cache; NOT the in-flight
    /// full-size decode buffers, which dominate RSS on very large source images).
    pub fn cache_bytes(&self) -> usize {
        self.shared
            .cache
            .lock()
            .unwrap()
            .ready
            .values()
            .map(|i| i.rgba.len())
            .sum()
    }
}

impl Drop for Thumbnailer {
    fn drop(&mut self) {
        {
            let mut w = self.shared.want.lock().unwrap();
            w.stop = true;
        }
        self.shared.cv.notify_all();
        for h in self.workers.drain(..) {
            crate::besteffort::join(h, "thumbnail");
        }
    }
}

fn worker_loop(shared: Arc<Shared>, wake: impl Fn()) {
    loop {
        // Pop the next wanted work item, blocking on the condvar while the queue is empty (~0% idle here).
        let (id, source, order) = {
            let mut w = shared.want.lock().unwrap();
            loop {
                if w.stop {
                    return;
                }
                match w.queue.pop_front() {
                    Some((id, source)) => {
                        // Cancellation: the viewport scrolled past this id before we started - skip it.
                        if !w.wanted.contains(&id) {
                            continue;
                        }
                        // Another worker is on it already (the queue was refilled meanwhile).
                        if !w.in_flight.insert(id) {
                            shared.stats.in_flight.fetch_add(1, Ordering::Relaxed);
                            continue;
                        }
                        let order = w.order.clone();
                        break (id, source, order);
                    }
                    None => {
                        w = shared.cv.wait(w).unwrap();
                    }
                }
            }
        };
        let center = order.first().copied();
        // Skip anything already decoded or already known-bad.
        let done = {
            let c = shared.cache.lock().unwrap();
            c.ready.contains_key(&id) || c.failed.contains_key(&id)
        };
        if done {
            shared.want.lock().unwrap().in_flight.remove(&id);
            continue;
        }
        let result = decode_thumb(
            &source,
            &shared.stats,
            shared.disk_cache,
            shared.video.get(),
        );
        {
            let mut w = shared.want.lock().unwrap();
            w.in_flight.remove(&id);
            if w.stale.remove(&id) {
                // forgotten while decoding: the file changed under us; decode it again
                w.dirty = true;
                drop(w);
                wake();
                continue;
            }
            let mut c = shared.cache.lock().unwrap();
            drop(w);
            match result {
                Ok(img) => {
                    c.ready.insert(id, Arc::new(img));
                    shared.decoded.fetch_add(1, Ordering::Relaxed);
                }
                Err(e) => {
                    shared.stats.failed.fetch_add(1, Ordering::Relaxed);
                    c.failed.insert(id, e);
                }
            }
            evict_to_budget(&mut c, &order, center, THUMB_BYTES_CAP);
        }
        wake();
    }
}

/// Decode `source` and downscale its first frame to a `THUMB_PX` thumbnail (aspect preserved). Animated
/// images thumbnail their first frame; the grid is a still overview. A JPEG takes the camera's preview
/// or a scaled decode when one fits (T-050, `jpeg_thumb`), else the full decode below. The read and
/// the decode are timed into `stats`. With `disk_cache` a valid cached thumbnail skips both, and a
/// fresh one is stored (a failed store is counted, never fails the thumbnail).
fn decode_thumb(
    source: &Source,
    stats: &Stats,
    disk_cache: bool,
    video: Option<&VideoFrameFn>,
) -> Result<DecodedImage, DecodeError> {
    let add = |a: &AtomicU64, t: Instant| {
        a.fetch_add(t.elapsed().as_nanos() as u64, Ordering::Relaxed);
    };
    // the stamp is taken before the read: a file changed meanwhile misses next time
    let cached = disk_cache
        .then(|| source.path())
        .flatten()
        .and_then(|path| {
            let t = Instant::now();
            let stamp = crate::thumb_cache::Stamp::of(path)?;
            let hit = crate::thumb_cache::load(path, stamp);
            if hit.is_some() {
                add(&stats.cache_hit_ns, t);
            } else {
                add(&stats.cache_miss_ns, t);
                stats.cache_misses.fetch_add(1, Ordering::Relaxed);
            }
            Some((path, stamp, hit))
        });
    if let Some((_, _, Some(img))) = cached {
        stats.cache_hits.fetch_add(1, Ordering::Relaxed);
        return Ok(downscale_to_fit(&img, THUMB_PX));
    }
    // a video: its frame from the front-end, never its bytes (a whole video read per cell, T-124)
    if let Some(path) = source.path().filter(|p| crate::scan::is_video(p)) {
        let Some(make) = video else {
            return Err(DecodeError::Format("a video (no frame maker)".into()));
        };
        let t = Instant::now();
        let result = make(path).map(|img| downscale_to_fit(&img, THUMB_PX));
        add(&stats.decode_ns, t);
        if let (Some((path, stamp, None)), Ok(img)) = (cached, &result) {
            let t = Instant::now();
            match crate::thumb_cache::store(path, stamp, img) {
                Ok(()) => &stats.cache_stored,
                Err(_) => &stats.cache_errors,
            }
            .fetch_add(1, Ordering::Relaxed);
            add(&stats.cache_store_ns, t);
        }
        return result;
    }
    let t = Instant::now();
    let bytes = source.read_bytes();
    add(&stats.read_ns, t);
    let bytes = bytes.map_err(|e| DecodeError::Io(e.to_string()))?;
    let t = Instant::now();
    let result = decode_bytes_thumb(source, &bytes, stats);
    add(&stats.decode_ns, t);
    if let (Some((path, stamp, None)), Ok(img)) = (cached, &result) {
        let t = Instant::now();
        match crate::thumb_cache::store(path, stamp, img) {
            Ok(()) => &stats.cache_stored,
            Err(_) => &stats.cache_errors,
        }
        .fetch_add(1, Ordering::Relaxed);
        add(&stats.cache_store_ns, t);
    }
    result
}

fn decode_bytes_thumb(
    source: &Source,
    bytes: &[u8],
    stats: &Stats,
) -> Result<DecodedImage, DecodeError> {
    let mut ext = source.ext();
    // a RAW's thumb comes from its preview JPEG, through the JPEG thumb path (T-053, D-288)
    let raw_jpeg = crate::raw::preview_jpeg(ext.as_deref(), bytes).map(|(j, _)| j);
    let bytes = match &raw_jpeg {
        Some(j) => {
            ext = Some("jpg".into());
            j.as_slice()
        }
        None => bytes,
    };
    if let Some((mut t, served)) = crate::jpeg_thumb::thumb(bytes, THUMB_PX) {
        match served {
            Served::Preview => &stats.preview,
            Served::Scaled => &stats.scaled,
        }
        .fetch_add(1, Ordering::Relaxed);
        // the thumb in sRGB like the viewer's picture (T-052, D-285): an EXIF preview is in the
        // file's colour space too
        crate::colour::manage_image(&mut t, ext.as_deref(), bytes);
        return Ok(t);
    }
    let frames = crate::decode::decode_bytes(ext.as_deref(), bytes)?;
    let first = frames
        .frames
        .first()
        .ok_or_else(|| DecodeError::Format("decoded image had no frames".into()))?;
    stats.full.fetch_add(1, Ordering::Relaxed);
    let mut thumb = downscale_to_fit(&first.image, THUMB_PX);
    crate::colour::manage_image(&mut thumb, ext.as_deref(), bytes);
    Ok(thumb)
}

/// Drop decoded thumbs until the retained bytes fit `cap`: thumbs OUTSIDE the window go first, then the
/// farthest inside it (by priority position), never the `center`. Failed entries are pruned to the window.
/// (The same shape as the prefetch budget, keyed on thumbnail pixel bytes.)
fn evict_to_budget(cache: &mut Cache, order: &[ItemId], center: Option<ItemId>, cap: usize) {
    let mut total: usize = cache.ready.values().map(|i| i.rgba.len()).sum();
    if total > cap {
        // Rank by priority position in the window; out-of-window ids get usize::MAX (evicted first).
        let rank = |id: &ItemId| order.iter().position(|w| w == id).unwrap_or(usize::MAX);
        let mut ids: Vec<ItemId> = cache.ready.keys().copied().collect();
        ids.sort_by_key(|id| rank(id));
        // Evict from the back (highest rank = out-of-window / farthest).
        while total > cap {
            match ids.pop() {
                Some(id) => {
                    if Some(id) == center {
                        continue;
                    }
                    if let Some(i) = cache.ready.remove(&id) {
                        total -= i.rgba.len();
                    }
                }
                None => break,
            }
        }
    }
    let win: HashSet<ItemId> = order.iter().copied().collect();
    cache.failed.retain(|id, _| win.contains(id));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    /// A decoded thumb of a chosen byte size (a 1-row RGBA image of `bytes/4` pixels).
    fn thumb_of(bytes: usize) -> Arc<DecodedImage> {
        let px = (bytes / 4).max(1);
        Arc::new(DecodedImage {
            width: px as u32,
            height: 1,
            rgba: vec![0u8; px * 4],
        })
    }

    #[test]
    fn evict_drops_out_of_window_first_and_keeps_center() {
        let mut c = Cache::default();
        for id in [10u64, 11, 12, 13] {
            c.ready.insert(id, thumb_of(100));
        }
        // Window is [12 (center), 13]; cap fits only 2 of the 4 thumbs.
        evict_to_budget(&mut c, &[12, 13], Some(12), 250);
        assert!(c.ready.contains_key(&12), "center kept");
        assert!(c.ready.contains_key(&13), "in-window kept");
        assert!(!c.ready.contains_key(&10), "out-of-window evicted");
        assert!(!c.ready.contains_key(&11), "out-of-window evicted");
    }

    #[test]
    fn clear_drops_every_thumb_and_dirties_the_window() {
        let t = Thumbnailer::new(|| {}, 1, false);
        t.shared
            .cache
            .lock()
            .unwrap()
            .ready
            .insert(3, thumb_of(100));
        t.set_want(vec![(3, Source::File(PathBuf::from("/nope/a.png")))]);
        assert!(t.get(3).is_some());
        t.clear();
        assert!(t.get(3).is_none());
        let w = t.shared.want.lock().unwrap();
        assert!(w.order.is_empty() && w.wanted.is_empty() && w.queue.is_empty());
        assert!(w.dirty);
    }

    #[test]
    fn evict_never_drops_center_even_when_over_budget() {
        let mut c = Cache::default();
        c.ready.insert(7, thumb_of(1000));
        evict_to_budget(&mut c, &[7], Some(7), 10);
        assert!(c.ready.contains_key(&7));
    }

    /// A unique temp path so parallel test runs never collide (pid + a process-local counter).
    fn temp_png_path() -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("blik_thumb_test_{}_{}.png", std::process::id(), n))
    }

    /// Poll `f` up to ~2s (200 * 10ms) for a `Some`, so the pool has time to decode off-thread.
    fn poll_some<T>(mut f: impl FnMut() -> Option<T>) -> Option<T> {
        for _ in 0..200 {
            if let Some(v) = f() {
                return Some(v);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }

    #[test]
    fn thumbnailer_decodes_and_downscales_a_real_png() {
        // A 512x300 image downscales to fit THUMB_PX (256) on the long side: 256x150.
        let path = temp_png_path();
        let img = image::RgbaImage::from_fn(512, 300, |x, y| {
            image::Rgba([(x % 256) as u8, (y % 256) as u8, 128, 255])
        });
        img.save(&path).expect("write test png");

        let t = Thumbnailer::new(|| {}, 3, false);
        t.set_want(vec![(1u64, Source::File(path.clone()))]);
        let d = poll_some(|| t.get(1)).expect("thumb decoded within timeout");

        assert!(d.width <= THUMB_PX && d.height <= THUMB_PX, "within bucket");
        assert_eq!(
            (d.width, d.height),
            (256, 150),
            "aspect preserved to the long side"
        );
        let s = t.stats();
        assert_eq!(
            (s.preview, s.scaled, s.full, s.failed),
            (0, 0, 1, 0),
            "a PNG: full decode"
        );
        assert!(s.read_ms > 0.0 && s.decode_ms > 0.0, "{s:?}");
        crate::testutil::remove_file(&path);
    }

    /// A Display P3 picture's thumb is in sRGB like the viewer's picture (T-052, D-285).
    #[test]
    fn a_p3_thumb_is_shown_in_srgb() {
        let png = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/colour-p3.png");
        let t = Thumbnailer::new(|| {}, 1, false);
        t.set_want(vec![(1u64, Source::File(png))]);
        let d = poll_some(|| t.get(1)).expect("thumb decoded within timeout");
        // S13's lcms2 reference for P3 (200, 100, 0): (215, 93, 0)
        let ok = d.rgba[..3]
            .iter()
            .zip([215u8, 93, 0])
            .all(|(a, b)| a.abs_diff(b) <= 1);
        assert!(ok, "{:?}", &d.rgba[..3]);
    }

    /// With the disk cache on, a second pool finds the first pool's thumbnail on disk (T-015).
    #[test]
    fn a_second_pool_reads_the_thumbnail_from_the_disk_cache() {
        let path = temp_png_path();
        image::RgbaImage::from_fn(512, 300, |x, y| image::Rgba([x as u8, y as u8, 7, 255]))
            .save(&path)
            .expect("write test png");
        let first = Thumbnailer::new(|| {}, 1, true);
        first.set_want(vec![(1u64, Source::File(path.clone()))]);
        let a = poll_some(|| first.get(1)).expect("decoded");
        assert_eq!(first.stats().cache_stored, 1, "{:?}", first.stats());
        let second = Thumbnailer::new(|| {}, 1, true);
        second.set_want(vec![(1u64, Source::File(path.clone()))]);
        let b = poll_some(|| second.get(1)).expect("from the cache");
        let s = second.stats();
        assert_eq!((s.cache_hits, s.full, s.read_ms), (1, 0, 0.0), "{s:?}");
        assert_eq!((a.width, a.height, &a.rgba), (b.width, b.height, &b.rgba));
        crate::thumb_cache::forget(&path);
        crate::testutil::remove_file(&path);
    }

    /// Scroll steps refill the queue while a slow decode runs: no second worker takes the same id.
    #[test]
    fn a_refilled_window_does_not_decode_an_id_twice() {
        let slow = temp_png_path();
        image::RgbaImage::from_fn(3000, 2000, |x, y| {
            image::Rgba([(x % 251) as u8, (y % 241) as u8, (x ^ y) as u8, 255])
        })
        .save(&slow)
        .expect("write test png");
        let quick = temp_png_path();
        image::RgbaImage::new(64, 64)
            .save(&quick)
            .expect("write test png");

        let t = Thumbnailer::new(|| {}, 4, false);
        let one = (1u64, Source::File(slow.clone()));
        let two = (2u64, Source::File(quick.clone()));
        for i in 0..40 {
            // two different windows in turn: each change refills the queue with id 1 at the front
            if i % 2 == 0 {
                t.set_want(vec![one.clone()]);
            } else {
                t.set_want(vec![one.clone(), two.clone()]);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        t.set_want(vec![one, two]);
        poll_some(|| t.get(1)).expect("the slow one decoded");
        poll_some(|| t.get(2)).expect("the quick one decoded");
        assert_eq!(t.decoded_count(), 2, "{:?}", t.stats());
        crate::testutil::remove_file(&slow);
        crate::testutil::remove_file(&quick);
    }

    #[test]
    fn a_video_gets_its_frame_from_the_hook_and_is_never_read() {
        // T-124, D-186: the path does not exist, so any read would fail with a read error
        let video =
            std::env::temp_dir().join(format!("blik_thumb_test_{}.mkv", std::process::id()));
        let t = Thumbnailer::new(|| {}, 2, false);
        t.set_want(vec![(1u64, Source::File(video.clone()))]);
        let err = poll_some(|| t.error(1)).expect("no hook: the video fails");
        assert!(err.contains("no frame maker"), "{err}");

        let t = Thumbnailer::new(|| {}, 2, false);
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&asked);
        t.set_video(Arc::new(move |p: &std::path::Path| {
            seen.lock().unwrap().push(p.to_path_buf());
            Ok(DecodedImage {
                width: 640,
                height: 360,
                rgba: vec![200; 640 * 360 * 4],
            })
        }));
        t.set_want(vec![(2u64, Source::File(video.clone()))]);
        let d = poll_some(|| t.get(2)).expect("the hook's frame");
        assert_eq!((d.width, d.height), (256, 144));
        assert_eq!(*asked.lock().unwrap(), vec![video]);
        assert_eq!(t.stats().read_ms, 0.0, "a video's bytes are never read");
    }

    #[test]
    fn thumbnailer_records_a_decode_failure() {
        let t = Thumbnailer::new(|| {}, 3, false);
        let missing = temp_png_path(); // never created
        t.set_want(vec![(9u64, Source::File(missing))]);
        let err = poll_some(|| t.error(9));
        assert!(err.is_some(), "a missing file lands in the failed map");
    }

    #[test]
    fn set_want_is_a_noop_when_the_window_is_unchanged() {
        // The anti-spin gate: an identical id-window must not refill the queue. We check via the internal
        // state rather than CPU: after a decode drains the queue, an identical set_want leaves it empty.
        let t = Thumbnailer::new(|| {}, 3, false);
        let path = temp_png_path();
        image::RgbaImage::from_fn(16, 16, |_, _| image::Rgba([1, 2, 3, 255]))
            .save(&path)
            .expect("write test png");
        let want = vec![(5u64, Source::File(path.clone()))];
        t.set_want(want.clone());
        poll_some(|| t.get(5)).expect("decoded");
        // Same window again: the queue must stay empty (no re-enqueue of an already-decoded id).
        t.set_want(want);
        assert!(
            t.shared.want.lock().unwrap().queue.is_empty(),
            "unchanged window does not refill the queue"
        );
        crate::testutil::remove_file(&path);
    }

    #[test]
    fn forget_refills_queue_on_unchanged_window() {
        let t = Thumbnailer::new(|| {}, 2, false);
        let path = temp_png_path();
        image::RgbaImage::from_fn(16, 16, |_, _| image::Rgba([4, 5, 6, 255]))
            .save(&path)
            .expect("write test png");
        let want = vec![(5u64, Source::File(path.clone()))];
        t.set_want(want.clone());
        poll_some(|| t.get(5)).expect("decoded");
        assert_eq!(t.decoded_count(), 1);
        t.forget(5);
        assert!(t.get(5).is_none(), "the thumb is forgotten");
        // The SAME window now re-decodes it (dirty), exactly once.
        t.set_want(want.clone());
        poll_some(|| t.get(5)).expect("re-decoded after forget");
        assert_eq!(t.decoded_count(), 2);
        t.set_want(want);
        assert!(
            t.shared.want.lock().unwrap().queue.is_empty(),
            "dirty was consumed: the next unchanged window is a no-op again"
        );
        crate::testutil::remove_file(&path);
    }
}
