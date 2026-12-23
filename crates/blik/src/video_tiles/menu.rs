//! A menu on a tile (T-552, DESIGN 49, D-454): a controller opens it on the tile's socket with its lines in
//! a file, blik draws it with `list_box`'s list under a search line, and the pick goes back as the event
//! `NAME menu ID KEY`. One menu a window; while it is open it has the keyboard and the pointer.

use blik_core::tile_menu::Menu;
use eframe::egui;

use super::{Tile, To};
use crate::list_box::{self, Line};
use crate::{style, App};

/// The box's width on a tile with room for it.
const WIDTH: f32 = 360.0;
/// Around the list inside the box's frame, as `ListBox` has it.
const PAD: f32 = 6.0;
/// Under these heights the box leaves out its last line, then its title.
const FOR_BELOW: f32 = 230.0;
const FOR_TITLE: f32 = 180.0;

/// The open menu: whose, where, and what of it is on screen.
pub(crate) struct OpenMenu {
    /// Its tile's number (`Tile::n`, stable across reorders).
    pub(crate) n: usize,
    pub(crate) menu: Menu,
    /// Its ID is a button of the tile: the row stays, the box hangs under it.
    pub(crate) button: bool,
    /// That button as last drawn.
    pub(crate) anchor: Option<egui::Rect>,
    /// Apart from every other menu for egui, which keeps a box's size and scroll by its id.
    id: egui::Id,
    query: String,
    lines: Vec<Line>,
    /// A key or a letter moved the mark: the list scrolls to it.
    moved: bool,
    /// The box's height without its list, as last drawn.
    around: f32,
    said: String,
}

impl OpenMenu {
    #[cfg(feature = "ipc")]
    fn new(n: usize, menu: Menu, button: bool, nr: u64) -> OpenMenu {
        let mut m = OpenMenu {
            n,
            menu,
            button,
            anchor: None,
            id: egui::Id::unique(("blik-tile-menu", nr)),
            query: String::new(),
            lines: Vec::new(),
            moved: false,
            around: 0.0,
            said: String::new(),
        };
        m.fill();
        m
    }

    /// The list's lines as the search leaves them.
    fn fill(&mut self) {
        let line = |e: &blik_core::tile_menu::Entry| Line {
            name: e.text.clone(),
            right: e.note.clone(),
            off: e.is_heading(),
            ..Line::default()
        };
        self.lines = self.menu.lines().map(line).collect();
    }

    /// Its one event, to the tile's socket: the KEY picked, or an empty one and why.
    pub(super) fn answer(&self, tile: &Tile, key: Option<&str>, why: &str, verbose: bool) {
        #[cfg(feature = "ipc")]
        {
            let words = self.menu.answer(key.unwrap_or_default());
            tile.send(&blik_core::ipc::event_client_message(&words));
        }
        if verbose {
            let id = &self.menu.id;
            match key {
                Some(k) => println!("blik: tile {} menu {id} picked {k}", tile.n),
                None => println!("blik: tile {} menu {id} closed: {why}", tile.n),
            }
        }
    }

    /// The box inside `room`, `under` its button or in the middle. The KEY picked, and whether it closes.
    fn show(
        &mut self,
        ctx: &egui::Context,
        room: egui::Rect,
        p: &blik_core::config::Palette,
    ) -> (Option<String>, bool, egui::Rect) {
        use egui::Key as K;
        let hit = |k: K| ctx.input(|i| i.key_pressed(k));
        let (enter, esc) = (hit(K::Enter), hit(K::Escape));
        let top = self.anchor.map(|a| a.max.y + style::STEP);
        let high = room.max.y - top.unwrap_or(room.min.y);
        let list_most = (high - self.around)
            .min(ctx.content_rect().height() * 0.6)
            .max(list_box::LINE_H);
        // as high as the whole list wants, whatever the search leaves of it: the box stays still
        let list_h = list_most.min(self.menu.whole() as f32 * list_box::LINE_H);
        let page = ((list_h / list_box::LINE_H) as isize - 1).max(1);
        for (key, by) in [
            (K::ArrowDown, 1),
            (K::ArrowUp, -1),
            (K::PageDown, page),
            (K::PageUp, -page),
        ] {
            if hit(key) {
                self.menu.step(by);
                self.moved = true;
            }
        }
        let size = egui::AreaState::load(ctx, self.id).and_then(|s| s.size);
        let size = size.unwrap_or_default();
        let at = match (self.anchor, top) {
            (Some(a), Some(top)) => egui::pos2(a.min.x, top),
            _ => room.center() - size / 2.0,
        };
        let most = (room.max - size).max(room.min);
        let mut clicked = None;
        let at = at.clamp(room.min, most);
        let shown = style::modal_list(ctx, self.id, at, PAD, |ui, margins| {
            let wide = (room.width().min(WIDTH) - margins.x).max(1.0);
            ui.set_width(wide);
            ui.style_mut().spacing.scroll = egui::style::ScrollStyle::thin();
            let whole = ui.next_widget_position().y;
            if high >= FOR_TITLE {
                let title = egui::RichText::new(&self.menu.title).size(style::TITLE);
                let title = title.color(style::text(p));
                ui.add(egui::Label::new(title).truncate());
            }
            let find = egui::TextEdit::singleline(&mut self.query)
                .hint_text("type to search")
                .desired_width(f32::INFINITY)
                .show(ui)
                .response;
            if !find.has_focus() {
                find.request_focus();
            }
            if find.changed() {
                self.menu.find(&self.query);
                self.fill();
                self.moved = true;
            }
            ui.add_space(style::STEP);
            let from = ui.next_widget_position().y;
            let mark = self.menu.marked();
            let on = mark.unwrap_or(usize::MAX);
            let space = ui.spacing().item_spacing.y;
            // the heading over the first entry comes back with it
            let to = if self.menu.at_first() { 0 } else { on };
            let to = std::mem::take(&mut self.moved).then_some(to);
            let listed = list_box::list(ui, &self.lines, on, None, to, list_h, p);
            clicked = listed.clicked;
            ui.spacing_mut().item_spacing.y = space;
            let used = ui.next_widget_position().y - from;
            ui.add_space((list_h + space - used).max(0.0));
            if high >= FOR_BELOW {
                let (some, all) = self.menu.count();
                let words = format!("{some} of {all}   Enter or a click picks, Esc closes");
                let words = egui::RichText::new(words).size(style::SUB);
                ui.add(egui::Label::new(words).truncate());
            }
            let box_h = ui.min_rect().max.y - whole + margins.y;
            (
                box_h - list_h,
                mark.and_then(|k| listed.rects.get(k).copied()),
            )
        });
        let (around, mark) = shown.inner;
        if (around - self.around).abs() > 0.5 {
            // the list's height follows from it: once more in this frame, before anything is seen
            self.around = around;
            ctx.request_discard("a tile menu's first size");
        }
        let rect = shown.response.rect;
        self.say(ctx, rect, mark);
        let picked = clicked.or_else(|| enter.then(|| self.menu.marked()).flatten());
        let key = picked.and_then(|at| self.menu.key(at)).map(str::to_string);
        (key, esc || shown.backdrop_response.clicked(), rect)
    }

    /// The line for `--verbose`, made when it changes: the box, how many entries show, the marked KEY and
    /// its line.
    fn say(&mut self, ctx: &egui::Context, rect: egui::Rect, mark: Option<egui::Rect>) {
        let ppp = ctx.pixels_per_point();
        let px = |r: egui::Rect| {
            let [x, y, w, h] = [r.min.x, r.min.y, r.width(), r.height()].map(|v| (v * ppp).round());
            format!("{x},{y},{w},{h}")
        };
        let (some, all) = self.menu.count();
        let key = self.menu.marked().and_then(|at| self.menu.key(at));
        self.said = format!(
            "blik: tile {} menu {} at {}, {some} of {all}, on {} at {}",
            self.n,
            self.menu.id,
            px(rect),
            key.unwrap_or("none"),
            mark.map_or("none".to_string(), px),
        );
    }
}

impl App {
    /// A menu is up on a tile of this window.
    pub(crate) fn tile_menu_open(&self) -> bool {
        self.video_tiles.as_ref().is_some_and(|t| t.menu.is_some())
    }

    /// `["blik", "menu_open", ID, TITLE, FILE]` on a tile's socket: FILE is read now, the menu is on
    /// screen in the next frame. A view tile's view hands it to its window.
    #[cfg(feature = "ipc")]
    pub(crate) fn menu_open(
        &mut self,
        target: crate::ipc::Target,
        id: &str,
        title: &str,
        path: &str,
        ctx: &egui::Context,
    ) -> Result<serde_json::Value, String> {
        use crate::ipc::Target;
        let n = match (target, self.host) {
            (Target::Tile(n), _) => Ok(Some(n)),
            (Target::Window, crate::Host::Tile(_)) => Ok(None),
            (Target::Window, crate::Host::Window) => {
                Err("send it to a tile's socket, not the window's".to_string())
            }
        };
        let r = n.and_then(|n| Ok((n, read(id, title, path)?)));
        match r {
            Ok((n, menu)) => {
                match n {
                    Some(n) => self.menu_put(n, menu, ctx),
                    None => self.menus_asked.push(menu),
                }
                ctx.request_repaint();
                Ok(serde_json::Value::Null)
            }
            Err(reason) => {
                let reason = format!("menu_open: {reason}");
                if self.verbose {
                    eprintln!("blik: {reason}");
                }
                Err(format!("{}: {reason}", blik_core::ipc::ERR_PARAM))
            }
        }
    }

    /// Tile `n`'s menu, in place of the one that is open: that one ends without a pick.
    #[cfg(feature = "ipc")]
    pub(crate) fn menu_put(&mut self, n: usize, menu: Menu, ctx: &egui::Context) {
        let old = self.video_tiles.as_mut().and_then(|t| t.menu.take());
        if let Some(old) = old {
            self.menu_end(&old, None, "another menu");
        }
        let at = |t: &super::Tiles| t.tiles.iter().position(|x| x.n == n);
        let Some(i) = self.video_tiles.as_ref().and_then(at) else {
            return;
        };
        let button = self.tile_ctls(i).iter().any(|c| c.id == menu.id);
        if let Some((answers, _)) = self.answers_to(&To::Tile(i)) {
            answers.stop(&menu.id);
        }
        if let Some(t) = self.video_tiles.as_mut() {
            t.more = None;
            t.menu = Some(OpenMenu::new(n, menu, button, ctx.cumulative_pass_nr()));
        }
        ctx.request_repaint();
    }

    /// The menu ends: its event, and the ring of its button when that one is slow and a line was picked.
    fn menu_end(&mut self, m: &OpenMenu, key: Option<&str>, why: &str) {
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_ref() else {
            return;
        };
        let Some(i) = t.tiles.iter().position(|x| x.n == m.n) else {
            return;
        };
        m.answer(&t.tiles[i], key, why, verbose);
        let ctls = self.tile_ctls(i);
        let slow = ctls.iter().find(|c| c.id == m.menu.id).and_then(|c| c.slow);
        if let (Some(_), Some(wait)) = (key, slow) {
            if let Some((answers, place)) = self.answers_to(&To::Tile(i)) {
                answers.start(&m.menu.id, wait, std::time::Instant::now());
                if verbose {
                    println!("blik: {place} ring {} start", m.menu.id);
                }
            }
        }
    }

    /// The open menu's frame, over everything the tiles drew; `rect` is the tiles' area.
    pub(super) fn tile_menu(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        let Some(mut m) = t.menu.take() else {
            return;
        };
        let i = t.tiles.iter().position(|x| x.n == m.n);
        let views_ask = |t: &super::Tiles| {
            let asks = |x: &Tile| x.view.as_ref().is_some_and(|v| v.owns_keys());
            t.tiles.iter().any(asks)
        };
        let Some(r) = i.and_then(|i| t.shown(i, rect)) else {
            return self.menu_end(&m, None, "its tile is not on screen");
        };
        // with the menu taken out these are the others that own the keys
        if views_ask(t) || self.owns_keys() {
            return self.menu_end(&m, None, "something else has the keyboard");
        }
        let before = std::mem::take(&mut m.said);
        let (key, closes, _) = m.show(ctx, r.shrink(style::STEP), &self.palette);
        if self.verbose && m.said != before && !ctx.will_discard() {
            println!("{}", m.said);
        }
        if key.is_some() || closes {
            self.menu_end(&m, key.as_deref(), "Esc or a click beside it");
            ctx.request_repaint();
        } else if let Some(t) = self.video_tiles.as_mut() {
            t.menu = Some(m);
        }
    }
}

/// FILE's menu: a plain file, no larger than its lines can be.
#[cfg(feature = "ipc")]
fn read(id: &str, title: &str, path: &str) -> Result<Menu, String> {
    let of_file = |e: std::io::Error| format!("{path}: {e}");
    let meta = std::fs::metadata(path).map_err(of_file)?;
    if !meta.is_file() {
        return Err(format!("{path}: not a file"));
    }
    if meta.len() > blik_core::tile_menu::FILE_MOST {
        return Err(format!("{path}: larger than a menu can be"));
    }
    Menu::parse(id, title, &std::fs::read_to_string(path).map_err(of_file)?)
}
