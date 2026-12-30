//! Leaving blik: what a quit waits for (a write, a video's end), the question before it, the window's end.

use super::video_view::Host;
use crate::{rename, signals, style, App};
use eframe::egui;
use std::time::Instant;

/// Said while a quit waits for an export.
const QUIT_WAITS_FOR_EXPORT: &str = "blik closes when the export is done; quit again to end it";

/// Said while a quit waits for a new video.
pub(super) const QUIT_WAITS_FOR_VIDEO: &str =
    "blik closes when the video is done; quit again to stop it";

impl App {
    /// Quit, unless a target slot changed this session and the user has not yet said what to do with it:
    /// then the Save / Forget / Stay prompt opens instead (DESIGN sec 5 Cull: runtime targets persist in
    /// the state file only on request).
    pub(crate) fn request_quit(&mut self, ctx: &egui::Context) {
        if self.wait_before_quit() {
            return;
        }
        // a view tile closes without the targets prompt: the window's own quit asks it (T-208); a
        // signal quits without it too, as mpv does (T-204)
        if self.targets != self.targets_loaded
            && !self.exit_dialog
            && self.host == Host::Window
            && !self.signalled
        {
            self.exit_dialog = true;
        } else {
            self.quit_now(ctx);
        }
    }

    /// A worker writes files that quitting now would cut in half: a cull op, a write-back, one over the marked
    /// pictures (T-575), an undo of them (T-623), a rename; a copy saved, a PNG for another program or its way back (T-622). An export is asked
    /// for on its own ([`Self::wait_before_quit`]).
    fn writing(&self) -> bool {
        self.cull.is_some()
            || self.edit_run.is_some()
            || self.bulk.is_some()
            || self.undo_run.is_some()
            || !self.saves.is_empty()
            || self.png_copy.is_some()
            || self.png_backs.iter().any(|b| b.job.is_some())
            || matches!(self.rename, Some(rename::RenameRun::Working(_)))
    }

    /// ffmpeg makes a video, which can take minutes.
    fn making_video(&self) -> bool {
        #[cfg(feature = "video")]
        return self.video_tool.is_some();
        #[cfg(not(feature = "video"))]
        false
    }

    /// Whether the quit waits: blik closes when what a worker writes has landed ([`Self::quit_if_asked`]). An export and
    /// a new video are waited for too, until the quit is asked for again: the export then ends with the pictures it has
    /// begun, and the video stops, and nothing of it stays.
    pub(crate) fn wait_before_quit(&mut self) -> bool {
        let again = self.quit_after_work;
        if let Some(run) = self.export.as_ref().filter(|_| again) {
            run.end();
        }
        #[cfg(feature = "video")]
        if again && self.making_video() {
            blik_core::videotools::stop();
        }
        let said = if self.writing() {
            "blik closes when the running file operation ends"
        } else if self.export.is_some() && again {
            "blik closes when the pictures it has begun are done"
        } else if self.export.is_some() {
            QUIT_WAITS_FOR_EXPORT
        } else if self.making_video() && !again {
            QUIT_WAITS_FOR_VIDEO
        } else {
            return false;
        };
        self.quit_after_work = true;
        self.alert(said.to_string());
        true
    }

    /// SIGTERM, SIGINT or SIGHUP (T-204): quit as q does, so every libmpv core shuts down and its
    /// scripts' `shutdown` runs; a running file operation still lands first (`wait_before_quit`).
    pub(crate) fn signal_quit(&mut self, sig: i32, ctx: &egui::Context) {
        if self.verbose {
            println!("blik: {}: quitting as q does", signals::name(sig));
        }
        self.signalled = true;
        self.exit_dialog = false;
        self.request_quit(ctx);
    }

    /// Each frame, and at the landing of a cull op or a write-back: quit if q came meanwhile.
    pub(crate) fn quit_if_asked(&mut self, ctx: &egui::Context) {
        let busy = self.writing() || self.export.is_some() || self.making_video();
        if self.quit_after_work && !busy {
            self.quit_after_work = false;
            self.request_quit(ctx);
        }
    }

    /// T-049, D-107: a cull op, a write-back or an undo on its worker owns the files it touches and the list
    /// it was planned on until it lands, so anything else that writes files or replaces the list is
    /// refused meanwhile (said in the status line). Viewing, riffling, zoom and the grid stay live.
    pub(crate) fn disk_busy(&mut self) -> bool {
        let Some(doing) = self.disk_work() else {
            return false;
        };
        self.alert(format!("still {doing} ... - wait for it to finish"));
        true
    }

    /// What that worker does, in words.
    pub(crate) fn disk_work(&self) -> Option<String> {
        if matches!(self.rename, Some(rename::RenameRun::Working(_))) {
            Some("renaming".to_string())
        } else if let Some(r) = &self.cull {
            Some(format!("{} {}/{}", r.verb, r.done, r.total))
        } else if self.edit_run.is_some() {
            Some("writing the edit".to_string())
        } else {
            self.undo_run.as_ref().map(|r| r.words())
        }
    }

    /// The reverse (D-107): a bulk write or an export is reading the files a cull would move away.
    pub(crate) fn batch_busy(&mut self) -> bool {
        if self.bulk_busy() {
            return true;
        }
        if self.export.is_some() {
            self.alert("an export is still running".to_string());
        }
        self.export.is_some()
    }

    /// A bulk write is on the files another edit would write.
    pub(crate) fn bulk_busy(&mut self) -> bool {
        if self.bulk.is_some() {
            self.alert("rotating or flipping is still running".to_string());
        }
        self.bulk.is_some()
    }

    pub(crate) fn quit_now(&mut self, ctx: &egui::Context) {
        // a view tile's quit closes the tile, never the window (T-208, D-260)
        if self.host != Host::Window {
            self.tile_quit = true;
            ctx.request_repaint();
            return;
        }
        self.quit_confirmed = true;
        self.quit_at.get_or_insert_with(Instant::now);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// D-328: the close of every video core this window holds begun (the viewer's, the collage's
    /// cells, the tiles and their view tiles), so their waits for a stuck core overlap.
    #[cfg(feature = "video")]
    pub(crate) fn begin_video_closes(&mut self) {
        if let Some(v) = self.video.as_mut() {
            v.begin_close();
        }
        self.cell_cores.begin_closes();
        self.tiles_begin_closes();
    }

    /// The exit prompt's "save": write the state file, then quit; on failure stay open and say why.
    pub(crate) fn save_targets_and_quit(&mut self, ctx: &egui::Context) {
        match blik_core::config::save_targets_state(&self.targets) {
            Ok(path) => {
                if self.verbose {
                    println!("blik: saved targets to {}", path.display());
                }
                self.quit_now(ctx);
            }
            Err(e) => {
                self.alert(format!("cannot save the folders for keys 1 to 9: {e}"));
                self.exit_dialog = false;
            }
        }
    }

    /// The Save / Forget / Stay modal (keys s / f / Escape, or the buttons).
    pub(crate) fn show_exit_dialog(&mut self, ctx: &egui::Context) {
        if !self.exit_dialog {
            return;
        }
        let mut save = false;
        let mut forget = false;
        let mut stay = false;
        let targets = self.targets.clone();
        let modal = style::modal(ctx, self.ui_id("exit_prompt"), |ui| {
            ui.heading("Save the changed folders for keys 1 to 9?");
            for (i, t) in targets.iter().enumerate() {
                if let Some(p) = t {
                    ui.monospace(format!("{} = {}", i + 1, p.display()));
                }
            }
            ui.label("s = save    f = don't save    Esc = cancel");
            ui.horizontal(|ui| {
                save |= ui.button("Save").clicked();
                forget |= ui.button("Don't save").clicked();
                stay |= ui.button("Cancel").clicked();
            });
        });
        if save {
            self.save_targets_and_quit(ctx);
        } else if forget {
            self.quit_now(ctx);
        } else if stay || modal.should_close() {
            self.exit_dialog = false;
        }
    }
}
