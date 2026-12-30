//! Clip screens (`--clip-screens FILE`, DESIGN 27): a list of screens, each a few clips side by side in step, the one shown and
//! the picks made on it.

use super::{clip_transport, clip_view, need_glow, Tile, Tiles};
use crate::App;
use blik_core::collage::Layout;
use blik_core::{clip_screens, Mode};

/// Why a screen was not shown (T-216): the socket answers mpv's "property unavailable" / "invalid
/// parameter".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoScreen {
    NoneOpen,
    OutOfRange,
}

/// `--clip-screens FILE` / `loadlist FILE clip-screens` (T-216): the screens and the one shown (0-based).
pub(crate) struct ClipScreens {
    list: Vec<clip_screens::Screen>,
    pub(crate) at: usize,
    /// By time (T-530): the second of the reference each screen begins at. None: by frame number.
    pub(crate) by_time: Option<f64>,
    /// The last pick of each screen with its number (T-219); a new list starts afresh.
    picks: Vec<Option<(u64, clip_screens::Pick)>>,
    /// Picks made on this list: `blik-clip-pick`'s `n`, so a pick repeated still changes the value.
    n: u64,
    /// The newest pick: its number, its screen (0-based), the pick.
    last: Option<(u64, usize, clip_screens::Pick)>,
    /// The screen's one transport (T-217, D-296), and what each screen left behind (h128).
    pub(crate) tr: clip_transport::Transport,
    left: Vec<Option<clip_transport::Leave>>,
    /// The screens' one zoom, pan and flash (T-218): kept across screens, the clips' shapes alike.
    pub(crate) view: clip_view::ClipView,
}

const NO_SCREENS: &str = "clip screens: none open (blik --clip-screens FILE)";

/// A pick as the socket gives it (T-219): `{"n", "screen", "tile", "label", "path"}` or `{"n",
/// "screen", "same": true}`, the screen and tile 1-based.
#[cfg(feature = "ipc")]
fn pick_json(n: u64, k: usize, pick: &clip_screens::Pick) -> serde_json::Value {
    match pick {
        clip_screens::Pick::Tile { tile, clip } => serde_json::json!({
            "n": n, "screen": k + 1, "tile": tile, "label": clip.label, "path": clip.path
        }),
        clip_screens::Pick::Same => serde_json::json!({"n": n, "screen": k + 1, "same": true}),
    }
}

impl Tiles {
    /// Clip screens are open (T-216): they keep their own transport, so the window bar stays off
    /// there (T-364: its pause all and layouts would bypass the clip barrier, D-296).
    pub(crate) fn clip_screens_open(&self) -> bool {
        self.screens.is_some()
    }
}

impl App {
    /// The clips a screen may hold: `[video] tiles`, at most `clip_screens::MOST` (T-216, D-389).
    #[cfg(feature = "ipc")]
    pub(crate) fn clip_screens_most(&self) -> usize {
        self.tiles_cfg
            .count
            .clamp(clip_screens::LEAST, clip_screens::MOST)
    }

    /// Open clip screens (T-216, D-291): screen 1's clips as tiles in `best`, each its label on a plate,
    /// the first the reference. Tiles already open close first; `from_viewer` as `tiles_open`'s.
    pub(crate) fn clip_screens_open(
        &mut self,
        screens: Vec<clip_screens::Screen>,
        how: clip_screens::Match,
        from_viewer: bool,
    ) -> Result<(), String> {
        let refuse = |why: &str| Err(format!("clip screens: {why}"));
        if !self.videos_on {
            return refuse("videos are off ([plugins] video = false)");
        }
        if self.video_setup.is_none() {
            return Err(need_glow().to_string());
        }
        if self.compare.is_some() || self.collage.is_some() {
            return refuse("close the compare view (d) or the collage (w) first");
        }
        let Some(first) = screens.first() else {
            return refuse("the list holds no screen");
        };
        let from_viewer = match self.video_tiles.take() {
            Some(mut t) => {
                t.close_all(self.verbose);
                #[cfg(feature = "ipc")]
                self.release_owners(std::mem::take(&mut t.gone_owners));
                t.from_viewer
            }
            None => from_viewer,
        };
        let by_time = match how {
            clip_screens::Match::Frame => None,
            clip_screens::Match::Time { start } => Some(start),
        };
        let tiles: Vec<Tile> = first
            .iter()
            .enumerate()
            .map(|(i, clip)| {
                let mut tile = Tile::new(i + 1, vec![clip.path.clone().into()]);
                tile.flags = self.tiles_flags.clone();
                tile.label = Some(clip_screens::plate_label(i, clip));
                tile.clip = Some(i);
                tile.sync.by_time = by_time.map(|_| clip.offset);
                tile
            })
            .collect();
        if self.verbose {
            println!(
                "blik: tiles open {} for {} files (best)",
                tiles.len(),
                tiles.len()
            );
        }
        self.mode = Mode::Viewer;
        self.crop = None;
        let mut t = Tiles::new(tiles, Layout::Best, from_viewer, &self.tiles_cfg);
        t.screens = Some(ClipScreens {
            picks: vec![None; screens.len()],
            left: vec![None; screens.len()],
            list: screens,
            at: 0,
            by_time,
            n: 0,
            last: None,
            tr: clip_transport::Transport::beginning(by_time),
            view: clip_view::ClipView::default(),
        });
        self.video_tiles = Some(t);
        // every tile from frame 0, then all play together (T-217)
        self.clip_op_start("show", Some(0), 0, true);
        self.clip_screen_announce();
        Ok(())
    }

    /// Screen `k` (0-based) of the open clip screens: the cores reused where the count allows, the
    /// extra ones closed or started, the focus on tile 1.
    pub(crate) fn clip_screen_show(&mut self, k: usize) -> Result<(), NoScreen> {
        let verbose = self.verbose;
        let flags = self.tiles_flags.clone();
        let Some(s) = self.video_tiles.as_mut().and_then(|t| t.screens.as_mut()) else {
            return Err(NoScreen::NoneOpen);
        };
        let Some(screen) = s.list.get(k).cloned() else {
            return Err(NoScreen::OutOfRange);
        };
        if k == s.at {
            return Ok(());
        }
        let old = s.at;
        let leave = self.clip_leave();
        let Some(s) = self.video_tiles.as_mut().and_then(|t| t.screens.as_mut()) else {
            return Err(NoScreen::NoneOpen);
        };
        if let Some(slot) = s.left.get_mut(old) {
            *slot = leave;
        }
        s.at = k;
        let back = s.left.get(k).copied().flatten();
        let by_time = s.by_time;
        s.tr.begin = by_time.filter(|_| back.is_none_or(|b| b.ended));
        s.tr.slow = false;
        s.tr.speed = back.map_or(1.0, |b| b.speed);
        s.tr.ab = back.map_or(clip_screens::AbLoop::Whole, |b| b.ab);
        let speed = format!("{:.6}", s.tr.speed);
        let Some(t) = self.video_tiles.as_mut() else {
            return Err(NoScreen::NoneOpen);
        };
        t.set_fill(false, verbose);
        // a view tile (added by a helper) is never reused: its place takes a new bare tile
        while let Some(i) = t.tiles.iter().position(|x| x.view.is_some()) {
            t.close(i, verbose);
        }
        while t.tiles.len() > screen.len() {
            let last = t.tiles.len() - 1;
            t.close(last, verbose);
        }
        let mut errors = Vec::new();
        for (i, clip) in screen.iter().enumerate() {
            let label = Some(clip_screens::plate_label(i, clip));
            let files = vec![std::ffi::OsString::from(&clip.path)];
            if let Some(tile) = t.tiles.get_mut(i) {
                tile.label = label;
                tile.clip = Some(i);
                tile.sync.by_time = by_time.map(|_| clip.offset);
                tile.new_list(files.clone());
                tile.held = None;
                if let Some(v) = tile.video.as_mut() {
                    // the new file loads paused at the screen's speed; its old values stop counting,
                    // and its kept frames are the old file's (T-266)
                    tile.sync.loading(v.loads());
                    v.ring_clear();
                    v.set_soon("pause", "yes");
                    v.set_soon("speed", &speed);
                    if !v.load_list(&files) {
                        let why = v.refusal().unwrap_or_else(|| clip.path.clone());
                        errors.push(format!("cannot open: {why}"));
                    }
                }
            } else {
                let n = t.take_number();
                let mut tile = Tile::new(n, files);
                tile.flags = flags.clone();
                tile.label = label;
                tile.clip = Some(i);
                tile.sync.by_time = by_time.map(|_| clip.offset);
                t.tiles.push(tile);
            }
        }
        t.focus = 0;
        t.sound_for = None;
        t.info = None;
        // back where it was left, playing or paused as it was; one that had ended from its start (h128)
        let (want, resume) = match back {
            Some(b) if !b.ended => (b.frame, b.playing),
            Some(_) => (0, true),
            None => (0, true),
        };
        self.clip_op_start("show", Some(want), 0, resume);
        self.clip_screen_announce();
        if let Some(e) = errors.first() {
            self.alert(e.clone());
        }
        Ok(())
    }

    /// PageDown / PageUp over clip screens: the next / previous one; at either end the plate says so
    /// and nothing changes.
    pub(crate) fn clip_screen_step(&mut self, next: bool) {
        let Some((at, m)) = self
            .video_tiles
            .as_ref()
            .and_then(|t| t.screens.as_ref())
            .map(|s| (s.at, s.list.len()))
        else {
            return self.alert(NO_SCREENS);
        };
        let to = if next { at + 1 } else { at.wrapping_sub(1) };
        if to >= m {
            let end = if next { "last" } else { "first" };
            if self.verbose {
                println!("blik: clip screen {} of {m}: the {end} screen", at + 1);
            }
            self.status = Some(format!("screen {} of {m}: the {end} screen", at + 1));
            return;
        }
        // `to` is in range and screens are open: nothing to refuse
        let _ = self.clip_screen_show(to);
    }

    /// `y` / `=` on clip screens (T-219): the focused tile's clip preferred, or "no visible difference",
    /// for the screen shown, in place of that screen's earlier pick; the status plate, the verbose
    /// line, `--clip-picks FILE` and the socket's `blik-clip-pick` / `blik-clip-picks` carry it.
    pub(crate) fn clip_pick(&mut self, same: bool) {
        let (k, m, pick) = match self.clip_pick_make(same) {
            Ok(made) => made,
            Err(e) => return self.alert(e),
        };
        let (what, shown) = match &pick {
            clip_screens::Pick::Tile { tile, clip } => {
                (format!("tile {tile} {}", clip.label), clip.label.clone())
            }
            clip_screens::Pick::Same => ("same".to_string(), "same".to_string()),
        };
        if self.verbose {
            println!("blik: clip pick {}: {what}", k + 1);
        }
        self.status = Some(format!("screen {} of {m}, picked: {shown}", k + 1));
        if let Some((path, f)) = self.clip_picks_out.as_mut() {
            use std::io::Write;
            let line = clip_screens::pick_line(k + 1, &pick);
            if let Err(e) = writeln!(f, "{line}").and_then(|()| f.flush()) {
                let msg = format!("--clip-picks {}: {e}", path.display());
                eprintln!("blik: {msg}");
                self.alert(msg);
            }
        }
    }

    /// The pick itself, kept on the screens: (screen 0-based, screens, pick).
    fn clip_pick_make(&mut self, same: bool) -> Result<(usize, usize, clip_screens::Pick), String> {
        let t = self
            .video_tiles
            .as_mut()
            .ok_or_else(|| NO_SCREENS.to_string())?;
        let clip = t.tiles.get(t.focus).and_then(|x| x.clip);
        let s = t.screens.as_mut().ok_or_else(|| NO_SCREENS.to_string())?;
        let k = s.at;
        let pick = if same {
            clip_screens::Pick::Same
        } else {
            let c = clip
                .and_then(|i| s.list.get(k)?.get(i).cloned().map(|c| (i, c)))
                .ok_or_else(|| {
                    "clip pick: the active tile is none of the screen's clips".to_string()
                })?;
            clip_screens::Pick::Tile {
                tile: c.0 + 1,
                clip: c.1,
            }
        };
        s.n += 1;
        if let Some(slot) = s.picks.get_mut(k) {
            *slot = Some((s.n, pick.clone()));
        }
        s.last = Some((s.n, k, pick.clone()));
        Ok((k, s.list.len(), pick))
    }

    /// `blik-clip-pick`: the newest pick; None before the first or without clip screens.
    #[cfg(feature = "ipc")]
    pub(crate) fn clip_pick_json(&self) -> Option<serde_json::Value> {
        let s = self.video_tiles.as_ref()?.screens.as_ref()?;
        let (n, k, pick) = s.last.as_ref()?;
        Some(pick_json(*n, *k, pick))
    }

    /// `blik-clip-picks`: each screen's last pick in screen order, null where none; None without screens.
    #[cfg(feature = "ipc")]
    pub(crate) fn clip_picks_json(&self) -> Option<serde_json::Value> {
        let s = self.video_tiles.as_ref()?.screens.as_ref()?;
        Some(serde_json::Value::Array(
            s.picks
                .iter()
                .enumerate()
                .map(|(k, p)| {
                    p.as_ref()
                        .map_or(serde_json::Value::Null, |(n, p)| pick_json(*n, k, p))
                })
                .collect(),
        ))
    }

    /// The screen shown, 1-based, for the socket's `blik-clip-screen` and the palette's state; None
    /// without clip screens. Not gated to `ipc` (T-383): the palette reads it in a `video` build
    /// without the socket too.
    pub(crate) fn clip_screen_number(&self) -> Option<usize> {
        let s = self.video_tiles.as_ref()?.screens.as_ref()?;
        Some(s.at + 1)
    }

    /// The verbose lines and the status plate of the screen shown.
    fn clip_screen_announce(&mut self) {
        let Some(t) = self.video_tiles.as_ref() else {
            return;
        };
        let Some(s) = t.screens.as_ref() else {
            return;
        };
        let (k, m) = (s.at + 1, s.list.len());
        if self.verbose {
            println!("blik: clip screen {k} of {m}: {} clips", t.tiles.len());
            for (i, tile) in t.tiles.iter().enumerate() {
                if let Some(l) = tile.label.as_ref() {
                    println!("blik: clip label {}: {l}", i + 1);
                }
            }
        }
        self.status = Some(format!(
            "screen {k} of {m}: PageDown / PageUp the next / previous screen, Tab the next tile"
        ));
    }
}
