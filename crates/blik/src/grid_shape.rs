//! The shape the grid's cells take from their folder (D-421, T-512): read once a list from the first
//! pictures' headers on threads of its own, from the first thumbnails where no header tells (RAWs, videos).
//! Until it is known the cells keep the shape of the list before.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui;

use blik_core::grid_layout::shape_of;
use blik_core::pass::Pass;
use blik_core::playlist::Item;

/// The pictures that give a folder its shape.
const ASKED: usize = 50;
const WORKERS: usize = 4;
/// Nothing is painted this long while the headers are read: they take a few ms on a local disk, and cells
/// that change their shape right after they came look like a fault.
const QUIET: Duration = Duration::from_millis(100);

/// The folder's shape and how it is being found out.
pub(crate) struct FolderShape {
    shape: f32,
    pass: Option<Pass<Option<(u32, u32)>>>,
    got: Vec<(u32, u32)>,
    asked: Option<Instant>,
    known: bool,
}

impl FolderShape {
    pub(crate) fn new() -> FolderShape {
        FolderShape {
            shape: 1.0,
            pass: None,
            got: Vec::new(),
            asked: None,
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
            ..FolderShape::new()
        };
    }

    /// A grid frame: ask for the headers once a list, take what came.
    pub(crate) fn sync(&mut self, items: &[Item], ctx: &egui::Context, verbose: bool) {
        if self.known || items.is_empty() {
            return;
        }
        let asked = *self.asked.get_or_insert_with(|| {
            let paths: Vec<PathBuf> = items
                .iter()
                .filter_map(|it| it.source.path())
                .filter(|p| !blik_core::scan::is_video(p))
                .take(ASKED)
                .map(PathBuf::from)
                .collect();
            let wake = ctx.clone();
            if !paths.is_empty() {
                let size = blik_core::sizes::shown_size;
                let pass = Pass::start("blik-sizes", paths, WORKERS, size, move || {
                    wake.request_repaint()
                });
                // no thread to be had: the thumbnails tell
                self.pass = pass.ok();
            }
            Instant::now()
        });
        let Some(pass) = &mut self.pass else { return };
        self.got
            .extend(pass.take().into_iter().filter_map(|r| r.got));
        if !pass.finished() {
            return;
        }
        self.pass = None;
        if let Some(shape) = shape_of(self.got.drain(..)) {
            self.is(shape);
            if verbose {
                let ms = asked.elapsed().as_secs_f64() * 1000.0;
                println!("blik: grid shape {shape:.3} from the headers in {ms:.0} ms");
            }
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

    /// How long the grid stays unpainted yet, while the headers are on their way.
    pub(crate) fn quiet(&self) -> Option<Duration> {
        self.pass.as_ref()?;
        QUIET
            .checked_sub(self.asked?.elapsed())
            .filter(|d| !d.is_zero())
    }
}
