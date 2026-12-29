//! The folder-tree side panel (DESIGN sec 5 "Folder TREE side panel"; spike S6 PASS, journal 0025).
//!
//! Fresh production code lifting the spike's patterns (spike code is never promoted):
//! - The model lives in blik-core (`blik_core::Tree`: lazy, path-keyed, pure nav); this file holds the panel's
//!   state, its keys and its two prompts, `tree_rows.rs` paints the flattened rows and takes the clicks.
//! - `egui::Panel::left(..).show(ui, ..)` inside the vendored fork's root `Ui` (there is no `SidePanel` in
//!   egui 0.36); `CentralPanel` takes the remainder in `app/frame.rs`.
//! - The per-folder counts come from `blik_core::counts::Counter`: the visible folder rows are handed to
//!   it every frame; an unchanged list is a no-op, so a still tree costs no wakeups (D-010).

use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::egui;

use blik_core::counts::Counter;
use blik_core::tree::{mount_points, Start};
use blik_core::{fileops, places, ItemId, Nav, NavEffect, Row, Tree};

use crate::list_box::{Line, ListBox};
use crate::{style, App};

/// Background count workers: two is plenty (115k folders/s in the spike) and bounds a busy network share.
const COUNT_WORKERS: usize = 2;
/// Which side of the window owns the keyboard: the tree panel or the content (viewer / grid).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Tree,
    Content,
}

/// The drag-and-drop payload: the image ids being dragged from the grid (the marked set if the dragged
/// cell is marked, else that one cell). Ids, not paths: the drop goes through `cull::send_to_dir`, the
/// same code as the digit keys, so undo works the same.
pub struct DragPayload {
    pub ids: Vec<ItemId>,
}

/// The recent-folders picker (`r` in the tree, ctrl+r elsewhere): j/k or arrows move, Enter opens, 1 to 9
/// their line, Escape closes; a click opens too. A folder that no longer exists is shown dim and skipped.
struct RecentPicker {
    dirs: Vec<PathBuf>,
    exists: Vec<bool>,
    cursor: usize,
    /// A key moved the cursor since the last frame: the list scrolls to it.
    moved: bool,
}

/// What a recent folder's line says when the folder is gone.
const GONE: &str = "not there now";

/// The one-line "new folder" prompt.
struct Prompt {
    parent: PathBuf,
    /// The place `parent`'s row lies in.
    place: usize,
    text: String,
    first_frame: bool,
}

/// The panel's state: the model, its flattened rows, the counts pool, and the UI bookkeeping.
pub struct Panel {
    pub model: Tree,
    pub(crate) rows: Vec<Row>,
    rows_dirty: bool,
    pub(crate) counts: Counter,
    pub counts_on: bool,
    /// `[tree] count_below` (D-420).
    pub(crate) count_below: bool,
    /// Whether the panel is shown. Showing it takes the focus; hiding it hands the focus back.
    pub open: bool,
    /// Starting width in points (`[tree] width`); egui remembers a drag-resize for the session.
    pub width: f32,
    /// The measured width of the last painted panel (0 when hidden): the grid geometry, computed before
    /// the layout runs, subtracts it from the window width.
    pub last_width: f32,
    pub focus: Focus,
    /// A row index to scroll into view once (set by keyboard moves and reveals).
    pub(crate) pending_scroll: Option<usize>,
    /// The row range painted last frame: page size for PageUp/PageDown, and the "already visible" test.
    pub(crate) last_range: Range<usize>,
    /// The folder the panel last revealed, so reopening on the same folder costs nothing.
    revealed: Option<PathBuf>,
    /// The "new folder" prompt, while it is up. It is the ONLY text input in blik: while it is open the
    /// app leaves egui's widget focus alone and passes no keys to the keymap.
    prompt: Option<Prompt>,
    /// The row key a drag has been hovering, and since when (the spring-load timer).
    pub(crate) spring: Option<(String, Instant)>,
    /// The recent-folders picker, while it is up.
    recent: Option<RecentPicker>,
    /// `[tree] recent`: how many folders to remember (0 = off, never written).
    pub recent_max: usize,
    pub(crate) verbose: bool,
    /// `--verbose`: each cut name's place last said (said again when it moves, T-319), and the last
    /// tooltip said (T-308).
    pub(crate) cut_said: std::collections::HashMap<String, (i64, i64)>,
    pub(crate) tip_said: Option<String>,
    /// `--verbose`: the header and the rows last said.
    pub(crate) rows_said: Vec<String>,
}

/// `[tree]` as the panel takes it.
pub struct Settings {
    pub start: Start,
    pub counts: bool,
    pub count_below: bool,
    pub show_hidden: bool,
    pub width: usize,
    pub recent: usize,
}

impl Panel {
    pub fn new(
        wake: impl Fn() + Send + Clone + 'static,
        settings: Settings,
        verbose: bool,
    ) -> Self {
        // the places are read when the panel shows: until then nothing of them is needed
        let mut model = Tree::new(settings.start, Vec::new(), HashSet::new());
        model.show_hidden = settings.show_hidden;
        Panel {
            model,
            rows: Vec::new(),
            rows_dirty: true,
            counts: Counter::new(wake, COUNT_WORKERS),
            counts_on: settings.counts,
            count_below: settings.count_below,
            open: false,
            width: settings.width as f32,
            last_width: 0.0,
            focus: Focus::Content,
            pending_scroll: None,
            last_range: 0..0,
            revealed: None,
            prompt: None,
            spring: None,
            recent: None,
            recent_max: settings.recent,
            verbose,
            cut_said: std::collections::HashMap::new(),
            tip_said: None,
            rows_said: Vec::new(),
        }
    }

    /// A text prompt or picker is up: the app leaves egui's focus alone and the keymap is paused.
    pub fn prompt_open(&self) -> bool {
        self.prompt.is_some() || self.recent.is_some()
    }

    pub fn recent_open(&self) -> bool {
        self.recent.is_some()
    }

    /// Open the recent-folders picker (a no-op with an empty memory: the status line says so).
    pub fn open_recent(&mut self) -> Result<(), String> {
        if self.recent_max == 0 {
            return Err("recent folders are off ([tree] recent = 0)".to_string());
        }
        let dirs = blik_core::recent::load();
        if dirs.is_empty() {
            return Err("no recent folders yet".to_string());
        }
        let exists = dirs.iter().map(|d| d.is_dir()).collect();
        self.recent = Some(RecentPicker {
            dirs,
            exists,
            cursor: 0,
            moved: false,
        });
        Ok(())
    }

    /// Remember `dir` as the most recently opened folder (writes the state file unless off).
    pub fn remember(&self, dir: &Path) -> Option<String> {
        blik_core::recent::push(dir, self.recent_max).err()
    }

    /// The picker's keys, from the raw chords: returns the folder chosen by Enter, if any.
    pub fn recent_key(&mut self, key: blik_core::Key) -> Option<PathBuf> {
        use blik_core::Key as K;
        let picker = self.recent.as_mut()?;
        let last = picker.dirs.len().saturating_sub(1);
        // T-509: a digit opens its line at once
        let at = match key {
            K::Char(c @ '1'..='9') => (c as usize - '1' as usize).min(last + 1),
            _ => picker.cursor,
        };
        picker.moved = true;
        match key {
            K::Down | K::Char('j') => picker.cursor = (picker.cursor + 1).min(last),
            K::Up | K::Char('k') => picker.cursor = picker.cursor.saturating_sub(1),
            K::Home | K::Char('g') => picker.cursor = 0,
            K::End => picker.cursor = last,
            K::Esc | K::Char('q') => self.recent = None,
            K::Enter | K::Char('1'..='9') if picker.exists.get(at) == Some(&true) => {
                let dir = picker.dirs[at].clone();
                self.recent = None;
                return Some(dir);
            }
            _ => {}
        }
        None
    }

    /// Open the "new folder" prompt for a folder under `parent`, whose row lies in `place`.
    pub fn open_prompt(&mut self, parent: PathBuf, place: usize) {
        self.prompt = Some(Prompt {
            parent,
            place,
            text: String::new(),
            first_frame: true,
        });
    }

    /// The same for the folder under the cursor.
    pub fn open_prompt_here(&mut self) {
        let row = self.model.cursor_index(&self.rows).map(|i| &self.rows[i]);
        if let Some((dir, place)) = row
            .filter(|r| r.is_dir())
            .map(|r| (r.path.clone(), r.place))
        {
            self.open_prompt(dir, place);
        }
    }

    pub fn focused(&self) -> bool {
        self.open && self.focus == Focus::Tree
    }

    /// Show the panel revealed to `dir` (the loaded folder) and give it the focus.
    pub fn show(&mut self, dir: &Path) {
        self.open = true;
        self.focus = Focus::Tree;
        // a stick plugged in since is a place too
        let mounts = mount_points();
        let places = match self.model.start() {
            Start::Places => places::system(&mounts),
            Start::Root | Start::Folder => Vec::new(),
        };
        self.model.set_places(places, mounts);
        self.reveal(dir);
    }

    /// Hide the panel; the content gets the keyboard back.
    pub fn hide(&mut self) {
        self.open = false;
        self.focus = Focus::Content;
        self.last_width = 0.0;
    }

    pub fn toggle(&mut self, dir: &Path) {
        if self.open {
            self.hide();
        } else {
            self.show(dir);
        }
    }

    /// Tab: hop the focus between the tree and the content. A no-op while the panel is hidden.
    pub fn hop(&mut self) {
        if !self.open {
            return;
        }
        self.focus = match self.focus {
            Focus::Tree => Focus::Content,
            Focus::Content => Focus::Tree,
        };
        if self.focus == Focus::Tree {
            self.pending_scroll = self.model.cursor_index(&self.rows);
        }
    }

    /// Expand every ancestor of `dir` and put the cursor on it (N synchronous readdirs, N = depth; the
    /// spike measured under 1 ms locally, 39 ms cold over sshfs). Cached: a second reveal of the same
    /// folder reads nothing. Nothing at all while the panel is hidden: `show` reveals.
    pub fn reveal(&mut self, dir: &Path) {
        if !self.open {
            return;
        }
        let t = Instant::now();
        let reads = self.model.reveal(dir);
        self.rows_dirty = true;
        self.rebuild_rows();
        self.pending_scroll = self.model.cursor_index(&self.rows);
        if self.verbose && self.revealed.as_deref() != Some(dir) {
            println!(
                "blik: tree reveal {} ({reads} readdirs, {:.1} ms, {} rows)",
                dir.display(),
                t.elapsed().as_secs_f64() * 1000.0,
                self.rows.len()
            );
        }
        self.revealed = Some(dir.to_path_buf());
    }

    /// The folder under the cursor, if the cursor is on a folder row.
    pub fn cursor_dir(&self) -> Option<PathBuf> {
        self.model.cursor_dir(&self.rows)
    }

    /// Apply one keyboard intent to the model and keep the rows + scroll position in step.
    pub fn nav(&mut self, nav: Nav) {
        if self.rows_dirty {
            self.rebuild_rows();
        }
        let effect = self.model.apply(nav, &self.rows);
        self.took(effect);
        self.pending_scroll = self.model.cursor_index(&self.rows);
    }

    /// Say what was read, and the rows anew when they changed.
    fn took(&mut self, effect: NavEffect) {
        if let (true, Some(dir)) = (self.verbose, &effect.loaded) {
            println!("blik: tree readdir {}", dir.display());
        }
        if effect.dirty {
            self.rebuild_rows();
        }
    }

    /// Open or close `row`'s branch.
    pub(crate) fn toggle_row(&mut self, row: &Row) {
        let effect = self.model.toggle(row);
        self.took(effect);
        if self.model.start() == Start::Folder {
            self.pending_scroll = self.model.cursor_index(&self.rows);
        }
    }

    /// `[tree] start = "folder"`: the folders one level up.
    pub(crate) fn up(&mut self) {
        let effect = self.model.up();
        self.took(effect);
        self.pending_scroll = self.model.cursor_index(&self.rows);
    }

    /// The branches that are open, as a number of rows (T-601).
    pub(crate) fn seen_rows(&self) -> usize {
        self.rows.len()
    }

    /// PageUp / PageDown step by the rows visible last frame.
    pub fn page_rows(&self) -> usize {
        self.last_range.len().max(1)
    }

    /// `[tree] start` is another one: the tree from its first row, on `dir`.
    pub(crate) fn begin_with(&mut self, start: Start, dir: &Path) {
        if start == self.model.start() {
            return;
        }
        let hidden = self.model.show_hidden;
        self.model = Tree::new(start, Vec::new(), HashSet::new());
        self.model.show_hidden = hidden;
        self.rows_dirty = true;
        self.revealed = None;
        if self.open {
            let focus = self.focus;
            self.show(dir);
            self.focus = focus;
        }
    }

    pub fn toggle_hidden(&mut self) {
        self.model.show_hidden = !self.model.show_hidden;
        self.rows_dirty = true;
    }

    /// Files came into `dir` or left it: its number is counted again. The folders in it are as they were, so
    /// nothing is read here; the old number stands until the new one is there.
    pub fn recount(&mut self, dir: &Path) {
        self.counts.recount(dir);
    }

    /// Forget one folder's listing and count (a folder was created in it) so the next paint re-reads it.
    pub fn refresh_dir(&mut self, dir: &Path) {
        self.model.invalidate(dir);
        self.counts.forget(dir);
        self.rows_dirty = true;
    }

    fn rebuild_rows(&mut self) {
        self.rows = self.model.flatten();
        self.rows_dirty = false;
    }

    /// The rows as the model has them.
    pub(crate) fn fresh_rows(&mut self) {
        if self.rows_dirty {
            self.rebuild_rows();
        }
    }
}

/// A folder's own name, `/` for the root.
pub(crate) fn last_name(p: &Path) -> String {
    p.file_name().map_or_else(
        || p.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The recent-folders modal. Keys are handled in `app/frame.rs` (raw chords -> `Panel::recent_key`); here
/// the rows paint, a click opens one, and a click outside closes it.
pub fn show_recent(app: &mut App, ctx: &egui::Context) {
    let Some(picker) = app.tree.recent.as_ref() else {
        return;
    };
    let home = blik_core::os::home().unwrap_or_default();
    let lines: Vec<Line> = picker
        .dirs
        .iter()
        .zip(&picker.exists)
        .enumerate()
        .map(|(i, (dir, there))| Line {
            key: if i < 9 {
                (i + 1).to_string()
            } else {
                String::new()
            },
            name: last_name(dir),
            words: blik_core::recent::place(dir, &home),
            right: if *there { "" } else { GONE }.to_string(),
            off: !there,
        })
        .collect();
    let list = ListBox {
        id: egui::Id::unique("recent_dirs"),
        title: "Recent folders",
        lines: &lines,
        on: picker.cursor,
        names_w: None,
        moved: picker.moved,
        below: "1 to 9 opens, arrows and Enter too, Esc closes",
        width: 460.0,
    };
    let (picked, close) = list.show(ctx, &app.palette, app.tree.verbose);
    let chosen = picked.map(|i| picker.dirs[i].clone());
    if let Some(picker) = app.tree.recent.as_mut() {
        picker.moved = false;
    }
    if let Some(dir) = chosen {
        app.tree.recent = None;
        app.open_folder(dir, false);
    } else if close {
        app.tree.recent = None;
    }
}

/// The "new folder" modal: one text field; Enter creates, Escape (or clicking outside) cancels. On
/// success the parent is re-read, expanded, and the cursor lands on the new folder - a digit then sets
/// it as a target (DESIGN sec 5: "mkdir a cull bin on the fly, then set it as a target").
pub fn show_prompt(app: &mut App, ctx: &egui::Context) {
    let Some(mut prompt) = app.tree.prompt.take() else {
        return;
    };
    let mut done = false;
    let mut create = false;
    let modal = style::modal(ctx, egui::Id::unique("new_folder"), |ui| {
        ui.label(format!("New folder in {}", prompt.parent.display()));
        let out = egui::TextEdit::singleline(&mut prompt.text)
            .hint_text("name")
            .desired_width(360.0)
            .show(ui);
        if prompt.first_frame {
            out.response.request_focus();
            prompt.first_frame = false;
        }
        if out.response.lost_focus() {
            create = ui.input(|i| i.key_pressed(egui::Key::Enter));
            done = true;
        }
        ui.label("Enter = create   Esc = cancel");
    });
    if modal.should_close() {
        done = true;
    }
    if create {
        match fileops::make_dir(&prompt.parent, &prompt.text) {
            Ok(path) => {
                app.tree.refresh_dir(&prompt.parent);
                app.tree.model.reveal_in(prompt.place, &path);
                app.tree.rows_dirty = true;
                app.tree.rebuild_rows();
                app.tree.pending_scroll = app.tree.model.cursor_index(&app.tree.rows);
                app.status = Some(format!(
                    "created {} (a digit sets it as a target)",
                    path.display()
                ));
                if app.tree.verbose {
                    println!("blik: mkdir {}", path.display());
                }
            }
            Err(e) => app.alert(format!("new folder: {e}")),
        }
    }
    if !done {
        app.tree.prompt = Some(prompt);
    }
    ctx.request_repaint();
}
