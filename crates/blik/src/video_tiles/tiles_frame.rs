//! One frame of the tiles before anything is painted: the cores started and closed, whose sound plays, the layout, each
//! video into its own texture.

use super::{
    collage, need_glow, snap_px, to_pane, to_rect, Tile, Tiles, TilesCfg, GAP, UNKNOWN_ASPECT,
};
use crate::{video, App};
use blik_core::collage::Layout;
use blik_core::config::TileSound;
use eframe::egui;
use std::path::Path;

impl Tile {
    /// This tile's core started, its files loaded. The answer is what went wrong, for the plate.
    fn start(
        &mut self,
        (setup, mpv): (&video::GlSetup, &video::MpvConfig),
        ctx: &egui::Context,
        cfg: &TilesCfg,
        clip_speed: Option<&str>,
        focused: bool,
        verbose: bool,
    ) -> Option<String> {
        // D-255: a helper's own log, else beside the window's
        let log = self
            .flags
            .log_file
            .clone()
            .or_else(|| (mpv.log_file.as_deref()).map(|p| video::tile_log(p, self.n)));
        let role = video::Role::Tile;
        let fields = &self.flags.headers;
        let mut v = match video::Video::new(setup, ctx, mpv, role, log.as_deref(), fields, verbose)
        {
            Ok(v) => v,
            Err(e) => return Some(e),
        };
        let mut wrong = None;
        self.view_applied = None;
        // a clip screen's core (T-217, D-296): loads paused for the transport's first
        // barrier, holds its last frame, never skips a late one (`clip_framedrop`);
        // one tone-map for every tile (D-292, as S29b measured it): the peak is the
        // clip's tag, never measured per core from that core's own frames. The curve
        // is the viewer's (D-384: hable, or the user's mpv.conf line), the same on
        // every core
        if self.clip.is_some() {
            v.set("pause", "yes");
            v.set("keep-open", "yes");
            // by time (T-530) a core that falls behind catches up, as mpv does alone
            v.set(
                "framedrop",
                match self.sync.by_time {
                    Some(_) => "vo",
                    None => cfg.clip_framedrop,
                },
            );
            v.set("hdr-compute-peak", "no");
            if let Some(sp) = clip_speed {
                v.set("speed", sp);
            }
        } else {
            // T-524 (D-435): a volume or a seek by key shows on the tile's strip; a clip
            // screen has no strip and keeps mpv's bar
            v.set("osd-bar", "no");
        }
        let mute = cfg.sound == TileSound::Focused && self.own_mute.set(focused);
        // before the list: no tile plays a moment of sound it should not
        v.set("mute", if mute { "yes" } else { "no" });
        if let Err(e) = self.flags.apply(&v) {
            wrong = Some(e);
        } else if let Some(first) = self.files.first() {
            if !v.load_list(&self.files) {
                let why = v
                    .refusal()
                    .unwrap_or_else(|| blik_core::source::shown(&first.to_string_lossy()));
                wrong = Some(format!("cannot open: {why}"));
            }
        }
        if verbose {
            println!(
                "blik: tile {} up, {} files, mute {}",
                self.n,
                self.files.len(),
                if mute { "yes" } else { "no" }
            );
        }
        self.video = Some(v);
        wrong
    }
}

impl App {
    /// Once a frame, before the window paints: every tile's core ends up with its newest picture in its own
    /// texture (`tiles_content` draws them).
    pub(crate) fn tiles_frame(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let verbose = self.verbose;
        let sound = self.tiles_cfg.sound;
        if self.video_tiles.as_ref().is_none_or(|t| t.quitting) {
            return;
        }
        let mut errors: Vec<String> = Vec::new();
        if !self.start_tiles(ctx, &mut errors) {
            return self.alert(need_glow());
        }
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        // a core that quit by itself, would not start, or a tile blik closes (`quit`, its helper gone)
        while let Some(i) = t.tiles.iter().position(Tile::ended) {
            t.close(i, verbose);
        }
        if t.tiles.is_empty() {
            return self.no_tiles_left(ctx, &errors);
        }
        errors.extend(t.broken_files(verbose));
        t.settle();
        t.views_frame(ctx, frame, sound);
        t.sound_to_focus(sound, verbose);
        t.lay_out(ctx);
        if verbose {
            t.say_layout();
        }
        t.render(ctx, frame, verbose);
        if let Some(e) = errors.first() {
            eprintln!("blik: {e}");
            self.alert(e.clone());
        }
        if let Some(t) = self.video_tiles.as_mut() {
            t.clip_view_frame(ctx, verbose);
        }
        self.clip_transport_frame(ctx);
    }

    /// The cores of new tiles (all at the first frame, one added by `blik-tile-open` in the next). False on
    /// a renderer no core can draw with: the tiles are gone.
    fn start_tiles(&mut self, ctx: &egui::Context, errors: &mut Vec<String>) -> bool {
        let Some(t) = self.video_tiles.as_mut() else {
            return true;
        };
        if !t.tiles.iter().any(|tile| tile.pending) {
            return true;
        }
        let Some(setup) = self.video_setup.as_ref() else {
            self.video_tiles = None;
            return false;
        };
        // a clip screen's speed (T-217): a core started for a screen plays at it
        let clip_speed = t.screens.as_ref().map(|s| format!("{:.6}", s.tr.speed));
        let (cfg, speed) = (&self.tiles_cfg, clip_speed.as_deref());
        for (i, tile) in t.tiles.iter_mut().enumerate() {
            if std::mem::take(&mut tile.pending) {
                let with = (setup, &self.mpv_cfg);
                errors.extend(tile.start(with, ctx, cfg, speed, i == t.focus, self.verbose));
            }
        }
        t.sound_for = t.focused().map(|f| f.n);
        true
    }

    /// No tile: none came yet, or the last one closed.
    fn no_tiles_left(&mut self, ctx: &egui::Context, errors: &[String]) {
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        if !t.had_tiles {
            // T-251: started by a helper that ended before its tile came: nothing will come
            if t.starter.as_mut().is_some_and(|s| s.gone(ctx)) {
                if verbose {
                    println!("blik: tiles window: its helper ended before a tile came, quitting");
                }
                return self.tiles_after_close(ctx);
            }
            // started with none (`--tiles --input-ipc-server`): waits for its first like mpv's --idle
            return;
        }
        // none left (closed, or no core would start): the last close's rule, the reason shown
        if let Some(e) = errors.first() {
            eprintln!("blik: {e}");
            self.alert(e.clone());
        }
        self.tiles_after_close(ctx);
    }
}

impl Tiles {
    /// What libmpv could not play in a tile (audit entry 11), each said once. libmpv goes on to the next file of the
    /// tile's list by itself; a clip screen goes on without that clip.
    fn broken_files(&mut self, verbose: bool) -> Vec<String> {
        let mut said = Vec::new();
        for tile in &mut self.tiles {
            let Some(v) = tile.video.as_mut() else {
                continue;
            };
            let clip = tile.clip.is_some();
            for b in v.take_all_broken(clip) {
                let name = b.file.as_ref().or(tile.files.first());
                let name = name.map_or_else(String::new, |f| crate::file_name_of(Path::new(f)));
                let line = format!("tile {}: cannot play {name}: {}", tile.n, b.why);
                if verbose {
                    println!("blik: {line}");
                }
                tile.broken = Some((v.loads(), format!("cannot play {name}: {}", b.why)));
                said.push(line);
            }
        }
        self.clip_reference_plays();
        said
    }

    /// The view tiles (T-208): which one has the keyboard, its video's sound, its video's frame.
    fn views_frame(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame, sound: TileSound) {
        let window_focused = ctx.input(|i| i.focused);
        let focus = self.focus;
        // a menu's search line has the keyboard while it is open (T-552)
        let menu = self.menu.is_some();
        let hidden: Vec<bool> = (0..self.tiles.len())
            .map(|i| self.out_of_sight(i))
            .collect();
        for (i, (tile, hidden)) in self.tiles.iter_mut().zip(hidden).enumerate() {
            if let Some(v) = tile.view.as_mut() {
                v.tile_focused = window_focused && i == focus && !menu;
                if v.tile_hidden != hidden {
                    v.tile_hidden = hidden;
                    // its socket is served in a frame's `logic`, and this one's is over
                    ctx.request_repaint();
                }
                if sound == TileSound::Focused {
                    v.tile_mute(i != focus);
                }
                // T-486: the ask before its video loads (its `frame_ui` runs later), as the
                // window's own frame takes it, so the load's count is the ask's
                v.note_ask();
                v.video_frame(ctx, frame);
                // its video's first frame, for its `shown` line to the tile's helper
                v.note_shown_video();
            }
        }
    }

    /// The sound follows the focus (`tile_sound = "focused"`); "all" leaves each tile's own mute.
    /// The focused tile's own mute (m, a script's button) is followed while it has the sound and
    /// given back when the focus returns to it (T-223, D-269).
    fn sound_to_focus(&mut self, sound: TileSound, verbose: bool) {
        let focus = self.focus;
        let focus_n = self.focused().map(|f| f.n);
        if sound == TileSound::Focused && self.sound_for == focus_n {
            if let Some(tile) = self.tiles.get_mut(focus) {
                let heard = tile.video.as_ref().and_then(video::Video::muted);
                tile.own_mute.follow(heard);
            }
        }
        if sound == TileSound::Focused && self.sound_for != focus_n {
            for (i, tile) in self.tiles.iter_mut().enumerate() {
                if let Some(v) = tile.video.as_ref() {
                    let mute = tile.own_mute.set(i == focus);
                    v.set_soon("mute", if mute { "yes" } else { "no" });
                }
            }
            if verbose {
                if let Some(n) = focus_n {
                    println!("blik: tile {n} sound");
                }
            }
            self.sound_for = focus_n;
        }
    }

    /// The layout of the tiles the zoom shows (D-497): each video at its own shape (16:9 until mpv reports
    /// it). A view tile fills its cell and fits what it shows into it; only `mosaic`, which has no cells,
    /// asks it for its shape.
    fn lay_out(&mut self, ctx: &egui::Context) {
        let area = self.area.unwrap_or_else(|| ctx.content_rect());
        let shown = self.on_screen();
        let packed = self.layout == Layout::Mosaic && self.share.is_none();
        let aspects: Vec<f32> = self.tiles[..shown]
            .iter_mut()
            .map(|tile| match tile.view.as_ref() {
                Some(v) if packed => {
                    // between two files it keeps the last one's, so nothing moves
                    tile.shape = v.shape().unwrap_or(tile.shape);
                    tile.shape
                }
                _ => (tile.video.as_ref())
                    .and_then(video::Video::aspect)
                    .unwrap_or(UNKNOWN_ASPECT),
            })
            .collect();
        let (room, area) = (to_pane(self.room.unwrap_or(area)), to_pane(area));
        let panes = match self.share {
            Some(i) => collage::big_share(area, &aspects, collage::BIG_SHARES[i], GAP),
            None if packed => {
                // some 10 ms for a dozen tiles: once for each change of a shape or a size
                let asked = (room, area, aspects);
                if self.packed.as_ref().is_none_or(|(of, _)| *of != asked) {
                    let (room, area, aspects) = &asked;
                    let panes = collage::layout_chosen_in(self.layout, *room, *area, aspects, GAP);
                    self.packed = Some((asked, panes));
                }
                self.packed
                    .as_ref()
                    .map_or_else(Vec::new, |(_, p)| p.clone())
            }
            None => collage::layout_chosen_in(self.layout, room, area, &aspects, GAP),
        };
        let ppp = ctx.pixels_per_point();
        for (tile, p) in self.tiles.iter_mut().zip(&panes) {
            tile.rect = snap_px(to_rect(*p), ppp);
        }
        // a tile that opened out of sight draws its first picture at a size it may get
        let last = self.tiles.get(shown - 1).map(|t| t.rect);
        for tile in self.tiles.iter_mut().skip(shown) {
            if !tile.rect.is_positive() {
                tile.rect = last.unwrap_or(tile.rect);
            }
        }
    }

    /// `--verbose`: where the tiles are, said when it changes.
    fn say_layout(&mut self) {
        let n = self.focused().map_or(0, |f| f.n);
        let (shown, open) = (self.on_screen(), self.tiles.len());
        let line = format!(
            "blik: tiles {}{} {} focus {n}{}: {}",
            shown,
            if shown < open {
                format!(" of {open}")
            } else {
                String::new()
            },
            self.layout_label(),
            if self.filled { " filled" } else { "" },
            // the drawn rects (snapped edges), not the layout's panes rounded field by field, which
            // could end a pixel short of the tile (T-370's bar checks read the bottom row)
            self.tiles[..shown]
                .iter()
                .map(|tile| {
                    let r = tile.rect;
                    format!(
                        "{},{},{},{}",
                        r.min.x.round(),
                        r.min.y.round(),
                        r.width().round(),
                        r.height().round()
                    )
                })
                .collect::<Vec<_>>()
                .join(" ")
        );
        if line != self.printed {
            println!("{line}");
            self.printed = line;
        }
    }

    /// Each core draws into its own texture at the size it shows (the others keep playing while one
    /// fills the window).
    fn render(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame, verbose: bool) {
        let area = self.area.unwrap_or_else(|| ctx.content_rect());
        let ppp = ctx.pixels_per_point();
        let (focus, filled) = (self.focus, self.filled);
        for (i, tile) in self.tiles.iter_mut().enumerate() {
            let r = if filled && i == focus {
                snap_px(area, ppp)
            } else {
                tile.rect
            };
            let size = (
                (r.width() * ppp).round() as i32,
                (r.height() * ppp).round() as i32,
            );
            // A plain tile makes its texture once mpv reports its video's shape (T-221): until then its
            // cell is the 16:9 guess, and a frame drawn at a guessed size would be drawn twice. The
            // shape comes only after mpv's first frame is taken, so a frame
            // libmpv has waiting before it is taken undrawn (`take_hidden_frame`): waiting for the
            // shape first cost 200 ms a start (journal 0316). The cell stays black until the
            // texture; the aspect's property event wakes the window. A core with no video reports
            // no shape and has nothing to draw.
            if let Some(v) = tile.video.as_mut() {
                if v.aspect().is_some() {
                    tile.tex = Some(v.frame(frame, size));
                    if !tile.drawn_said && v.video_drawn() {
                        tile.drawn_said = true;
                        if verbose {
                            println!("blik: tile {} first video frame", tile.n);
                        }
                    }
                } else {
                    v.take_hidden_frame();
                }
            }
        }
    }
}
