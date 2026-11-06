//! Video tiles (T-161, D-226, DESIGN 25): several videos in one window, each tile its own mpv (a
//! libmpv core with its own render context and its own list), laid out by the collage's functions.
//! The focus, fill and close keys are blik's (`[keys.tiles]`); every other key goes to the focused
//! tile's mpv, and the mouse over a tile to that tile's.

use eframe::egui;

use blik_core::collage::{self, Dir, Layout};
use blik_core::compare::Pane;
use blik_core::config::TileSound;
use blik_core::{tiles, Command, KeyChord, Mode};

use crate::{color, video, video_path, App};

/// A tile's shape until mpv reports its video's (most videos are 16:9).
const UNKNOWN_ASPECT: f32 = 16.0 / 9.0;

/// Points between two tiles.
const GAP: f32 = collage::GAP;

/// The refusal on wgpu (videos play on the OpenGL renderer, D-179).
pub(crate) const NEED_GLOW: &str =
    "tiles play on the OpenGL renderer: set [perf] renderer = \"glow\" (and no --no-gpu)";

/// `[video] tiles`, `tiles_layout` and `tile_sound`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TilesCfg {
    pub(crate) count: usize,
    pub(crate) layout: Layout,
    pub(crate) sound: TileSound,
}

/// One tile: its core (made in the first frame, where eframe's OpenGL context is current), its list,
/// the texture its core draws into and where it sat last frame.
struct Tile {
    /// Its number in the open order (1, 2, ...), kept when others close: the verbose lines' name.
    n: usize,
    video: Option<video::Video>,
    files: Vec<String>,
    tex: Option<egui::TextureId>,
    rect: egui::Rect,
}

/// The tiles on screen.
pub(crate) struct Tiles {
    tiles: Vec<Tile>,
    focus: usize,
    /// The focused tile fills the window.
    filled: bool,
    /// Opened by shift+w over blik's list: the last close goes back there; `--tiles` quits instead.
    from_viewer: bool,
    started: bool,
    /// The last tile closed and blik is quitting (`--tiles`): nothing starts any more, not even the
    /// viewer's core on blik's list, which the tiles still cover until the window goes.
    quitting: bool,
    /// The tile the sound was last set for (`tile_sound = "focused"`); None = set it again.
    sound_for: Option<usize>,
    /// The tile a mouse button went down on: its release goes there too.
    pressed: Option<usize>,
    area: Option<egui::Rect>,
    printed: String,
}

fn to_pane(r: egui::Rect) -> Pane {
    Pane::new(r.min.x, r.min.y, r.width(), r.height())
}

fn to_rect(p: Pane) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(p.x, p.y), egui::vec2(p.w, p.h))
}

impl Tiles {
    fn focused(&self) -> Option<&Tile> {
        self.tiles.get(self.focus)
    }

    /// Where tile `i` shows now: the whole area when it fills the window, else its layout cell.
    fn shown(&self, i: usize, area: egui::Rect) -> Option<egui::Rect> {
        if self.filled {
            (i == self.focus).then_some(area)
        } else {
            self.tiles.get(i).map(|t| t.rect)
        }
    }

    /// The tile under `at` among those shown.
    fn hit(&self, at: egui::Pos2, area: egui::Rect) -> Option<usize> {
        (0..self.tiles.len()).find(|i| self.shown(*i, area).is_some_and(|r| r.contains(at)))
    }

    /// Close tile `i`'s core (inside a frame or `on_exit`: its renderer needs the OpenGL context).
    fn close(&mut self, i: usize, verbose: bool) {
        let mut t = self.tiles.remove(i);
        if let Some(v) = t.video.as_mut() {
            v.close();
        }
        if verbose {
            println!("blik: tile {} closed", t.n);
        }
        if i < self.focus || self.focus >= self.tiles.len() {
            self.focus = self.focus.saturating_sub(1);
        }
        self.sound_for = None;
        self.pressed = None;
        if self.tiles.len() < 2 {
            self.filled = false;
        }
    }

    fn close_all(&mut self, verbose: bool) {
        while !self.tiles.is_empty() {
            let last = self.tiles.len() - 1;
            self.close(last, verbose);
        }
    }
}

impl App {
    /// The focused tile's core, once it started: the window socket answers for it (D-226).
    pub(crate) fn tiles_focused_video(&self) -> Option<&video::Video> {
        self.video_tiles.as_ref()?.focused()?.video.as_ref()
    }

    /// shift+w (`tiles`): the marked videos, else the list's videos from the cursor on, as tiles;
    /// again closes them and the viewer shows blik's list.
    fn tiles_toggle(&mut self) {
        if self.video_tiles.is_some() {
            return self.tiles_end("tiles closed");
        }
        if !self.videos_on {
            return self.alert("tiles: videos are off ([plugins] video = false)");
        }
        if self.video_setup.is_none() {
            return self.alert(NEED_GLOW);
        }
        if self.compare.is_some() || self.collage.is_some() {
            return self.alert("tiles: close the compare view (d) or the collage (w) first");
        }
        let marked = self.playlist.marked_count() > 0;
        let items = self.playlist.items();
        let from = if marked { 0 } else { self.playlist.cursor() };
        let files: Vec<String> = items
            .iter()
            .skip(from)
            .filter(|it| !marked || self.playlist.is_marked(it.id))
            .filter_map(|it| video_path(&it.source))
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        if files.is_empty() {
            return self.alert(if marked {
                "tiles: none of the marked files is a video"
            } else {
                "tiles: no video from here on (shift+w takes the marked videos, else the videos from the cursor on)"
            });
        }
        self.tiles_open(files, true);
    }

    /// Open `files` (videos) as tiles: N = least of the files, `[video] tiles` and 9, the files dealt
    /// over them as a media library organizer deals (tile k plays k, k + N, ...). The cores start in the next frame. An EDL
    /// blik's check refuses never reaches libmpv (D-211).
    pub(crate) fn tiles_open(&mut self, files: Vec<String>, from_viewer: bool) {
        let total = files.len();
        let files: Vec<String> = files
            .into_iter()
            .filter(|f| {
                let p = std::path::Path::new(f);
                !blik_core::edl::is_edl(p) || blik_core::edl::check(p).is_ok()
            })
            .collect();
        let refused = total - files.len();
        let n = tiles::count(files.len(), self.tiles_cfg.count);
        if n == 0 {
            return self.alert(format!("tiles: cannot open: {refused} EDL file(s) refused"));
        }
        let tiles: Vec<Tile> = tiles::deal(files.len(), n)
            .into_iter()
            .enumerate()
            .map(|(i, idx)| Tile {
                n: i + 1,
                video: None,
                files: idx.iter().map(|j| files[*j].clone()).collect(),
                tex: None,
                rect: egui::Rect::NOTHING,
            })
            .collect();
        if self.verbose {
            println!(
                "blik: tiles open {} for {} files ({})",
                tiles.len(),
                files.len(),
                self.tiles_cfg.layout.name()
            );
        }
        self.mode = Mode::Viewer;
        self.crop = None;
        self.video_tiles = Some(Tiles {
            tiles,
            focus: 0,
            filled: false,
            from_viewer,
            started: false,
            quitting: false,
            sound_for: None,
            pressed: None,
            area: None,
            printed: String::new(),
        });
        self.status = Some(if refused > 0 {
            format!("tiles: {refused} EDL file(s) refused; Tab / alt+arrows move the focus, double click fills, q closes a tile")
        } else {
            "tiles: Tab / alt+arrows move the focus, double click fills, q closes a tile, shift+w goes back"
                .to_string()
        });
    }

    /// Close every tile; the viewer shows blik's list again.
    fn tiles_end(&mut self, why: &str) {
        if let Some(mut t) = self.video_tiles.take() {
            t.close_all(self.verbose);
        }
        if self.verbose {
            println!("blik: tiles off");
        }
        self.status = Some(why.to_string());
        self.refocus();
    }

    /// The last tile closed: blik quits (`--tiles`), or goes back to the viewer (shift+w).
    fn tiles_after_close(&mut self, ctx: &egui::Context) {
        let Some(t) = self.video_tiles.as_ref() else {
            return;
        };
        if !t.tiles.is_empty() {
            return;
        }
        if t.from_viewer {
            self.tiles_end("tiles closed");
        } else if !t.quitting {
            if let Some(t) = self.video_tiles.as_mut() {
                t.quitting = true;
            }
            self.request_quit(ctx);
        }
    }

    /// On exit: every core's renderer goes while eframe's OpenGL context is still current.
    pub(crate) fn tiles_exit(&mut self) {
        if let Some(t) = self.video_tiles.as_mut() {
            t.close_all(self.verbose);
        }
    }

    /// Before the frame draws: start the cores, close the tiles whose core quit, set the sound, lay the
    /// tiles out and let each core draw into its texture at its tile's size.
    pub(crate) fn tiles_frame(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let verbose = self.verbose;
        let cfg = self.tiles_cfg;
        let mut errors: Vec<String> = Vec::new();
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        if t.quitting {
            return;
        }
        if !t.started {
            t.started = true;
            let Some(setup) = self.video_setup.as_ref() else {
                self.video_tiles = None;
                return self.alert(NEED_GLOW);
            };
            for (i, tile) in t.tiles.iter_mut().enumerate() {
                match video::Video::new(setup, ctx, &self.mpv_cfg, video::Role::Tile, verbose) {
                    Ok(mut v) => {
                        let mute = cfg.sound == TileSound::Focused && i != t.focus;
                        // before the list: no tile plays a moment of sound it should not
                        v.set("mute", if mute { "yes" } else { "no" });
                        if !v.load_list(&tile.files) {
                            errors.push(format!("cannot open: {}", tile.files[0]));
                        }
                        if verbose {
                            println!(
                                "blik: tile {} up, {} files, mute {}",
                                tile.n,
                                tile.files.len(),
                                if mute { "yes" } else { "no" }
                            );
                        }
                        tile.video = Some(v);
                    }
                    Err(e) => errors.push(e),
                }
            }
            t.tiles.retain(|tile| tile.video.is_some());
            t.sound_for = t.focused().map(|f| f.n);
        }
        // a core that quit by itself (a binding, a script, `quit` on its own) closes its tile
        while let Some(i) = t
            .tiles
            .iter()
            .position(|tile| tile.video.as_ref().is_none_or(|v| v.shut_down()))
        {
            t.close(i, verbose);
        }
        if t.tiles.is_empty() {
            // none left (closed, or no core would start): the last close's rule, the reason shown
            if let Some(e) = errors.first() {
                eprintln!("blik: {e}");
                self.alert(e.clone());
            }
            return self.tiles_after_close(ctx);
        }
        // the sound follows the focus (`tile_sound = "focused"`); "all" leaves each tile's own mute
        let focus_n = t.focused().map(|f| f.n);
        if cfg.sound == TileSound::Focused && t.sound_for != focus_n {
            for (i, tile) in t.tiles.iter().enumerate() {
                if let Some(v) = tile.video.as_ref() {
                    v.set("mute", if i == t.focus { "no" } else { "yes" });
                }
            }
            if verbose {
                if let Some(n) = focus_n {
                    println!("blik: tile {n} sound");
                }
            }
            t.sound_for = focus_n;
        }
        // the layout: each video at its own shape (16:9 until mpv reports it)
        let area = t.area.unwrap_or_else(|| ctx.content_rect());
        let aspects: Vec<f32> = t
            .tiles
            .iter()
            .map(|tile| {
                tile.video
                    .as_ref()
                    .and_then(video::Video::aspect)
                    .unwrap_or(UNKNOWN_ASPECT)
            })
            .collect();
        let panes = collage::layout(cfg.layout, to_pane(area), &aspects, GAP);
        for (tile, p) in t.tiles.iter_mut().zip(&panes) {
            tile.rect = to_rect(*p);
        }
        if verbose {
            let n = t.focused().map_or(0, |f| f.n);
            let line = format!(
                "blik: tiles {} {} focus {n}{}: {}",
                t.tiles.len(),
                cfg.layout.name(),
                if t.filled { " filled" } else { "" },
                panes
                    .iter()
                    .map(|r| format!(
                        "{},{},{},{}",
                        r.x.round(),
                        r.y.round(),
                        r.w.round(),
                        r.h.round()
                    ))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            if line != t.printed {
                println!("{line}");
                t.printed = line;
            }
        }
        // each core draws into its own texture at the size it shows (the others keep playing while one
        // fills the window)
        let ppp = ctx.pixels_per_point();
        let (focus, filled) = (t.focus, t.filled);
        for (i, tile) in t.tiles.iter_mut().enumerate() {
            let r = if filled && i == focus {
                area
            } else {
                tile.rect
            };
            let size = (
                (r.width() * ppp).round() as i32,
                (r.height() * ppp).round() as i32,
            );
            if let Some(v) = tile.video.as_mut() {
                tile.tex = Some(v.frame(frame, size));
            }
        }
        if let Some(e) = errors.first() {
            eprintln!("blik: {e}");
            self.alert(e.clone());
        }
    }

    /// The tiles' commands (`[keys.tiles]`). Without tiles only shift+w acts; the rest says so.
    pub(crate) fn tiles_command(&mut self, cmd: Command, ctx: &egui::Context) {
        if cmd == Command::TilesToggle {
            return self.tiles_toggle();
        }
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_mut() else {
            return self.alert(format!(
                "{}: the tiles are off (shift+w opens them)",
                cmd.name()
            ));
        };
        let len = t.tiles.len();
        if len == 0 {
            return;
        }
        let before = t.focus;
        match cmd {
            Command::TileNext | Command::TilePrev => {
                t.focus = tiles::step(t.focus, len, cmd == Command::TileNext);
            }
            Command::TileLeft | Command::TileRight | Command::TileUp | Command::TileDown => {
                let dir = match cmd {
                    Command::TileLeft => Dir::Left,
                    Command::TileRight => Dir::Right,
                    Command::TileUp => Dir::Up,
                    _ => Dir::Down,
                };
                let panes: Vec<Pane> = t.tiles.iter().map(|tile| to_pane(tile.rect)).collect();
                if let Some(j) = collage::neighbour(&panes, t.focus, dir) {
                    t.focus = j;
                }
            }
            Command::TileFill => {
                t.filled = !t.filled && len > 1;
                if verbose {
                    println!("blik: tile fill {}", if t.filled { "on" } else { "off" });
                }
            }
            Command::TileClose => {
                let i = t.focus;
                t.close(i, verbose);
                ctx.request_repaint();
                return self.tiles_after_close(ctx);
            }
            _ => {}
        }
        if verbose && t.focus != before {
            if let Some(f) = t.focused() {
                println!("blik: tile focus {}", f.n);
            }
        }
        ctx.request_repaint();
    }

    /// A key over the tiles: blik's `[keys.tiles]` keys run as commands (false); every other key goes
    /// to the focused tile's mpv by its input.conf name (true = taken).
    pub(crate) fn tiles_key(&mut self, chord: &KeyChord) -> bool {
        if self.keymap.lookup(Mode::Tiles, chord).is_some() {
            return false;
        }
        if let (Some(v), Some(name)) = (self.tiles_focused_video(), chord.mpv_name()) {
            v.key(&name);
        }
        true
    }

    /// The tiles on screen: each core's texture in its cell (or the focused one over the whole area),
    /// the focus outline; a click focuses a tile, a double click fills the window with it and back,
    /// and the pointer goes to the tile under it (its OSC, uosc's buttons, the wheel).
    pub(crate) fn tiles_content(
        &mut self,
        ui: &egui::Ui,
        ctx: &egui::Context,
        rect: egui::Rect,
        resp: &egui::Response,
    ) {
        let accent = color(self.palette.accent);
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        t.area = Some(rect);
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, egui::Color32::BLACK);
        // libmpv draws the framebuffer top row first and letterboxes inside it
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        for i in 0..t.tiles.len() {
            if let (Some(r), Some(id)) = (t.shown(i, rect), t.tiles[i].tex) {
                painter.image(id, r, uv, egui::Color32::WHITE);
            }
        }
        if !t.filled && t.tiles.len() > 1 {
            if let Some(f) = t.focused() {
                painter.rect_stroke(
                    f.rect,
                    0.0,
                    egui::Stroke::new(2.0, accent),
                    egui::StrokeKind::Inside,
                );
            }
        }
        if !t.started {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "starting the tiles",
                egui::FontId::proportional(18.0),
                accent,
            );
            ctx.request_repaint();
        }
        // a click focuses, a double click fills (egui reports both on the release)
        if resp.clicked() || resp.double_clicked() {
            if let Some(i) = resp.interact_pointer_pos().and_then(|p| t.hit(p, rect)) {
                if i != t.focus && verbose {
                    println!("blik: tile focus {}", t.tiles[i].n);
                }
                t.focus = i;
                if resp.double_clicked() && t.tiles.len() > 1 {
                    t.filled = !t.filled;
                    if verbose {
                        println!("blik: tile fill {}", if t.filled { "on" } else { "off" });
                    }
                }
            }
        }
        let ppp = ctx.pixels_per_point();
        let events = ctx.input(|i| i.events.clone());
        for e in events {
            match e {
                egui::Event::PointerMoved(p) => {
                    if let Some(i) = t.pressed.or_else(|| t.hit(p, rect)) {
                        if let (Some(r), Some(v)) = (t.shown(i, rect), t.tiles[i].video.as_ref()) {
                            v.mouse_move(
                                ((p.x - r.min.x) * ppp).round() as i32,
                                ((p.y - r.min.y) * ppp).round() as i32,
                            );
                        }
                    }
                }
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                } => {
                    // a release goes to the tile the press went to, so no button stays down in mpv
                    let to = if pressed { t.hit(pos, rect) } else { t.pressed };
                    t.pressed = if pressed { to } else { None };
                    if let Some(i) = to {
                        if let (Some(r), Some(v)) = (t.shown(i, rect), t.tiles[i].video.as_ref()) {
                            v.mouse_move(
                                ((pos.x - r.min.x) * ppp).round() as i32,
                                ((pos.y - r.min.y) * ppp).round() as i32,
                            );
                            v.button(video::button_name(button), pressed);
                        }
                    }
                }
                egui::Event::MouseWheel { delta, .. } if delta.y != 0.0 => {
                    let over = ctx.pointer_hover_pos().and_then(|p| t.hit(p, rect));
                    if let Some(v) = over.and_then(|i| t.tiles[i].video.as_ref()) {
                        v.key(if delta.y > 0.0 {
                            "WHEEL_UP"
                        } else {
                            "WHEEL_DOWN"
                        });
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiles_of(rects: &[egui::Rect]) -> Tiles {
        Tiles {
            tiles: rects
                .iter()
                .enumerate()
                .map(|(i, r)| Tile {
                    n: i + 1,
                    video: None,
                    files: vec![format!("{i}.mkv")],
                    tex: None,
                    rect: *r,
                })
                .collect(),
            focus: 0,
            filled: false,
            from_viewer: true,
            started: true,
            quitting: false,
            sound_for: None,
            pressed: None,
            area: None,
            printed: String::new(),
        }
    }

    fn r(x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
    }

    #[test]
    fn a_hit_finds_the_tile_shown_under_the_pointer() {
        let area = r(0.0, 0.0, 200.0, 100.0);
        let mut t = tiles_of(&[r(0.0, 0.0, 100.0, 100.0), r(100.0, 0.0, 100.0, 100.0)]);
        assert_eq!(t.hit(egui::pos2(50.0, 50.0), area), Some(0));
        assert_eq!(t.hit(egui::pos2(150.0, 50.0), area), Some(1));
        // filled: only the focused tile shows, over the whole area
        t.focus = 1;
        t.filled = true;
        assert_eq!(t.hit(egui::pos2(50.0, 50.0), area), Some(1));
        assert_eq!(t.shown(0, area), None);
    }

    #[test]
    fn closing_keeps_the_focus_on_a_live_tile() {
        let cells = [
            r(0.0, 0.0, 10.0, 10.0),
            r(10.0, 0.0, 10.0, 10.0),
            r(20.0, 0.0, 10.0, 10.0),
        ];
        // a tile before the focus closes: the focus stays on the same tile
        let mut t = tiles_of(&cells);
        t.focus = 2;
        t.close(0, false);
        assert_eq!((t.focus, t.tiles[t.focus].n), (1, 3));
        // the focused last tile closes: the one before it takes the focus
        let mut t = tiles_of(&cells);
        t.focus = 2;
        t.close(2, false);
        assert_eq!((t.focus, t.tiles[t.focus].n), (1, 2));
        // the focused first tile closes: the next one (now first) has it
        let mut t = tiles_of(&cells);
        t.close(0, false);
        assert_eq!((t.focus, t.tiles[t.focus].n), (0, 2));
        // one left: no fill
        t.filled = true;
        t.close(0, false);
        assert!(!t.filled);
        t.close(0, false);
        assert!(t.tiles.is_empty());
    }
}
