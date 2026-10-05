//! blik spike S6 - folder-tree side panel. THROWAWAY.
//!
//! Answers ROADMAP v0.5's gate (DESIGN sec 6 S6): can an XnViewMP-style LAZY folder tree live inside the
//! vendored eframe fork's single-`ui()` model - a resizable side panel + a context menu + drag-and-drop
//! from the content grid onto a folder + a modal exit prompt - while keeping D-010 (idle / occluded 0%),
//! staying well under a frame on a 10k-subdir tree, and never stalling on a lazy readdir? Plus: the
//! keyboard focus split (tree keys vs content keys; digits in the tree NEVER cull) as pure functions.
//!
//! Design (lifted patterns, NOT app code - a spike is never promoted):
//! - tree.rs: lazy model (one read_dir per expand), path keys, flatten-on-change, pure nav (unit-tested).
//! - counts.rs: condvar-gated worker pool counting images per VISIBLE folder row (anti-spin gate).
//! - main.rs: egui Panel::left + CentralPanel inside the fork's root Ui; rows via ScrollArea::show_rows;
//!   context menu via Response::context_menu; dnd via Response::dnd_* payloads; Modal for the prompts;
//!   window-close intercept via ViewportCommand::CancelClose; zero-idle style knobs.
//!
//! The spike NEVER writes the filesystem: every mutation is an eprintln!("WOULD ...") line.
//!
//! Keys (panel open): Tab hop focus tree<->content; t toggle panel; q quit (exit prompt if targets changed)
//!   tree:    j/k/Up/Down move, l/Right expand-or-child, h/Left collapse-or-parent, Enter load folder,
//!            1-9 set target N = cursor folder, n new folder prompt, . toggle hidden, c toggle counts,
//!            PageUp/PageDown/Home/End; right-click = context menu; click = load; caret click = toggle
//!   content: h/j/k/l/arrows move, m mark, 1-9 = WOULD CULL (proves digits split), drag cell -> tree row
//! Usage: blik-tree-spike [--start DIR] [--no-counts] [--hidden] [--closed] [--bench-reveal]
//!        [--bench-expand DIR] [--bench-flatten N] [--bench-counts DIR]   (app_id BlikTreeSpike; --release)

mod counts;
mod tree;

use eframe::egui;
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tree::{Nav, Row, RowKind, Tree};

const ROW_H: f32 = 20.0;
const INDENT: f32 = 14.0;
const CARET_W: f32 = 14.0;
const CELL: f32 = 120.0;
const SCROLLBAR_W: f32 = 16.0;
const SPRING_MS: u64 = 700;
const COUNT_WORKERS: usize = 2;
/// Scroll by bar + wheel only. egui's default drag-scroll is `OnTouch` (off for a mouse); pinned to
/// Never so a touch screen can never turn a dnd source drag into a kinetic scroll.
const SCROLL_NO_DRAG: egui::containers::scroll_area::ScrollSource =
    egui::containers::scroll_area::ScrollSource {
        scroll_bar: true,
        drag: egui::containers::scroll_area::DragScroll::Never,
        mouse_wheel: true,
    };

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Focus {
    Tree,
    Content,
}

/// The drag payload: image paths (marked-if-any-else-the-dragged-cell).
struct DragPayload {
    paths: Vec<PathBuf>,
}

struct Content {
    dir: PathBuf,
    files: Vec<String>,
    cursor: usize,
    marks: HashSet<usize>,
    scroll_y: f32,
    scroll_to_cursor: bool,
}

struct Prompt {
    parent: PathBuf,
    text: String,
    first_frame: bool,
}

/// Actions recorded inside the paint closures (which only borrow `App` immutably), applied after.
enum Action {
    Cursor(String),
    Load(PathBuf),
    ToggleExpand(PathBuf),
    SetTarget(u8, PathBuf),
    NewFolder(PathBuf),
    Drop {
        dir: PathBuf,
        paths: Vec<PathBuf>,
        copy: bool,
    },
    SpringHover(String),
    ContentCursor(usize),
    Focus(Focus),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bench {
    None,
    Flatten(usize),
}

struct App {
    tree: Tree,
    rows: Vec<Row>,
    rows_dirty: bool,
    counts: counts::Counter,
    counts_on: bool,
    panel_open: bool,
    focus: Focus,
    content: Content,
    content_cols_cache: usize,
    targets: [Option<PathBuf>; 9],
    targets_loaded: [Option<PathBuf>; 9],
    pending_scroll: Option<usize>,
    last_tree_range: std::ops::Range<usize>,
    prompt: Option<Prompt>,
    exit_dialog: bool,
    quit_confirmed: bool,
    spring: Option<(String, Instant)>,
    // diag
    frames: u32,
    last_diag: Instant,
    paint_ms_acc: f64,
    last_flatten_ms: f64,
    menu_open: bool,
    // bench
    bench: Bench,
    bench_frames: usize,
    bench_flatten: Vec<f64>,
    bench_paint: Vec<f64>,
    bench_toggle: Option<PathBuf>,
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        tree: Tree,
        start: PathBuf,
        counts_on: bool,
        panel_open: bool,
        bench: Bench,
    ) -> Self {
        // The four knobs between "reactive" and a 2-12 Hz idle trickle (see RUN.md).
        cc.egui_ctx.all_styles_mut(|s| {
            s.animation_time = 0.0;
            s.visuals.text_cursor.blink = false;
            s.scroll_animation = egui::style::ScrollAnimation::none();
        });
        let ctx = cc.egui_ctx.clone();
        let counts = counts::Counter::new(move || ctx.request_repaint(), COUNT_WORKERS);
        let files = tree::list_images(&start);
        let mut app = App {
            rows: Vec::new(),
            rows_dirty: true,
            tree,
            counts,
            counts_on,
            panel_open,
            focus: Focus::Tree,
            content: Content {
                dir: start,
                files,
                cursor: 0,
                marks: HashSet::new(),
                scroll_y: 0.0,
                scroll_to_cursor: false,
            },
            content_cols_cache: 1,
            targets: Default::default(),
            targets_loaded: Default::default(),
            pending_scroll: None,
            last_tree_range: 0..0,
            prompt: None,
            exit_dialog: false,
            quit_confirmed: false,
            spring: None,
            frames: 0,
            last_diag: Instant::now(),
            paint_ms_acc: 0.0,
            last_flatten_ms: 0.0,
            menu_open: false,
            bench,
            bench_frames: 0,
            bench_flatten: Vec::new(),
            bench_paint: Vec::new(),
            bench_toggle: None,
        };
        app.rebuild_rows();
        app.pending_scroll = app.tree.cursor_index(&app.rows);
        app
    }

    fn rebuild_rows(&mut self) {
        let t = Instant::now();
        self.rows = self.tree.flatten();
        self.last_flatten_ms = t.elapsed().as_secs_f64() * 1000.0;
        self.rows_dirty = false;
    }

    fn targets_dirty(&self) -> bool {
        self.targets != self.targets_loaded
    }

    fn request_quit(&mut self, ctx: &egui::Context) {
        if self.targets_dirty() && !self.exit_dialog {
            self.exit_dialog = true;
            eprintln!("EXIT-PROMPT targets changed (s=save f=forget Esc=stay)");
        } else {
            self.quit_now(ctx);
        }
    }

    fn quit_now(&mut self, ctx: &egui::Context) {
        self.quit_confirmed = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn load_dir(&mut self, dir: PathBuf) {
        let t = Instant::now();
        self.content.files = tree::list_images(&dir);
        self.content.cursor = 0;
        self.content.marks.clear();
        self.content.scroll_y = 0.0;
        eprintln!(
            "LOAD {} ({} images, {:.1} ms)",
            dir.display(),
            self.content.files.len(),
            t.elapsed().as_secs_f64() * 1000.0
        );
        self.content.dir = dir;
    }

    fn nav(&mut self, nav: Nav) {
        if self.rows_dirty {
            self.rebuild_rows();
        }
        let eff = self.tree.apply(nav, &self.rows);
        if let Some(d) = eff.loaded {
            eprintln!("READDIR {}", d.display());
        }
        if eff.dirty {
            self.rebuild_rows();
        }
        self.pending_scroll = self.tree.cursor_index(&self.rows);
    }

    fn apply_actions(&mut self, actions: Vec<Action>, ctx: &egui::Context) {
        for a in actions {
            match a {
                Action::Cursor(k) => self.tree.cursor = Some(k),
                Action::Load(d) => self.load_dir(d),
                Action::ToggleExpand(d) => {
                    if self.tree.is_expanded(&d) {
                        self.tree.collapse(&d);
                    } else if self.tree.expand(&d) {
                        eprintln!("READDIR {}", d.display());
                    }
                    self.rows_dirty = true;
                }
                Action::SetTarget(n, d) => {
                    eprintln!("TARGET {n} -> {}", d.display());
                    self.targets[n as usize - 1] = Some(d);
                }
                Action::NewFolder(parent) => {
                    self.prompt = Some(Prompt {
                        parent,
                        text: String::new(),
                        first_frame: true,
                    });
                }
                Action::Drop { dir, paths, copy } => {
                    let verb = if copy { "COPY" } else { "MOVE" };
                    eprintln!("WOULD {verb} {} -> {}", paths.len(), dir.display());
                    for p in paths.iter().take(3) {
                        eprintln!("  {}", p.display());
                    }
                    self.spring = None;
                }
                Action::SpringHover(key) => match &self.spring {
                    Some((k, since)) if *k == key => {
                        if since.elapsed() >= Duration::from_millis(SPRING_MS) {
                            if let Some(row) = self.rows.iter().find(|r| r.key == key) {
                                if row.is_dir() && !row.expanded() {
                                    let d = row.path.clone();
                                    if self.tree.expand(&d) {
                                        eprintln!("READDIR {}", d.display());
                                    }
                                    eprintln!("SPRING-EXPAND {}", d.display());
                                    self.rows_dirty = true;
                                }
                            }
                            self.spring = None;
                        } else {
                            // one timer, not a per-frame poll
                            let left = Duration::from_millis(SPRING_MS) - since.elapsed();
                            ctx.request_repaint_after(left);
                        }
                    }
                    _ => {
                        self.spring = Some((key, Instant::now()));
                        ctx.request_repaint_after(Duration::from_millis(SPRING_MS));
                    }
                },
                Action::ContentCursor(i) => self.content.cursor = i,
                Action::Focus(f) => self.focus = f,
            }
        }
        if self.rows_dirty {
            self.rebuild_rows();
        }
    }

    // ----------------------------------------------------------------------------------------------
    // keys
    // ----------------------------------------------------------------------------------------------

    fn handle_keys(&mut self, ctx: &egui::Context) {
        // RAW events, not `i.events`: egui's own focus traversal claims Tab (it moves focus to the first
        // focusable widget - a menu button, a scroll bar) and the filtered list may no longer carry it.
        let keys: Vec<(egui::Key, bool, egui::Modifiers)> = ctx.input(|i| {
            i.raw
                .events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        repeat,
                        modifiers,
                        ..
                    } => Some((*key, *repeat, *modifiers)),
                    _ => None,
                })
                .collect()
        });
        if keys.is_empty() {
            return;
        }
        if self.exit_dialog {
            for (k, _, _) in keys {
                match k {
                    egui::Key::S => {
                        eprintln!("WOULD SAVE targets.toml {:?}", self.targets_summary());
                        self.quit_now(ctx);
                    }
                    egui::Key::F => {
                        eprintln!("FORGET targets");
                        self.quit_now(ctx);
                    }
                    egui::Key::Escape => {
                        self.exit_dialog = false;
                        eprintln!("EXIT-PROMPT cancelled");
                    }
                    _ => {}
                }
            }
            return;
        }
        // The prompt's TextEdit owns the keyboard while it is open; a menu owns Esc/Enter/arrows.
        if self.prompt.is_some() || egui::Popup::is_any_open(ctx) {
            return;
        }
        for (k, repeat, mods) in &keys {
            eprintln!(
                "KEY {k:?} repeat={repeat} shift={} focus={:?}",
                mods.shift, self.focus
            );
        }
        let mut nav = Vec::new();
        let mut actions = Vec::new();
        let rows_vis = self.last_tree_range.len().max(1);
        for (k, repeat, mods) in keys {
            // toggles never auto-repeat
            let toggle = !repeat;
            match (k, self.focus) {
                (egui::Key::Q, _) if toggle => self.request_quit(ctx),
                (egui::Key::T, _) if toggle => {
                    self.panel_open = !self.panel_open;
                    self.focus = if self.panel_open {
                        Focus::Tree
                    } else {
                        Focus::Content
                    };
                    if self.panel_open {
                        self.pending_scroll = self.tree.cursor_index(&self.rows);
                    }
                }
                (egui::Key::Tab, _) if toggle && self.panel_open => {
                    self.focus = match self.focus {
                        Focus::Tree => Focus::Content,
                        Focus::Content => Focus::Tree,
                    };
                }
                (egui::Key::Escape, Focus::Content) if toggle => self.content.marks.clear(),
                // ---- tree ----
                (egui::Key::J | egui::Key::ArrowDown, Focus::Tree) => nav.push(Nav::Down),
                (egui::Key::K | egui::Key::ArrowUp, Focus::Tree) => nav.push(Nav::Up),
                (egui::Key::L | egui::Key::ArrowRight, Focus::Tree) => nav.push(Nav::ExpandOrChild),
                (egui::Key::H | egui::Key::ArrowLeft, Focus::Tree) => {
                    nav.push(Nav::CollapseOrParent)
                }
                (egui::Key::PageDown, Focus::Tree) => nav.push(Nav::PageDown(rows_vis)),
                (egui::Key::PageUp, Focus::Tree) => nav.push(Nav::PageUp(rows_vis)),
                (egui::Key::Home, Focus::Tree) => nav.push(Nav::Home),
                (egui::Key::End, Focus::Tree) => nav.push(Nav::End),
                (egui::Key::Space, Focus::Tree) if toggle => nav.push(Nav::Toggle),
                (egui::Key::Enter, Focus::Tree) if toggle => {
                    if let Some(d) = self.tree.cursor_dir(&self.rows) {
                        actions.push(Action::Load(d));
                        actions.push(Action::Focus(Focus::Content));
                    }
                }
                (egui::Key::N, Focus::Tree) if toggle => {
                    if let Some(d) = self.tree.cursor_dir(&self.rows) {
                        actions.push(Action::NewFolder(d));
                    }
                }
                (egui::Key::Period, Focus::Tree) if toggle => {
                    self.tree.show_hidden = !self.tree.show_hidden;
                    self.rows_dirty = true;
                }
                (egui::Key::C, Focus::Tree) if toggle => {
                    self.counts_on = !self.counts_on;
                    eprintln!("COUNTS {}", if self.counts_on { "on" } else { "off" });
                }
                (k, Focus::Tree) if toggle && digit(k).is_some() => {
                    if let Some(d) = self.tree.cursor_dir(&self.rows) {
                        actions.push(Action::SetTarget(digit(k).unwrap(), d));
                    }
                }
                // ---- content ----
                (k, Focus::Content) if toggle && digit(k).is_some() => {
                    let n = digit(k).unwrap();
                    let verb = if mods.shift { "COPY" } else { "CULL" };
                    eprintln!(
                        "WOULD {verb} slot {n} ({} images) - content focus, digits are cull keys",
                        self.content.marks.len().max(1)
                    );
                }
                (egui::Key::M, Focus::Content) if toggle => {
                    let c = self.content.cursor;
                    if !self.content.marks.remove(&c) {
                        self.content.marks.insert(c);
                    }
                }
                (egui::Key::H | egui::Key::ArrowLeft, Focus::Content) => self.content_move(-1),
                (egui::Key::L | egui::Key::ArrowRight, Focus::Content) => self.content_move(1),
                (egui::Key::K | egui::Key::ArrowUp, Focus::Content) => {
                    self.content_move(-(self.content_cols() as isize))
                }
                (egui::Key::J | egui::Key::ArrowDown, Focus::Content) => {
                    self.content_move(self.content_cols() as isize)
                }
                _ => {}
            }
        }
        for n in nav {
            self.nav(n);
        }
        self.apply_actions(actions, ctx);
        if self.rows_dirty {
            self.rebuild_rows();
            self.pending_scroll = self.tree.cursor_index(&self.rows);
        }
    }

    fn content_cols(&self) -> usize {
        self.content_cols_cache.max(1)
    }

    fn content_move(&mut self, delta: isize) {
        let n = self.content.files.len();
        if n == 0 {
            return;
        }
        let next = (self.content.cursor as isize + delta).clamp(0, n as isize - 1) as usize;
        self.content.cursor = next;
        self.content.scroll_to_cursor = true;
    }

    /// `n=<last two path components>` per set slot (short, so the header never wraps).
    fn targets_summary(&self) -> Vec<String> {
        self.targets
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                t.as_ref().map(|p| {
                    let tail: Vec<String> = p
                        .components()
                        .rev()
                        .take(2)
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect();
                    let tail: Vec<String> = tail.into_iter().rev().collect();
                    format!("{}={}", i + 1, tail.join("/"))
                })
            })
            .collect()
    }

    // ----------------------------------------------------------------------------------------------
    // tree panel
    // ----------------------------------------------------------------------------------------------

    fn tree_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.rows_dirty {
            self.rebuild_rows();
        }
        let focused = self.focus == Focus::Tree;
        let head_color = if focused {
            egui::Color32::from_rgb(120, 200, 255)
        } else {
            egui::Color32::GRAY
        };
        ui.colored_label(
            head_color,
            format!(
                "TREE{}  counts={}  hidden={}  rows={}",
                if focused { " [focus]" } else { "" },
                if self.counts_on { "on" } else { "off" },
                if self.tree.show_hidden { "on" } else { "off" },
                self.rows.len()
            ),
        );
        let ts = self.targets_summary();
        ui.colored_label(
            egui::Color32::from_rgb(230, 180, 80),
            if ts.is_empty() {
                "targets: (none)".to_string()
            } else {
                format!("targets: {}", ts.join("  "))
            },
        );
        ui.separator();

        let rows = std::mem::take(&mut self.rows);
        let mut actions: Vec<Action> = Vec::new();
        let pending = self.pending_scroll.take();
        let last_range = self.last_tree_range.clone();
        let view_h = ui.available_height();
        let mut painted_range = 0..0;
        {
            let this = &*self;
            let mut area = egui::ScrollArea::vertical()
                .id_salt("tree_rows")
                .auto_shrink(false)
                .scroll_source(SCROLL_NO_DRAG);
            // one-shot scroll when the wanted row is outside what was painted last frame
            if let Some(i) = pending {
                if !last_range.contains(&i) {
                    area = area.vertical_scroll_offset((i as f32 * ROW_H - view_h * 0.4).max(0.0));
                }
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            let out = area.show_rows(ui, ROW_H, rows.len(), |ui, range| {
                painted_range = range.clone();
                let w = ui.available_width();
                for i in range {
                    let row = &rows[i];
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(w, ROW_H), egui::Sense::empty());
                    let resp = ui.interact(
                        rect,
                        egui::Id::new(&row.key),
                        egui::Sense::CLICK | egui::Sense::DRAG,
                    );
                    if pending == Some(i) && last_range.contains(&i) {
                        ui.scroll_to_rect_animation(
                            rect,
                            None,
                            egui::style::ScrollAnimation::none(),
                        );
                    }
                    let is_cursor = this.tree.cursor.as_deref() == Some(row.key.as_str());
                    let is_loaded = row.is_dir() && row.path == this.content.dir;
                    let hover_drop = resp.dnd_hover_payload::<DragPayload>().is_some();
                    draw_row(
                        ui.painter(),
                        rect,
                        row,
                        this,
                        is_cursor,
                        is_loaded,
                        hover_drop,
                        resp.hovered(),
                    );

                    // ---- interactions (recorded, applied after the closure) ----
                    let caret_zone = rect.left() + 4.0 + row.depth as f32 * INDENT + CARET_W;
                    if resp.double_clicked() {
                        if row.is_dir() {
                            actions.push(Action::ToggleExpand(row.path.clone()));
                        }
                    } else if resp.clicked() {
                        actions.push(Action::Cursor(row.key.clone()));
                        actions.push(Action::Focus(Focus::Tree));
                        if row.is_dir() {
                            let on_caret = resp
                                .interact_pointer_pos()
                                .is_some_and(|p| p.x < caret_zone);
                            if on_caret {
                                actions.push(Action::ToggleExpand(row.path.clone()));
                            } else {
                                actions.push(Action::Load(row.path.clone()));
                            }
                        }
                    }
                    if resp.secondary_clicked() {
                        actions.push(Action::Cursor(row.key.clone()));
                        actions.push(Action::Focus(Focus::Tree));
                    }
                    if row.is_dir() {
                        // The payload for the menu is built INSIDE the closure: it only runs while open.
                        let path = row.path.clone();
                        let expanded = row.expanded();
                        resp.context_menu(|ui| {
                            if ui.button("Open").clicked() {
                                actions.push(Action::Load(path.clone()));
                                ui.close();
                            }
                            if ui
                                .button(if expanded { "Collapse" } else { "Expand" })
                                .clicked()
                            {
                                actions.push(Action::ToggleExpand(path.clone()));
                                ui.close();
                            }
                            ui.separator();
                            for n in 1..=9u8 {
                                let cur = this.targets[n as usize - 1]
                                    .as_ref()
                                    .map(|p| format!("  (now {})", p.display()))
                                    .unwrap_or_default();
                                if ui.button(format!("Set as target {n}{cur}")).clicked() {
                                    actions.push(Action::SetTarget(n, path.clone()));
                                    ui.close();
                                }
                            }
                            ui.separator();
                            if ui.button("New folder...").clicked() {
                                actions.push(Action::NewFolder(path.clone()));
                                ui.close();
                            }
                        });
                        if hover_drop {
                            actions.push(Action::SpringHover(row.key.clone()));
                        }
                        if let Some(p) = resp.dnd_release_payload::<DragPayload>() {
                            let copy = ui.input(|i| i.modifiers.shift);
                            actions.push(Action::Drop {
                                dir: path,
                                paths: p.paths.clone(),
                                copy,
                            });
                        }
                    }
                }
            });
            let _ = out;
        }
        self.rows = rows;
        self.last_tree_range = painted_range.clone();
        // counts: the visible folder rows (never other-fs), in view order; no-op when unchanged
        if self.counts_on {
            let want: Vec<PathBuf> = self.rows[painted_range]
                .iter()
                .filter(|r| {
                    matches!(
                        r.kind,
                        RowKind::Dir {
                            other_fs: false,
                            ..
                        }
                    )
                })
                .map(|r| r.path.clone())
                .collect();
            self.counts.set_want(want);
        }
        self.apply_actions(actions, ctx);
    }

    // ----------------------------------------------------------------------------------------------
    // content (fake grid)
    // ----------------------------------------------------------------------------------------------

    fn content_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let focused = self.focus == Focus::Content;
        let head_color = if focused {
            egui::Color32::from_rgb(120, 200, 255)
        } else {
            egui::Color32::GRAY
        };
        ui.colored_label(
            head_color,
            format!(
                "CONTENT{}  {}  ({} images, {} marked)  drag a cell onto a folder",
                if focused { " [focus]" } else { "" },
                self.content.dir.display(),
                self.content.files.len(),
                self.content.marks.len()
            ),
        );
        ui.separator();
        let avail_w = ui.available_width().clamp(0.0, 10_000.0);
        let view_h = ui.available_height().clamp(0.0, 10_000.0);
        if avail_w < CELL || view_h < CELL {
            return;
        }
        let n = self.content.files.len();
        let cols = (((avail_w - SCROLLBAR_W) / CELL).floor() as usize).max(1);
        self.content_cols_cache = cols;
        let rows_n = n.div_ceil(cols);
        let total_h = rows_n as f32 * CELL;
        let mut actions = Vec::new();
        let scroll_to = std::mem::take(&mut self.content.scroll_to_cursor);
        {
            let this = &*self;
            // No drag-to-scroll here: a drag on a cell must be a dnd source, not a kinetic scroll.
            let out = egui::ScrollArea::vertical()
                .id_salt("content_cells")
                .auto_shrink(false)
                .scroll_source(SCROLL_NO_DRAG)
                .show_viewport(ui, |ui, viewport| {
                    let (area, _) = ui.allocate_exact_size(
                        egui::vec2(avail_w - SCROLLBAR_W, total_h),
                        egui::Sense::empty(),
                    );
                    let origin = area.min;
                    let fr = (viewport.min.y / CELL).floor().max(0.0) as usize;
                    let lr = ((viewport.max.y / CELL).ceil() as usize).min(rows_n);
                    for row in fr..lr {
                        for c in 0..cols {
                            let idx = row * cols + c;
                            if idx >= n {
                                break;
                            }
                            let cell = egui::Rect::from_min_size(
                                origin + egui::vec2(c as f32 * CELL, row as f32 * CELL),
                                egui::vec2(CELL, CELL),
                            );
                            let resp = ui.interact(
                                cell,
                                egui::Id::new(("cell", idx)),
                                egui::Sense::CLICK | egui::Sense::DRAG,
                            );
                            if scroll_to && idx == this.content.cursor {
                                ui.scroll_to_rect_animation(
                                    cell,
                                    None,
                                    egui::style::ScrollAnimation::none(),
                                );
                            }
                            if resp.clicked() {
                                actions.push(Action::ContentCursor(idx));
                                actions.push(Action::Focus(Focus::Content));
                            }
                            if resp.drag_started() {
                                let paths: Vec<PathBuf> = if this.content.marks.contains(&idx) {
                                    let mut v: Vec<usize> =
                                        this.content.marks.iter().copied().collect();
                                    v.sort_unstable();
                                    v.iter()
                                        .map(|&i| this.content.dir.join(&this.content.files[i]))
                                        .collect()
                                } else {
                                    vec![this.content.dir.join(&this.content.files[idx])]
                                };
                                eprintln!("DRAG-START {} images", paths.len());
                                resp.dnd_set_drag_payload(DragPayload { paths });
                            }
                            draw_cell(
                                ui.painter(),
                                cell,
                                &this.content.files[idx],
                                this.content.marks.contains(&idx),
                                idx == this.content.cursor,
                            );
                        }
                    }
                });
            self.content.scroll_y = out.state.offset.y;
        }
        self.apply_actions(actions, ctx);
    }

    // ----------------------------------------------------------------------------------------------
    // prompts
    // ----------------------------------------------------------------------------------------------

    fn show_prompt(&mut self, ctx: &egui::Context) {
        let Some(mut p) = self.prompt.take() else {
            return;
        };
        let mut done = false;
        let m = egui::Modal::new(egui::Id::new("new_folder")).show(ctx, |ui| {
            ui.label(format!("New folder in {}", p.parent.display()));
            let out = egui::TextEdit::singleline(&mut p.text)
                .hint_text("name")
                .desired_width(320.0)
                .show(ui);
            if p.first_frame {
                out.response.request_focus();
                p.first_frame = false;
            }
            if out.response.lost_focus() {
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) && !p.text.trim().is_empty() {
                    eprintln!("WOULD MKDIR {}", p.parent.join(p.text.trim()).display());
                } else {
                    eprintln!("NEW-FOLDER cancelled");
                }
                done = true;
            }
            ui.label("Enter = create   Esc = cancel");
        });
        if m.should_close() && !done {
            eprintln!("NEW-FOLDER cancelled");
            done = true;
        }
        if !done {
            self.prompt = Some(p);
        }
    }

    fn show_exit_dialog(&mut self, ctx: &egui::Context) {
        if !self.exit_dialog {
            return;
        }
        let mut save = false;
        let mut forget = false;
        let m = egui::Modal::new(egui::Id::new("exit_prompt")).show(ctx, |ui| {
            ui.heading("Targets changed this session");
            for t in self.targets_summary() {
                ui.monospace(t);
            }
            ui.label("s = save to targets.toml    f = forget    Esc = stay");
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    save = true;
                }
                if ui.button("Forget").clicked() {
                    forget = true;
                }
                if ui.button("Stay").clicked() {
                    ui.close();
                }
            });
        });
        if save {
            eprintln!("WOULD SAVE targets.toml {:?}", self.targets_summary());
            self.quit_now(ctx);
        } else if forget {
            eprintln!("FORGET targets");
            self.quit_now(ctx);
        } else if m.should_close() {
            self.exit_dialog = false;
            eprintln!("EXIT-PROMPT cancelled");
        }
    }

    fn drag_ghost(&self, ctx: &egui::Context) {
        if !egui::DragAndDrop::has_payload_of_type::<DragPayload>(ctx) {
            return;
        }
        let Some(pos) = ctx.pointer_hover_pos() else {
            return;
        };
        let n = egui::DragAndDrop::payload::<DragPayload>(ctx)
            .map(|p| p.paths.len())
            .unwrap_or(0);
        let p = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            egui::Id::new("dnd_ghost"),
        ));
        let text = format!("{n} image{}", if n == 1 { "" } else { "s" });
        let anchor = pos + egui::vec2(14.0, 14.0);
        let galley = p.layout_no_wrap(text, egui::FontId::proportional(14.0), egui::Color32::WHITE);
        let r = egui::Rect::from_min_size(anchor, galley.size() + egui::vec2(12.0, 6.0));
        p.rect_filled(
            r,
            4.0,
            egui::Color32::from_rgba_unmultiplied(30, 90, 160, 220),
        );
        p.galley(anchor + egui::vec2(6.0, 3.0), galley, egui::Color32::WHITE);
    }
}

fn digit(k: egui::Key) -> Option<u8> {
    Some(match k {
        egui::Key::Num1 => 1,
        egui::Key::Num2 => 2,
        egui::Key::Num3 => 3,
        egui::Key::Num4 => 4,
        egui::Key::Num5 => 5,
        egui::Key::Num6 => 6,
        egui::Key::Num7 => 7,
        egui::Key::Num8 => 8,
        egui::Key::Num9 => 9,
        _ => return None,
    })
}

#[allow(clippy::too_many_arguments)]
fn draw_row(
    painter: &egui::Painter,
    rect: egui::Rect,
    row: &Row,
    app: &App,
    is_cursor: bool,
    is_loaded: bool,
    hover_drop: bool,
    hovered: bool,
) {
    let tree_focused = app.focus == Focus::Tree;
    if hover_drop {
        painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(40, 90, 50));
    } else if is_loaded {
        painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(40, 55, 80));
    } else if hovered {
        painter.rect_filled(rect, 0.0, egui::Color32::from_gray(45));
    }
    if is_cursor {
        let c = if tree_focused {
            egui::Color32::from_rgb(120, 200, 255)
        } else {
            egui::Color32::from_gray(120)
        };
        painter.rect_stroke(
            rect.shrink(0.5),
            0.0,
            egui::Stroke::new(1.0, c),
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
            let caret = if *expanded { "v" } else { ">" };
            let mut color = egui::Color32::from_gray(220);
            if *other_fs {
                color = egui::Color32::from_gray(130);
            }
            painter.text(
                egui::pos2(x, rect.center().y),
                egui::Align2::LEFT_CENTER,
                caret,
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
            painter.text(
                egui::pos2(x + CARET_W, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                font.clone(),
                color,
            );
            if app.counts_on && !*other_fs {
                let txt = match app.counts.get(&row.path) {
                    Some(Ok(c)) => format!("{}", c.images),
                    Some(Err(_)) => "!".to_string(),
                    None => "..".to_string(),
                };
                painter.text(
                    egui::pos2(rect.right() - 6.0, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    txt,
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
                egui::Color32::from_rgb(200, 90, 90),
            );
        }
    }
}

fn draw_cell(painter: &egui::Painter, cell: egui::Rect, name: &str, marked: bool, cursor: bool) {
    let inner = cell.shrink(6.0);
    painter.rect_filled(inner, 4.0, egui::Color32::from_gray(50));
    let short: String = name.chars().take(14).collect();
    painter.text(
        inner.center(),
        egui::Align2::CENTER_CENTER,
        short,
        egui::FontId::proportional(11.0),
        egui::Color32::from_gray(200),
    );
    if marked {
        painter.rect_stroke(
            inner,
            4.0,
            egui::Stroke::new(2.0, egui::Color32::from_rgb(230, 170, 60)),
            egui::StrokeKind::Inside,
        );
    }
    if cursor {
        painter.rect_stroke(
            inner.expand(2.0),
            4.0,
            egui::Stroke::new(2.0, egui::Color32::from_rgb(120, 200, 255)),
            egui::StrokeKind::Outside,
        );
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let t0 = Instant::now();
        let ctx = ui.ctx().clone();

        // ----- window close: a ONE-FRAME flag; cancel it now, decide in the dialog -----
        if ctx.input(|i| i.viewport().close_requested()) && !self.quit_confirmed {
            if self.targets_dirty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.request_quit(&ctx);
            } else {
                self.quit_confirmed = true;
            }
        }

        // Nothing but the new-folder prompt may hold egui's widget focus: a stray focus would swallow
        // Tab/arrows/Esc via egui's own traversal. Log it - it is a finding either way.
        if self.prompt.is_none() {
            if let Some(id) = ctx.memory(|m| m.focused()) {
                eprintln!("STRAY-FOCUS {id:?} - surrendered");
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        }

        self.handle_keys(&ctx);

        // pointer trace while a button is down (dnd debugging; the log is the assertion medium)
        let ptr = ctx.input(|i| {
            i.pointer.any_down().then(|| {
                (
                    i.pointer.latest_pos(),
                    i.pointer.press_origin(),
                    i.pointer.is_decidedly_dragging(),
                )
            })
        });
        if let Some((pos, origin, dragging)) = ptr {
            eprintln!("PTR down pos={pos:?} origin={origin:?} decidedly_dragging={dragging}");
        }

        // ----- focus by click location (explicit, never "last egui focus") -----
        let pressed_at = ctx.input(|i| {
            if i.pointer.primary_pressed() {
                i.pointer.interact_pos()
            } else {
                None
            }
        });

        // ----- layout: side panel INSIDE the fork's root Ui, then the central content -----
        if self.panel_open {
            let inner = egui::Panel::left(egui::Id::new("tree_panel"))
                .resizable(true)
                .default_size(300.0)
                .min_size(160.0)
                .frame(egui::Frame::NONE.inner_margin(egui::Margin::same(4)))
                .show(ui, |ui| self.tree_panel(ui, &ctx));
            if pressed_at.is_some_and(|p| inner.response.rect.contains(p)) {
                self.focus = Focus::Tree;
            }
        }
        let inner = egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::same(4)))
            .show(ui, |ui| self.content_panel(ui, &ctx));
        if pressed_at.is_some_and(|p| inner.response.rect.contains(p)) {
            self.focus = Focus::Content;
        }

        self.drag_ghost(&ctx);
        self.show_prompt(&ctx);
        self.show_exit_dialog(&ctx);
        self.menu_open = egui::Popup::is_any_open(&ctx);

        // ----- DIAG once per second (only emitted while frames are actually being produced) -----
        let paint_ms = t0.elapsed().as_secs_f64() * 1000.0;
        self.paint_ms_acc += paint_ms;
        self.frames += 1;
        let since = self.last_diag.elapsed();
        if since >= Duration::from_secs(1) {
            let (done, queued) = self.counts.stats();
            eprintln!(
                "DIAG fps={:.0} rows={} vis={} expanded={} dirs_cached={} counts_done={} counts_queued={} flatten_ms={:.3} paint_ms={:.3} focus={:?} panel={} menu={} modal={}",
                self.frames as f64 / since.as_secs_f64(),
                self.rows.len(),
                self.last_tree_range.len(),
                self.tree.expanded.len(),
                self.tree.children.len(),
                done,
                queued,
                self.last_flatten_ms,
                self.paint_ms_acc / self.frames as f64,
                self.focus,
                if self.panel_open { "open" } else { "closed" },
                self.menu_open as u8,
                (self.exit_dialog || self.prompt.is_some()) as u8,
            );
            self.frames = 0;
            self.paint_ms_acc = 0.0;
            self.last_diag = Instant::now();
        }

        // ----- bench-flatten: toggle one node per frame so flatten runs every frame -----
        if let Bench::Flatten(n) = self.bench {
            if self.quit_confirmed {
                return; // printed already; the Close takes one more frame
            }
            if self.bench_toggle.is_none() {
                // expand the start dir (the wide one) and pick its first child as the toggle victim
                let start = self.content.dir.clone();
                if self.tree.expand(&start) {
                    eprintln!("READDIR {}", start.display());
                }
                self.rebuild_rows();
                let victim = self
                    .rows
                    .iter()
                    .find(|r| r.depth > 0 && r.path.parent() == Some(start.as_path()))
                    .map(|r| r.path.clone());
                self.bench_toggle = Some(victim.unwrap_or(start));
            } else {
                let v = self.bench_toggle.clone().unwrap();
                if self.tree.is_expanded(&v) {
                    self.tree.collapse(&v);
                } else {
                    self.tree.expand(&v);
                }
                self.rebuild_rows();
                self.bench_flatten.push(self.last_flatten_ms);
                self.bench_paint.push(paint_ms);
                self.bench_frames += 1;
            }
            if self.bench_frames >= n {
                let stat = |v: &[f64]| {
                    let mean = v.iter().sum::<f64>() / v.len().max(1) as f64;
                    let min = v.iter().cloned().fold(f64::INFINITY, f64::min);
                    let max = v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                    format!("{mean:.3}/{min:.3}/{max:.3}")
                };
                let line = format!(
                    "BENCH flatten frames={} flatten_ms(mean/min/max)={} paint_ms(mean/min/max)={} rows={} vis={}",
                    self.bench_frames,
                    stat(&self.bench_flatten),
                    stat(&self.bench_paint),
                    self.rows.len(),
                    self.last_tree_range.len()
                );
                println!("{line}");
                eprintln!("{line}");
                self.quit_now(&ctx);
            } else {
                ctx.request_repaint();
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------------------------------

fn usage() -> ! {
    eprintln!(
        "usage: blik-tree-spike [--start DIR] [--no-counts] [--hidden] [--closed]\n       [--bench-reveal] [--bench-expand DIR] [--bench-flatten N] [--bench-counts DIR]"
    );
    std::process::exit(2);
}

fn main() -> eframe::Result<()> {
    let mut start = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    let mut counts_on = true;
    let mut hidden = false;
    let mut panel_open = true;
    let mut bench = Bench::None;
    let mut bench_reveal = false;
    let mut bench_expand: Option<PathBuf> = None;
    let mut bench_counts: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--start" => start = PathBuf::from(args.next().unwrap_or_else(|| usage())),
            "--no-counts" => counts_on = false,
            "--hidden" => hidden = true,
            "--closed" => panel_open = false,
            "--bench-reveal" => bench_reveal = true,
            "--bench-expand" => {
                bench_expand = Some(PathBuf::from(args.next().unwrap_or_else(|| usage())))
            }
            "--bench-counts" => {
                bench_counts = Some(PathBuf::from(args.next().unwrap_or_else(|| usage())))
            }
            "--bench-flatten" => {
                bench = Bench::Flatten(
                    args.next()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or_else(|| usage()),
                )
            }
            _ => usage(),
        }
    }
    let start = std::fs::canonicalize(&start).unwrap_or(start);
    let any_bench =
        bench != Bench::None || bench_reveal || bench_expand.is_some() || bench_counts.is_some();
    if any_bench {
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(60));
            eprintln!("BENCH watchdog: timeout, forcing exit");
            std::process::exit(3);
        });
    }

    // ----- headless benches (pure IO / model; no window needed) -----
    if let Some(dir) = bench_expand {
        let mounts = tree::mount_points();
        let t = Instant::now();
        let ch = tree::read_children(&dir, &mounts);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let n = match ch {
            tree::Children::Loaded(v) => v.len(),
            tree::Children::Failed(e) => {
                eprintln!("expand failed: {e}");
                0
            }
        };
        println!("BENCH expand ms={ms:.2} subdirs={n} dir={}", dir.display());
        return Ok(());
    }
    if let Some(dir) = bench_counts {
        let mounts = tree::mount_points();
        let dirs: Vec<PathBuf> = match tree::read_children(&dir, &mounts) {
            tree::Children::Loaded(v) => v.into_iter().map(|n| n.path).collect(),
            tree::Children::Failed(e) => {
                eprintln!("bench-counts: {e}");
                std::process::exit(1)
            }
        };
        let total = dirs.len();
        let counter = counts::Counter::new(|| {}, COUNT_WORKERS);
        let t = Instant::now();
        counter.set_want(dirs);
        loop {
            let (done, _) = counter.stats();
            if done >= total {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let secs = t.elapsed().as_secs_f64();
        println!(
            "BENCH counts dirs={total} secs={secs:.3} dirs_per_s={:.0} workers={COUNT_WORKERS}",
            total as f64 / secs
        );
        return Ok(());
    }

    // ----- the tree: whole filesystem, lazily, revealed to the start dir -----
    let t = Instant::now();
    let mounts = tree::mount_points();
    let mut tree = Tree::new(PathBuf::from("/"), mounts);
    tree.show_hidden = hidden;
    let reads = tree.reveal(&start);
    let rows = tree.flatten();
    let depth = start.components().count();
    eprintln!(
        "open-to-reveal {:.2} ms depth={} readdirs={} rows={} mounts={} app_id=BlikTreeSpike",
        t.elapsed().as_secs_f64() * 1000.0,
        depth,
        reads,
        rows.len(),
        tree.mounts.len()
    );
    if bench_reveal {
        println!(
            "BENCH reveal ms={:.2} depth={depth} readdirs={reads} rows={}",
            t.elapsed().as_secs_f64() * 1000.0,
            rows.len()
        );
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1400.0, 900.0])
            .with_app_id("BlikTreeSpike")
            .with_title("blik s6 tree-panel spike"),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "blik s6 tree-panel spike",
        options,
        Box::new(move |cc| {
            Ok(Box::new(App::new(
                cc, tree, start, counts_on, panel_open, bench,
            )))
        }),
    )
}
