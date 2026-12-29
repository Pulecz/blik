//! The runs without a window: `--selftest` and its kin, and the race.

use super::args::absolute_dir;
use crate::{config_stop, radius_for, window_items};
use blik_core::colour::Reach;
use blik_core::fileops::CompanionRule;
use blik_core::{
    cull, prefetch_radius, scan_dir, ItemId, Limits, Playlist, Prefetcher, Source,
    FRAME_BYTES_ESTIMATE,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Headless validation of the scan + prefetch loop (no window). Focuses each of the first `n` indices in
/// turn and measures how long until it is ready. `dwell_ms` models the user pausing to look at each image
/// (browse), which lets the worker run ahead; 0 means scrubbing as fast as decode allows (worst case).
pub(crate) fn run_selftest(mut playlist: Playlist, n: usize, dwell_ms: u64, cache_bytes: usize) {
    use std::time::{Duration, Instant};
    let mode = if dwell_ms > 0 { "browse" } else { "scrub" };
    let pf = Prefetcher::new(|| {}, cache_bytes);
    // No window here: size the cache entries as the bench rig's fullscreen draw region would, so the RSS
    // this prints is comparable to `bench.py` (a 3440x1440 output; 1416 = minus the sway bar).
    let limits = Limits {
        fit: (3440, 1416),
        max_dim: 8192,
        scaled_jpeg: false,
        strips: false,
        reach: Reach::default(),
    };
    pf.set_limits(limits);
    println!(
        "  limits: fit {}x{} max_dim {}",
        limits.fit.0, limits.fit.1, limits.max_dim
    );
    let n = n.min(playlist.len());
    let mut worst = 0.0_f64;
    let mut radius_seen = 0;
    for i in 0..n {
        playlist.go(i);
        let Some(id) = playlist.current_id() else {
            break;
        };
        let label = playlist
            .current()
            .map(|it| it.source.label())
            .unwrap_or_default();
        let t = Instant::now();
        // The app's rule: the radius follows the budget and the current entry's size (`radius_for`).
        let radius = radius_for(&pf, Some(id), cache_bytes);
        if radius != radius_seen {
            radius_seen = radius;
            println!(
                "  prefetch radius {radius} (cache_mb {})",
                cache_bytes / (1024 * 1024)
            );
        }
        pf.set_want(window_items(&playlist, radius));
        let mut decode_ms = 0.0_f32;
        let mut scale_ms = 0.0_f32;
        let mut cached = (0, 0);
        loop {
            if let Some(r) = pf.get(id) {
                decode_ms = r.decode_ms;
                scale_ms = r.scale_ms;
                cached = r.cached_dims();
                break;
            }
            if let Some(e) = pf.error(id) {
                println!("  [{}/{}] {label} FAILED: {e}", i + 1, n);
                break;
            }
            if t.elapsed() > Duration::from_secs(30) {
                println!("  [{}/{}] {label} TIMEOUT", i + 1, n);
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        worst = worst.max(ms);
        println!(
            "  [{}/{}] {label} ready in {:.1} ms (decode_ms={decode_ms:.1} scale_ms={scale_ms:.1} cached {}x{})",
            i + 1,
            n,
            ms,
            cached.0,
            cached.1
        );
        if dwell_ms > 0 {
            std::thread::sleep(Duration::from_millis(dwell_ms));
        }
    }
    println!(
        "selftest ({mode}): {n} images, worst {worst:.1} ms, rss {} MB",
        rss_kb() / 1024
    );
}

/// `--selftest-collage DIR [count]` (T-065, DESIGN 16): two collage pages of `count` pictures through the
/// read-ahead worker at the justified layout's largest cell on the bench's 3440x1416 region, as the app
/// asks for them. Prints each page's time and the decoded bytes against `[perf] cache_mb`; fails when a
/// page does not fit the budget.
pub(crate) fn run_selftest_collage(dir: &Path, count: usize, config_path: Option<&Path>) -> i32 {
    use blik_core::collage::{self, Layout};
    use blik_core::compare::Pane;
    let loaded = blik_core::config::load(config_path);
    if let Some(code) = config_stop::refused(&loaded) {
        return code;
    }
    let cache_bytes = loaded.cache_mb * 1024 * 1024;
    let files = scan_dir(dir);
    if files.len() < count {
        eprintln!(
            "blik: --selftest-collage: {} needs at least {count} images",
            dir.display()
        );
        return 2;
    }
    let pl = Playlist::new(files.into_iter().map(Source::File), 0);
    let pf = Prefetcher::new(|| {}, cache_bytes);
    let area = Pane::new(0.0, 0.0, 3440.0, 1416.0);
    let mut worst_bytes = 0usize;
    let mut fit = (0u32, 0u32);
    for page in 0..2usize.min(pl.len() / count) {
        let ids: Vec<ItemId> = pl.items()[page * count..(page + 1) * count]
            .iter()
            .map(|it| it.id)
            .collect();
        // The cell size comes from the pictures' shapes: 3:2 first, then the decoded sizes (as the app
        // lays out a page while it decodes).
        let aspects = vec![collage::UNKNOWN_ASPECT; count];
        let rects = collage::layout(Layout::Justified, area, &aspects, collage::GAP);
        let big = rects
            .iter()
            .fold((1.0f32, 1.0f32), |(w, h), r| (w.max(r.w), h.max(r.h)));
        fit = (big.0.round() as u32, big.1.round() as u32);
        pf.set_limits(Limits {
            fit,
            max_dim: 8192,
            scaled_jpeg: true,
            strips: false,
            reach: Reach::default(),
        });
        let t = Instant::now();
        pf.set_want(
            ids.iter()
                .filter_map(|id| pl.get(*id).map(|it| (*id, it.source.clone())))
                .collect(),
        );
        while !ids
            .iter()
            .all(|id| pf.get(*id).is_some() || pf.error(*id).is_some())
        {
            if t.elapsed() > Duration::from_secs(60) {
                println!("  page {}: TIMEOUT", page + 1);
                return 1;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let bytes: usize = ids
            .iter()
            .filter_map(|id| pf.get(*id))
            .map(|r| r.frames.bytes())
            .sum();
        worst_bytes = worst_bytes.max(bytes);
        let failed = ids.iter().filter(|id| pf.error(**id).is_some()).count();
        println!(
            "  page {}: {count} cells ready in {ms:.1} ms, cell fit {}x{}, decoded {} MB, {failed} failed",
            page + 1,
            fit.0,
            fit.1,
            bytes / (1024 * 1024)
        );
    }
    let ok = worst_bytes <= cache_bytes;
    println!(
        "selftest-collage: {count} a page, cell fit {}x{}, decoded {} MB of cache_mb {} ({}), rss {} MB",
        fit.0,
        fit.1,
        worst_bytes / (1024 * 1024),
        cache_bytes / (1024 * 1024),
        if ok { "inside" } else { "OVER" },
        rss_kb() / 1024
    );
    if ok {
        0
    } else {
        1
    }
}

/// Validate the in-flight handoff: fire several focus jumps WITHOUT waiting, then time until the newest is
/// ready. The worker must abandon the stale window and prioritize the latest focus (newest wins).
pub(crate) fn run_race(mut playlist: Playlist, cache_bytes: usize) {
    use std::time::{Duration, Instant};
    let len = playlist.len();
    if len < 3 {
        return;
    }
    let pf = Prefetcher::new(|| {}, cache_bytes);
    let radius = prefetch_radius(cache_bytes, FRAME_BYTES_ESTIMATE);
    let targets = [0usize, len / 2, len - 2];
    let final_idx = targets[targets.len() - 1];
    let t = Instant::now();
    // Fire the focus jumps back-to-back without waiting; the gen-gate makes the newest window win.
    for &i in &targets {
        playlist.go(i);
        pf.set_want(window_items(&playlist, radius));
    }
    let final_id = playlist.current_id().unwrap();
    loop {
        if pf.get(final_id).is_some() || pf.error(final_id).is_some() {
            break;
        }
        if t.elapsed() > Duration::from_secs(30) {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    println!(
        "race: focus {:?} rapid -> newest ({}) ready in {:.1} ms",
        targets,
        final_idx,
        t.elapsed().as_secs_f64() * 1000.0
    );
}

/// Read-only headless thumbnail bench (NO window): scan the folder, then slide a fixed grid window across
/// the whole list decoding thumbnails through the `Thumbnailer` pool. Reports scan time, decode throughput,
/// and peak/final RSS - the flat RSS across a big folder is the proof the byte-budget thumb cache stays
/// bounded (does not track folder size). This is the "just CLI, no screen" grid bench.
pub(crate) fn run_selftest_thumbs(
    dir: &Path,
    max: Option<usize>,
    config_path: Option<&Path>,
) -> i32 {
    use blik_core::Thumbnailer;
    // A representative on-screen grid plus read-ahead; step one row per tick (matches grid.rs bookkeeping).
    const COLS: usize = 8;
    const ROWS: usize = 6;
    const READAHEAD_ROWS: usize = 3;
    // Scroll at a fixed cadence (a fast flick) rather than waiting per window - so the bench measures real
    // streaming throughput + RSS, always terminates, and never stalls on slow (e.g. NAS) I/O.
    const DWELL_MS: u64 = 25;
    const BUDGET_SECS: u64 = 40;
    let window = COLS * (ROWS + READAHEAD_ROWS);
    let step = COLS;

    let t0 = Instant::now();
    let files = scan_dir(dir);
    let scan_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let n = files.len();
    if n == 0 {
        eprintln!("blik: --selftest-thumbs: no images in {}", dir.display());
        return 2;
    }
    let limit = max.map_or(n, |m| m.min(n));
    let pl = Playlist::new(files.into_iter().map(Source::File), 0);
    // Use the configured pool width so tuning `[perf] thumb_workers` and re-benching reflects the real app.
    let loaded = blik_core::config::load(config_path);
    if let Some(code) = config_stop::refused(&loaded) {
        return code;
    }
    let workers = loaded.thumb_workers;
    let thumbs = Thumbnailer::new(|| {}, workers, loaded.perf_thumb_cache);

    println!(
        "selftest-thumbs: {n} images in {} (scrolling up to {limit}, budget {BUDGET_SECS}s)",
        dir.display()
    );
    println!(
        "  scan: {scan_ms:.0} ms  ({workers} workers, grid window {window} cells, step {step}, dwell {DWELL_MS}ms)"
    );

    selftest_jpeg_sources(pl.items());

    let mut peak_rss = rss_kb();
    let mut center = 0usize;
    let mut last_print = Instant::now();
    let t1 = Instant::now();
    while center < limit && t1.elapsed() < Duration::from_secs(BUDGET_SECS) {
        let end = (center + window).min(n);
        let want: Vec<(ItemId, Source)> = (center..end)
            .filter_map(|i| pl.items().get(i).map(|it| (it.id, it.source.clone())))
            .collect();
        thumbs.set_want(want, blik_core::thumbs::TIERS[0]);
        std::thread::sleep(Duration::from_millis(DWELL_MS));
        peak_rss = peak_rss.max(rss_kb());
        center += step;
        if last_print.elapsed() >= Duration::from_secs(5) {
            println!(
                "  ... scrolled {center}/{limit}, decoded {}, RSS {} MB",
                thumbs.decoded_count(),
                rss_kb() / 1024
            );
            last_print = Instant::now();
        }
    }
    // Let the final windows' in-flight decodes settle so the count is not truncated, sampling RSS meanwhile.
    let settle = Instant::now();
    while settle.elapsed() < Duration::from_secs(2) {
        peak_rss = peak_rss.max(rss_kb());
        std::thread::sleep(Duration::from_millis(20));
    }

    let run_ms = t1.elapsed().as_secs_f64() * 1000.0;
    let decoded = thumbs.decoded_count();
    let per_s = decoded as f64 / (run_ms / 1000.0).max(0.001);
    println!(
        "  scrolled {center} images, decoded {decoded} thumbs in {run_ms:.0} ms ({per_s:.0}/s)"
    );
    // Where the workers' time went: if read + decode fill every worker, the per-thumb time explains the
    // rate; if the workers sat idle, the pool itself is the limit (T-050, H-32).
    let st = thumbs.stats();
    let tries = (st.preview + st.scaled + st.full + st.failed).max(1) as f64;
    let cache_ms = st.cache_hit_ms + st.cache_miss_ms + st.cache_store_ms;
    let busy =
        (st.read_ms + st.decode_ms + cache_ms) / (workers.max(1) as f64 * run_ms.max(1.0)) * 100.0;
    println!(
        "  pool: {} camera preview, {} scaled, {} full decode, {} failed, {} skipped as in flight; per thumb \
         read {:.1} ms + decode {:.1} ms; workers busy {busy:.0} %",
        st.preview,
        st.scaled,
        st.full,
        st.failed,
        st.in_flight,
        st.read_ms / tries,
        st.decode_ms / tries
    );
    if loaded.perf_thumb_cache {
        let each = |ms: f64, n: usize| ms / n.max(1) as f64;
        println!(
            "  disk cache: {} hits ({:.1} ms each), {} misses ({:.1} ms to look), {} stored ({:.1} ms \
             each), {} failed stores",
            st.cache_hits,
            each(st.cache_hit_ms, st.cache_hits),
            st.cache_misses,
            each(st.cache_miss_ms, st.cache_misses),
            st.cache_stored,
            each(st.cache_store_ms, st.cache_stored + st.cache_errors),
            st.cache_errors
        );
    }
    println!(
        "  thumb cache: {} MB retained (byte-budget bound)",
        thumbs.cache_bytes() / 1024 / 1024
    );
    println!(
        "  RSS: peak {} MB, final {} MB  (RSS above the cache = in-flight full-size decode buffers)",
        peak_rss / 1024,
        rss_kb() / 1024
    );
    0
}

/// `--selftest-decode` (T-022): every image in `dir` through the viewer's own decoder, no window - the
/// display-free check that would have caught T-001 (every HEIF / AVIF refused for three releases). Per
/// extension: files, decoded, damaged (decoded with a damage note), failed, frames, median / max ms and
/// the largest picture. Counts only, no file names (it may run on the owner's folders). Exit 1 when a
/// file failed.
pub(crate) fn run_selftest_decode(dir: &Path, config_path: Option<&Path>) -> i32 {
    #[derive(Default)]
    pub(crate) struct Row {
        files: usize,
        ok: usize,
        damaged: usize,
        failed: usize,
        frames: usize,
        ms: Vec<f64>,
        max_mp: f64,
        errors: BTreeMap<String, usize>,
    }
    // The viewer's ceiling too (D-202): loading the config sets `[perf] decode_max_mb` before any decode.
    let loaded = blik_core::config::load(config_path);
    for w in &loaded.warnings {
        eprintln!("blik: {w}");
    }
    if let Some(code) = config_stop::refused(&loaded) {
        return code;
    }
    let files = scan_dir(dir);
    if files.is_empty() {
        eprintln!("blik: --selftest-decode: no images in {}", dir.display());
        return 2;
    }
    let mut rows: BTreeMap<String, Row> = BTreeMap::new();
    let t0 = Instant::now();
    for path in &files {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        let row = rows.entry(ext.clone()).or_default();
        row.files += 1;
        let t = Instant::now();
        let result = std::fs::read(path)
            .map_err(|e| e.kind().to_string())
            .and_then(|b| {
                blik_core::decode::decode_bytes(Some(&ext), &b).map_err(|e| e.to_string())
            });
        match result {
            Ok(f) => {
                row.ms.push(t.elapsed().as_secs_f64() * 1000.0);
                row.ok += 1;
                row.damaged += usize::from(f.damage.is_some());
                row.frames += f.frames.len();
                if let Some(first) = f.frames.first() {
                    let mp = first.image.width as f64 * first.image.height as f64 / 1e6;
                    row.max_mp = row.max_mp.max(mp);
                }
            }
            Err(e) => {
                row.failed += 1;
                let kind: String = e.chars().take(70).collect();
                *row.errors.entry(kind).or_default() += 1;
            }
        }
    }
    println!(
        "selftest-decode: {} images in {} ({:.1} s), decode ceiling {} MB",
        files.len(),
        dir.display(),
        t0.elapsed().as_secs_f64(),
        blik_core::decode::max_mb()
    );
    let mut failed = 0;
    for (ext, mut r) in rows {
        r.ms.sort_by(f64::total_cmp);
        let median = r.ms.get(r.ms.len() / 2).copied().unwrap_or(0.0);
        let max = r.ms.last().copied().unwrap_or(0.0);
        println!(
            "  {:<5} {:>5} files: {} ok, {} damaged, {} failed; {} frames; median {median:.0} ms, max \
             {max:.0} ms; largest {:.1} MP",
            if ext.is_empty() { "-" } else { &ext },
            r.files,
            r.ok,
            r.damaged,
            r.failed,
            r.frames,
            r.max_mp
        );
        for (e, n) in &r.errors {
            println!("        {n} x {e}");
        }
        failed += r.failed;
    }
    i32::from(failed > 0)
}

/// `--selftest-thumbs`' JPEG pass (T-050): up to 100 JPEGs spread over the folder, one thread, each
/// read and then thumbnailed three ways - the full decode, the camera's preview, the scaled decode - with
/// the median, mean and 90th percentile time of each, the files' size, how many files each source can
/// serve and why the rest were not scaled, and whether the preview shows the same picture as the photo's
/// own pixels. Counts and times only: no file names (it runs on the owner's photos).
fn selftest_jpeg_sources(items: &[blik_core::playlist::Item]) {
    use blik_core::jpeg_thumb::{difference, header_walk, preview_thumb, scaled_thumb, NoHeader};
    const SAMPLE: usize = 100;
    const PX: u32 = 256;
    let jpegs: Vec<&Path> = items
        .iter()
        .filter_map(|it| it.source.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"))
        })
        .collect();
    if jpegs.is_empty() {
        return;
    }
    let stride = jpegs.len().div_ceil(SAMPLE).max(1);
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    let (mut read, mut full, mut preview, mut scaled) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut megabytes, mut megapixels) = (Vec::new(), Vec::new());
    let (mut unreadable, mut same, mut differ, mut other_shape) = (0, 0, 0, 0);
    let (mut too_small, mut refused) = (0, 0);
    let (mut resynced, mut not_jpeg, mut truncated, mut scan_first) = (0, 0, 0, 0);
    let mut sampled = 0;
    for path in jpegs.iter().step_by(stride) {
        sampled += 1;
        let t = Instant::now();
        let Ok(bytes) = std::fs::read(path) else {
            unreadable += 1;
            continue;
        };
        read.push(ms(t));
        megabytes.push(bytes.len() as f64 / 1e6);
        let size = match header_walk(&bytes) {
            Ok((size, skipped)) => {
                resynced += usize::from(skipped);
                megapixels.push(size.0 as f64 * size.1 as f64 / 1e6);
                Some(size)
            }
            Err(NoHeader::NotJpeg) => {
                not_jpeg += 1;
                None
            }
            Err(NoHeader::Truncated) => {
                truncated += 1;
                None
            }
            Err(NoHeader::ScanFirst) => {
                scan_first += 1;
                None
            }
        };
        let t = Instant::now();
        let whole = blik_core::decode::decode_bytes(Some("jpg"), &bytes)
            .ok()
            .and_then(|f| f.frames.into_iter().next())
            .map(|f| blik_core::downscale_to_fit(&f.image, PX));
        if whole.is_some() {
            full.push(ms(t));
        }
        let t = Instant::now();
        let from_preview = preview_thumb(&bytes, PX);
        if from_preview.is_some() {
            preview.push(ms(t));
        }
        let t = Instant::now();
        if scaled_thumb(&bytes, PX).is_some() {
            scaled.push(ms(t));
        } else {
            match size {
                // 1/2 of the long side under PX: nothing to save, the full decode is right
                Some((w, h)) if w.max(h) < PX * 2 => too_small += 1,
                _ => refused += 1,
            }
        }
        if let (Some(p), Some(w)) = (&from_preview, &whole) {
            match difference(p, w) {
                Some(d) if d <= 25.0 => same += 1,
                Some(_) => differ += 1,
                None => other_shape += 1,
            }
        }
    }
    // median, mean, 90th percentile
    let spread = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        let at = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
        (!v.is_empty()).then(|| (at(0.5), v.iter().sum::<f64>() / v.len() as f64, at(0.9)))
    };
    let show = |name: &str, unit: &str, v: &mut Vec<f64>| match spread(v) {
        Some((m, mean, p90)) => println!(
            "  jpeg {name}: {} files, median {m:.1}, mean {mean:.1}, p90 {p90:.1} {unit}",
            v.len()
        ),
        None => println!("  jpeg {name}: 0 files"),
    };
    println!(
        "  jpeg sources (one thread, {sampled} of {} JPEGs, every {stride}th):",
        jpegs.len()
    );
    show("file size", "MB", &mut megabytes);
    show("pixels", "MP", &mut megapixels);
    show("file read", "ms", &mut read);
    show("full decode", "ms per thumb", &mut full);
    show("camera preview", "ms per thumb", &mut preview);
    show("scaled decode", "ms per thumb", &mut scaled);
    println!(
        "  jpeg not scaled: {too_small} under {} px, {refused} refused by libjpeg-turbo",
        PX * 2
    );
    println!(
        "  jpeg frame header: {resynced} found after stray bytes, {not_jpeg} not a JPEG by its bytes, \
         {truncated} cut short, {scan_first} scan before the header"
    );
    println!(
        "  jpeg preview vs the photo's pixels: {same} same, {differ} differ, {other_shape} another shape, \
         {unreadable} unreadable"
    );
}

/// The memory in kB, as macOS counts it (0 if unavailable).
#[cfg(target_os = "macos")]
fn rss_kb() -> usize {
    blik_core::os::footprint().map_or(0, |b| (b >> 10) as usize)
}

/// Current resident set size in kB from /proc/self/status (0 if unavailable, e.g. non-Linux).
#[cfg(not(target_os = "macos"))]
fn rss_kb() -> usize {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse().ok())
        })
        .unwrap_or(0)
}

/// `--selftest-cull`'s sandbox, and how it went.
struct CullTest<'a> {
    dir: &'a Path,
    pl: Playlist,
    /// How many files the list had at the start.
    len: usize,
    targets: [Option<PathBuf>; 9],
    undo: Option<cull::CullOp>,
    ok: bool,
}

impl CullTest<'_> {
    fn check(&mut self, cond: bool, what: &str) {
        println!("  [{}] {what}", if cond { "OK " } else { "FAIL" });
        self.ok &= cond;
    }

    /// Move current -> slot 1, then undo.
    fn move_and_undo(&mut self) {
        let name = self.pl.current().unwrap().source.label();
        let o = cull::send_targets(
            &mut self.pl,
            &self.targets,
            &mut self.undo,
            1,
            false,
            &CompanionRule::builtin(),
        );
        println!("CULL {}", o.status);
        self.check(
            self.pl.len() == self.len - 1,
            "move removed the item from the list",
        );
        self.check(
            self.dir.join("bin1").join(&name).exists(),
            "moved file landed in bin1",
        );
        self.check(!self.dir.join(&name).exists(), "moved file left the inbox");
        let o = cull::undo_last(&mut self.pl, &mut self.undo);
        println!("UNDO {}", o.status);
        self.check(self.pl.len() == self.len, "undo restored the list length");
        self.check(
            self.dir.join(&name).exists(),
            "undo moved the file back to the inbox",
        );
        self.check(
            !self.dir.join("bin1").join(&name).exists(),
            "undo emptied bin1",
        );
    }

    /// Move again, seed an occupant at the original path, undo must REFUSE (never clobber), keep the entry
    /// for a retry, and add no phantom list entry; clearing the occupant lets the retry succeed.
    fn undo_onto_a_file(&mut self) {
        let name = self.pl.current().unwrap().source.label();
        let len_before = self.pl.len();
        let o = cull::send_targets(
            &mut self.pl,
            &self.targets,
            &mut self.undo,
            1,
            false,
            &CompanionRule::builtin(),
        );
        println!("CULL {}", o.status);
        std::fs::write(self.dir.join(&name), b"occupant")
            .unwrap_or_else(|e| eprintln!("seed: {e}"));
        let o = cull::undo_last(&mut self.pl, &mut self.undo);
        println!("UNDO {}", o.status);
        self.check(
            o.status.contains("1 failed (u retries)"),
            "undo onto an occupied original is refused + retryable",
        );
        self.check(
            std::fs::read(self.dir.join(&name)).ok().as_deref() == Some(b"occupant"),
            "the occupant was not overwritten",
        );
        self.check(
            self.pl.len() == len_before - 1,
            "no phantom list entry for the unrestored file",
        );
        self.check(
            self.undo.is_some(),
            "the failed entry stays in the undo record",
        );
        std::fs::remove_file(self.dir.join(&name)).unwrap_or_else(|e| eprintln!("unseed: {e}"));
        let o = cull::undo_last(&mut self.pl, &mut self.undo);
        println!("UNDO {}", o.status);
        self.check(
            self.pl.len() == len_before && self.dir.join(&name).exists(),
            "the retry restored the file + list entry",
        );
    }

    /// Copy current -> slot 2, then undo.
    fn copy_and_undo(&mut self) {
        let name = self.pl.current().unwrap().source.label();
        let o = cull::send_targets(
            &mut self.pl,
            &self.targets,
            &mut self.undo,
            2,
            true,
            &CompanionRule::builtin(),
        );
        println!("CULL {}", o.status);
        self.check(self.pl.len() == self.len, "copy did not change the list");
        self.check(
            self.dir.join(&name).exists(),
            "copy left the original in the inbox",
        );
        self.check(
            self.dir.join("bin2").join(&name).exists(),
            "copy landed in bin2",
        );
        let o = cull::undo_last(&mut self.pl, &mut self.undo);
        println!("UNDO {}", o.status);
        self.check(
            !self.dir.join("bin2").join(&name).exists(),
            "undo removed the copy",
        );
        self.check(
            self.dir.join(&name).exists(),
            "original still present after copy-undo",
        );
    }

    /// Trash current, then undo (round-trips the XDG trash).
    fn trash_and_undo(&mut self) {
        let name = self.pl.current().unwrap().source.label();
        let o = cull::trash_targets(
            &mut self.pl,
            &mut self.undo,
            false,
            &CompanionRule::builtin(),
        );
        println!("CULL {}", o.status);
        self.check(
            self.pl.len() == self.len - 1,
            "trash removed the item from the list",
        );
        self.check(
            !self.dir.join(&name).exists(),
            "trashed file left the inbox",
        );
        let o = cull::undo_last(&mut self.pl, &mut self.undo);
        println!("UNDO {}", o.status);
        self.check(self.pl.len() == self.len, "undo restored the list length");
        self.check(
            self.dir.join(&name).exists(),
            "undo restored the file from the trash",
        );
    }

    /// Batch: mark several, cull them in one keystroke, undo restores all + auto-unmark.
    fn batch_and_undo(&mut self) {
        if self.pl.len() >= 3 {
            let before = self.pl.len();
            let ids: Vec<u64> = self.pl.items().iter().take(3).map(|it| it.id).collect();
            let names: Vec<String> = ids
                .iter()
                .filter_map(|id| self.pl.get(*id).map(|it| it.source.label()))
                .collect();
            for id in &ids {
                self.pl.mark_toggle(*id);
            }
            self.check(self.pl.marked_count() == 3, "marked 3 images");
            let o = cull::trash_targets(
                &mut self.pl,
                &mut self.undo,
                false,
                &CompanionRule::builtin(),
            );
            println!("CULL {}", o.status);
            self.check(
                self.pl.len() == before - 3,
                "batch trash removed 3 from the list",
            );
            self.check(
                self.pl.marked_count() == 0,
                "batch trash auto-unmarked the 3",
            );
            self.check(
                names.iter().all(|n| !self.dir.join(n).exists()),
                "all 3 left the inbox",
            );
            let o = cull::undo_last(&mut self.pl, &mut self.undo);
            println!("UNDO {}", o.status);
            self.check(self.pl.len() == before, "undo restored all 3");
            self.check(
                names.iter().all(|n| self.dir.join(n).exists()),
                "all 3 back in the inbox",
            );
        }
    }

    /// T-049: 50 files moved to another filesystem (the temp dir, when it is one) on a worker thread while
    /// this thread keeps polling like the window does, then the undo the same way.
    fn across_filesystems(&mut self) {
        let xdev = self.dir.join("xdev");
        let bin = std::env::temp_dir().join(format!("blik-selftest-xdev-{}", std::process::id()));
        let made =
            std::fs::create_dir_all(&xdev).and_then(|()| blik_core::os::new_private_dir(&bin));
        self.check(made.is_ok(), "made the cross-device sandbox and bin");
        if made.is_err() {
            // a bin that is there already is somebody else's
            return;
        }
        let bytes_of =
            |i: usize| -> Vec<u8> { (0..2 << 20).map(|k| (k * 31 + i * 7) as u8).collect() };
        let names: Vec<PathBuf> = (0..50)
            .map(|i| xdev.join(format!("x_{i:02}.bin")))
            .collect();
        for (i, f) in names.iter().enumerate() {
            std::fs::File::create_new(f)
                .and_then(|mut f| std::io::Write::write_all(&mut f, &bytes_of(i)))
                .unwrap_or_else(|e| eprintln!("seed {}: {e}", f.display()));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let dev = |p: &Path| std::fs::metadata(p).map(|m| m.dev()).ok();
            if dev(&xdev) == dev(&bin) {
                println!(
                    "  note: {} is on the sandbox's filesystem - the copy path is not exercised",
                    bin.display()
                );
            } else {
                println!("  cross-device: {} -> {}", xdev.display(), bin.display());
            }
        }
        let mut xpl = Playlist::new(names.iter().cloned().map(Source::File), 0);
        let ids: Vec<ItemId> = xpl.items().iter().map(|it| it.id).collect();
        let mut xundo: Option<cull::CullOp> = None;
        let rule = CompanionRule::builtin();
        match cull::plan_send(&xpl, &ids, &bin, false, "xdev", &rule) {
            Ok(job) => {
                let (done, ticks, gap, ms) = selftest_run_async(job);
                let (o, _) = cull::apply(&mut xpl, &mut xundo, done);
                println!("CULL {}", o.status);
                println!("  moved 50 x 2 MB in {ms:.0} ms, polling thread longest gap {gap:.1} ms");
                self.check(ticks == 50, "one progress tick per file");
                self.check(gap < 50.0, "the polling thread never waited 50 ms");
                self.check(
                    xpl.is_empty(),
                    "the list lost all 50 when the result landed",
                );
                self.check(
                    names.iter().enumerate().all(|(i, f)| {
                        !f.exists()
                            && std::fs::read(bin.join(f.file_name().unwrap())).ok()
                                == Some(bytes_of(i))
                    }),
                    "all 50 in the bin, byte for byte, none left behind",
                );
            }
            Err(o) => self.check(false, &format!("plan the move: {}", o.status)),
        }
        match cull::plan_undo(&mut xundo, true) {
            Ok(job) => {
                let (done, _, gap, ms) = selftest_run_async(job);
                let (o, _) = cull::apply(&mut xpl, &mut xundo, done);
                println!("UNDO {} ({ms:.0} ms, longest gap {gap:.1} ms)", o.status);
                self.check(
                    xpl.items().iter().map(|it| it.id).collect::<Vec<_>>() == ids,
                    "undo put all 50 back in their order",
                );
                self.check(
                    names
                        .iter()
                        .enumerate()
                        .all(|(i, f)| std::fs::read(f).ok() == Some(bytes_of(i))),
                    "undo brought every file back byte for byte",
                );
                self.check(
                    std::fs::read_dir(&bin).map(|d| d.count()).ok() == Some(0),
                    "undo emptied the bin",
                );
            }
            Err(o) => self.check(false, &format!("plan the undo: {}", o.status)),
        }
        for d in [&xdev, &bin] {
            std::fs::remove_dir_all(d).unwrap_or_else(|e| eprintln!("clean {}: {e}", d.display()));
        }
    }
}

/// Headless, DESTRUCTIVE cull smoke: drive the real `cull::` functions (move/copy/trash + undo) over a
/// throwaway sandbox and assert the filesystem + list effects. Refuses to run unless the dir holds a
/// `.blik-cull-sandbox` sentinel (so it can never touch real photos). Returns a process exit code.
pub(crate) fn run_selftest_cull(dir: &Path) -> i32 {
    // The trash records absolute originals; a relative sandbox path (the one gen_cull_sandbox.sh
    // prints) made every undo-from-trash miss ("not found in trash"). The GUI already does this.
    let dir = &absolute_dir(dir);
    if !dir.join(".blik-cull-sandbox").exists() {
        eprintln!(
            "blik: refusing --selftest-cull: {} has no .blik-cull-sandbox sentinel. \
             This test TRASHES and MOVES files - point it only at a throwaway sandbox \
             (see scripts/gen_cull_sandbox.sh).",
            dir.display()
        );
        return 2;
    }
    let files = scan_dir(dir);
    if files.len() < 2 {
        eprintln!(
            "blik: --selftest-cull needs at least 2 images in {}",
            dir.display()
        );
        return 2;
    }
    // Keep the trash round-trip out of the user's real trash: the `trash` crate puts a file that lives on
    // the home filesystem into `$XDG_DATA_HOME/Trash`, so point that at the sandbox. (A sandbox on another
    // mount uses that mount's `.Trash-<uid>` regardless.) Single-threaded here, so setting the env is safe.
    std::env::set_var("XDG_DATA_HOME", dir.join("xdg-data"));
    let pl = Playlist::new(files.into_iter().map(Source::File), 0);
    let mut targets: [Option<PathBuf>; 9] = std::array::from_fn(|_| None);
    targets[0] = Some(dir.join("bin1"));
    targets[1] = Some(dir.join("bin2"));
    let mut t = CullTest {
        dir,
        len: pl.len(),
        pl,
        targets,
        undo: None,
        ok: true,
    };
    t.move_and_undo();
    t.undo_onto_a_file();
    t.copy_and_undo();
    t.trash_and_undo();
    t.batch_and_undo();
    t.across_filesystems();
    println!("selftest-cull: {}", if t.ok { "PASS" } else { "FAIL" });
    i32::from(!t.ok)
}

/// `--selftest-cull`'s worker: run `job` on its own thread while this one polls every 5 ms, as the
/// window does. Returns the result, the progress ticks, this thread's longest gap between polls and
/// the run time (ms).
fn selftest_run_async(job: cull::CullJob) -> (cull::CullDone, usize, f64, f64) {
    let (tx, rx) = std::sync::mpsc::channel();
    let t = Instant::now();
    let worker = std::thread::spawn(move || {
        job.run(&|| {
            let _ = tx.send(());
        })
    });
    let (mut ticks, mut longest, mut last) = (0, Duration::ZERO, Instant::now());
    loop {
        match rx.recv_timeout(Duration::from_millis(5)) {
            Ok(()) => ticks += 1,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
        longest = longest.max(last.elapsed());
        last = Instant::now();
    }
    let done = worker.join().expect("the cull worker panicked");
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    (done, ticks, ms(longest), ms(t.elapsed()))
}
