//! The order of the list: sorting, groups, and the two passes that read every file first (sharpness and time).

use crate::App;
use blik_core::details::{sorted, turned_round, type_of};
use blik_core::input::OrderPick;
use blik_core::{units, ItemId};
use eframe::egui;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The read of every file for an order by pixels or by size (T-613).
pub(crate) struct FactsRun {
    done: usize,
    total: usize,
    started: Instant,
    sorted_at: Instant,
    dirty: bool,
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
    /// For pictures that joined the list: nothing is said of it.
    quiet: bool,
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
    /// For pictures that joined the list: nothing is said of it.
    quiet: bool,
}

/// How often landings re-sort the list while the pass runs (D-257): often enough to watch it fill,
/// rarely enough that the grid does not jump under the pointer each picture.
#[cfg(feature = "wasm")]
const SHARP_RESORT: Duration = Duration::from_millis(500);

/// "by name" as what was done; the folder's own order is no "by".
fn sorted_words(words: &str) -> String {
    match words.starts_with("by ") {
        true => format!("sorted {words}"),
        false => words.to_string(),
    }
}

impl App {
    /// shift+o (T-164, D-253; T-232, D-280; T-327, D-341 R4): sharpest first, measured by the folder
    /// pass, then by colour (the pass's largest swatch), then by capture time, then the list's own
    /// order again. The pass starts at the first shift+o on a list and keeps running when the order
    /// goes back (its numbers serve alt+m). A step whose plugin is off (or a build without plugins)
    /// is left out, and the line says so; the time step needs no plugin.
    pub(crate) fn sort_next(&mut self, ctx: &egui::Context) {
        self.turned = false;
        if self.sharp_base.is_some() && self.sort_by == OrderPick::Colour {
            self.sort_by_time(ctx, "");
            return;
        }
        if self.sharp_base.is_some() && self.sort_by == OrderPick::Sharpest && !self.show_colours {
            self.sort_by_time(
                ctx,
                " (sorting by colour needs the colours plugin: [plugins] wasm, colours)",
            );
            return;
        }
        if self.sharp_base.is_some() && self.sort_by == OrderPick::Sharpest && self.show_colours {
            self.sort_by = OrderPick::Colour;
            self.apply_order();
            self.status = Some(match self.sharp_state {
                blik_core::sharpness::PassState::Running { done, total } => {
                    format!("sorting by colour, measuring {done} / {total} ...")
                }
                _ => "sorted by colour".into(),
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
                " (sorting by sharpness and by colour needs a build with plugins, cargo feature `wasm`)",
            );
        }
        #[cfg(feature = "wasm")]
        {
            use blik_core::sharpness::PassState;
            if !self.show_assess {
                self.sort_by_time(
                    ctx,
                    " (sorting by sharpness needs the assess plugin: [plugins] wasm, assess)",
                );
                return;
            }
            if let Err(e) = self.start_sharp_pass(ctx) {
                self.alert(format!("sort by sharpness: {e}"));
                return;
            }
            // with a filter on, the hidden pictures keep their places in the base (T-200)
            self.sharp_base = Some(self.own_order_all());
            self.sort_by = OrderPick::Sharpest;
            self.apply_order();
            self.status = Some(match self.sharp_state {
                PassState::Running { done, total } => {
                    format!("sorting by sharpness, measuring {done} / {total} ...")
                }
                _ => "sorted by sharpness".into(),
            });
            if self.verbose {
                println!("blik: order sharpest first");
            }
        }
    }

    /// The order there is.
    pub(crate) fn order_now(&self) -> OrderPick {
        if self.sharp_base.is_some() {
            self.sort_by
        } else {
            OrderPick::List
        }
    }

    /// `order_*`, `order_reverse` and the headings of the details list (T-332, T-613): that order, from its usual end
    /// or `turned` round.
    pub(crate) fn order_facing(&mut self, pick: OrderPick, turned: bool, ctx: &egui::Context) {
        let was = self.turned;
        if self.order_now() == pick && was == turned && pick != OrderPick::List {
            let name = blik_core::palette::order_pick_name(pick);
            let turned = self.turned_words();
            self.status = Some(format!("sorted {name}{turned} already"));
            if self.verbose {
                println!("blik: order {name}{turned} already");
            }
            return;
        }
        self.turned = turned;
        match pick {
            OrderPick::List if !turned => self.order_list_own(),
            OrderPick::Time => self.sort_by_time(ctx, ""),
            OrderPick::Sharpest | OrderPick::Colour => self.order_by_pass(pick, ctx),
            _ => self.order_by_key(pick, ctx),
        }
        // refused: the list has the order it had
        if self.order_now() != pick {
            self.turned = was;
        }
    }

    /// An order by what the names, the files or their sidecars tell.
    fn order_by_key(&mut self, pick: OrderPick, ctx: &egui::Context) {
        if self.sharp_base.is_none() {
            // with a filter on, the hidden pictures keep their places in the base (T-200)
            self.sharp_base = Some(self.own_order_all());
        }
        self.sort_by = pick;
        if pick == OrderPick::Rating && !self.list_filter.sidecars_asked() {
            self.start_sidecar_read(ctx);
        }
        self.facts_asked = None;
        self.ask_facts(ctx);
        self.apply_order();
        self.say_order();
        if self.verbose {
            println!("blik: order {}{}", self.order_words(), self.turned_words());
        }
    }

    /// The order on the plate, with what is still to be read for it.
    fn say_order(&mut self) {
        let mut line = format!(
            "{}{}",
            sorted_words(self.order_words()),
            self.turned_words()
        );
        if let Some(run) = &self.facts_run {
            let done = units::count(run.done, run.total);
            line += &format!(", reading {done} / {} ...", run.total);
        } else if self.sort_by == OrderPick::Rating && !self.list_filter.sidecars_read() {
            line += ", reading the ratings ...";
        }
        self.status = Some(line);
    }

    /// The sidecars came in, all of them at `first`: the order by rating has something to go by.
    pub(crate) fn ratings_read(&mut self, first: bool) {
        if self.order_now() == OrderPick::Rating {
            self.apply_order();
            if first {
                self.say_order();
            }
        }
    }

    /// An order by pixels or by size needs every file of the list: read the ones nobody read, once a change of it.
    fn ask_facts(&mut self, ctx: &egui::Context) {
        let now = Some(self.playlist.changes());
        let needs = matches!(self.order_now(), OrderPick::Pixels | OrderPick::Size);
        if !needs || self.facts_run.is_some() || self.facts_asked == now {
            return;
        }
        self.facts_asked = now;
        let all = self.playlist.items().iter();
        let all = all.chain(self.list_filter.aside_items());
        let total = self.file_facts.read_whole(all, ctx);
        if total > 0 {
            let now = Instant::now();
            self.facts_run = Some(FactsRun {
                done: 0,
                total,
                started: now,
                sorted_at: now,
                dirty: false,
            });
        }
    }

    /// Each frame: what the files told into the order, at most every `TIME_RESORT` and at the end.
    fn poll_facts(&mut self, ctx: &egui::Context) {
        if !matches!(self.order_now(), OrderPick::Pixels | OrderPick::Size) {
            if self.facts_run.take().is_some() {
                self.file_facts.stop_whole();
            }
            return;
        }
        self.ask_facts(ctx);
        let Some(mut run) = self.facts_run.take() else {
            return;
        };
        let (n, goes_on) = self.file_facts.take_whole();
        run.done += n;
        run.dirty |= n > 0;
        if run.dirty && (!goes_on || run.sorted_at.elapsed() >= TIME_RESORT) {
            self.apply_order();
            run.sorted_at = Instant::now();
            run.dirty = false;
        }
        if goes_on {
            self.facts_run = Some(run);
            if n > 0 {
                self.say_order();
            }
            return;
        }
        if self.verbose {
            let ms = run.started.elapsed().as_secs_f64() * 1000.0;
            println!("blik: facts pass {} files, {ms:.0} ms", run.done);
        }
        self.say_order();
    }

    /// shift+o back to the list's own order, from any of its other states (and `order_list`).
    pub(crate) fn order_list_own(&mut self) {
        self.turned = false;
        if let Some(base) = self.sharp_base.take() {
            self.sort_by = OrderPick::Sharpest;
            self.playlist.reorder(&base);
            self.after_reorder();
        }
        self.status = Some("default order".into());
        if self.verbose {
            println!("blik: order list");
        }
    }

    /// shift+o's time step (T-327, D-341 R4): oldest first by capture time (EXIF, else the file's
    /// time), read on the workers; `skipped` names a step left out on the way here.
    pub(crate) fn sort_by_time(&mut self, ctx: &egui::Context, skipped: &str) {
        if self.cap_pass.is_none() && self.cap_note.is_none() {
            if let Err(e) = self.start_time_pass(ctx) {
                self.alert(format!("sort by date taken: {e}"));
                return;
            }
        }
        if self.sharp_base.is_none() {
            // with a filter on, the hidden pictures keep their places in the base (T-200)
            self.sharp_base = Some(self.own_order_all());
        }
        self.sort_by = OrderPick::Time;
        self.apply_order();
        let turned = self.turned_words();
        self.status = Some(match &self.cap_pass {
            Some(run) => {
                let (done, total) = run.progress();
                let done = units::count(done, total);
                format!("sorted by date taken{turned}, reading {done} / {total} ...{skipped}")
            }
            None => format!(
                "sorted by date taken{turned}{}{skipped}",
                self.cap_note.as_deref().unwrap_or("")
            ),
        });
        if self.verbose {
            println!("blik: order by time{turned}{skipped}");
        }
    }

    /// T-328 (D-341 R5): the shown list's time groups, only in shift+o's time order (the list is then
    /// oldest first, so a gap is a pause in shooting); none in any other order.
    pub(crate) fn refresh_groups(&mut self) {
        self.group_starts.clear();
        if self.order_now() != OrderPick::Time {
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
            self.alert("time groups: only when sorted by date taken (shift+o until \"sorted by date taken\")");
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
            quiet: false,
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
        let by_time = self.order_now() == OrderPick::Time;
        let turned = self.turned_words();
        if by_time && run.dirty && (finished || run.sorted_at.elapsed() >= TIME_RESORT) {
            self.apply_order();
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
            if by_time && !run.quiet {
                self.status = Some(format!("sorted by date taken{turned}{note}"));
            }
            self.cap_note = Some(note);
            return;
        }
        if landed && by_time && !run.quiet {
            let (done, total) = run.progress();
            self.status = Some(format!(
                "sorted by date taken{turned}, reading {} / {total} ...",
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
        if self.sharp_pass.is_some() || (self.sharp_state != PassState::None && !self.sharp_lacks())
        {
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
            quiet: false,
        });
        Ok(())
    }

    /// A picture of the list was not measured: it came after the pass.
    #[cfg(feature = "wasm")]
    fn sharp_lacks(&self) -> bool {
        self.any_file(|p| !self.sharp_results.has(p))
    }

    /// Whether `is` holds for a file of the list, a hidden one too.
    fn any_file(&self, is: impl Fn(&Path) -> bool) -> bool {
        let mut all = self
            .playlist
            .items()
            .iter()
            .chain(self.list_filter.aside_items());
        all.any(|it| it.source.path().is_some_and(&is))
    }

    /// Pictures that came after a pass over the list are read too, once the order or the filter goes by what it tells
    /// (T-624): they stood at the end, as without a time or a number, until the folder was opened again.
    fn passes_follow(&mut self, ctx: &egui::Context) {
        let now = self.playlist.changes();
        if self.passes_seen == now {
            return;
        }
        let order = self.order_now();
        if order == OrderPick::Time && self.cap_note.is_some() && self.cap_pass.is_none() {
            self.passes_seen = now;
            if self.any_file(|p| !self.cap_times.contains_key(p)) {
                if let Err(e) = self.start_time_pass(ctx) {
                    self.alert(format!("sort by date taken: {e}"));
                }
                if let Some(run) = &mut self.cap_pass {
                    run.quiet = true;
                }
            }
        }
        #[cfg(feature = "wasm")]
        if (matches!(order, OrderPick::Sharpest | OrderPick::Colour)
            || self.list_filter.asks_screenshots())
            && self.sharp_state == blik_core::sharpness::PassState::Done
        {
            self.passes_seen = now;
            if let Err(e) = self.start_sharp_pass(ctx) {
                self.alert(format!("sharpness: {e}"));
            }
            if let Some(run) = &mut self.sharp_pass {
                run.quiet = true;
            }
        }
    }

    /// Sort the list by `sort_by` over `sharp_base` (the list's own order): what nothing is known of
    /// follows in that order. Ids that left the list drop out of the base; ids that arrived join its end.
    pub(crate) fn apply_order(&mut self) {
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
        let label_of = |id: &ItemId| by_id.get(id).map(|it| it.source.label());
        let turned = self.turned;
        let ends = |order: Vec<usize>, known: &dyn Fn(usize) -> bool| match turned {
            true => turned_round(order, known),
            false => order,
        };
        let order = match self.sort_by {
            OrderPick::List => ends((0..base.len()).collect(), &|_| true),
            OrderPick::Name => {
                let name = |id| match path_of(id) {
                    Some(p) => Some(p.to_path_buf()),
                    None => label_of(id).map(PathBuf::from),
                };
                let names: Vec<Option<PathBuf>> = base.iter().map(name).collect();
                let by = |a: &PathBuf, b: &PathBuf| blik_core::natural_path_cmp(a, b);
                ends(sorted(&names, by), &|i| names[i].is_some())
            }
            OrderPick::Type => {
                let kind = |id| label_of(id).map(|l| type_of(&l).to_ascii_lowercase());
                let kinds: Vec<Option<String>> = base
                    .iter()
                    .map(|id| kind(id).filter(|k| !k.is_empty()))
                    .collect();
                ends(sorted(&kinds, |a, b| a.cmp(b)), &|i| kinds[i].is_some())
            }
            by @ (OrderPick::Pixels | OrderPick::Size | OrderPick::Rating) => {
                let facts = |id: &ItemId| self.file_facts.get(*id);
                let of = |id: &ItemId| match by {
                    OrderPick::Size => facts(id)?.bytes,
                    OrderPick::Pixels => facts(id)?.dims.map(|(w, h)| u64::from(w) * u64::from(h)),
                    _ => self.list_filter.stars(path_of(id)?).map(|n| n as u64),
                };
                let numbers: Vec<Option<u64>> = base.iter().map(of).collect();
                // the largest first
                ends(sorted(&numbers, |a, b| b.cmp(a)), &|i| numbers[i].is_some())
            }
            OrderPick::Sharpest => {
                let values: Vec<Option<f32>> = base
                    .iter()
                    .map(|id| path_of(id).and_then(|p| self.sharp_results.sharpness(p)))
                    .collect();
                ends(blik_core::sharpness::order(&values), &|i| {
                    values[i].is_some()
                })
            }
            OrderPick::Colour => {
                let swatches: Vec<Option<[u8; 3]>> = base
                    .iter()
                    .map(|id| path_of(id).and_then(|p| self.sharp_results.swatch(p)))
                    .collect();
                ends(blik_core::sharpness::colour_order(&swatches), &|i| {
                    swatches[i].is_some()
                })
            }
            OrderPick::Time => {
                let of = |id| self.cap_times.get(path_of(id)?).copied().flatten();
                let times: Vec<Option<blik_core::organize::CaptureDate>> =
                    base.iter().map(|id| of(id).map(|c| c.date)).collect();
                ends(blik_core::capture::time_order(&times), &|i| {
                    times[i].is_some()
                })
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

    /// `[view] sort` is another one: the folder's list in that order. On a thread, since two of the orders ask the disk
    /// about every file. An order picked for the session stays, laid over the new one.
    pub(crate) fn sort_again(&mut self) {
        let generation = self.playlist.generation();
        if self.folder_list != Some(generation) {
            return; // a list somebody gave has its own order
        }
        let mut of = self.list_filter.aside_by_id();
        of.extend(self.playlist.items().iter().map(|it| (it.id, it)));
        let path = |it: &blik_core::playlist::Item| it.source.path().map(PathBuf::from);
        let of = of.into_iter().filter_map(|(id, it)| Some((path(it)?, id)));
        let of: HashMap<PathBuf, ItemId> = of.collect();
        let (key, reverse, wake) = (self.sort, self.sort_reverse, self.wake_ctx.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut files: Vec<PathBuf> = of.keys().cloned().collect();
            files.sort(); // as a folder is read: what the key calls equal stays by its path
            blik_core::sort_paths(&mut files, key, reverse);
            let ids = files.iter().filter_map(|f| of.get(f).copied()).collect();
            blik_core::besteffort::send(&tx, ids);
            wake.request_repaint();
        });
        self.sorting = Some((generation, rx));
    }

    fn poll_sort_again(&mut self) {
        let Some((generation, rx)) = &self.sorting else {
            return;
        };
        let here = *generation == self.playlist.generation();
        let got = rx.try_recv();
        if here && matches!(got, Err(std::sync::mpsc::TryRecvError::Empty)) {
            return;
        }
        self.sorting = None;
        if let (Ok(ids), true) = (got, here) {
            if self.verbose {
                println!("blik: the folder's order again, {} files", ids.len());
            }
            self.own_order_to(ids);
        }
    }

    /// Each frame: the pass's landings, and the order again after an undo or a new file.
    pub(crate) fn poll_sharpness(&mut self, ctx: &egui::Context) {
        #[cfg(feature = "wasm")]
        self.poll_pass();
        self.poll_time_pass();
        self.poll_sort_again();
        self.poll_facts(ctx);
        self.passes_follow(ctx);
        if self.sharp_base.is_some() && self.playlist.len() != self.sharp_len {
            self.apply_order();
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
        let sorted = matches!(self.order_now(), OrderPick::Sharpest | OrderPick::Colour);
        if sorted && run.dirty && (finished || run.sorted_at.elapsed() >= SHARP_RESORT) {
            self.apply_order();
            run.sorted_at = Instant::now();
            run.dirty = false;
        }
        let what = match self.order_now() {
            OrderPick::Sharpest => format!("sort by sharpness{}", self.turned_words()),
            OrderPick::Colour => format!("sort by colour{}", self.turned_words()),
            _ => "sharpness".to_string(),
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
            if !run.quiet {
                self.status = Some(format!(
                    "{what}: {} of {total} measured",
                    run.measured + run.unchanged
                ));
            }
            if std::mem::take(&mut self.keep_sharp_pending) {
                self.keep_sharpest_now();
            }
            return;
        }
        if landed && !run.quiet {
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
                    "{} less sharp than {line:.0} selected ({} selected)",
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
            if self.sharp_state == PassState::Done && !self.sharp_lacks() {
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
                    "alt+d: measuring {done} / {total}, then they are selected"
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
                        "{} near duplicates selected, the sharpest of {} groups kept ({} selected)",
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
