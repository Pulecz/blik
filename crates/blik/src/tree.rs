//! The folder-tree side panel (DESIGN sec 5 "Folder TREE side panel"; spike S6 PASS, journal 0025).
//!
//! Fresh production code lifting the spike's patterns (spike code is never promoted):
//! - The model lives in blik-core (`blik_core::Tree`: lazy, path-keyed, pure nav); this file only paints
//!   the flattened rows and turns clicks / keys into model calls.
//! - `egui::Panel::left(..).show(ui, ..)` inside the vendored fork's root `Ui` (there is no `SidePanel` in
//!   egui 0.36); `CentralPanel` takes the remainder in `main.rs`.
//! - Rows are virtualized with `ScrollArea::show_rows` and `item_spacing.y = 0` (else the hit-test rects
//!   drift one spacing per row); each row is a stable, NON-focusable `ui.interact` id keyed by its path
//!   (egui's own Tab traversal would otherwise contest the app's Tab).
//! - Interactions are RECORDED inside the paint closure (which only borrows `App` immutably through the
//!   rows) and applied after it, like the grid's click handling.
//! - The per-folder counts come from `blik_core::counts::Counter`: the visible folder rows are handed to
//!   it every frame; an unchanged list is a no-op, so a still tree costs no wakeups (D-010).

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;

use blik_core::counts::Counter;
use blik_core::tree::key_of;
use blik_core::{fileops, ItemId, Nav, Row, RowKind, Tree};

use crate::{color, App};

/// Hovering a collapsed folder with a drag for this long expands it (spring-load), so a drop can reach a
/// folder that is not yet visible. One `request_repaint_after`, never a per-frame poll.
const SPRING_MS: u64 = 700;

/// Row height in points.
const ROW_H: f32 = 20.0;
/// Indent per tree depth, in points.
const INDENT: f32 = 14.0;
/// Width of the expand caret zone at the start of a row: a click there toggles instead of loading.
const CARET_W: f32 = 14.0;
/// Lines the fixed-height header takes (the loaded folder + the targets); it must never wrap, or every
/// row below shifts (spike gotcha 9).
const HEADER_LINES: f32 = 2.0;
/// Background count workers: two is plenty (115k folders/s in the spike) and bounds a busy network share.
const COUNT_WORKERS: usize = 2;
/// Scroll by bar + wheel only: egui's default drag-scroll is `OnTouch`; pinned to Never so a touch screen
/// can never turn a future dnd source drag into a kinetic scroll.
const SCROLL_NO_DRAG: egui::containers::scroll_area::ScrollSource =
    egui::containers::scroll_area::ScrollSource {
        scroll_bar: true,
        drag: egui::containers::scroll_area::DragScroll::Never,
        mouse_wheel: true,
    };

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

/// The recent-folders picker (`r` in the tree, ctrl+r elsewhere): j/k or arrows move, Enter opens,
/// Escape closes; a click opens too. A folder that no longer exists is shown dim and skipped.
struct RecentPicker {
    dirs: Vec<PathBuf>,
    exists: Vec<bool>,
    cursor: usize,
}

/// The one-line "new folder" prompt.
struct Prompt {
    parent: PathBuf,
    text: String,
    first_frame: bool,
}

/// What a mouse interaction on a row asks for; applied after the paint pass.
enum RowAction {
    Cursor(String),
    /// Load a folder (the bool = with its subfolders).
    Load(PathBuf, bool),
    ToggleExpand(PathBuf),
    SetTarget(u8, PathBuf),
    NewFolder(PathBuf),
    /// Images dropped on a folder row (shift held = copy).
    Drop {
        dir: PathBuf,
        ids: Vec<ItemId>,
        copy: bool,
    },
    /// A drag is hovering this row: start or check its spring-load timer.
    SpringHover(String),
    /// A cut name's whole name shows on hover (T-308): said once in `--verbose`.
    Tooltip(String),
}

/// The panel's state: the model, its flattened rows, the counts pool, and the UI bookkeeping.
pub struct Panel {
    pub model: Tree,
    rows: Vec<Row>,
    rows_dirty: bool,
    counts: Counter,
    pub counts_on: bool,
    /// Whether the panel is shown. Showing it takes the focus; hiding it hands the focus back.
    pub open: bool,
    /// Starting width in points (`[tree] width`); egui remembers a drag-resize for the session.
    pub width: f32,
    /// The measured width of the last painted panel (0 when hidden): the grid geometry, computed before
    /// the layout runs, subtracts it from the window width.
    pub last_width: f32,
    pub focus: Focus,
    /// A row index to scroll into view once (set by keyboard moves and reveals).
    pending_scroll: Option<usize>,
    /// The row range painted last frame: page size for PageUp/PageDown, and the "already visible" test.
    last_range: Range<usize>,
    /// The folder the panel last revealed, so reopening on the same folder costs nothing.
    revealed: Option<PathBuf>,
    /// The "new folder" prompt, while it is up. It is the ONLY text input in blik: while it is open the
    /// app leaves egui's widget focus alone and passes no keys to the keymap.
    prompt: Option<Prompt>,
    /// The row key a drag has been hovering, and since when (the spring-load timer).
    spring: Option<(String, Instant)>,
    /// The recent-folders picker, while it is up.
    recent: Option<RecentPicker>,
    /// `[tree] recent`: how many folders to remember (0 = off, never written).
    pub recent_max: usize,
    verbose: bool,
    /// `--verbose`: each cut name's place last said (said again when it moves, T-319), and the last
    /// tooltip said (T-308).
    cut_said: std::collections::HashMap<String, (i64, i64)>,
    tip_said: Option<String>,
}

impl Panel {
    pub fn new(
        wake: impl Fn() + Send + Clone + 'static,
        counts_on: bool,
        show_hidden: bool,
        width: usize,
        verbose: bool,
    ) -> Self {
        let mut model = Tree::whole_filesystem();
        model.show_hidden = show_hidden;
        Panel {
            model,
            rows: Vec::new(),
            rows_dirty: true,
            counts: Counter::new(wake, COUNT_WORKERS),
            counts_on,
            open: false,
            width: width as f32,
            last_width: 0.0,
            focus: Focus::Content,
            pending_scroll: None,
            last_range: 0..0,
            revealed: None,
            prompt: None,
            spring: None,
            recent: None,
            recent_max: 0,
            verbose,
            cut_said: std::collections::HashMap::new(),
            tip_said: None,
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
        match key {
            K::Down | K::Char('j') => picker.cursor = (picker.cursor + 1).min(last),
            K::Up | K::Char('k') => picker.cursor = picker.cursor.saturating_sub(1),
            K::Home | K::Char('g') => picker.cursor = 0,
            K::End => picker.cursor = last,
            K::Esc | K::Char('q') => self.recent = None,
            K::Enter if picker.exists[picker.cursor] => {
                let dir = picker.dirs[picker.cursor].clone();
                self.recent = None;
                return Some(dir);
            }
            _ => {}
        }
        None
    }

    /// Open the "new folder" prompt for a folder under `parent`.
    pub fn open_prompt(&mut self, parent: PathBuf) {
        self.prompt = Some(Prompt {
            parent,
            text: String::new(),
            first_frame: true,
        });
    }

    pub fn focused(&self) -> bool {
        self.open && self.focus == Focus::Tree
    }

    /// Show the panel revealed to `dir` (the loaded folder) and give it the focus.
    pub fn show(&mut self, dir: &Path) {
        self.open = true;
        self.focus = Focus::Tree;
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
    /// folder reads nothing.
    pub fn reveal(&mut self, dir: &Path) {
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
        if let (true, Some(dir)) = (self.verbose, &effect.loaded) {
            println!("blik: tree readdir {}", dir.display());
        }
        if effect.dirty {
            self.rebuild_rows();
        }
        self.pending_scroll = self.model.cursor_index(&self.rows);
    }

    /// PageUp / PageDown step by the rows visible last frame.
    pub fn page_rows(&self) -> usize {
        self.last_range.len().max(1)
    }

    pub fn toggle_hidden(&mut self) {
        self.model.show_hidden = !self.model.show_hidden;
        self.rows_dirty = true;
    }

    /// Forget one folder's listing and count (a folder was created or a cull moved files) so the next
    /// paint re-reads it.
    pub fn refresh_dir(&mut self, dir: &Path) {
        self.model.invalidate(dir);
        self.counts.forget(dir);
        self.rows_dirty = true;
    }

    fn rebuild_rows(&mut self) {
        self.rows = self.model.flatten();
        self.rows_dirty = false;
    }

    fn toggle_expand(&mut self, dir: &Path) {
        if self.model.is_expanded(dir) {
            self.model.collapse(dir);
        } else if self.model.expand(dir) && self.verbose {
            println!("blik: tree readdir {}", dir.display());
        }
        self.rows_dirty = true;
    }
}

/// `n=<last two path components>` per set slot: short, so the header never wraps.
fn targets_summary(targets: &[Option<PathBuf>; 9]) -> String {
    let parts: Vec<String> = targets
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            t.as_ref()
                .map(|p| format!("{}={}", i + 1, short_path(p, 2)))
        })
        .collect();
    if parts.is_empty() {
        "targets: none (digits set them here)".to_string()
    } else {
        format!("targets: {}", parts.join("  "))
    }
}

/// The last `n` components of `p`, joined with `/`.
fn short_path(p: &Path, n: usize) -> String {
    let tail: Vec<String> = p
        .components()
        .rev()
        .take(n)
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    tail.into_iter().rev().collect::<Vec<_>>().join("/")
}

/// Paint the panel for this frame and apply what the mouse asked for.
/// The scroll offset that shows row `i` of `rows` at 40 % of a view `view_h` tall, never past the list's
/// end (T-319): egui clamps an offset past the end only on the next frame, so a short tree drew its first
/// frame scrolled too far and then jumped (255 px on testpc's 39 rows).
fn reveal_offset(i: usize, rows: usize, view_h: f32) -> f32 {
    let (i, rows) = (i as f32, rows as f32);
    let end = (rows * ROW_H - view_h).max(0.0);
    (i * ROW_H - view_h * 0.4).clamp(0.0, end)
}

pub fn draw(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    if app.tree.rows_dirty {
        app.tree.rebuild_rows();
    }
    let focused = app.tree.focused();
    let accent = if focused {
        color(app.palette.accent)
    } else {
        egui::Color32::from_gray(140)
    };
    // --- fixed-height header: the loaded folder and the target slots ---
    let header_h = HEADER_LINES * ROW_H;
    let (header, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), header_h),
        egui::Sense::empty(),
    );
    let painter = ui.painter();
    let font = egui::FontId::proportional(13.0);
    painter.text(
        header.left_top() + egui::vec2(4.0, ROW_H * 0.5),
        egui::Align2::LEFT_CENTER,
        format!(
            "{}{}",
            short_path(&app.cur_dir, 2),
            if focused { "  [tree]" } else { "" }
        ),
        font.clone(),
        accent,
    );
    painter.text(
        header.left_top() + egui::vec2(4.0, ROW_H * 1.5),
        egui::Align2::LEFT_CENTER,
        targets_summary(&app.targets),
        egui::FontId::proportional(12.0),
        color(app.palette.mark),
    );
    ui.separator();

    // --- rows ---
    let rows = std::mem::take(&mut app.tree.rows);
    let mut actions: Vec<RowAction> = Vec::new();
    let pending = app.tree.pending_scroll.take();
    let last_range = app.tree.last_range.clone();
    let view_h = ui.available_height();
    let mut painted_range = 0..0;
    // the rows whose name was cut this frame: the whole name and where the cut one is (T-308)
    let mut cut_rows: Vec<(String, egui::Pos2)> = Vec::new();
    {
        let this: &App = app;
        let cursor_key = this.tree.model.cursor.as_deref();
        let mut area = egui::ScrollArea::vertical()
            .id_salt("tree_rows")
            .auto_shrink(false)
            .scroll_source(SCROLL_NO_DRAG);
        // One-shot scroll when the wanted row was not painted last frame; a wanted row that WAS painted
        // scrolls in place below (no jump for a one-row move at the edge).
        if let Some(i) = pending {
            if !last_range.contains(&i) {
                area = area.vertical_scroll_offset(reveal_offset(i, rows.len(), view_h));
            }
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        area.show_rows(ui, ROW_H, rows.len(), |ui, range| {
            painted_range = range.clone();
            let w = ui.available_width();
            for i in range {
                let row = &rows[i];
                let (rect, _) = ui.allocate_exact_size(egui::vec2(w, ROW_H), egui::Sense::empty());
                let resp = ui.interact(
                    rect,
                    egui::Id::unique(&row.key),
                    egui::Sense::CLICK | egui::Sense::DRAG,
                );
                if pending == Some(i) && last_range.contains(&i) {
                    ui.scroll_to_rect_animation(rect, None, egui::style::ScrollAnimation::none());
                }
                let is_cursor = cursor_key == Some(row.key.as_str());
                let is_loaded = row.is_dir() && row.path == this.cur_dir;
                // `hovered()` is false during a drag: the payload hover is the drop-highlight test.
                let hover_drop = row.is_dir() && resp.dnd_hover_payload::<DragPayload>().is_some();
                let cut = draw_row(
                    ui.painter(),
                    rect,
                    row,
                    this,
                    focused,
                    is_cursor,
                    is_loaded,
                    hover_drop,
                    resp.hovered(),
                );
                // T-308: a cut name's whole name on hover
                let resp = match cut {
                    Some((whole, at)) => {
                        cut_rows.push((whole.clone(), at));
                        resp.on_hover_ui(|ui| {
                            ui.label(&whole);
                            actions.push(RowAction::Tooltip(whole.clone()));
                        })
                    }
                    None => resp,
                };
                // --- interactions (recorded, applied after the closure) ---
                let caret_zone = rect.left() + 4.0 + row.depth as f32 * INDENT + CARET_W;
                if resp.double_clicked() {
                    if row.is_dir() {
                        actions.push(RowAction::ToggleExpand(row.path.clone()));
                    }
                } else if resp.clicked() {
                    actions.push(RowAction::Cursor(row.key.clone()));
                    if row.is_dir() {
                        let on_caret = resp
                            .interact_pointer_pos()
                            .is_some_and(|p| p.x < caret_zone);
                        if on_caret {
                            actions.push(RowAction::ToggleExpand(row.path.clone()));
                        } else {
                            actions.push(RowAction::Load(row.path.clone(), false));
                        }
                    }
                }
                if resp.secondary_clicked() {
                    actions.push(RowAction::Cursor(row.key.clone()));
                }
                if row.is_dir() {
                    // The menu closure runs only while the menu is open; it records like the clicks do.
                    let path = row.path.clone();
                    let expanded = row.expanded();
                    resp.context_menu(|ui| {
                        if ui.button("Open").clicked() {
                            actions.push(RowAction::Load(path.clone(), false));
                            ui.close();
                        }
                        if ui.button("Open recursively").clicked() {
                            actions.push(RowAction::Load(path.clone(), true));
                            ui.close();
                        }
                        if ui
                            .button(if expanded { "Collapse" } else { "Expand" })
                            .clicked()
                        {
                            actions.push(RowAction::ToggleExpand(path.clone()));
                            ui.close();
                        }
                        ui.separator();
                        for n in 1..=9u8 {
                            let now = this.targets[n as usize - 1]
                                .as_ref()
                                .map(|p| format!("   (now {})", short_path(p, 2)))
                                .unwrap_or_default();
                            if ui.button(format!("Set as target {n}{now}")).clicked() {
                                actions.push(RowAction::SetTarget(n, path.clone()));
                                ui.close();
                            }
                        }
                        ui.separator();
                        if ui.button("New folder...").clicked() {
                            actions.push(RowAction::NewFolder(path.clone()));
                            ui.close();
                        }
                    });
                    if hover_drop {
                        actions.push(RowAction::SpringHover(row.key.clone()));
                    }
                    // `dnd_release_payload` CONSUMES the payload: the first row that takes it wins.
                    if let Some(payload) = resp.dnd_release_payload::<DragPayload>() {
                        let copy = ui.input(|i| i.modifiers.shift);
                        actions.push(RowAction::Drop {
                            dir: row.path.clone(),
                            ids: payload.ids.clone(),
                            copy,
                        });
                    }
                }
            }
        });
    }
    app.tree.rows = rows;
    app.tree.last_range = painted_range.clone();
    if app.tree.verbose {
        let ppp = ctx.pixels_per_point();
        for (whole, at) in cut_rows {
            let at = ((at.x * ppp).round() as i64, (at.y * ppp).round() as i64);
            if app.tree.cut_said.get(&whole) != Some(&at) {
                println!("blik: tree name cut: {whole} at {},{}", at.0, at.1);
                app.tree.cut_said.insert(whole, at);
            }
        }
    }

    // --- counts: the visible folder rows (never another filesystem), in view order; a no-op when unchanged
    if app.tree.counts_on {
        let want: Vec<PathBuf> = app.tree.rows[painted_range]
            .iter()
            .filter(|r| r.is_dir() && !r.other_fs())
            .map(|r| r.path.clone())
            .collect();
        app.tree.counts.set_want(want);
    }

    // --- apply the recorded actions (one repaint per action, never a spin) ---
    let mut repaint = false;
    for action in actions {
        repaint = true;
        match action {
            RowAction::Cursor(key) => {
                app.tree.model.cursor = Some(key);
                app.tree.focus = Focus::Tree;
            }
            RowAction::Load(dir, recursive) => app.open_folder(dir, recursive),
            RowAction::ToggleExpand(dir) => app.tree.toggle_expand(&dir),
            RowAction::SetTarget(n, dir) => app.set_target(n, dir),
            RowAction::NewFolder(parent) => app.tree.open_prompt(parent),
            RowAction::Drop { dir, ids, copy } => {
                app.tree.spring = None;
                app.drop_onto(&dir, &ids, copy, ctx);
            }
            RowAction::SpringHover(key) => {
                repaint = false; // the timer below schedules exactly the wake it needs
                spring_hover(app, ctx, key);
            }
            RowAction::Tooltip(whole) => {
                repaint = false; // egui draws its own tooltip; this only says it once
                if app.tree.verbose && app.tree.tip_said.as_ref() != Some(&whole) {
                    println!("blik: tree tooltip: {whole}");
                    app.tree.tip_said = Some(whole);
                }
            }
        }
    }
    if app.tree.rows_dirty {
        app.tree.rebuild_rows();
    }
    if repaint {
        ctx.request_repaint();
    }
}

/// Spring-load: a drag hovering a collapsed folder for `SPRING_MS` expands it. The timer is one
/// `request_repaint_after` for the remaining time, never a per-frame poll (idle stays 0 after the drop).
fn spring_hover(app: &mut App, ctx: &egui::Context, key: String) {
    let wait = Duration::from_millis(SPRING_MS);
    match &app.tree.spring {
        Some((k, since)) if *k == key => {
            let elapsed = since.elapsed();
            if elapsed >= wait {
                let dir = app
                    .tree
                    .rows
                    .iter()
                    .find(|r| r.key == key && r.is_dir() && !r.expanded())
                    .map(|r| r.path.clone());
                if let Some(dir) = dir {
                    app.tree.toggle_expand(&dir);
                    if app.tree.verbose {
                        println!("blik: tree spring-expand {}", dir.display());
                    }
                }
                app.tree.spring = None;
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(wait - elapsed);
            }
        }
        _ => {
            app.tree.spring = Some((key, Instant::now()));
            ctx.request_repaint_after(wait);
        }
    }
}

/// The "N images" label that follows the pointer during a drag (on the tooltip layer, above panels).
pub fn draw_drag_ghost(ctx: &egui::Context) {
    if !egui::DragAndDrop::has_payload_of_type::<DragPayload>(ctx) {
        return;
    }
    let Some(pos) = ctx.pointer_hover_pos() else {
        return;
    };
    let n = egui::DragAndDrop::payload::<DragPayload>(ctx)
        .map(|p| p.ids.len())
        .unwrap_or(0);
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::unique("dnd_ghost"),
    ));
    let text = format!("{n} image{}", if n == 1 { "" } else { "s" });
    let anchor = pos + egui::vec2(14.0, 14.0);
    let galley =
        painter.layout_no_wrap(text, egui::FontId::proportional(14.0), egui::Color32::WHITE);
    let rect = egui::Rect::from_min_size(anchor, galley.size() + egui::vec2(12.0, 6.0));
    painter.rect_filled(
        rect,
        4.0,
        egui::Color32::from_rgba_unmultiplied(30, 90, 160, 220),
    );
    painter.galley(anchor + egui::vec2(6.0, 3.0), galley, egui::Color32::WHITE);
}

/// The recent-folders modal. Keys are handled in `main.rs` (raw chords -> `Panel::recent_key`); here
/// the rows paint, a click opens one, and a click outside closes it.
pub fn show_recent(app: &mut App, ctx: &egui::Context) {
    let Some(picker) = app.tree.recent.as_ref() else {
        return;
    };
    let mut chosen: Option<PathBuf> = None;
    let mut close = false;
    let rows: Vec<(String, bool, bool)> = picker
        .dirs
        .iter()
        .enumerate()
        .map(|(i, d)| {
            (
                d.to_string_lossy().into_owned(),
                picker.exists[i],
                i == picker.cursor,
            )
        })
        .collect();
    let modal = egui::Modal::new(egui::Id::unique("recent_dirs")).show(ctx, |ui| {
        ui.heading("Recent folders");
        ui.label("j/k move   Enter = open   Esc = close");
        for (i, (text, exists, is_cursor)) in rows.iter().enumerate() {
            let color = match (exists, is_cursor) {
                (false, _) => egui::Color32::from_gray(110),
                (true, true) => color(app.palette.accent),
                (true, false) => egui::Color32::from_gray(220),
            };
            let label = egui::RichText::new(if *is_cursor {
                format!("> {text}")
            } else {
                format!("  {text}")
            })
            .monospace()
            .color(color);
            let resp = ui.add(egui::Label::new(label).sense(egui::Sense::click()));
            if resp.clicked() && *exists {
                chosen = Some(PathBuf::from(&picker.dirs[i]));
            }
        }
    });
    if modal.should_close() {
        close = true;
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
    let modal = egui::Modal::new(egui::Id::unique("new_folder")).show(ctx, |ui| {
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
                app.tree.model.expand(&prompt.parent);
                app.tree.model.cursor = Some(key_of(&path));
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

/// Paint one row: cursor frame, loaded / hover background, caret, name (+ ` ~` symlink, ` [fs]` mount),
/// the image count right-aligned; an unreadable row in red.
#[allow(clippy::too_many_arguments)]
fn draw_row(
    painter: &egui::Painter,
    rect: egui::Rect,
    row: &Row,
    app: &App,
    tree_focused: bool,
    is_cursor: bool,
    is_loaded: bool,
    hover_drop: bool,
    hovered: bool,
) -> Option<(String, egui::Pos2)> {
    if hover_drop {
        painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(0x28, 0x5a, 0x32));
    } else if is_loaded {
        // the loaded folder's row: the accent at a third of its strength over the panel
        let a = app.palette.accent;
        let bg = app.palette.panel_background;
        let blend = |i: usize| ((a[i] as u16 + 2 * bg[i] as u16) / 3) as u8;
        painter.rect_filled(
            rect,
            0.0,
            egui::Color32::from_rgb(blend(0), blend(1), blend(2)),
        );
    } else if hovered {
        painter.rect_filled(rect, 0.0, egui::Color32::from_gray(45));
    }
    if is_cursor {
        let stroke = if tree_focused {
            color(app.palette.accent)
        } else {
            egui::Color32::from_gray(120)
        };
        painter.rect_stroke(
            rect.shrink(0.5),
            0.0,
            egui::Stroke::new(1.0, stroke),
            egui::StrokeKind::Inside,
        );
    }
    let x = rect.left() + 4.0 + row.depth as f32 * INDENT;
    let font = egui::FontId::proportional(13.0);
    match &row.kind {
        RowKind::Dir {
            symlink,
            other_fs,
            expanded,
        } => {
            painter.text(
                egui::pos2(x, rect.center().y),
                egui::Align2::LEFT_CENTER,
                if *expanded { "v" } else { ">" },
                font.clone(),
                egui::Color32::from_gray(150),
            );
            let mut label = row.name.clone();
            if *symlink {
                label.push_str(" ~");
            }
            if *other_fs {
                label.push_str(" [fs]");
            }
            let color = if *other_fs {
                egui::Color32::from_gray(130)
            } else {
                egui::Color32::from_gray(220)
            };
            // the count first: the name ends before it (T-308)
            let mut right = rect.right() - 6.0;
            if app.tree.counts_on && !*other_fs {
                let text = match app.tree.counts.get(&row.path) {
                    Some(Ok(c)) => c.images.to_string(),
                    Some(Err(_)) => "!".to_string(),
                    None => "..".to_string(),
                };
                let count = painter.text(
                    egui::pos2(right, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    text,
                    egui::FontId::proportional(11.0),
                    egui::Color32::from_gray(140),
                );
                right = count.min.x - 6.0;
            }
            name_in(painter, rect, x + CARET_W, right, label, font, color)
        }
        RowKind::Unreadable(_) => name_in(
            painter,
            rect,
            x + CARET_W,
            rect.right() - 6.0,
            row.name.clone(),
            font,
            egui::Color32::from_rgb(0xc8, 0x5a, 0x5a),
        ),
    }
}

/// A row's name from `left`, ending in `...` where it would pass `right` (T-308); returns the whole
/// name and where the cut one is drawn when it was cut.
fn name_in(
    painter: &egui::Painter,
    rect: egui::Rect,
    left: f32,
    right: f32,
    name: String,
    font: egui::FontId,
    color: egui::Color32,
) -> Option<(String, egui::Pos2)> {
    let width_of = |s: &str| {
        painter
            .layout_no_wrap(s.to_owned(), font.clone(), color)
            .size()
            .x
    };
    let shown = crate::fit::fit_end(&name, (right - left).max(0.0), &width_of);
    let at = egui::pos2(left, rect.center().y);
    let drawn = painter.text(at, egui::Align2::LEFT_CENTER, &shown, font.clone(), color);
    (shown != name).then(|| (name, drawn.center()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reveal_never_scrolls_past_the_lists_end() {
        // testpc's tree (T-319): 39 rows of 20 px in a 670 px view, the loaded folder row 32; 40 % of the
        // view above it would be 372 px, past the end at 110
        assert!((reveal_offset(32, 39, 670.0) - 110.0).abs() < 1e-3);
        // a long tree: the row at 40 % of the view
        assert!((reveal_offset(100, 400, 670.0) - (2000.0 - 268.0)).abs() < 1e-3);
        // near the top, and a tree shorter than its view: no scroll
        assert!(reveal_offset(3, 400, 670.0).abs() < 1e-3);
        assert!(reveal_offset(10, 12, 670.0).abs() < 1e-3);
    }
}
