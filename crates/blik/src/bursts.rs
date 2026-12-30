//! Bursts in the grid (T-463, D-424, DESIGN 46.5): an amber line joins the pictures taken right after each
//! other, a plate on the first one has their number, and a burst can be folded into one cell. The rule is
//! `blik_core::burst`; this file reads the times it asks for, keeps what is folded and draws. A folded cell
//! shows the picture under the cursor if that is one of its own, else its first, and every key acts on that one
//! picture; ctrl+g alone acts on the whole burst.

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use blik_core::burst::{self, At, Found, Run, Show};
use blik_core::capture::{self, Captured, Source as TimeFrom};
use blik_core::grid_layout::{Layout, INSET};
use blik_core::input::OrderPick;
use blik_core::pass::Pass;
use blik_core::playlist::Item;
use blik_core::scan::{is_video, SortKey};
use blik_core::{units, ItemId};
use eframe::egui;

use crate::{color, grid, App, Mode, TimeRun};

/// Threads that read the times around the screen: more gained nothing over a network mount.
const WORKERS: usize = 4;
/// The line's height, its distance from the cell's top (inside the padding over the picture), a dash and its gap.
const LINE_H: f32 = 3.0;
const LINE_TOP: f32 = 2.0;
const DASH: (f32, f32) = (8.0, 5.0);
/// How the line on the status plate starts while the whole list is read, and how long after the start it comes.
const READING: &str = "bursts: reading the times";
const SOON: Duration = Duration::from_millis(300);

/// What the bursts were last looked for in: the part of the list, the list's and the times' state.
type Asked = (Range<usize>, u64, u64);

pub(crate) struct Bursts {
    show: Show,
    gap_s: u32,
    /// Every burst has one cell.
    pub(crate) folded: bool,
    /// The bursts that are the other way round: each picture of one, with the burst's number.
    turned: HashMap<ItemId, u32>,
    /// One more at each change of the two above.
    turns: u64,
    /// alt+g was pressed and its answer is still to be told.
    asked: bool,
    found: Found,
    found_in: Option<Asked>,
    /// The first picture of each cell while bursts are folded (`Layout::shared`), what it was worked out
    /// from, and a number that differs whenever it does.
    firsts: Vec<usize>,
    firsts_from: Option<(u64, u64, u64, bool, bool)>,
    folds: u64,
    /// The times around the screen, being read.
    near: Option<Pass<Option<Captured>>>,
    /// ctrl+g on this picture waits for the times around it.
    swap: Option<ItemId>,
    /// The plates drawn last, each with its burst's first picture.
    plates: Vec<(usize, egui::Rect)>,
    said: String,
}

impl Bursts {
    pub(crate) fn new(show: Show, gap_s: u32) -> Bursts {
        Bursts {
            show,
            gap_s,
            folded: show == Show::Folded,
            turned: HashMap::new(),
            turns: 0,
            asked: false,
            found: Found::default(),
            found_in: None,
            firsts: Vec::new(),
            firsts_from: None,
            folds: 0,
            near: None,
            swap: None,
            plates: Vec::new(),
            said: String::new(),
        }
    }

    /// Another list: nothing of the last one's is known. Folded stays folded.
    pub(crate) fn new_list(&mut self) {
        self.turned.clear();
        self.turns += 1;
        self.asked = false;
        self.found = Found::default();
        self.found_in = None;
        self.near = None;
        self.swap = None;
        self.plates.clear();
    }

    /// `[grid] bursts` and `burst_gap_s` changed: looked for again, folded as a start has them.
    pub(crate) fn show_to(&mut self, show: Show) {
        (self.show, self.folded) = (show, show == Show::Folded);
        self.look_again();
    }

    pub(crate) fn gap_to(&mut self, gap_s: u32) {
        self.gap_s = gap_s;
        self.look_again();
    }

    fn look_again(&mut self) {
        self.turned.clear();
        self.turns += 1;
        self.found_in = None;
    }

    #[cfg(test)]
    pub(crate) fn show_and_gap(&self) -> (Show, u32) {
        (self.show, self.gap_s)
    }

    /// Whether some may have a plate to draw.
    pub(crate) fn any(&self) -> bool {
        !self.found.runs.is_empty() || !self.firsts.is_empty()
    }

    pub(crate) fn firsts(&self) -> &[usize] {
        &self.firsts
    }

    /// The burst whose plate is at `at`, by its first picture.
    pub(crate) fn plate_at(&self, at: egui::Pos2) -> Option<usize> {
        let hit = self.plates.iter().find(|(_, r)| r.contains(at));
        hit.map(|(first, _)| *first)
    }
}

/// The picture the cell of `idx` shows: the cursor's if it is one of the cell's, else the first.
pub(crate) fn face(layout: &Layout, idx: usize, cursor: usize) -> usize {
    let all = layout.members(idx);
    if all.contains(&cursor) {
        cursor
    } else {
        all.start
    }
}

impl App {
    /// Whether the list has an order that bursts can be seen in.
    fn bursts_apply(&self) -> bool {
        self.bursts.show != Show::Off
            && !self.details_shown()
            && match self.order_now() {
                OrderPick::Time | OrderPick::Name => true,
                OrderPick::List => self.sort != SortKey::Size,
                _ => false,
            }
    }

    /// Why there is none, for the two keys.
    fn bursts_refused(&self) -> Option<&'static str> {
        if self.bursts.show == Show::Off {
            Some("bursts are off ([grid] bursts)")
        } else if !self.bursts_apply() {
            Some("bursts: only when sorted by name or date taken")
        } else {
            None
        }
    }

    fn taken(&self, it: &Item) -> At {
        let path = it.source.path();
        let Some(path) = path.filter(|p| !is_video(p) && !it.source.is_book()) else {
            return At::None;
        };
        match self.cap_times.get(path) {
            None => At::Unread,
            Some(None) => At::None,
            Some(Some(c)) => At::Taken {
                secs: capture::seconds(&c.date),
                nanos: c.nanos,
                by_file: c.source == TimeFrom::FileTime,
            },
        }
    }

    /// The bursts with a picture in `part`, by the times known now.
    fn bursts_in(&self, part: Range<usize>) -> Found {
        let items = self.playlist.items();
        burst::find(
            part,
            items.len(),
            self.bursts.gap_s,
            |i| self.taken(&items[i]),
            |i| items[i].source.path()?.file_stem(),
        )
    }

    /// The same, kept until the part, the list or the times change.
    fn bursts_find(&mut self, part: Range<usize>) {
        let now = (part, self.playlist.changes(), self.cap_changes);
        if self.bursts.found_in.as_ref() != Some(&now) {
            self.bursts.found = self.bursts_in(now.0.clone());
            self.bursts.found_in = Some(now);
        }
    }

    /// Whether the times of the whole list were read.
    fn all_times_read(&self) -> bool {
        self.cap_note.is_some()
    }

    /// Before the grid is laid out: which pictures share a cell. The number differs whenever they do.
    pub(crate) fn burst_folds(&mut self) -> u64 {
        let whole = self.bursts.folded && self.all_times_read();
        let now = (
            self.playlist.changes(),
            self.bursts.turns,
            if whole { self.cap_changes } else { 0 },
            whole,
            self.bursts_apply(),
        );
        if self.bursts.firsts_from == Some(now) {
            return self.bursts.folds;
        }
        self.bursts.firsts_from = Some(now);
        let n = self.playlist.len();
        let turned = &self.bursts.turned;
        let of = |it: &Item| turned.get(&it.id).copied();
        let folds: Vec<Range<usize>> = if !self.bursts_apply() {
            Vec::new()
        } else if whole {
            self.bursts_find(0..n);
            let (items, turned) = (self.playlist.items(), &self.bursts.turned);
            let open = |r: &Run| {
                let mut ids = items[r.range.clone()].iter().map(|it| it.id);
                ids.any(|id| turned.contains_key(&id))
            };
            let runs = self.bursts.found.runs.iter();
            runs.filter(|r| !open(r)).map(|r| r.range.clone()).collect()
        } else if self.bursts.folded || turned.is_empty() {
            Vec::new()
        } else {
            // the ones folded one by one, as long as their pictures stand side by side
            let items = self.playlist.items();
            let mut out = Vec::new();
            let mut first = 0;
            for run in items.chunk_by(|a, b| of(a).is_some() && of(a) == of(b)) {
                if run.len() >= burst::LEAST {
                    out.push(first..first + run.len());
                }
                first += run.len();
            }
            out
        };
        let firsts = burst::cell_starts(n, folds);
        if firsts != self.bursts.firsts {
            self.bursts.firsts = firsts;
            self.bursts.folds += 1;
        }
        self.bursts.folds
    }

    /// A grid frame with the pictures `on_screen`: find their bursts, read the times that takes, and all of the
    /// list's while every burst is folded.
    pub(crate) fn burst_sync(&mut self, on_screen: Range<usize>, ctx: &egui::Context) {
        if !self.bursts_apply() {
            self.bursts.found = Found::default();
            self.bursts.found_in = None;
            return;
        }
        let whole = self.bursts.folded && self.all_times_read();
        if self.bursts.folded && !whole {
            if self.cap_pass.is_none() {
                if let Err(e) = self.start_time_pass(ctx) {
                    self.bursts.folded = false;
                    self.alert(format!("bursts: {e}"));
                    return;
                }
            }
            // a folder read at once needs no line for it
            let slow = |run: &&TimeRun| run.started.elapsed() > SOON && !self.status_alert;
            if let Some(run) = self.cap_pass.as_ref().filter(slow) {
                let (done, total) = run.progress();
                self.status = Some(format!("{READING} {} / {total}", units::count(done, total)));
            }
        }
        let n = self.playlist.len();
        self.bursts_find(if whole { 0..n } else { on_screen });
        if whole {
            let reading = |s: &String| s.starts_with(READING);
            if std::mem::take(&mut self.bursts.asked) {
                self.status = Some(match self.bursts.found.runs.len() {
                    0 => "no bursts in this list".to_string(),
                    1 => "1 burst grouped".to_string(),
                    k => format!("{k} bursts grouped"),
                });
                ctx.request_repaint();
            } else if self.status.as_ref().is_some_and(reading) {
                self.status = None;
                ctx.request_repaint();
            }
        }
        let unread = std::mem::take(&mut self.bursts.found.unread);
        if let Err(e) = self.read_near(&unread, ctx) {
            self.alert(format!("bursts: {e}"));
        }
        self.bursts.found.unread = unread;
    }

    /// Read the times of these pictures, unless some are on their way: then the next frame asks again, for
    /// what is on screen by that time.
    fn read_near(&mut self, unread: &[usize], ctx: &egui::Context) -> std::io::Result<()> {
        if unread.is_empty() || self.bursts.near.is_some() || self.cap_pass.is_some() {
            return Ok(());
        }
        let items = self.playlist.items();
        let path = |i: &usize| items.get(*i)?.source.path().map(|p| p.to_path_buf());
        let paths: Vec<PathBuf> = unread.iter().filter_map(path).collect();
        // one frame for all of them, not one each
        let left = AtomicUsize::new(paths.len());
        let wake = ctx.clone();
        let pass = capture::start(paths, WORKERS, move || {
            if left.fetch_sub(1, Ordering::Relaxed) == 1 {
                wake.request_repaint();
            }
        })?;
        self.bursts.near = Some(pass);
        Ok(())
    }

    /// Each frame, in the viewer too: take the times that came, and ctrl+g's swap once they are enough for it.
    pub(crate) fn poll_bursts(&mut self, ctx: &egui::Context) {
        if let Some(pass) = &mut self.bursts.near {
            let got = pass.take();
            if pass.finished() {
                self.bursts.near = None;
            }
            self.cap_changes += u64::from(!got.is_empty());
            for r in got {
                self.cap_times.insert(r.path, r.got);
            }
        }
        let Some(id) = self.bursts.swap else {
            return;
        };
        let Some(at) = self.playlist.index_of(id).filter(|_| self.bursts_apply()) else {
            self.bursts.swap = None;
            return;
        };
        let found = self.bursts_in(at..at + 1);
        if !found.unread.is_empty() {
            if let Err(e) = self.read_near(&found.unread, ctx) {
                self.bursts.swap = None;
                self.alert(format!("bursts: {e}"));
            }
            return;
        }
        self.bursts.swap = None;
        let Some(run) = found.runs.first() else {
            self.alert("no burst here: three or more pictures taken right after each other");
            return;
        };
        self.playlist.invert_marks_of(|i| run.range.contains(&i));
        let of = run.range.len();
        let inside = self.marked_in(run.range.clone());
        let more = self.playlist.marked_count() - inside;
        let rest = match more {
            0 => String::new(),
            m => format!(", {m} more elsewhere"),
        };
        self.status = Some(format!("{inside} of {of} in this burst selected{rest}"));
        if self.verbose {
            println!("blik: burst marks: {inside} of {of}{rest}");
        }
        ctx.request_repaint();
    }

    fn marked_in(&self, part: Range<usize>) -> usize {
        let items = self.playlist.items()[part].iter();
        items.filter(|it| self.playlist.is_marked(it.id)).count()
    }

    /// alt+shift+m, of a folded burst only the picture its cell shows.
    pub(crate) fn mark_range_shown(&mut self) -> Option<usize> {
        let (layout, cursor) = (&self.grid_layout, self.playlist.cursor());
        let grid = self.mode == Mode::Grid;
        let shows = |i| !grid || face(layout, i, cursor) == i;
        self.playlist.mark_range_of(shows)
    }

    /// ctrl+shift+m, the same.
    pub(crate) fn invert_marks_shown(&mut self) {
        let (layout, cursor) = (&self.grid_layout, self.playlist.cursor());
        let grid = self.mode == Mode::Grid;
        let shows = |i| !grid || face(layout, i, cursor) == i;
        self.playlist.invert_marks_of(shows);
    }

    /// ctrl+g: the marks inside the shown picture's burst swapped.
    pub(crate) fn burst_swap_marks(&mut self, ctx: &egui::Context) {
        if let Some(why) = self.bursts_refused() {
            self.alert(why);
            return;
        }
        self.bursts.swap = self.playlist.current_id();
        self.poll_bursts(ctx);
        if self.bursts.swap.is_some() {
            self.status = Some("looking for the burst".to_string());
        }
    }

    /// alt+g: every burst in one cell, or all open.
    pub(crate) fn burst_fold(&mut self, ctx: &egui::Context) {
        if self.mode != Mode::Grid {
            self.alert("group burst photos: only in the grid");
            return;
        }
        if let Some(why) = self.bursts_refused() {
            self.alert(why);
            return;
        }
        let b = &mut self.bursts;
        b.folded = !b.folded;
        b.turned.clear();
        b.turns += 1;
        b.asked = b.folded;
        let how = if b.folded {
            "looking for bursts"
        } else {
            "bursts not grouped"
        };
        self.status = Some(how.to_string());
        if self.verbose {
            println!("blik: bursts folded {}", self.bursts.folded);
        }
        ctx.request_repaint();
    }

    /// A click on the plate of the burst that starts at `first`, or Enter on its folded cell: the other way.
    pub(crate) fn burst_turn(&mut self, first: usize, ctx: &egui::Context) {
        let folded = self.grid_layout.members(first);
        let range = if folded.len() > 1 {
            folded
        } else {
            let mut runs = self.bursts.found.runs.iter();
            let Some(run) = runs.find(|r| r.range.contains(&first)) else {
                return;
            };
            run.range.clone()
        };
        let Some(items) = self.playlist.items().get(range.clone()) else {
            return;
        };
        let b = &mut self.bursts;
        let was = items.iter().any(|it| b.turned.contains_key(&it.id));
        let number = b.turns as u32;
        for it in items {
            if was {
                b.turned.remove(&it.id);
            } else {
                b.turned.insert(it.id, number);
            }
        }
        b.turns += 1;
        // the burst's first cell stays where it is
        let at = grid::anchor_at(&self.grid_layout, range.start, 0.0, self.grid_scroll_y);
        self.grid_zoom.anchor.get_or_insert(at);
        ctx.request_repaint();
    }

    /// Enter or a double click in the grid: a folded burst under the cursor opens, and that is all.
    pub(crate) fn burst_opens(&mut self, ctx: &egui::Context) -> bool {
        let cursor = self.playlist.cursor();
        let opens = self.mode == Mode::Grid && self.grid_layout.members(cursor).len() > 1;
        if opens {
            self.burst_turn(cursor, ctx);
        }
        opens
    }

    /// The cursor onto the cell of `idx`: its first picture, or where it is if that cell has it already.
    pub(crate) fn grid_go(&mut self, idx: usize) {
        let to = face(&self.grid_layout, idx, self.playlist.cursor());
        self.go(if self.mode == Mode::Grid { to } else { idx });
    }

    /// Draw the bursts among the pictures `on_screen` over their cells. `pictures` has where each cell's picture
    /// is, with the room its other corner's plate takes.
    pub(crate) fn draw_bursts(
        &mut self,
        painter: &egui::Painter,
        layout: &Layout,
        origin: egui::Pos2,
        on_screen: Range<usize>,
        pictures: &[(usize, egui::Rect, f32)],
        icons: bool,
    ) {
        let runs = &self.bursts.found.runs;
        let from = runs.partition_point(|r| r.range.end <= on_screen.start);
        let runs = runs[from..]
            .iter()
            .take_while(|r| r.range.start < on_screen.end);
        let run_of = |i: usize| runs.clone().find(|r| r.range.contains(&i));
        let ink = color(self.palette.mark);
        let mut said: Vec<String> = Vec::new();
        for run in runs.clone() {
            if layout.members(run.range.start).len() > 1 {
                continue;
            }
            let shown = run.range.start.max(on_screen.start)..run.range.end.min(on_screen.end);
            let mut lines = Vec::new();
            for row in layout.row_of(shown.start)..=layout.row_of(shown.end - 1) {
                let of_row = layout.row_items(row);
                let (a, b) = (
                    layout.place(of_row.start.max(shown.start)),
                    layout.place(of_row.end.min(shown.end) - 1),
                );
                let line = egui::Rect::from_min_max(
                    origin + egui::vec2(a.x + INSET, a.y + LINE_TOP),
                    origin + egui::vec2(b.x + b.w - INSET, a.y + LINE_TOP + LINE_H),
                );
                draw_line(painter, line, run.by_file, ink);
                let [x, y, w] = [line.min.x, line.min.y, line.width()].map(|v| v.round() as i32);
                lines.push(format!("{x},{y},{w}"));
            }
            said.push(format!(
                "{}-{} {} {}",
                run.range.start + 1,
                run.range.end,
                if run.by_file { "dashed" } else { "line" },
                lines.join(" ")
            ));
        }
        let mut plates = Vec::new();
        for (idx, picture, taken) in pictures {
            let all = layout.members(*idx);
            let folded = all.len() > 1;
            let run = run_of(all.start);
            let range = match run {
                Some(r) if !folded && r.range.start == all.start => r.range.clone(),
                _ if folded => all,
                _ => continue,
            };
            let n = range.len();
            let guess = match run {
                Some(r) if r.by_file => " by file time",
                _ => "",
            };
            let marks = match self.marked_in(range.clone()) {
                m if folded && m > 0 => format!(", {m} selected"),
                _ => String::new(),
            };
            let size = grid::plate_size(picture.size());
            let words = [
                format!("{n}{guess}{marks}"),
                format!("{n}{marks}"),
                n.to_string(),
            ];
            let room = picture.width() - taken;
            let plate = crate::chrome::draw_burst_mark(
                painter,
                *picture,
                &words,
                room,
                icons,
                &self.palette,
                size,
            );
            let [x, y, w, h] = [
                plate.0.min.x,
                plate.0.min.y,
                plate.0.width(),
                plate.0.height(),
            ]
            .map(|v| v.round() as i32);
            said.push(format!(
                "{}-{} {} \"{}\" {x},{y},{w},{h}",
                range.start + 1,
                range.end,
                if folded { "folded" } else { "plate" },
                plate.1
            ));
            plates.push((range.start, plate.0));
        }
        self.bursts.plates = plates;
        if self.verbose {
            let said = said.join("; ");
            if said != self.bursts.said {
                let none = if said.is_empty() { "none" } else { &said };
                println!("blik: grid bursts: {none}");
                self.bursts.said = said;
            }
        }
    }
}

/// The line over a row of a burst's pictures; dashed when only the file times say so.
fn draw_line(painter: &egui::Painter, at: egui::Rect, dashed: bool, ink: egui::Color32) {
    if !dashed {
        painter.rect_filled(at, LINE_H / 2.0, ink);
        return;
    }
    let mut x = at.min.x;
    while x < at.max.x {
        let dash = at.with_min_x(x).with_max_x((x + DASH.0).min(at.max.x));
        painter.rect_filled(dash, LINE_H / 2.0, ink);
        x += DASH.0 + DASH.1;
    }
}
