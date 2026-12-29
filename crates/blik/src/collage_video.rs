//! The collage's video cells (T-209, D-262, DESIGN 16 "Video cells"): a cell holding a video plays it
//! through a libmpv core of its own, at most [`CAP`] at once (the cursor's cell first, then the page
//! order), each drawn into its own texture at its cell's size; the other video cells show the grid's
//! still frame. A video loops in its cell. The sound follows `[video] tile_sound`; the wheel over a
//! playing cell goes to its core, where mpv's own binding sets that cell's volume.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui;

use blik_core::config::TileSound;
use blik_core::ItemId;

use crate::{video, video_path, App};

/// At most this many cells play at once (the owner, 2026-11-08: "6"; S27 measured six 1080p cores in
/// one window with no dropped frame).
pub(crate) const CAP: usize = 6;

/// One playing cell's core.
struct Cell {
    id: ItemId,
    video: video::Video,
    tex: Option<egui::TextureId>,
    /// The mute last set on its core (None: not yet).
    muted: Option<bool>,
    /// Whether it played once (D-262: the slideshow replaces a video cell only after one full play).
    round: Round,
    /// T-277: the cell shows its core's texture (it holds a video frame); its still until then.
    shown: bool,
    /// The volume last heard (the verbose line names a change).
    #[cfg(feature = "ipc")]
    volume: Option<f64>,
}

/// How long a video of one picture stands before it has been seen.
const STANDS: Duration = Duration::from_secs(1);

/// One full play of a looping video, as its core's time tells it (audit entry 24).
#[derive(Default)]
struct Round {
    furthest: f64,
    /// The time last seen and since when.
    at: Option<(f64, Instant)>,
    done: bool,
}

/// What a cell's core says of its video at one moment.
struct Now {
    time: Option<f64>,
    length: Option<f64>,
    /// How many starts and seeks have ended (`Video::seeks_ended`).
    starts: u64,
    /// Its picture is there and it is not paused.
    plays: bool,
}

impl Round {
    /// True once, when the video has been seen whole: its time fell back, or its core began again from the start (a
    /// video under half a second falls back by less than the time's own steps), or it stands on its only picture.
    fn seen(&mut self, now: &Now, when: Instant) -> bool {
        let t = now.time.unwrap_or(0.0);
        let back = t + 0.5 < self.furthest || now.starts > 1;
        self.furthest = self.furthest.max(t);
        if !now.plays || self.at.is_none_or(|(was, _)| was != t) {
            self.at = Some((t, when));
        }
        let stands = now.length.is_none_or(|l| l < STANDS.as_secs_f64())
            && self.at.is_some_and(|(_, since)| when - since >= STANDS);
        let first = !self.done && (back || stands);
        self.done |= first;
        first
    }
}

/// The playing cells of this view's collage; empty without a collage page.
#[derive(Default)]
pub(crate) struct CellCores {
    cells: Vec<Cell>,
    /// Numbers the cores this view started, for their log files (`-cellN`).
    started: usize,
    /// A core would not start (no glow, libmpv missing): no retry until the collage closes.
    failed: bool,
    /// Cells on the page whose file libmpv was not given (T-579): asked again every frame, each time with a new core.
    refused: Vec<ItemId>,
    /// The last `blik: collage playing` line (printed on a change only).
    printed: String,
}

impl CellCores {
    /// Every core ends (the collage closed, the view closed).
    /// D-328: every cell's close begun at once, so stuck cores cost one `CLOSE_WAIT` in all.
    pub(crate) fn begin_closes(&mut self) {
        for c in &mut self.cells {
            c.video.begin_close();
        }
    }

    /// Another tile fills the tiles window (T-363, D-276): every playing cell pauses; the ones that
    /// played are returned for `release`.
    pub(crate) fn hold(&mut self) -> Vec<ItemId> {
        let mut held = Vec::new();
        for c in &self.cells {
            if c.video.paused() != Some(true) {
                c.video.set_soon("pause", "yes");
                held.push(c.id);
            }
        }
        held
    }

    /// The fill ended: the cells `hold` paused play again (a cell gone since is skipped).
    pub(crate) fn release(&mut self, ids: &[ItemId]) {
        for c in &self.cells {
            if ids.contains(&c.id) {
                c.video.set_soon("pause", "no");
            }
        }
    }

    pub(crate) fn close_all(&mut self, verbose: bool) {
        self.begin_closes();
        for c in &mut self.cells {
            c.video.close(&format!("collage cell {}", c.id));
            if verbose {
                println!("blik: collage cell stop {}", c.id);
            }
        }
        self.cells.clear();
        self.failed = false;
        self.refused.clear();
        self.printed.clear();
    }
}

/// What a collage cell shows when it holds a video.
pub(crate) enum VideoCell {
    /// Its core's frame, drawn over the whole cell (libmpv letterboxes inside it).
    Playing(egui::TextureId),
    /// The grid's still frame, fit inside the cell.
    Still(egui::TextureHandle),
    /// Neither yet.
    Waiting,
}

fn cell_log(path: &std::path::Path, n: usize) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(format!("-cell{n}"));
    PathBuf::from(s)
}

impl App {
    /// The file a collage cell plays, when its item is a video and videos are on.
    fn cell_video(&self, id: ItemId) -> Option<PathBuf> {
        if !self.videos_on {
            return None;
        }
        self.playlist
            .get(id)
            .and_then(|it| video_path(&it.source))
            .map(std::path::Path::to_path_buf)
    }

    /// Once a frame, before the window paints (from `video_frame`, for the window and for every view
    /// tile): the cores of the cells that play start and stop, their sound follows the cursor, the
    /// wheel over a cell goes to its core, and each core renders at the size its cell had last frame,
    /// never before the cell has a rectangle (H-112).
    pub(crate) fn collage_video_frame(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let verbose = self.verbose;
        let shown = self.collage_shown_cells();
        if shown.is_empty() {
            let c = &self.cell_cores;
            if !c.cells.is_empty() || c.failed || !c.refused.is_empty() {
                self.cell_cores.close_all(verbose);
            }
            return;
        }
        let files: Vec<Option<PathBuf>> =
            shown.iter().map(|(id, _)| self.cell_video(*id)).collect();
        let videos: Vec<bool> = files.iter().map(Option::is_some).collect();
        let cur = self.playlist.current_id();
        let cursor = shown.iter().position(|(id, _)| Some(*id) == cur);
        // a page turned away from forgets what was refused on it
        let refused = &mut self.cell_cores.refused;
        refused.retain(|r| shown.iter().any(|(id, _)| id == r));
        let mut plays = videos.clone();
        for (plays, (id, _)) in plays.iter_mut().zip(&shown) {
            *plays &= !refused.contains(id);
        }
        let want = blik_core::collage::playing_cells(&plays, cursor, CAP);
        let want_ids: Vec<ItemId> = want.iter().map(|i| shown[*i].0).collect();
        // the still frames of the page's video cells (the grid's pool; unchanged lists cost nothing)
        let stills: Vec<(ItemId, blik_core::Source)> = shown
            .iter()
            .zip(&videos)
            .filter(|(_, v)| **v)
            .filter_map(|((id, _), _)| self.playlist.get(*id).map(|it| (*id, it.source.clone())))
            .collect();
        // the small tier: the collage's stills stay what they were before the grid's tiers (T-307)
        self.thumbs.set_want(stills, blik_core::thumbs::TIERS[0]);
        // cores no longer wanted end (a page turn, the cursor on a seventh video)
        self.cell_cores.cells.retain_mut(|c| {
            let keep = want_ids.contains(&c.id);
            if !keep {
                c.video.close(&format!("collage cell {}", c.id));
                if verbose {
                    println!("blik: collage cell stop {}", c.id);
                }
            }
            keep
        });
        let sound_all = self.tiles_cfg.sound == TileSound::All;
        let has_sound = !self.view_muted;
        // new cores, muted before their file so none plays a moment of sound it should not
        for i in &want {
            let id = shown[*i].0;
            if self.cell_cores.failed || self.cell_cores.cells.iter().any(|c| c.id == id) {
                continue;
            }
            let Some(file) = files[*i].as_ref() else {
                continue;
            };
            let Some(setup) = self.video_setup.as_ref() else {
                self.cell_cores.failed = true;
                self.alert(crate::video::need_glow());
                break;
            };
            self.cell_cores.started += 1;
            let log = self
                .mpv_cfg
                .log_file
                .as_deref()
                .map(|p| cell_log(p, self.cell_cores.started));
            match video::Video::new(
                setup,
                ctx,
                &self.mpv_cfg,
                video::Role::Cell,
                log.as_deref(),
                &Default::default(),
                verbose,
            ) {
                Ok(mut v) => {
                    v.set_event_kind("cell");
                    v.set("loop-file", "inf");
                    let mute = !sound_all && !(has_sound && Some(id) == cur);
                    if !sound_all {
                        v.set("mute", if mute { "yes" } else { "no" });
                    }
                    if !v.load_list(&[file.as_os_str().to_owned()]) {
                        let why = v.refusal();
                        v.close(&format!("collage cell {id}"));
                        let why = why.unwrap_or_else(|| file.display().to_string());
                        self.alert(format!("cannot open: {why}"));
                        self.cell_cores.refused.push(id);
                        continue;
                    }
                    if verbose {
                        println!(
                            "blik: collage cell plays {id} at {i} mute {}",
                            if mute { "yes" } else { "no" }
                        );
                    }
                    self.cell_cores.cells.push(Cell {
                        id,
                        video: v,
                        tex: None,
                        muted: (!sound_all).then_some(mute),
                        round: Round::default(),
                        shown: false,
                        #[cfg(feature = "ipc")]
                        volume: None,
                    });
                }
                Err(e) => {
                    eprintln!("blik: {e}");
                    self.alert(e);
                    self.cell_cores.failed = true;
                    break;
                }
            }
        }
        self.broken_cells();
        // the sound follows the cursor (`focused`); `all` leaves each core's own mute (D-230)
        if !sound_all {
            for c in &mut self.cell_cores.cells {
                let mute = !(has_sound && Some(c.id) == cur);
                if c.muted != Some(mute) {
                    c.video.set_soon("mute", if mute { "yes" } else { "no" });
                    c.muted = Some(mute);
                    if verbose {
                        println!(
                            "blik: collage cell sound {} {}",
                            c.id,
                            if mute { "off" } else { "on" }
                        );
                    }
                }
            }
        }
        // the wheel over a playing cell: its core's own binding (mpv 0.41: add volume 2 / -2)
        let over = ctx.pointer_hover_pos();
        for e in ctx.input(|i| i.events.clone()) {
            if let egui::Event::MouseWheel { unit, delta, .. } = e {
                if delta.y == 0.0 {
                    continue;
                }
                let hit = over.and_then(|p| shown.iter().find(|(_, r)| r.contains(p)));
                if let Some(c) =
                    hit.and_then(|(id, _)| self.cell_cores.cells.iter().find(|c| c.id == *id))
                {
                    for up in crate::strip_parts::wheel_step(ctx, "collage", unit, delta.y) {
                        c.video.key(if up { "WHEEL_UP" } else { "WHEEL_DOWN" });
                    }
                }
            }
        }
        // each core renders at its cell's size (a reshaped cell is cleared and drawn again in `frame`)
        let ppp = ctx.pixels_per_point();
        for c in &mut self.cell_cores.cells {
            let Some((_, r)) = shown.iter().find(|(id, _)| *id == c.id) else {
                continue;
            };
            let size = (
                (r.width() * ppp).round() as i32,
                (r.height() * ppp).round() as i32,
            );
            if size.0 < 1 || size.1 < 1 {
                continue;
            }
            c.tex = Some(c.video.frame(frame, size));
            if !c.shown && c.video.video_drawn() {
                c.shown = true;
                if verbose {
                    println!("blik: collage cell first frame {}", c.id);
                }
            }
            let now = Now {
                time: c.video.time_pos(),
                length: c.video.duration(),
                starts: c.video.seeks_ended(),
                plays: c.shown && c.video.paused() != Some(true),
            };
            if c.round.seen(&now, Instant::now()) && verbose {
                println!("blik: collage cell looped {}", c.id);
            }
            #[cfg(feature = "ipc")]
            if let Some(vol) = c.video.observed("volume").and_then(|v| v.as_f64()) {
                if c.volume.is_some_and(|old| old != vol) && verbose {
                    println!("blik: collage cell volume {} {vol}", c.id);
                }
                c.volume = Some(vol);
            }
        }
        // the playing cells and where they draw, for the checks (on a change only)
        if verbose {
            let line = format!(
                "blik: collage playing {}",
                self.cell_cores
                    .cells
                    .iter()
                    .filter_map(|c| {
                        shown.iter().find(|(id, _)| *id == c.id).map(|(id, r)| {
                            format!(
                                "{id}:{},{},{},{}",
                                r.min.x.round(),
                                r.min.y.round(),
                                r.width().round(),
                                r.height().round()
                            )
                        })
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            if line != self.cell_cores.printed {
                println!("{line}");
                self.cell_cores.printed = line;
            }
        }
    }

    /// The cells whose file libmpv gave up on (audit entry 11): their cores end, and nothing waits for them.
    fn broken_cells(&mut self) {
        let mut said = Vec::new();
        self.cell_cores.cells.retain_mut(|c| {
            let Some(why) = c.video.take_broken() else {
                return true;
            };
            c.video.close(&format!("collage cell {}", c.id));
            said.push((c.id, why));
            false
        });
        for (id, why) in said {
            let name = self.cell_video(id).map(|p| crate::file_name_of(&p));
            let line = format!("cannot play {}: {why}", name.unwrap_or_default());
            if self.verbose {
                println!("blik: collage cell {id}: {line}");
            }
            self.alert(line);
            self.cell_cores.refused.push(id);
        }
    }

    /// `[video] tile_sound` changed for the session (T-340): under "all" no cell is muted by blik, under
    /// "focused" the next frame mutes all but the cursor's cell (a cell's `muted` None is set again).
    pub(crate) fn cells_sound_to(&mut self, sound: TileSound) {
        let all = sound == TileSound::All;
        for c in &mut self.cell_cores.cells {
            if all && c.muted == Some(true) {
                c.video.set_soon("mute", "no");
            }
            c.muted = None;
        }
    }

    /// What a video cell shows now; None for a picture's cell.
    pub(crate) fn collage_video_cell(
        &mut self,
        id: ItemId,
        ctx: &egui::Context,
    ) -> Option<VideoCell> {
        self.cell_video(id)?;
        if let Some(c) = self.cell_cores.cells.iter().find(|c| c.id == id) {
            // the core's texture once it holds a video frame; the still until then (T-277: mpv
            // reports a position before its first frame, and the texture is black up to that frame:
            // a page turn beside other work showed the cells black for a second)
            if let (Some(tex), true) = (c.tex, c.shown) {
                return Some(VideoCell::Playing(tex));
            }
        }
        if let Some((tex, _)) = self.cell_tex.get(&id) {
            return Some(VideoCell::Still(tex.clone()));
        }
        let Some(thumb) = self.thumbs.get(id, blik_core::thumbs::TIERS[0]) else {
            return Some(VideoCell::Waiting);
        };
        let color = egui::ColorImage::from_rgba_unmultiplied(
            [thumb.width as usize, thumb.height as usize],
            &thumb.rgba,
        );
        let tex = ctx.load_texture(
            format!("cellstill{id}"),
            color,
            egui::TextureOptions::LINEAR,
        );
        self.cell_tex.insert(id, (tex.clone(), None));
        Some(VideoCell::Still(tex))
    }

    /// A video cell's shape for the layout: its core's aspect, else its still frame's.
    pub(crate) fn collage_video_aspect(&self, id: ItemId) -> Option<f32> {
        self.cell_video(id)?;
        if let Some(a) = self
            .cell_cores
            .cells
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.video.aspect())
        {
            return Some(a);
        }
        self.thumbs
            .get(id, blik_core::thumbs::TIERS[0])
            .filter(|t| t.width > 0 && t.height > 0)
            .map(|t| t.width as f32 / t.height as f32)
    }

    /// The slideshow waits (D-262): a video cell it would replace has not played once to its end.
    pub(crate) fn collage_videos_hold(&self) -> bool {
        self.collage_replaced_ids().iter().any(|id| {
            self.cell_cores
                .cells
                .iter()
                .any(|c| c.id == *id && !c.round.done)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Audit entry 24: a video under half a second, one of a single picture, and a long one.
    #[test]
    fn a_cell_has_been_seen_after_one_play_however_short() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let say = |time: f64, length: f64, starts: u64| Now {
            time: Some(time),
            length: Some(length),
            starts,
            plays: true,
        };
        // 0.4 s: its time never falls back by half a second, its core begins again
        let mut r = Round::default();
        assert!(!r.seen(&say(0.0, 0.4, 1), at(0)));
        assert!(!r.seen(&say(0.36, 0.4, 1), at(360)));
        assert!(r.seen(&say(0.0, 0.4, 2), at(400)));
        assert!(!r.seen(&say(0.36, 0.4, 2), at(760)), "once");
        assert!(r.done);
        // one picture: nothing begins again, nothing moves
        let mut r = Round::default();
        assert!(!r.seen(&say(0.0, 0.04, 1), at(0)));
        assert!(!r.seen(&say(0.0, 0.04, 1), at(990)));
        assert!(r.seen(&say(0.0, 0.04, 1), at(1000)));
        // while it is paused, or its picture is not there yet, it has not been seen
        let mut r = Round::default();
        for ms in [0, 2000, 4000] {
            let held = Now {
                plays: false,
                ..say(0.0, 0.04, 1)
            };
            assert!(!r.seen(&held, at(ms)));
        }
        assert!(!r.seen(&say(0.0, 0.04, 1), at(4500)));
        assert!(r.seen(&say(0.0, 0.04, 1), at(5000)));
        // a long one that stutters for a second is not over; one that falls back is
        let mut r = Round::default();
        assert!(!r.seen(&say(3.0, 60.0, 1), at(0)));
        assert!(!r.seen(&say(3.0, 60.0, 1), at(3000)));
        assert!(r.seen(&say(0.1, 60.0, 1), at(3100)));
    }
}
