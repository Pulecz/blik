//! The shape the grid's cells take from their folder (D-421, T-512): read once a list from the first
//! pictures' headers on threads of its own, from the first thumbnails where no header tells (RAWs, videos).
//! Until it is known the cells keep the shape of the list before. With `[grid] shape = "rows"` (T-513) the
//! size of every other picture is read after it, the ones next to the cursor first.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use eframe::egui;

use blik_core::grid_layout::shape_of;
use blik_core::pass::Pass;
use blik_core::playlist::{Item, Playlist};
use blik_core::ItemId;

/// The pictures that give a folder its shape.
const ASKED: usize = 50;
const WORKERS: usize = 4;
/// So many sizes of a pass wake the window as they come, what is on screen among them; the rest of a large folder
/// in batches, or every one of its headers would draw a frame.
const AT_ONCE: usize = 256;
const BATCH: Duration = Duration::from_millis(100);
/// Nothing is painted this long while a pass reads the headers: they take a few ms on a local disk, and cells
/// that change their shape right after they came look like a fault.
const QUIET: Duration = Duration::from_millis(100);

/// The pictures by their distance from the cursor's: what is on screen is read first, wherever it is.
fn from_cursor(items: &[Item], cursor: usize) -> impl Iterator<Item = &Item> {
    let (before, after) = items.split_at(cursor.min(items.len()));
    (0..before.len().max(after.len())).flat_map(move |d| {
        let up = before.len().checked_sub(d + 1).and_then(|i| before.get(i));
        after.get(d).into_iter().chain(up)
    })
}

/// The folder's shape and how it is being found out.
pub(crate) struct FolderShape {
    shape: f32,
    pass: Option<Pass<Option<(u32, u32)>>>,
    got: Vec<(u32, u32)>,
    asked: Option<Instant>,
    /// When the pass that runs began.
    began: Option<Instant>,
    known: bool,
    rows: bool,
    /// Width over height of each picture asked about, `None` where the header does not tell.
    ratios: HashMap<ItemId, Option<f32>>,
    /// The pictures of the pass that runs, by their file.
    ids: HashMap<PathBuf, (ItemId, bool)>,
    /// Pictures blik turned or cropped: to be read again.
    again: Vec<ItemId>,
    /// The size of one of them came in, so its row changes though it is on screen.
    edited: bool,
    /// One more each time a ratio came in.
    reads: u64,
    /// The list's change count the pictures still unknown were asked for.
    rest: Option<u64>,
}

impl FolderShape {
    pub(crate) fn new(rows: bool) -> FolderShape {
        FolderShape {
            rows,
            ratios: HashMap::new(),
            ids: HashMap::new(),
            again: Vec::new(),
            edited: false,
            reads: 0,
            rest: None,
            shape: 1.0,
            pass: None,
            got: Vec::new(),
            asked: None,
            began: None,
            known: false,
        }
    }

    /// Height over width of a cell now.
    pub(crate) fn shape(&self) -> f32 {
        self.shape
    }

    /// Whether this list's own shape is in.
    pub(crate) fn known(&self) -> bool {
        self.known
    }

    /// A new list: its shape is asked for by the next grid frame; the one shown stays until then.
    pub(crate) fn new_list(&mut self) {
        *self = FolderShape {
            shape: self.shape,
            reads: self.reads + 1,
            ..FolderShape::new(self.rows)
        };
    }

    pub(crate) fn rows(&self) -> bool {
        self.rows
    }

    /// The view was changed: rows need every picture's own shape.
    pub(crate) fn set_rows(&mut self, rows: bool) {
        self.rows = rows;
    }

    /// Differs whenever a picture's own shape came in (T-513).
    pub(crate) fn reads(&self) -> u64 {
        self.reads
    }

    /// Width over height of each picture, the folder's shape for the ones not read yet.
    pub(crate) fn ratios(&self, items: &[Item]) -> Vec<f32> {
        let own = |it: &Item| self.ratios.get(&it.id).copied().flatten();
        items
            .iter()
            .map(|it| own(it).unwrap_or(1.0 / self.shape))
            .collect()
    }

    /// Whether every size that a header tells is in.
    pub(crate) fn all_read(&self) -> bool {
        self.known && self.pass.is_none() && (!self.rows || self.rest.is_some())
    }

    /// A grid frame: ask for the headers once a list (and with rows for the rest once a change of it),
    /// take what came.
    pub(crate) fn sync(&mut self, list: &Playlist, ctx: &egui::Context, verbose: bool) {
        let items = list.items();
        if items.is_empty() {
            return;
        }
        if self.asked.is_none() {
            self.asked = Some(Instant::now());
            self.ask(items.iter(), ASKED, ctx);
        }
        self.take(verbose);
        let more = self.rest != Some(list.changes()) || !self.again.is_empty();
        if self.rows && self.known && self.pass.is_none() && more {
            self.rest = Some(list.changes());
            self.ask(from_cursor(items, list.cursor()), usize::MAX, ctx);
            // a small folder's are there before the frame is drawn, or never in it
            self.take(verbose);
        }
    }

    /// Start reading the sizes of the first `most` of `items` not asked about yet.
    fn ask<'a>(&mut self, items: impl Iterator<Item = &'a Item>, most: usize, ctx: &egui::Context) {
        let asked: Vec<(PathBuf, (ItemId, bool))> = items
            .filter(|it| !self.ratios.contains_key(&it.id) || self.again.contains(&it.id))
            .filter_map(|it| Some((it.source.path()?, (it.id, it.source.turn().swaps_axes()))))
            .filter(|(p, _)| !blik_core::scan::is_video(p))
            .take(most)
            .map(|(p, it)| (p.to_path_buf(), it))
            .collect();
        if asked.is_empty() {
            return;
        }
        self.began = Some(Instant::now());
        let paths = asked.iter().map(|(p, _)| p.clone()).collect();
        self.ids = asked.into_iter().collect();
        let wake = ctx.clone();
        let size = blik_core::sizes::shown_size;
        // no thread to be had: the thumbnails tell
        let came = AtomicUsize::new(0);
        self.pass = Pass::start("blik-sizes", paths, WORKERS, size, move || {
            if came.fetch_add(1, Ordering::Relaxed) < AT_ONCE {
                wake.request_repaint();
            } else {
                wake.request_repaint_after(BATCH);
            }
        })
        .ok();
    }

    /// Take what the threads read; the first pass over gives the folder its shape.
    fn take(&mut self, verbose: bool) {
        let Some(pass) = &mut self.pass else { return };
        for r in pass.take() {
            let asked = self.ids.get(&r.path);
            // turned by its list (T-553): the header does not know
            let on_side = asked.is_some_and(|(_, on_side)| *on_side);
            let got = (r.got).map(|(w, h)| if on_side { (h, w) } else { (w, h) });
            let ratio = got.map(|(w, h)| w as f32 / h.max(1) as f32);
            if let Some((id, _)) = asked {
                self.ratios.insert(*id, ratio);
                if let Some(i) = self.again.iter().position(|a| a == id) {
                    self.again.swap_remove(i);
                    self.edited = true;
                }
            }
            self.reads += u64::from(ratio.is_some());
            if !self.known {
                self.got.extend(got);
            }
        }
        if !pass.finished() {
            return;
        }
        let read = pass.total();
        self.pass = None;
        let ms = self
            .asked
            .map_or(0.0, |a| a.elapsed().as_secs_f64() * 1000.0);
        if self.known {
            if verbose {
                println!("blik: grid sizes of {read} more pictures in {ms:.0} ms");
            }
        } else if let Some(shape) = shape_of(self.got.drain(..)) {
            self.is(shape);
            if verbose {
                println!("blik: grid shape {shape:.3} from the headers in {ms:.0} ms");
            }
        }
    }

    /// blik changed the file of `id`: its size is read again, the old one stands until then.
    pub(crate) fn edited(&mut self, id: ItemId) {
        if self.rows && !self.again.contains(&id) {
            self.again.push(id);
        }
    }

    /// Whether an edited picture's size came in since the last call.
    pub(crate) fn take_edited(&mut self) -> bool {
        std::mem::take(&mut self.edited)
    }

    /// A picture's thumbnail came in: its shape, where no header told it.
    pub(crate) fn thumbnail(&mut self, id: ItemId, w: u32, h: u32) {
        if self.rows && self.ratios.get(&id).copied().flatten().is_none() && w > 0 && h > 0 {
            self.ratios.insert(id, Some(w as f32 / h as f32));
            self.reads += 1;
        }
    }

    /// The first thumbnails are all in: they give the shape where the headers did not.
    pub(crate) fn by_thumbnails(&mut self, sizes: impl Iterator<Item = (u32, u32)>, verbose: bool) {
        if self.known || self.asked.is_none() || self.pass.is_some() {
            return;
        }
        let shape = shape_of(sizes).unwrap_or(1.0);
        self.is(shape);
        if verbose {
            println!("blik: grid shape {shape:.3} from the thumbnails");
        }
    }

    fn is(&mut self, shape: f32) {
        self.shape = shape;
        self.known = true;
    }

    /// How long the grid stays unpainted yet: while the headers are on their way, with rows those of the
    /// pictures `on_screen` too. `laid`: the [`reads`](Self::reads) the layout to be painted knows; a
    /// thumbnail that came with this very frame tells a size as well, for the next one.
    pub(crate) fn quiet<'a>(
        &self,
        mut on_screen: impl Iterator<Item = &'a Item>,
        laid: u64,
    ) -> Option<Duration> {
        let unread = |it: &Item| !self.ratios.contains_key(&it.id);
        let waits = self.pass.is_some() && (!self.known || on_screen.any(unread));
        if !waits && (!self.rows || laid == self.reads) {
            return None;
        }
        QUIET
            .checked_sub(self.began?.elapsed())
            .filter(|d| !d.is_zero())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blik_core::Source;

    #[test]
    fn the_pictures_next_to_the_cursor_are_read_first() {
        let list = Playlist::new((0..6).map(|n| Source::File(format!("{n}").into())), 0);
        let order = |cursor| -> Vec<usize> {
            let at = |it: &Item| list.index_of(it.id).unwrap();
            from_cursor(list.items(), cursor).map(at).collect()
        };
        assert_eq!(order(0), [0, 1, 2, 3, 4, 5]);
        assert_eq!(order(4), [4, 3, 5, 2, 1, 0]);
        assert_eq!(order(5), [5, 4, 3, 2, 1, 0]);
    }
}
