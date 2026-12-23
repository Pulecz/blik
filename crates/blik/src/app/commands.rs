//! What each command does (`execute`), and the moves from one picture to the next.

use super::culling::CullAfter;
use super::exports::ShrinkPrompt;
use super::picture_view::{fade_left, Filter};
#[cfg(feature = "video")]
use super::video_view::video_path;
use crate::tree::Focus;
use crate::{grid, radius_for, window_items, App, PAN_STEP};
use blik_core::{batch, cull, Command, EditOp, Mode, Nav, ScaleMode};
use eframe::egui;
use std::time::Instant;

impl App {
    /// Hand the prefetch worker the window around the current cursor. Called after every cursor move or list
    /// mutation, and after the current image lands (its size may widen the radius); a no-op wake when the
    /// id-set is unchanged (the gen-gate keeps idle at ~0).
    pub(crate) fn refocus(&mut self) {
        let radius = radius_for(&self.prefetch, self.playlist.current_id(), self.cache_bytes);
        if radius != self.prefetch_radius {
            self.prefetch_radius = radius;
            if self.verbose {
                println!(
                    "blik: prefetch radius {radius} (cache_mb {})",
                    self.cache_bytes / (1024 * 1024)
                );
            }
        }
        // The collage's page (T-065): the cursor, the other cells, the next page.
        if let Some(ids) = self.collage_want() {
            let items = ids
                .into_iter()
                .filter_map(|id| self.playlist.get(id).map(|it| (id, it.source.clone())))
                .collect();
            self.prefetch.set_want(items);
            return;
        }
        let mut items = window_items(&self.playlist, radius);
        // The compare view's reference and pinned panes stay decoded while the active pane riffles
        // (D-136, T-331).
        if let Some(c) = &self.compare {
            for held in c.held() {
                if !items.iter().any(|(id, _)| *id == held) {
                    if let Some(it) = self.playlist.get(held) {
                        items.push((it.id, it.source.clone()));
                    }
                }
            }
        }
        self.prefetch.set_want(items);
    }

    /// Move the cursor to `next`, resetting the view + re-centering prefetch if it actually changed.
    pub(crate) fn go(&mut self, next: usize) {
        let next = match self.compare_pairs_target(next) {
            Some(active) => active,
            None => self.compare_skip(next),
        };
        if next != self.playlist.cursor() {
            self.playlist.go(next);
            // Mouse navigation bypasses execute(): neither a lossy-confirm nor a half-framed crop
            // survives leaving the image.
            self.pending_lossy = None;
            self.crop = None;
            self.on_current_changed();
        }
    }

    /// Move the grid cursor to where `to` finds it in the layout (T-512), for the row and page keys.
    fn grid_move(&mut self, to: impl Fn(&blik_core::grid_layout::Layout, usize) -> usize) {
        if let Some(last) = self.playlist.len().checked_sub(1) {
            self.grid_go(to(&self.grid_layout, self.playlist.cursor()).min(last));
        }
    }

    /// The current image changed (nav OR a cull auto-advance): reset the view to fit, restart the animation
    /// clock, and re-center the prefetch window.
    pub(crate) fn on_current_changed(&mut self) {
        self.zoom_settle();
        // Comparing, the view stays across pictures: riffle candidates at the zoom you check (D-136).
        if self.compare.is_none() {
            self.keep_view();
            self.view.reset();
            self.recall_view();
        }
        self.strip_pending = true;
        self.strip_shown = false;
        self.anim_base = Instant::now();
        self.anim_offset_ms = 0;
        self.playing = !self.paused;
        // Each picture gets its full slideshow interval, however it was reached (mpv's
        // image-display-duration counts per picture; a controller moves the cursor too).
        self.slide_timer.restart(Instant::now());
        self.refocus();
    }

    /// Toggle between the single-image viewer and the grid overview. Returning to the viewer re-centers the
    /// prefetch window on the (possibly moved) grid cursor.
    pub(crate) fn toggle_grid(&mut self) {
        self.mode = match self.mode {
            Mode::Grid => Mode::Viewer,
            _ => Mode::Grid,
        };
        if self.mode == Mode::Viewer {
            self.on_current_changed();
        } else {
            // the grid opens where the viewer has gone meanwhile
            self.grid_scroll_to_cursor = true;
            self.grid_painted = false;
        }
        // For headless key checks (the mpv profile's F8 / Shift+Enter, D-155).
        if self.verbose {
            println!(
                "blik: grid {}",
                if self.mode == Mode::Grid { "on" } else { "off" }
            );
        }
    }

    pub(crate) fn alert(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        if self.verbose {
            println!("blik: alert {msg}");
        }
        self.status = Some(msg);
        self.status_alert = true;
    }

    /// End of frame: start a new line's clock, fade an information line after `stays_for` it (one
    /// repaint wake at the fade, so an idle window draws nothing in between).
    pub(crate) fn settle_status(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if self.status_alert || self.status != self.status_shown {
            self.status_shown = self.status.clone();
            self.status_since = now;
            self.status_alert_shown = std::mem::take(&mut self.status_alert);
            self.status_sticky = self.status_alert_shown
                || self.status.as_deref().is_some_and(|s| s.contains(" ..."))
                || self.status_question_open();
            // which line the plate holds and whether it fades (h171: a question that faded)
            if self.verbose {
                if let Some(s) = self.status.as_deref() {
                    let how = if self.status_sticky {
                        "sticky"
                    } else {
                        "fades"
                    };
                    println!("blik: status line {how}: {s}");
                }
            }
        }
        let Some(line) = self.status.as_deref().filter(|_| !self.status_sticky) else {
            return;
        };
        match fade_left(line, now.duration_since(self.status_since)) {
            Some(left) => ctx.request_repaint_after(left),
            None => {
                self.status = None;
                self.status_shown = None;
                if self.verbose {
                    println!("blik: status faded");
                }
                ctx.request_repaint();
            }
        }
    }

    /// A question on the plate waits for its answer (T-388's close every tile): its line stays until it
    /// is answered, never faded (h171: a faded question's next click closed every tile unasked).
    fn status_question_open(&self) -> bool {
        #[cfg(feature = "video")]
        return self.tiles_question_open();
        #[cfg(not(feature = "video"))]
        false
    }

    /// Run one named command - the key -> command -> fn seam (DESIGN O-1).
    pub(crate) fn execute(&mut self, cmd: Command, ctx: &egui::Context) {
        // An alert stays until the next command (H-59); the command may set its own line.
        if self.status_sticky && !self.status.as_deref().is_some_and(|s| s.contains(" ...")) {
            self.status = None;
            self.status_shown = None;
            self.status_sticky = false;
            self.status_alert_shown = false;
        }
        // the card of the list's end (T-458) stands for its own key only
        if !matches!(cmd, Command::Next | Command::Prev) {
            self.list_end = None;
        }
        // Anything but an immediate write-back press drops a pending lossy confirm (write_edit itself
        // re-checks the image + op, so a different write key simply raises a fresh warning).
        if !matches!(
            cmd,
            Command::WriteRotateCW
                | Command::WriteRotateCCW
                | Command::WriteFlipHorizontal
                | Command::WriteFlipVertical
        ) {
            self.pending_lossy = None;
        }
        // D-333 (T-332): every guard in one function, which the palette's dimmed rows read too: a
        // view tile has no tree (D-260); compare (D-136) and the collage (D-141) keep their own
        // keys; a book's page is view-only (DESIGN 26); a spread's pair is two pictures (D-241); a
        // book in a folder's list is a file to cull, not a picture (D-237); a mode's command
        // outside its mode.
        if let Some(line) = self.refusal(cmd) {
            if self.verbose {
                println!("blik: {line}");
            }
            self.alert(line);
            return;
        }
        if !matches!(cmd, Command::ZoomIn | Command::ZoomOut) {
            self.zoom_settle();
        }
        if cmd != Command::Crop {
            self.end_crop_wait();
        }
        let last = self.playlist.len().saturating_sub(1);
        match cmd {
            // by a spread while spreads apply (T-180, D-241)
            Command::Next | Command::Prev => self.step_list(cmd, ctx),
            Command::First => self.grid_go(0),
            Command::Last => self.grid_go(last),
            Command::ScrollPageDown
            | Command::ScrollPageUp
            | Command::ScrollTop
            | Command::ScrollBottom => {
                if !self.strip_key(cmd) {
                    match cmd {
                        Command::ScrollPageDown => self.go(self.step_target(1)),
                        Command::ScrollPageUp => self.go(self.step_target(-1)),
                        Command::ScrollTop => self.go(0),
                        _ => self.go(last),
                    }
                }
            }
            Command::ZoomIn => self.zoom_key(true),
            Command::ZoomOut => self.zoom_key(false),
            Command::Fit => self.view.reset(),
            Command::ScaleFit => self.view.set_mode(ScaleMode::Fit),
            Command::ScaleFill => self.view.set_mode(ScaleMode::Fill),
            Command::ScaleActual => self.view.set_mode(ScaleMode::Actual),
            Command::ScaleWidth => self.view.set_mode(ScaleMode::Width),
            Command::ScaleHeight => self.view.set_mode(ScaleMode::Height),
            Command::RotateCW => self.view.rotate_cw(),
            Command::RotateCCW => self.view.rotate_ccw(),
            Command::WriteRotateCW => self.write_edit(EditOp::RotateCW, ctx),
            Command::WriteRotateCCW => self.write_edit(EditOp::RotateCCW, ctx),
            Command::WriteFlipHorizontal => self.write_edit(EditOp::FlipHorizontal, ctx),
            Command::WriteFlipVertical => self.write_edit(EditOp::FlipVertical, ctx),
            Command::Crop => self.enter_crop(),
            Command::CompareToggle
            | Command::CompareSwap
            | Command::ComparePromote
            | Command::CompareBlink
            | Command::CompareFlip
            | Command::CompareLink
            | Command::CompareLinkMode
            | Command::ComparePin
            | Command::CompareUnpin
            | Command::CompareNextPane => self.compare_command(cmd),
            Command::CollageToggle
            | Command::CollageLayout
            | Command::CollageMore
            | Command::CollageFewer
            | Command::CollageLeft
            | Command::CollageRight
            | Command::CollageUp
            | Command::CollageDown
            | Command::CollagePageNext
            | Command::CollagePagePrev
            | Command::CollageSlideshowMode
            | Command::CollageOpen
            | Command::CollageLayoutTo(_) => self.collage_command(cmd),
            Command::TilesToggle
            | Command::TileNext
            | Command::TilePrev
            | Command::TileLeft
            | Command::TileRight
            | Command::TileUp
            | Command::TileDown
            | Command::TileFill
            | Command::TileClose
            | Command::TilesLayout
            | Command::TileBig
            | Command::TileMoveLeft
            | Command::TileMoveRight
            | Command::TileMoveUp
            | Command::TileMoveDown
            | Command::TileGrow
            | Command::TileShrink
            | Command::TilesPauseAll
            | Command::TilesSound
            | Command::TilesReorder
            | Command::TilesCloseAll
            | Command::ClipScreenNext
            | Command::ClipScreenPrev
            | Command::ClipPick
            | Command::ClipPickSame
            | Command::TilesLayoutTo(_) => {
                #[cfg(feature = "video")]
                self.tiles_command(cmd, ctx);
                #[cfg(not(feature = "video"))]
                self.alert(format!("{}: this build plays no videos", cmd.name()));
            }
            Command::SlideshowSlower | Command::SlideshowFaster => {
                let faster = cmd == Command::SlideshowFaster;
                self.slideshow_secs = blik_core::slideshow::stepped(
                    self.slideshow_secs,
                    self.slideshow_cfg.step,
                    faster,
                );
                self.status = Some(format!("slideshow {:.1} s", self.slideshow_secs));
                if self.verbose {
                    println!("blik: slideshow_secs={:.1}", self.slideshow_secs);
                }
            }
            Command::SlideshowShuffle => {
                let on = !self.slide_order.shuffle;
                self.slide_order.set_shuffle(on);
                self.status = Some(if on {
                    "slideshow shuffled (each picture once a round)".to_string()
                } else {
                    "slideshow in order".to_string()
                });
            }
            Command::Shrink => {
                let n = self.batch_cfg.shrink_size;
                let op = batch::Op::Shrink {
                    size: (n, n),
                    fill: None,
                    max_bytes: None,
                };
                self.start_export(op, None, false, ctx);
            }
            Command::CopyImage | Command::CopyPath => {
                self.copy_to_clipboard(cmd == Command::CopyImage)
            }
            Command::Reload => self.reload_shown(),
            Command::OpenWithMenu => {
                if self.playlist.current().is_some() {
                    self.open_menu = Some(blik_core::open_with::menu(&self.open_with));
                }
            }
            Command::OpenWith(n) => match self.open_with.get(usize::from(n) - 1).cloned() {
                Some(entry) => self.open_with_entry(&entry, ctx),
                None => self.alert(format!(
                    "open_with_{n}: no [open_with] entry {n} in the config (o lists the apps)"
                )),
            },
            Command::ToggleFullscreen => {
                let on = ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!on));
                if on {
                    if let Some(m) = self.pre_fullscreen_mode.take() {
                        self.view.set_mode(m);
                    }
                } else {
                    self.pre_fullscreen_mode = Some(self.view.mode);
                    self.view.set_mode(self.fullscreen_fit);
                }
            }
            // mpv's Esc (D-154): leave fullscreen; windowed, nothing. Over the tiles a filled tile
            // goes back to its cell first (T-207, D-259).
            Command::FullscreenOff => {
                // T-365 (D-359): the reorder mode first, its order unchanged
                #[cfg(feature = "video")]
                let unfilled = self.tiles_reorder_cancel() || self.tiles_unfill();
                #[cfg(not(feature = "video"))]
                let unfilled = false;
                if !unfilled && ctx.input(|i| i.viewport().fullscreen).unwrap_or(false) {
                    self.execute(Command::ToggleFullscreen, ctx);
                }
            }
            Command::ToggleFilter => {
                self.filter = match self.filter {
                    Filter::Auto => Filter::Nearest,
                    Filter::Nearest => Filter::Linear,
                    Filter::Linear => Filter::Auto,
                };
                self.status = Some(
                    match self.filter {
                        Filter::Auto => "filter: auto (smooth up to 200%, sharp pixels above)",
                        Filter::Nearest => "filter: nearest (sharp pixels)",
                        Filter::Linear => "filter: linear (smooth)",
                    }
                    .to_string(),
                );
            }
            Command::OpenFile | Command::OpenFolder | Command::SaveCopy => {
                self.open_dialog(cmd, ctx)
            }
            Command::SetChrome(c) => self.set_chrome(c),
            Command::MenuBar => self.toggle_menu_bar(ctx),
            Command::Help => {
                #[cfg(feature = "video")]
                {
                    // D-245: mpv's keys in the help wherever the list holds a video
                    self.help_video = self.videos_on
                        && self
                            .playlist
                            .items()
                            .iter()
                            .any(|it| video_path(&it.source).is_some());
                }
                let mode = if self.tiles_on() {
                    Mode::Tiles
                } else if self.tree.focused() {
                    Mode::Tree
                } else if self.video_shown().is_some() {
                    Mode::Video
                } else if self.compare.is_some() {
                    Mode::Compare
                } else if self.collage.is_some() && self.mode == Mode::Viewer {
                    Mode::Collage
                } else {
                    self.mode
                };
                if self.verbose {
                    #[cfg(feature = "video")]
                    let extra = if self.help_video {
                        ", video section"
                    } else {
                        ""
                    };
                    #[cfg(not(feature = "video"))]
                    let extra = "";
                    println!("blik: help {}{extra}", mode.name());
                }
                self.help = Some(mode);
            }
            Command::OptimizeMarked
            | Command::StripMarked
            | Command::OrientMarked
            | Command::RecompressMarked => self.confirm_fix(cmd),
            Command::ShrinkPrompt => {
                if self.export.is_some() {
                    self.alert("an export is still running".to_string());
                } else {
                    let n = self.batch_cfg.shrink_size;
                    self.shrink_prompt = Some(ShrinkPrompt {
                        text: n.to_string(),
                        first_frame: true,
                        error: None,
                    });
                }
            }
            Command::Convert => {
                if self.export.is_some() {
                    self.alert("an export is still running".to_string());
                } else {
                    self.convert_chooser = Some(0);
                }
            }
            Command::VideoTools => self.open_video_tools(),
            Command::TogglePlay => self.set_paused(!self.paused),
            Command::FramePrev => self.frame_step(-1),
            Command::FrameNext => self.frame_step(1),
            Command::ToggleInfo => self.toggle_info(),
            Command::VideoStats => {
                // on the tiles: the focused tile's mpv (T-231, D-278)
                #[cfg(feature = "video")]
                if self.video_tiles.is_some() {
                    if let Some(v) = self.tiles_focused_video() {
                        v.command_soon(&["script-binding", "stats/display-stats-toggle"]);
                        return;
                    }
                }
                #[cfg(feature = "video")]
                if let Some(v) = self.video.as_ref().filter(|_| self.video_shown().is_some()) {
                    v.command_soon(&["script-binding", "stats/display-stats-toggle"]);
                    return;
                }
                self.alert("video_stats: on a video only".to_string());
            }
            Command::LutNext => self.lut_next(),
            Command::PeakingToggle => self.peaking_toggle(),
            Command::Loupe => self.loupe_step(),
            Command::ToggleSlideshow => {
                self.slideshow_quiet = false;
                self.slideshow = !self.slideshow;
                self.slide_timer.restart(Instant::now());
                self.status = Some(if self.slideshow {
                    format!("slideshow on ({:.1}s)", self.slideshow_secs)
                } else {
                    "slideshow off".to_string()
                });
            }
            Command::PanLeft => self.view.pan_by(-PAN_STEP, 0.0),
            Command::PanRight => self.view.pan_by(PAN_STEP, 0.0),
            Command::PanUp => self.view.pan_by(0.0, -PAN_STEP),
            Command::PanDown => self.view.pan_by(0.0, PAN_STEP),
            Command::ScaleCycleNext => self.view.cycle_mode(),
            Command::ScaleCyclePrev => self.view.cycle_mode_rev(),
            Command::GridUp => self.grid_move(|l, i| l.up(i)),
            Command::GridDown => self.grid_move(|l, i| l.down(i)),
            Command::GridPageUp => {
                let h = self.grid_view_h;
                self.grid_move(|l, i| l.page(i, h, false));
            }
            Command::GridPageDown => {
                let h = self.grid_view_h;
                self.grid_move(|l, i| l.page(i, h, true));
            }
            Command::GridNames => {
                // the selected cell keeps its top where it is, as at a change of the size
                let at = self.playlist.cursor();
                let anchor = grid::anchor_at(&self.grid_layout, at, 0.0, self.grid_scroll_y);
                self.grid_zoom.anchor = Some(anchor);
                self.grid_scroll_to_cursor = true;
                self.grid_names.on = !self.grid_names.on;
            }
            Command::GridLarger | Command::GridSmaller => {
                let larger = cmd == Command::GridLarger;
                if self.mode != Mode::Grid {
                    self.alert(format!("{}: in the grid only", cmd.name()));
                    return;
                }
                // the cursor's cell keeps its top where it is; the next frame scrolls it into view
                // if the larger cells pushed it out
                let at = self.playlist.cursor();
                let anchor = grid::anchor_at(&self.grid_layout, at, 0.0, self.grid_scroll_y);
                if self.grid_zoom.step(larger, anchor, "key") {
                    self.grid_scroll_to_cursor = true;
                    self.status = Some(format!("cells {} px", self.grid_zoom.cell()));
                } else {
                    let end = if larger { "largest" } else { "smallest" };
                    self.status = Some(format!(
                        "cells at their {end}, {} px",
                        self.grid_zoom.cell()
                    ));
                }
                ctx.request_repaint();
            }
            Command::Trash | Command::DeletePermanent => {
                if !self.disk_busy() && !self.batch_busy() {
                    let ids = self.cull_ids();
                    let permanent = cmd == Command::DeletePermanent;
                    let job = cull::plan_trash(&self.playlist, &ids, permanent, &self.companions);
                    self.run_cull(job, CullAfter::Act, ctx);
                }
            }
            Command::Undo | Command::Redo if self.bulk.is_some() => {
                self.alert("a bulk rotate / flip is still running".to_string())
            }
            Command::Undo | Command::Redo if self.disk_busy() => {}
            Command::Undo => self.undo(ctx),
            Command::Redo => self.redo(ctx),
            Command::MoveToTarget(n) | Command::CopyToTarget(n) => {
                if self.cull_gate() && !self.disk_busy() && !self.batch_busy() {
                    let copy = matches!(cmd, Command::CopyToTarget(_));
                    let job = cull::plan_targets(
                        &self.playlist,
                        &self.cull_ids(),
                        &self.targets,
                        n,
                        copy,
                        &self.companions,
                    );
                    self.run_cull(job, CullAfter::Act, ctx);
                }
            }
            Command::ToggleCullArm => {
                self.cull_armed = !self.cull_armed;
                self.status = Some(if self.cull_armed {
                    "CULL ARMED - 1-9 move, c locks".to_string()
                } else {
                    "cull locked".to_string()
                });
            }
            Command::MarkToggle => {
                if let Some(id) = self.playlist.current_id() {
                    self.playlist.mark_toggle(id);
                    self.status = Some(format!("{} marked", self.playlist.marked_count()));
                    if self.verbose {
                        println!("blik: marked {}", self.playlist.marked_count());
                    }
                }
            }
            Command::MarkClear => {
                self.playlist.clear_marks();
                self.status = Some("marks cleared".to_string());
                if self.verbose {
                    println!("blik: marked 0");
                }
            }
            // T-329 (D-341 R1): marks are one bit in memory, no file work, so neither goes into
            // the undo history
            Command::MarkRange => match self.mark_range_shown() {
                Some(added) => {
                    let n = self.playlist.marked_count();
                    self.status = Some(format!("{n} marked ({added} added by the range)"));
                    if self.verbose {
                        println!("blik: marked {n} (range +{added})");
                    }
                }
                None => {
                    self.alert("mark a range: mark a picture first (m), then go to the other end")
                }
            },
            Command::MarkInvert => {
                self.invert_marks_shown();
                let n = self.playlist.marked_count();
                let hidden = self.list_filter.hidden();
                self.status = Some(if hidden > 0 {
                    format!("{n} marked (inverted; the {hidden} the filter hides keep theirs)")
                } else {
                    format!("{n} marked (inverted)")
                });
                if self.verbose {
                    println!("blik: marked {n} (inverted)");
                }
            }
            Command::SortNext => self.sort_next(ctx),
            Command::MarkBelow => self.mark_below(),
            Command::MarkDupesKeepSharpest => self.mark_dupes_keep_sharpest(ctx),
            Command::BurstFold => self.burst_fold(ctx),
            Command::BurstSwapMarks => self.burst_swap_marks(ctx),
            Command::FilterBar => self.filter_bar_key(ctx),
            Command::FilterStars => self.filter_stars(ctx),
            Command::GroupNext => self.group_jump(true),
            Command::GroupPrev => self.group_jump(false),
            Command::RenameMarked => self.rename_marked(ctx),
            Command::DateFoldersMarked => self.datefolders_marked(ctx),
            // Enter on a comic book in a folder's list opens it, on a picture it toggles the grid
            // (T-182, D-237: the owner's choice of two meanings for one key).
            // a key on a folded burst opens it (T-463); the button goes back to the picture
            Command::ToggleGrid if self.key_now.is_some() && self.burst_opens(ctx) => {}
            Command::ToggleGrid => match self.book_under_cursor() {
                Some(book) => self.open_book(book),
                None => self.toggle_grid(),
            },
            Command::LeaveBook => self.leave_book(),
            Command::SpreadToggle => self.spread_toggle(),
            Command::SpreadShift => self.spread_shift(),
            Command::ReadingOrder => self.reading_order(),
            // --- folder tree (v0.5) ---
            Command::ToggleTree => {
                let dir = self.cur_dir.clone();
                self.tree.toggle(&dir);
            }
            Command::TreeHop => self.tree.hop(),
            Command::TreeUp => self.tree.nav(Nav::Up),
            Command::TreeDown => self.tree.nav(Nav::Down),
            Command::TreePageUp => self.tree.nav(Nav::PageUp(self.tree.page_rows())),
            Command::TreePageDown => self.tree.nav(Nav::PageDown(self.tree.page_rows())),
            Command::TreeHome => self.tree.nav(Nav::Home),
            Command::TreeEnd => self.tree.nav(Nav::End),
            Command::TreeExpand => self.tree.nav(Nav::ExpandOrChild),
            Command::TreeCollapse => self.tree.nav(Nav::CollapseOrParent),
            Command::TreeToggleExpand => self.tree.nav(Nav::Toggle),
            Command::TreeOpen | Command::TreeOpenRecursive => {
                if let Some(dir) = self.tree.cursor_dir() {
                    self.open_folder(dir, matches!(cmd, Command::TreeOpenRecursive));
                    self.tree.focus = Focus::Content;
                }
            }
            Command::SetTarget(n) => {
                if let Some(dir) = self.tree.cursor_dir() {
                    self.set_target(n, dir);
                }
            }
            Command::TreeNewFolder => {
                self.tree.open_prompt_here();
            }
            Command::TreeToggleHidden => self.tree.toggle_hidden(),
            Command::TreeToggleCounts => {
                self.tree.counts_on = !self.tree.counts_on;
                self.status = Some(if self.tree.counts_on {
                    "folder counts on".to_string()
                } else {
                    "folder counts off".to_string()
                });
            }
            Command::Recent => {
                if let Err(e) = self.tree.open_recent() {
                    self.alert(e);
                }
            }
            Command::Palette => self.open_palette(ctx),
            Command::OrderTo(pick) => self.order_to(pick, ctx),
            Command::FilterTo(f) => self.filter_set(f, ctx),
            Command::Theme(pick) => self.theme_to(pick.theme(), ctx),
            Command::ColourManagementToggle => self.colour_management_toggle(ctx),
            Command::StatsReport => self.open_stats(ctx),
            #[cfg(feature = "video")]
            Command::TileSoundTo(sound) => self.tile_sound_to(sound, ctx),
            #[cfg(not(feature = "video"))]
            Command::TileSoundTo(_) => {}
            Command::Quit => self.request_quit(ctx),
        }
    }
}
