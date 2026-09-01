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
//!   it every frame; an unchanged list is a no-op, so a still tree costs no wakeups (D-5b).

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::egui;

use blik_core::counts::Counter;
use blik_core::{Nav, Row, RowKind, Tree};

use crate::App;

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

/// What a mouse interaction on a row asks for; applied after the paint pass.
enum RowAction {
    Cursor(String),
    Load(PathBuf),
    ToggleExpand(PathBuf),
    SetTarget(u8, PathBuf),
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
    verbose: bool,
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
            verbose,
        }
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
    #[allow(dead_code)] // used by "new folder" + drag-and-drop (the next slices)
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
pub fn draw(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    if app.tree.rows_dirty {
        app.tree.rebuild_rows();
    }
    let focused = app.tree.focused();
    let accent = if focused {
        egui::Color32::from_rgb(0x54, 0xa0, 0xf0)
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
        egui::Color32::from_rgb(0xf0, 0xc0, 0x40),
    );
    ui.separator();

    // --- rows ---
    let rows = std::mem::take(&mut app.tree.rows);
    let mut actions: Vec<RowAction> = Vec::new();
    let pending = app.tree.pending_scroll.take();
    let last_range = app.tree.last_range.clone();
    let view_h = ui.available_height();
    let mut painted_range = 0..0;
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
                area = area.vertical_scroll_offset((i as f32 * ROW_H - view_h * 0.4).max(0.0));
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
                    egui::Id::new(&row.key),
                    egui::Sense::CLICK | egui::Sense::DRAG,
                );
                if pending == Some(i) && last_range.contains(&i) {
                    ui.scroll_to_rect_animation(rect, None, egui::style::ScrollAnimation::none());
                }
                let is_cursor = cursor_key == Some(row.key.as_str());
                let is_loaded = row.is_dir() && row.path == this.cur_dir;
                draw_row(
                    ui.painter(),
                    rect,
                    row,
                    this,
                    focused,
                    is_cursor,
                    is_loaded,
                    resp.hovered(),
                );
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
                            actions.push(RowAction::Load(row.path.clone()));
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
                            actions.push(RowAction::Load(path.clone()));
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
                    });
                }
            }
        });
    }
    app.tree.rows = rows;
    app.tree.last_range = painted_range.clone();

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
            RowAction::Load(dir) => {
                app.load_dir(dir.clone());
                app.tree.reveal(&dir);
            }
            RowAction::ToggleExpand(dir) => app.tree.toggle_expand(&dir),
            RowAction::SetTarget(n, dir) => app.set_target(n, dir),
        }
    }
    if app.tree.rows_dirty {
        app.tree.rebuild_rows();
    }
    if repaint {
        ctx.request_repaint();
    }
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
    hovered: bool,
) {
    if is_loaded {
        painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(0x28, 0x37, 0x50));
    } else if hovered {
        painter.rect_filled(rect, 0.0, egui::Color32::from_gray(45));
    }
    if is_cursor {
        let color = if tree_focused {
            egui::Color32::from_rgb(0x54, 0xa0, 0xf0)
        } else {
            egui::Color32::from_gray(120)
        };
        painter.rect_stroke(
            rect.shrink(0.5),
            0.0,
            egui::Stroke::new(1.0, color),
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
            painter.text(
                egui::pos2(x + CARET_W, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                font,
                color,
            );
            if app.tree.counts_on && !*other_fs {
                let text = match app.tree.counts.get(&row.path) {
                    Some(Ok(c)) => c.images.to_string(),
                    Some(Err(_)) => "!".to_string(),
                    None => "..".to_string(),
                };
                painter.text(
                    egui::pos2(rect.right() - 6.0, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    text,
                    egui::FontId::proportional(11.0),
                    egui::Color32::from_gray(140),
                );
            }
        }
        RowKind::Unreadable(_) => {
            painter.text(
                egui::pos2(x + CARET_W, rect.center().y),
                egui::Align2::LEFT_CENTER,
                &row.name,
                font,
                egui::Color32::from_rgb(0xc8, 0x5a, 0x5a),
            );
        }
    }
}
