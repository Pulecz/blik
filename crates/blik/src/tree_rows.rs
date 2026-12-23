//! What the folder tree's panel draws (T-515, D-420, DESIGN 46.1): the open folder's name and count at the
//! top, the rows, and under `[tree] start = "folder"` the way up instead and the targets at the bottom.
//!
//! - Rows are virtualized with `ScrollArea::show_rows` and `item_spacing.y = 0` (else the hit-test rects
//!   drift one spacing per row); each row is a stable, NON-focusable `ui.interact` id keyed by its place and
//!   path (egui's own Tab traversal would otherwise contest the app's Tab).
//! - Interactions are RECORDED while painting (which only borrows `App` immutably through the rows) and applied
//!   after it, like the grid's click handling.
//! - An arrow stands only where a branch can open, a number only where there is one.
//! - `--verbose`: `blik: tree head A | B`, then one `blik: tree row at X,Y,W,H: ...` a row, said again when a
//!   row or its place changes; tests click there.

use std::ops::Range;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;

use blik_core::places::Kind;
use blik_core::tree::Start;
use blik_core::{ItemId, Row, RowKind};

use crate::chrome::paint_icon;
use crate::tree::{last_name, DragPayload, Focus};
use crate::{color, style, App};

/// Hovering a collapsed folder with a drag for this long expands it (spring-load), so a drop can reach a
/// folder that is not yet visible. One `request_repaint_after`, never a per-frame poll.
const SPRING_MS: u64 = 700;

/// A row's height, in points.
const ROW_H: f32 = 24.0;
/// Indent per tree depth.
const INDENT: f32 = 14.0;
/// The arrow with the gap after it: a click there opens the branch instead of loading the folder.
const ARROW_W: f32 = 20.0;
/// An icon with the gap after it.
const ICON_W: f32 = 21.0;
const ICON: f32 = 15.0;
/// The space left and right in a row.
const SIDE: f32 = 6.0;
/// The header with the open folder, and the one line of the way up. A fixed height: it must never wrap, or
/// every row below shifts (spike gotcha 9).
const HEAD_H: f32 = 44.0;
const WAY_H: f32 = 32.0;
/// A target's number: its plate's height and its least width.
const PLATE: f32 = 16.0;

/// Scroll by bar + wheel only: egui's default drag-scroll is `OnTouch`; pinned to Never so a touch screen
/// can never turn a future dnd source drag into a kinetic scroll.
const SCROLL_NO_DRAG: egui::containers::scroll_area::ScrollSource =
    egui::containers::scroll_area::ScrollSource {
        scroll_bar: true,
        drag: egui::containers::scroll_area::DragScroll::Never,
        mouse_wheel: true,
    };

/// What a mouse interaction on a row asks for; applied after the paint pass.
enum RowAction {
    Cursor(String),
    /// Load a folder (the bool = with its subfolders).
    Load(PathBuf, bool),
    Toggle(Row),
    /// The way up (`[tree] start = "folder"`).
    Up,
    SetTarget(u8, PathBuf),
    /// A new folder in this one, its row in that place.
    NewFolder(PathBuf, usize),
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

/// What a row shows beside its name.
struct Look {
    /// Whether its branch is open; `None` when nothing could open.
    arrow: Option<bool>,
    icon: Option<&'static str>,
    /// The targets this folder is, their digits.
    digits: String,
    /// At the right end: the pictures in it, or below it.
    count: String,
}

/// What one frame gathers while it only reads `App`.
#[derive(Default)]
struct Frame {
    actions: Vec<RowAction>,
    /// The rows whose name was cut: the whole name and where the cut one is (T-308).
    cut: Vec<(String, egui::Pos2)>,
    /// `--verbose`: what is drawn.
    said: Vec<String>,
}

/// The digits `dir` is a target of.
fn digits_of(targets: &[Option<PathBuf>; 9], dir: &Path) -> String {
    let held = (1..)
        .zip(targets)
        .filter(|(_, t)| t.as_deref() == Some(dir));
    let digits: Vec<String> = held.map(|(n, _): (u8, _)| n.to_string()).collect();
    digits.join(" ")
}

/// The last two parts of a path, as words.
fn two_parts(p: &Path) -> String {
    let parts: Vec<String> = p
        .components()
        .filter(|c| matches!(c, Component::Normal(_)))
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    match parts.len() {
        0 if cfg!(windows) => p.display().to_string(),
        0 => "/".to_string(),
        n => parts[n.saturating_sub(2)..].join(" / "),
    }
}

/// The header's second line: how many pictures the list has and where the folder lies.
fn count_words(shown: usize, hidden: usize, whole: bool, below: bool, parent: &str) -> String {
    let all = shown + hidden;
    let pictures = format!("{all} picture{}", if all == 1 { "" } else { "s" });
    let count = match hidden {
        0 => pictures,
        _ => format!("{shown} of {pictures}"),
    };
    match (whole, below) {
        (false, _) => format!("{count} opened"),
        (true, true) => format!("{count} here and in its folders"),
        (true, false) if parent.is_empty() => count,
        (true, false) => format!("{count} in {parent}"),
    }
}

/// The scroll offset that shows row `i` of `rows` at 40 % of a view `view_h` tall, never past the list's
/// end (T-319): egui clamps an offset past the end only on the next frame, so a short tree drew its first
/// frame scrolled too far and then jumped (255 px on testpc's 39 rows).
fn reveal_offset(i: usize, rows: usize, view_h: f32) -> f32 {
    let (i, rows) = (i as f32, rows as f32);
    let end = (rows * ROW_H - view_h).max(0.0);
    (i * ROW_H - view_h * 0.4).clamp(0.0, end)
}

/// Paint the panel for this frame and apply what the mouse asked for.
pub(crate) fn draw(app: &mut App, ui: &mut egui::Ui, ctx: &egui::Context) {
    app.tree.fresh_rows();
    let icons = app.load_icons(ctx);
    let rows = std::mem::take(&mut app.tree.rows);
    let pending = app.tree.pending_scroll.take();
    let last_range = app.tree.last_range.clone();
    let mut painted_range = 0..0;
    let mut f = Frame::default();
    let folder = app.tree.model.start() == Start::Folder;
    let below = if folder { target_rows(app) } else { Vec::new() };
    {
        let this: &App = app;
        ui.spacing_mut().item_spacing.y = 0.0;
        head(this, ui, folder, icons, &mut f);
        let below_h = match below.len() {
            0 => 0.0,
            n => n as f32 * ROW_H + SIDE,
        };
        let view_h = (ui.available_height() - below_h).max(ROW_H);
        let mut area = egui::ScrollArea::vertical()
            .id_salt("tree_rows")
            .auto_shrink(false)
            .max_height(view_h)
            .scroll_source(SCROLL_NO_DRAG);
        // One-shot scroll when the wanted row was not painted last frame; a wanted row that WAS painted
        // scrolls in place below (no jump for a one-row move at the edge).
        if let Some(i) = pending {
            if !last_range.contains(&i) {
                area = area.vertical_scroll_offset(reveal_offset(i, rows.len(), view_h));
            }
        }
        area.show_rows(ui, ROW_H, rows.len(), |ui, range| {
            painted_range = range.clone();
            let w = ui.available_width();
            for i in range {
                let row = &rows[i];
                let (rect, _) = ui.allocate_exact_size(egui::vec2(w, ROW_H), egui::Sense::empty());
                if pending == Some(i) && last_range.contains(&i) {
                    ui.scroll_to_rect_animation(rect, None, egui::style::ScrollAnimation::none());
                }
                // the other places begin: a line between them and the one that is open
                if i > 0 && row.top.is_some() && rows[i - 1].place == rows[0].place {
                    hairline(ui, rect, rect.top() + 0.5);
                }
                let id = egui::Id::unique(&row.key);
                row_ui(this, ui, rect, row, id, icons, true, &mut f);
            }
        });
        for (k, row) in below.iter().enumerate() {
            if k == 0 {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), SIDE),
                    egui::Sense::empty(),
                );
                hairline(ui, rect, rect.top() + 0.5);
            }
            let size = egui::vec2(ui.available_width(), ROW_H);
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::empty());
            let id = egui::Id::unique(("tree_target", k));
            row_ui(this, ui, rect, row, id, icons, false, &mut f);
        }
    }
    app.tree.rows = rows;
    app.tree.last_range = painted_range.clone();
    say(app, ctx, f.cut, f.said);
    want_counts(app, painted_range, &below);
    apply(app, ctx, f.actions);
}

/// The set targets as rows of their own: under `folder` their folders are seldom beside the open one.
fn target_rows(app: &App) -> Vec<Row> {
    let row = |(n, dir): (usize, &PathBuf)| Row {
        key: format!("target\u{0}{n}"),
        path: dir.clone(),
        name: last_name(dir),
        depth: 0,
        kind: RowKind::Dir {
            symlink: false,
            other_fs: app.tree.model.mounts().contains(dir),
            expanded: false,
        },
        place: 0,
        top: None,
    };
    let set = app.targets.iter().enumerate();
    set.filter_map(|(n, t)| Some(row((n + 1, t.as_ref()?))))
        .collect()
}

fn hairline(ui: &egui::Ui, rect: egui::Rect, y: f32) {
    ui.painter().hline(
        rect.shrink2(egui::vec2(SIDE, 0.0)).x_range(),
        y,
        ui.visuals().widgets.noninteractive.bg_stroke,
    );
}

/// The open folder, or under `folder` the way up.
fn head(this: &App, ui: &mut egui::Ui, folder: bool, icons: bool, f: &mut Frame) {
    let p = &this.palette;
    let h = if folder { WAY_H } else { HEAD_H };
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), h + SIDE),
        egui::Sense::empty(),
    );
    let line = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), h));
    hairline(ui, rect, line.bottom() + 0.5);
    let ink = if this.tree.focused() {
        color(p.accent)
    } else {
        style::text(p)
    };
    let title = style::prop(style::TITLE);
    let left = line.left() + SIDE;
    let right = line.right() - SIDE;
    if folder {
        let at = this.tree.model.at();
        let up = at.parent().is_some();
        let resp = ui
            .interact(line, egui::Id::unique("tree_way_up"), egui::Sense::click())
            .on_hover_text(at.display().to_string());
        if up && resp.hovered() {
            let states = p.states(p.panel_background);
            ui.painter().rect_filled(line, 0.0, color(states.hover));
        }
        let mut x = left;
        if up {
            let c = egui::pos2(x + ICON / 2.0, line.center().y);
            paint_icon(
                ui.painter(),
                c,
                "arrow-left",
                "<",
                ICON,
                style::dim_text(p),
                icons,
            );
            x += ICON_W;
        }
        name_in(ui.painter(), line, x, right, &two_parts(at), &title, ink);
        if up && resp.clicked() {
            f.actions.push(RowAction::Up);
        }
        if this.tree.verbose {
            let at_px = px(ui.ctx(), line);
            f.said
                .push(format!("tree head {} | at {at_px}", two_parts(at)));
        }
        return;
    }
    let name = last_name(&this.cur_dir);
    let parent = this.cur_dir.parent().map(two_parts).unwrap_or_default();
    let words = count_words(
        this.playlist.len(),
        this.list_filter.hidden(),
        this.folder_list == Some(this.playlist.generation()),
        this.cur_recursive,
        &parent,
    );
    let first = line.with_max_y(line.top() + 27.0);
    name_in(ui.painter(), first, left, right, &name, &title, ink);
    let second = line.with_min_y(line.top() + 23.0);
    let small = style::prop(style::SUB);
    let dim = style::dim_text(p);
    name_in(ui.painter(), second, left, right, &words, &small, dim);
    if this.tree.verbose {
        f.said.push(format!("tree head {name} | {words}"));
    }
}

/// A rectangle in the window's pixels, as the suites click it.
pub(crate) fn px(ctx: &egui::Context, r: egui::Rect) -> String {
    let k = ctx.pixels_per_point();
    let n = |v: f32| (v * k).round() as i64;
    let (w, h) = (n(r.width()), n(r.height()));
    format!("{},{},{w},{h}", n(r.left()), n(r.top()))
}

fn look_of(this: &App, row: &Row, listed: bool) -> Look {
    let model = &this.tree.model;
    let count = (this.tree.counts_on && !row.other_fs())
        .then(|| this.tree.counts.get(&row.path))
        .flatten();
    let opens = model.has_folders(&row.path).unwrap_or(match &count {
        Some(Ok(c)) => c.may_open(model.show_hidden),
        _ => true,
    });
    let icon = match row.top {
        Some(Kind::Home) => Some("house"),
        Some(Kind::Pictures) => Some("image"),
        Some(Kind::Disk) => Some("hard-drive"),
        Some(Kind::Computer) => Some("folder"),
        None if row.other_fs() => Some("hard-drive"),
        None => (listed && model.start() == Start::Folder).then_some("folder"),
    };
    Look {
        arrow: (listed && opens).then_some(row.expanded()),
        icon,
        digits: digits_of(&this.targets, &row.path),
        count: match count {
            Some(Ok(c)) if c.images > 0 => c.images.to_string(),
            Some(Ok(c)) if !row.expanded() => match c.below {
                Some(n) if n > 0 && this.tree.count_below => format!("{n} below"),
                _ => String::new(),
            },
            Some(Err(_)) => "!".to_string(),
            _ => String::new(),
        },
    }
}

/// One row: painted, its clicks and its drops recorded. `listed` is false for a target at the bottom.
#[allow(clippy::too_many_arguments)]
fn row_ui(
    this: &App,
    ui: &mut egui::Ui,
    rect: egui::Rect,
    row: &Row,
    id: egui::Id,
    icons: bool,
    listed: bool,
    f: &mut Frame,
) {
    let resp = ui.interact(rect, id, egui::Sense::CLICK | egui::Sense::DRAG);
    // `hovered()` is false during a drag: the payload hover is the drop-highlight test.
    let hover_drop = row.is_dir() && resp.dnd_hover_payload::<DragPayload>().is_some();
    let look = look_of(this, row, listed);
    ground(this, ui.painter(), rect, row, hover_drop, resp.hovered());
    let cut = paint(this, ui.painter(), rect, row, &look, icons, listed);
    if this.tree.verbose {
        let arrow = match look.arrow {
            Some(true) => "open",
            Some(false) => "closed",
            None => "none",
        };
        f.said.push(format!(
            "tree row at {}: depth={} arrow={arrow} icon={} target={} count={} name={}",
            px(ui.ctx(), rect),
            row.depth,
            look.icon.unwrap_or(""),
            look.digits.replace(' ', "+"),
            look.count.replace(' ', "-"),
            row.name
        ));
    }
    // T-308: a cut name's whole name on hover
    let resp = match cut {
        Some((whole, at)) => {
            f.cut.push((whole.clone(), at));
            resp.on_hover_ui(|ui| {
                ui.label(&whole);
                f.actions.push(RowAction::Tooltip(whole.clone()));
            })
        }
        None => resp,
    };
    if !row.is_dir() {
        if resp.clicked() || resp.secondary_clicked() {
            f.actions.push(RowAction::Cursor(row.key.clone()));
        }
        return;
    }
    let arrow_to = rect.left() + SIDE + row.depth as f32 * INDENT + ARROW_W;
    let on_arrow = |p: egui::Pos2| look.arrow.is_some() && p.x < arrow_to;
    if resp.double_clicked() {
        if listed {
            f.actions.push(RowAction::Toggle(row.clone()));
        }
    } else if resp.clicked() {
        if listed {
            f.actions.push(RowAction::Cursor(row.key.clone()));
        }
        f.actions
            .push(match resp.interact_pointer_pos().is_some_and(on_arrow) {
                true => RowAction::Toggle(row.clone()),
                false => RowAction::Load(row.path.clone(), false),
            });
    }
    if resp.secondary_clicked() && listed {
        f.actions.push(RowAction::Cursor(row.key.clone()));
    }
    // The menu closure runs only while the menu is open; it records like the clicks do.
    resp.context_menu(|ui| {
        use crate::context_menu::TreePick as P;
        let branch = (listed && look.arrow.is_some()).then_some(row.expanded());
        let Some(pick) = this.tree_menu_rows(ui, &row.path, branch) else {
            return;
        };
        let path = row.path.clone();
        f.actions.push(match pick {
            P::Open => RowAction::Load(path, false),
            P::OpenAll => RowAction::Load(path, true),
            P::Toggle => RowAction::Toggle(row.clone()),
            P::Target(n) => RowAction::SetTarget(n, path),
            P::NewFolder => RowAction::NewFolder(path, row.place),
        });
    });
    // under `folder` the rows under the pointer would become others in the middle of the drag
    if hover_drop && this.tree.model.start() != Start::Folder {
        f.actions.push(RowAction::SpringHover(row.key.clone()));
    }
    // `dnd_release_payload` CONSUMES the payload: the first row that takes it wins.
    if let Some(payload) = resp.dnd_release_payload::<DragPayload>() {
        f.actions.push(RowAction::Drop {
            dir: row.path.clone(),
            ids: payload.ids.clone(),
            copy: ui.input(|i| i.modifiers.shift),
        });
    }
}

/// A row's fill (the drop, the open folder, the pointer) and the cursor's frame.
fn ground(
    this: &App,
    painter: &egui::Painter,
    rect: egui::Rect,
    row: &Row,
    drop: bool,
    hovered: bool,
) {
    let states = this.palette.states(this.palette.panel_background);
    if drop {
        painter.rect_filled(rect, 0.0, style::TREE_DROP);
    } else if row.is_dir() && row.path == this.cur_dir {
        painter.rect_filled(rect, 0.0, color(states.selected));
    } else if hovered {
        painter.rect_filled(rect, 0.0, color(states.hover));
    }
    if this.tree.model.cursor.as_deref() == Some(row.key.as_str()) {
        let stroke = if this.tree.focused() {
            color(this.palette.accent)
        } else {
            color(this.palette.tree_cursor_idle)
        };
        painter.rect_stroke(
            rect.shrink(0.5),
            0.0,
            egui::Stroke::new(1.0, stroke),
            egui::StrokeKind::Inside,
        );
    }
}

/// Arrow, icon, name (+ ` ~` for a link), the target's number, the count at the right end; an unreadable row
/// in red. Without the icon font the arrow is `>` or `v` and a disk says ` [fs]`.
fn paint(
    this: &App,
    painter: &egui::Painter,
    rect: egui::Rect,
    row: &Row,
    look: &Look,
    icons: bool,
    listed: bool,
) -> Option<(String, egui::Pos2)> {
    let p = &this.palette;
    let mid = rect.center().y;
    let font = style::prop(style::BODY);
    let mut x = rect.left() + SIDE + row.depth as f32 * INDENT;
    let mut right = rect.right() - SIDE;
    let RowKind::Dir {
        symlink, other_fs, ..
    } = row.kind
    else {
        let ink = color(p.tree_unreadable);
        return name_in(painter, rect, x + ARROW_W, right, &row.name, &font, ink);
    };
    if let Some(open) = look.arrow {
        let (icon, word) = if open {
            ("caret-down", "v")
        } else {
            ("caret-right", ">")
        };
        let at = egui::pos2(x + 7.0, mid);
        paint_icon(painter, at, icon, word, 13.0, style::TREE_CARET, icons);
    }
    if listed {
        x += ARROW_W;
    }
    if let Some(icon) = look.icon {
        let ink = if other_fs {
            color(p.tree_other_fs)
        } else {
            style::TREE_CARET
        };
        let at = egui::pos2(x + ICON / 2.0, mid);
        if paint_icon(painter, at, icon, "", ICON, ink, icons) {
            x += ICON_W;
        }
    }
    let mut name = row.name.clone();
    if symlink {
        name.push_str(" ~");
    }
    if other_fs && !icons {
        name.push_str(" [fs]");
    }
    // from the right: the count, then the number, and the name ends before them (T-308)
    if !look.count.is_empty() {
        let at = egui::pos2(right, mid);
        let ink = style::faint_text(p);
        let small = style::prop(style::SUB);
        let align = egui::Align2::RIGHT_CENTER;
        right = painter.text(at, align, &look.count, small, ink).min.x - SIDE;
    }
    let plate = (!look.digits.is_empty()).then(|| {
        let ink = [p.panel_background, p.text]
            .into_iter()
            .max_by(|a, b| {
                let on = |c: &[u8; 3]| blik_core::config::contrast(*c, p.mark);
                on(a).total_cmp(&on(b))
            })
            .unwrap_or(p.text);
        painter.layout_no_wrap(look.digits.clone(), style::prop(style::SUB), color(ink))
    });
    let plate_w = plate
        .as_ref()
        .map_or(0.0, |g| (g.size().x + 8.0).max(PLATE));
    // a target at the bottom begins with its number, a folder ends with it
    let (from, to) = if listed {
        let room = if plate_w > 0.0 { plate_w + SIDE } else { 0.0 };
        (x, right - room)
    } else {
        (x + plate_w + SIDE, right)
    };
    let cut = name_in(painter, rect, from, to, &name, &font, style::TREE_ROW);
    if let Some(g) = plate {
        let name_w = painter
            .layout_no_wrap(name, font, egui::Color32::WHITE)
            .size()
            .x;
        let left = if listed {
            (from + name_w).min(to) + SIDE
        } else {
            x
        };
        let r = egui::Rect::from_min_size(
            egui::pos2(left, mid - PLATE / 2.0),
            egui::vec2(plate_w, PLATE),
        );
        painter.rect_filled(r, 4.0, color(p.mark));
        painter.galley(r.center() - g.size() / 2.0, g, egui::Color32::WHITE);
    }
    cut
}

/// A name from `left`, ending in `...` where it would pass `right` (T-308); returns the whole name and
/// where the cut one is drawn when it was cut.
fn name_in(
    painter: &egui::Painter,
    rect: egui::Rect,
    left: f32,
    right: f32,
    name: &str,
    font: &egui::FontId,
    ink: egui::Color32,
) -> Option<(String, egui::Pos2)> {
    let width_of = |s: &str| {
        painter
            .layout_no_wrap(s.to_owned(), font.clone(), ink)
            .size()
            .x
    };
    let shown = crate::fit::fit_end(name, (right - left).max(0.0), &width_of);
    let at = egui::pos2(left, rect.center().y);
    let drawn = painter.text(at, egui::Align2::LEFT_CENTER, &shown, font.clone(), ink);
    (shown != name).then(|| (name.to_string(), drawn.center()))
}

/// `--verbose`: the cut names (each again when it moves, T-319) and the rows, when anything in them changed.
fn say(app: &mut App, ctx: &egui::Context, cut: Vec<(String, egui::Pos2)>, said: Vec<String>) {
    if !app.tree.verbose {
        return;
    }
    let ppp = ctx.pixels_per_point();
    for (whole, at) in cut {
        let at = ((at.x * ppp).round() as i64, (at.y * ppp).round() as i64);
        if app.tree.cut_said.get(&whole) != Some(&at) {
            println!("blik: tree name cut: {whole} at {},{}", at.0, at.1);
            app.tree.cut_said.insert(whole, at);
        }
    }
    if app.tree.rows_said != said {
        for line in &said {
            println!("blik: {line}");
        }
        app.tree.rows_said = said;
    }
}

/// The folders on screen (never another file system) go to the counter, in view order; a no-op when unchanged.
fn want_counts(app: &mut App, painted: Range<usize>, below: &[Row]) {
    if !app.tree.counts_on {
        return;
    }
    let walk = app.tree.count_below;
    let want = app.tree.rows[painted]
        .iter()
        .chain(below)
        .filter(|r| r.is_dir() && !r.other_fs())
        .map(|r| (r.path.clone(), walk && !r.expanded()))
        .collect();
    app.tree.counts.set_want(want);
}

/// Apply the recorded actions (one repaint per action, never a spin).
fn apply(app: &mut App, ctx: &egui::Context, actions: Vec<RowAction>) {
    let mut repaint = false;
    for action in actions {
        repaint = true;
        match action {
            RowAction::Cursor(key) => {
                app.tree.model.cursor = Some(key);
                app.tree.focus = Focus::Tree;
            }
            RowAction::Load(dir, recursive) => app.open_folder(dir, recursive),
            RowAction::Toggle(row) => app.tree.toggle_row(&row),
            RowAction::Up => app.tree.up(),
            RowAction::SetTarget(n, dir) => app.set_target(n, dir),
            RowAction::NewFolder(parent, place) => app.tree.open_prompt(parent, place),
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
    app.tree.fresh_rows();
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
                let closed = |r: &&Row| r.key == key && r.is_dir() && !r.expanded();
                if let Some(row) = app.tree.rows.iter().find(closed).cloned() {
                    app.tree.toggle_row(&row);
                    if app.tree.verbose {
                        println!("blik: tree spring-expand {}", row.path.display());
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
pub(crate) fn draw_drag_ghost(ctx: &egui::Context) {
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
    let galley = painter.layout_no_wrap(text, style::prop(style::BODY), egui::Color32::WHITE);
    let rect = egui::Rect::from_min_size(anchor, galley.size() + egui::vec2(12.0, 6.0));
    painter.rect_filled(rect, 4.0, style::DRAG_PLATE);
    painter.galley(anchor + egui::vec2(6.0, 3.0), galley, egui::Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reveal_never_scrolls_past_the_lists_end() {
        // testpc's tree (T-319): 39 rows in a 670 px view, the loaded folder row 32; 40 % of the view above
        // it would be past the end
        let end = 39.0 * ROW_H - 670.0;
        assert!((reveal_offset(38, 39, 670.0) - end).abs() < 1e-3);
        // a long tree: the row at 40 % of the view
        assert!((reveal_offset(100, 400, 670.0) - (100.0 * ROW_H - 268.0)).abs() < 1e-3);
        // near the top, and a tree shorter than its view: no scroll
        assert!(reveal_offset(3, 400, 670.0).abs() < 1e-3);
        assert!(reveal_offset(10, 12, 670.0).abs() < 1e-3);
    }

    #[test]
    fn the_header_says_how_many_and_where() {
        let w = |s, h, whole, below| count_words(s, h, whole, below, "Pictures / 2026");
        assert_eq!(w(118, 0, true, false), "118 pictures in Pictures / 2026");
        assert_eq!(w(1, 0, true, false), "1 picture in Pictures / 2026");
        assert_eq!(
            w(40, 78, true, false),
            "40 of 118 pictures in Pictures / 2026"
        );
        assert_eq!(w(9, 0, true, true), "9 pictures here and in its folders");
        assert_eq!(w(5, 0, false, false), "5 pictures opened");
        assert_eq!(count_words(0, 0, true, false, ""), "0 pictures");
    }

    #[test]
    fn a_place_is_named_by_its_last_two_parts() {
        for (p, want) in [
            ("/", "/"),
            ("/home", "home"),
            ("/home/user", "home / user"),
            ("/home/user/Pictures", "user / Pictures"),
        ] {
            assert_eq!(two_parts(Path::new(p)), want);
        }
    }

    #[test]
    fn a_folder_says_every_digit_it_is_the_target_of() {
        let mut t: [Option<PathBuf>; 9] = std::array::from_fn(|_| None);
        t[0] = Some("/keep".into());
        t[2] = Some("/keep".into());
        t[3] = Some("/print".into());
        assert_eq!(digits_of(&t, Path::new("/keep")), "1 3");
        assert_eq!(digits_of(&t, Path::new("/print")), "4");
        assert_eq!(digits_of(&t, Path::new("/")), "");
    }
}
