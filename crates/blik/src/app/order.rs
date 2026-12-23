//! The order of the list: sorting, groups, and the two passes that read every file first (sharpness and time).

use crate::App;
use blik_core::{units, ItemId};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// shift+o's order (T-164, T-232, T-327): sharpest first, by the largest swatch's hue (D-280), or
/// by capture time (D-341 R4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SortBy {
    Sharp,
    Colour,
    Time,
}

/// T-327's capture-time pass and its counts for the plate and the `--verbose` line.
pub(crate) struct TimeRun {
    pass: blik_core::pass::Pass<Option<blik_core::capture::Captured>>,
    /// The list's pictures, and how many of their times were known before.
    total: usize,
    known: usize,
    pub(crate) started: Instant,
    /// When reads last re-sorted the list (at most every `TIME_RESORT`).
    sorted_at: Instant,
    /// Times read since the list was last sorted.
    dirty: bool,
    exif: usize,
    file_time: usize,
    without: usize,
}

impl TimeRun {
    /// The times known, of how many.
    pub(crate) fn progress(&self) -> (usize, usize) {
        (self.known + self.pass.done(), self.total)
    }
}

/// How often the time pass's reads re-sort the list while it runs, as `SHARP_RESORT`.
const TIME_RESORT: Duration = Duration::from_millis(500);

/// T-164's folder pass and its numbers for the `--verbose` line at the end.
#[cfg(feature = "wasm")]
pub(crate) struct SharpRun {
    pass: blik_core::sharpness::Pass,
    started: Instant,
    /// When landings last re-sorted the list (at most every `SHARP_RESORT`).
    sorted_at: Instant,
    /// Numbers landed since the list was last sorted.
    dirty: bool,
    measured: usize,
    without: usize,
    unchanged: usize,
    measure_ms: f64,
    longest_frame: Duration,
}

/// How often landings re-sort the list while the pass runs (D-257): often enough to watch it fill,
/// rarely enough that the grid does not jump under the pointer each picture.
#[cfg(feature = "wasm")]
const SHARP_RESORT: Duration = Duration::from_millis(500);

impl App {
    /// shift+o (T-164, D-253; T-232, D-280; T-327, D-341 R4): sharpest first, measured by the folder
    /// pass, then by colour (the pass's largest swatch), then by capture time, then the list's own
    /// order again. The pass starts at the first shift+o on a list and keeps running when the order
    /// goes back (its numbers serve alt+m). A step whose plugin is off (or a build without plugins)
    /// is left out, and the line says so; the time step needs no plugin.
    pub(crate) fn sort_next(&mut self, ctx: &egui::Context) {
        if self.sharp_base.is_some() && self.sort_by == SortBy::Colour {
            self.sort_by_time(ctx, "");
            return;
        }
        if self.sharp_base.is_some() && self.sort_by == SortBy::Sharp && !self.show_colours {
            self.sort_by_time(
                ctx,
                " (by colour needs the colours plugin: [plugins] wasm, colours)",
            );
            return;
        }
        if self.sharp_base.is_some() && self.sort_by == SortBy::Sharp && self.show_colours {
            self.sort_by = SortBy::Colour;
            self.apply_sharp_order();
            self.status = Some(match self.sharp_state {
                blik_core::sharpness::PassState::Running { done, total } => {
                    format!("order: by colour, measuring {done} / {total} ...")
                }
                _ => "order: by colour".into(),
            });
            if self.verbose {
                println!("blik: order by colour");
            }
            return;
        }
        if self.sharp_base.is_some() {
            self.order_list_own();
            return;
        }
        #[cfg(not(feature = "wasm"))]
        {
            self.sort_by_time(
                ctx,
                " (sharpest first and by colour need a build with plugins, cargo feature `wasm`)",
            );
        }
        #[cfg(feature = "wasm")]
        {
            use blik_core::sharpness::PassState;
            if !self.show_assess {
                self.sort_by_time(
                    ctx,
                    " (sharpest first needs the assess plugin: [plugins] wasm, assess)",
                );
                return;
            }
            if let Err(e) = self.start_sharp_pass(ctx) {
                self.alert(format!("sort by sharpness: {e}"));
                return;
            }
            // with a filter on, the hidden pictures keep their places in the base (T-200)
            self.sharp_base = Some(self.own_order_all());
            self.apply_sharp_order();
            self.status = Some(match self.sharp_state {
                PassState::Running { done, total } => {
                    format!("sharpest first: measuring {done} / {total} ...")
                }
                _ => "sharpest first".into(),
            });
            if self.verbose {
                println!("blik: order sharpest first");
            }
        }
    }

    /// shift+o back to the list's own order, from any of its other states (and `order_list`).
    pub(crate) fn order_list_own(&mut self) {
        if let Some(base) = self.sharp_base.take() {
            self.sort_by = SortBy::Sharp;
            self.playlist.reorder(&base);
            self.after_reorder();
        }
        self.status = Some("order: the list's own".into());
        if self.verbose {
            println!("blik: order list");
        }
    }

    /// shift+o's time step (T-327, D-341 R4): oldest first by capture time (EXIF, else the file's
    /// time), read on the workers; `skipped` names a step left out on the way here.
    pub(crate) fn sort_by_time(&mut self, ctx: &egui::Context, skipped: &str) {
        if self.cap_pass.is_none() && self.cap_note.is_none() {
            if let Err(e) = self.start_time_pass(ctx) {
                self.alert(format!("order by time: {e}"));
                return;
            }
        }
        if self.sharp_base.is_none() {
            // with a filter on, the hidden pictures keep their places in the base (T-200)
            self.sharp_base = Some(self.own_order_all());
        }
        self.sort_by = SortBy::Time;
        self.apply_sharp_order();
        self.status = Some(match &self.cap_pass {
            Some(run) => {
                let (done, total) = run.progress();
                let done = units::count(done, total);
                format!("order: by time, reading {done} / {total} ...{skipped}")
            }
            None => format!(
                "order: by time{}{skipped}",
                self.cap_note.as_deref().unwrap_or("")
            ),
        });
        if self.verbose {
            println!("blik: order by time{skipped}");
        }
    }

    /// T-328 (D-341 R5): the shown list's time groups, only in shift+o's time order (the list is then
    /// oldest first, so a gap is a pause in shooting); none in any other order.
    fn refresh_groups(&mut self) {
        self.group_starts.clear();
        if self.sharp_base.is_none() || self.sort_by != SortBy::Time {
            return;
        }
        let times: Vec<Option<blik_core::organize::CaptureDate>> = self
            .playlist
            .items()
            .iter()
            .map(|it| {
                it.source
                    .path()
                    .and_then(|p| self.cap_times.get(p).copied().flatten())
                    .map(|c| c.date)
            })
            .collect();
        self.group_starts = blik_core::capture::group_starts(&times, self.group_gap_s);
    }

    /// ctrl+right / ctrl+left (T-328, D-341 R5): the first picture of the next / previous time group;
    /// the plate names the group the cursor lands in.
    pub(crate) fn group_jump(&mut self, forward: bool) {
        let len = self.playlist.len();
        let cursor = self.playlist.cursor();
        let Some((g, _, _)) = blik_core::capture::group_of(&self.group_starts, len, cursor) else {
            self.alert("time groups: in the time order only (shift+o until \"order: by time\")");
            return;
        };
        let target = if forward {
            self.group_starts.get(g + 1).copied()
        } else {
            g.checked_sub(1).map(|k| self.group_starts[k])
        };
        let Some(target) = target else {
            let end = if forward { "the last" } else { "the first" };
            self.status = Some(format!("{end} time group"));
            if self.verbose {
                println!("blik: group jump: {end} time group already");
            }
            return;
        };
        self.go(target);
        let at = self.playlist.cursor();
        if let Some((g, first, size)) = blik_core::capture::group_of(&self.group_starts, len, at) {
            let of = self.group_starts.len();
            let pictures = if size == 1 { "picture" } else { "pictures" };
            self.status = Some(format!("group {} of {of}, {size} {pictures}", g + 1));
            if self.verbose {
                println!(
                    "blik: group {} of {of}, {size} {pictures}, first at {}",
                    g + 1,
                    first + 1
                );
            }
        }
    }

    /// The capture-time pass over the whole list, the pictures a filter hides included (T-327).
    pub(crate) fn start_time_pass(&mut self, ctx: &egui::Context) -> std::io::Result<()> {
        let mut paths: Vec<PathBuf> = self
            .playlist
            .items()
            .iter()
            .filter_map(|it| it.source.path().map(Path::to_path_buf))
            .collect();
        paths.extend(self.list_filter.aside_paths());
        // the ones on screen were read for their bursts (T-463)
        let all = paths.len();
        let known: Vec<_> = paths.iter().filter_map(|p| self.cap_times.get(p)).collect();
        let by = |s| known.iter().filter(|c| c.map(|c| c.source) == s).count();
        let (exif, file_time, without) = (
            by(Some(blik_core::capture::Source::Exif)),
            by(Some(blik_core::capture::Source::FileTime)),
            by(None),
        );
        let known = known.len();
        paths.retain(|p| !self.cap_times.contains_key(p));
        let wake = ctx.clone();
        let pass =
            blik_core::capture::start(paths, self.sharp_workers, move || wake.request_repaint())?;
        let now = Instant::now();
        self.cap_pass = Some(TimeRun {
            pass,
            known,
            total: all,
            started: now,
            sorted_at: now,
            dirty: known > 0,
            exif,
            file_time,
            without,
        });
        // with nothing left to read no thread wakes the window
        ctx.request_repaint();
        Ok(())
    }

    /// Each frame while the time pass runs: its reads into `cap_times`, the order again at most
    /// every `TIME_RESORT` and at the end, the plate's line.
    fn poll_time_pass(&mut self) {
        use blik_core::capture::Source;
        let Some(mut run) = self.cap_pass.take() else {
            return;
        };
        let got = run.pass.take();
        let landed = !got.is_empty();
        for r in got {
            match r.got.map(|c| c.source) {
                Some(Source::Exif) => run.exif += 1,
                Some(Source::FileTime) => run.file_time += 1,
                None => run.without += 1,
            }
            self.cap_times.insert(r.path, r.got);
            run.dirty = true;
        }
        self.cap_changes += u64::from(landed);
        let finished = run.pass.finished();
        let by_time = self.sharp_base.is_some() && self.sort_by == SortBy::Time;
        if by_time && run.dirty && (finished || run.sorted_at.elapsed() >= TIME_RESORT) {
            self.apply_sharp_order();
            run.sorted_at = Instant::now();
            run.dirty = false;
        }
        if finished {
            let mut note = Vec::new();
            if run.file_time > 0 {
                note.push(format!("{} by the file's time", run.file_time));
            }
            if run.without > 0 {
                note.push(format!("{} without a time, last", run.without));
            }
            let note = if note.is_empty() {
                String::new()
            } else {
                format!(" ({})", note.join(", "))
            };
            if self.verbose {
                println!(
                    "blik: time pass {} read, {} by EXIF, {} by file time, {} without, {:.0} ms",
                    run.total,
                    run.exif,
                    run.file_time,
                    run.without,
                    run.started.elapsed().as_secs_f64() * 1000.0
                );
            }
            if by_time {
                self.status = Some(format!("order: by time{note}"));
            }
            self.cap_note = Some(note);
            return;
        }
        if landed && by_time {
            let (done, total) = run.progress();
            self.status = Some(format!(
                "order: by time, reading {} / {total} ...",
                units::count(done, total)
            ));
        }
        self.cap_pass = Some(run);
    }

    /// The folder pass over the list (T-164), unless it already ran or runs for this list: shift+o
    /// and alt+d start it.
    #[cfg(feature = "wasm")]
    pub(crate) fn start_sharp_pass(&mut self, ctx: &egui::Context) -> std::io::Result<()> {
        use blik_core::sharpness::{Pass, PassState};
        if self.sharp_pass.is_some() || self.sharp_state != PassState::None {
            return Ok(());
        }
        // the shown pictures first, then those a filter hides (T-200): the order covers them all
        let mut paths: Vec<PathBuf> = self
            .playlist
            .items()
            .iter()
            .filter_map(|it| it.source.path().map(Path::to_path_buf))
            .collect();
        paths.extend(self.list_filter.aside_paths());
        let total = paths.len();
        let wake = ctx.clone();
        let pass = Pass::start(
            paths,
            self.sharp_results.stamps(),
            self.sharp_workers,
            blik_core::sharpness::Extra {
                screenshot: self.show_screenshot,
                colours: self.show_colours,
            },
            move || wake.request_repaint(),
        )?;
        let now = Instant::now();
        self.sharp_state = PassState::Running { done: 0, total };
        self.sharp_pass = Some(SharpRun {
            pass,
            started: now,
            sorted_at: now,
            dirty: false,
            measured: 0,
            without: 0,
            unchanged: 0,
            measure_ms: 0.0,
            longest_frame: Duration::ZERO,
        });
        Ok(())
    }

    /// Sort the list sharpest first over `sharp_base` (the list's own order): pictures without a
    /// number follow in that order. Ids that left the list drop out of the base; ids that arrived
    /// join its end.
    pub(crate) fn apply_sharp_order(&mut self) {
        let Some(base) = self.sharp_base.as_mut() else {
            return;
        };
        let mut present: std::collections::HashSet<ItemId> =
            self.playlist.items().iter().map(|it| it.id).collect();
        // the pictures a filter hides keep their places in the base (T-200)
        present.extend(self.list_filter.aside_ids());
        base.retain(|id| present.contains(id));
        let known: std::collections::HashSet<ItemId> = base.iter().copied().collect();
        base.extend(
            self.playlist
                .items()
                .iter()
                .map(|it| it.id)
                .filter(|id| !known.contains(id)),
        );
        // by id once per ordering, not a scan of the list per picture
        let mut by_id = self.list_filter.aside_by_id();
        by_id.extend(self.playlist.items().iter().map(|it| (it.id, it)));
        let path_of = |id: &ItemId| by_id.get(id).and_then(|it| it.source.path());
        let order = match self.sort_by {
            SortBy::Sharp => {
                let values: Vec<Option<f32>> = base
                    .iter()
                    .map(|id| path_of(id).and_then(|p| self.sharp_results.sharpness(p)))
                    .collect();
                blik_core::sharpness::order(&values)
            }
            SortBy::Colour => {
                let swatches: Vec<Option<[u8; 3]>> = base
                    .iter()
                    .map(|id| path_of(id).and_then(|p| self.sharp_results.swatch(p)))
                    .collect();
                blik_core::sharpness::colour_order(&swatches)
            }
            SortBy::Time => {
                let of = |id| self.cap_times.get(path_of(id)?).copied().flatten();
                let times: Vec<Option<blik_core::organize::CaptureDate>> =
                    base.iter().map(|id| of(id).map(|c| c.date)).collect();
                blik_core::capture::time_order(&times)
            }
        };
        let ids: Vec<ItemId> = order.into_iter().map(|i| base[i]).collect();
        self.playlist.reorder(&ids);
        self.after_reorder();
    }

    /// The list's order changed under the cursor (which stays on its picture): the prefetch window
    /// follows, the grid scrolls to the cursor.
    pub(crate) fn after_reorder(&mut self) {
        self.refresh_groups();
        self.sharp_len = self.playlist.len();
        self.grid_scroll_to_cursor = true;
        self.refocus();
    }

    /// Each frame: the pass's landings, and the order again after an undo or a new file.
    pub(crate) fn poll_sharpness(&mut self) {
        #[cfg(feature = "wasm")]
        self.poll_pass();
        self.poll_time_pass();
        if self.sharp_base.is_some() && self.playlist.len() != self.sharp_len {
            self.apply_sharp_order();
        }
    }

    #[cfg(feature = "wasm")]
    fn poll_pass(&mut self) {
        use blik_core::sharpness::PassState;
        let Some(mut run) = self.sharp_pass.take() else {
            return;
        };
        run.longest_frame = run.longest_frame.max(self.frame_start.elapsed());
        let got = run.pass.take();
        let landed = !got.is_empty();
        for l in got {
            if l.skipped {
                run.unchanged += 1;
                continue;
            }
            run.measure_ms += l.ms;
            match l.stamp {
                Some(stamp) => {
                    let n = l.sharpness.ok();
                    if n.is_some() {
                        run.measured += 1;
                    } else {
                        run.without += 1;
                    }
                    let measured = blik_core::sharpness::Measured {
                        sharpness: n,
                        dhash: l.dhash,
                        screenshot: l.screenshot,
                        swatch: l.swatch,
                    };
                    self.sharp_results.insert(l.path, stamp, measured);
                }
                None => run.without += 1,
            }
            run.dirty = true;
        }
        let (done, total) = (run.pass.done(), run.pass.total());
        let finished = run.pass.finished();
        self.sharp_state = if finished {
            PassState::Done
        } else {
            PassState::Running { done, total }
        };
        let sorted = self.sharp_base.is_some();
        if sorted && run.dirty && (finished || run.sorted_at.elapsed() >= SHARP_RESORT) {
            self.apply_sharp_order();
            run.sorted_at = Instant::now();
            run.dirty = false;
        }
        let what = match (sorted, self.sort_by) {
            (true, SortBy::Sharp) => "sharpest first",
            (true, SortBy::Colour) => "by colour",
            (true, SortBy::Time) | (false, _) => "sharpness",
        };
        if finished {
            if self.verbose {
                let each = run.measure_ms / (run.measured + run.without).max(1) as f64;
                println!(
                    "blik: sharpness pass {} measured, {} without a number, {} unchanged, {:.0} ms, \
                     {each:.1} ms each, longest frame {:.1} ms",
                    run.measured,
                    run.without,
                    run.unchanged,
                    run.started.elapsed().as_secs_f64() * 1000.0,
                    run.longest_frame.as_secs_f64() * 1000.0
                );
            }
            self.status = Some(format!(
                "{what}: {} of {total} measured",
                run.measured + run.unchanged
            ));
            if std::mem::take(&mut self.keep_sharp_pending) {
                self.keep_sharpest_now();
            }
            return;
        }
        if landed {
            self.status = Some(format!("{what}: measuring {done} / {total} ..."));
        }
        self.sharp_pass = Some(run);
    }

    /// alt+m (T-164, D-253): mark every picture less sharp than the shown one; the marks it finds
    /// set are added to those already there. Refused until the pass is done.
    pub(crate) fn mark_below(&mut self) {
        let ids: Vec<ItemId> = self.playlist.items().iter().map(|it| it.id).collect();
        let values: Vec<Option<f32>> = self
            .playlist
            .items()
            .iter()
            .map(|it| {
                it.source
                    .path()
                    .and_then(|p| self.sharp_results.sharpness(p))
            })
            .collect();
        let shown = self.playlist.cursor();
        match blik_core::sharpness::below(self.sharp_state, &values, shown) {
            Ok(below) => {
                for &i in &below {
                    if !self.playlist.is_marked(ids[i]) {
                        self.playlist.mark_toggle(ids[i]);
                    }
                }
                let line = values[shown].unwrap_or_default();
                self.status = Some(format!(
                    "{} below sharp {line:.0} marked ({} marked)",
                    below.len(),
                    self.playlist.marked_count()
                ));
                if self.verbose {
                    let at: Vec<String> = below.iter().map(usize::to_string).collect();
                    println!(
                        "blik: mark_below {} marked at positions {}",
                        below.len(),
                        at.join(" ")
                    );
                }
            }
            Err(refusal) => {
                let line = refusal.line();
                if self.verbose {
                    println!("blik: mark_below refused: {line}");
                }
                self.alert(line);
            }
        }
    }

    /// alt+d (T-101, D-271): every picture of a near-duplicate group but its sharpest is marked,
    /// added to the marks already there. The pass starts when the list is not measured, and the
    /// marks follow when it is done.
    pub(crate) fn mark_dupes_keep_sharpest(&mut self, ctx: &egui::Context) {
        #[cfg(not(feature = "wasm"))]
        {
            let _ = ctx;
            self.alert("keep the sharpest needs a build with plugins (cargo feature `wasm`)");
        }
        #[cfg(feature = "wasm")]
        {
            use blik_core::sharpness::PassState;
            if !self.show_assess {
                self.alert("alt+d: the assess plugin is off ([plugins] wasm, assess)");
                return;
            }
            if self.sharp_state == PassState::Done {
                self.keep_sharpest_now();
                return;
            }
            if let Err(e) = self.start_sharp_pass(ctx) {
                self.alert(format!("alt+d: {e}"));
                return;
            }
            self.keep_sharp_pending = true;
            if let PassState::Running { done, total } = self.sharp_state {
                self.status = Some(format!(
                    "alt+d: measuring {done} / {total}, the marks follow"
                ));
            }
            if self.verbose {
                println!("blik: mark_dupes_keep_sharpest waits for the pass");
            }
        }
    }

    /// alt+d's marks, the pass done.
    #[cfg(feature = "wasm")]
    fn keep_sharpest_now(&mut self) {
        let ids: Vec<ItemId> = self.playlist.items().iter().map(|it| it.id).collect();
        let (values, hashes): (Vec<Option<f32>>, Vec<Option<u64>>) = self
            .playlist
            .items()
            .iter()
            .map(|it| match it.source.path() {
                Some(p) => (self.sharp_results.sharpness(p), self.sharp_results.dhash(p)),
                None => (None, None),
            })
            .unzip();
        match blik_core::sharpness::keep_sharpest(
            self.sharp_state,
            &values,
            &hashes,
            blik_core::dupes::DEFAULT_THRESHOLD,
        ) {
            Ok(kept) => {
                for &i in &kept.marks {
                    if !self.playlist.is_marked(ids[i]) {
                        self.playlist.mark_toggle(ids[i]);
                    }
                }
                self.status = Some(if kept.groups == 0 {
                    "alt+d: no near duplicates in the list".to_string()
                } else {
                    format!(
                        "{} near duplicates marked, the sharpest of {} groups kept ({} marked)",
                        kept.marks.len(),
                        kept.groups,
                        self.playlist.marked_count()
                    )
                });
                if self.verbose {
                    let at: Vec<String> = kept.marks.iter().map(usize::to_string).collect();
                    println!(
                        "blik: mark_dupes_keep_sharpest {} marked in {} groups at positions {}",
                        kept.marks.len(),
                        kept.groups,
                        at.join(" ")
                    );
                }
            }
            Err(refusal) => {
                let line = refusal.line_for("alt+d");
                if self.verbose {
                    println!("blik: mark_dupes_keep_sharpest refused: {line}");
                }
                self.alert(line);
            }
        }
    }
}
