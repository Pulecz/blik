//! Leaving blik: what a quit waits for (a write, a video's end), the question before it, the window's end.

use super::video_view::Host;
use crate::{rename, signals, style, App};
use eframe::egui;
use std::time::Instant;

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

    /// A cull op or a write-back still running: quitting now would cut a copy in half, so blik
    /// closes when it lands instead (`poll_cull`, `poll_edit`).
    pub(crate) fn wait_before_quit(&mut self) -> bool {
        if self.cull.is_none() && self.edit_run.is_none() {
            return false;
        }
        self.quit_after_work = true;
        self.alert("blik closes when the running file operation ends".to_string());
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

    /// The landing of a cull op or a write-back: quit if q came meanwhile.
    pub(crate) fn quit_if_asked(&mut self, ctx: &egui::Context) {
        if self.quit_after_work && self.cull.is_none() && self.edit_run.is_none() {
            self.quit_after_work = false;
            self.request_quit(ctx);
        }
    }

    /// T-049, D-107: a cull op or a write-back on its worker owns the files it touches and the list
    /// it was planned on until it lands, so anything else that writes files or replaces the list is
    /// refused meanwhile (said in the status line). Viewing, riffling, zoom and the grid stay live.
    pub(crate) fn disk_busy(&mut self) -> bool {
        if matches!(self.rename, Some(rename::RenameRun::Working(_))) {
            self.alert("still renaming ... - wait for it to finish".to_string());
            return true;
        }
        let text = match (&self.cull, &self.edit_run) {
            (Some(r), _) => format!(
                "still {} {}/{} ... - wait for it to finish",
                r.verb, r.done, r.total
            ),
            (None, Some(_)) => "still writing the edit ... - wait for it to finish".to_string(),
            (None, None) => return false,
        };
        self.alert(text);
        true
    }

    /// The reverse (D-107): a bulk write or an export is reading the files a cull would move away.
    pub(crate) fn batch_busy(&mut self) -> bool {
        let text = if self.bulk.is_some() {
            "a bulk rotate / flip is still running"
        } else if self.export.is_some() {
            "an export is still running"
        } else {
            return false;
        };
        self.alert(text.to_string());
        true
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
                self.alert(format!("cannot save targets: {e}"));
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
            ui.heading("Cull targets changed this session");
            for (i, t) in targets.iter().enumerate() {
                if let Some(p) = t {
                    ui.monospace(format!("{} = {}", i + 1, p.display()));
                }
            }
            ui.label("s = save to the state file    f = forget    Esc = stay");
            ui.horizontal(|ui| {
                save |= ui.button("Save").clicked();
                forget |= ui.button("Forget").clicked();
                stay |= ui.button("Stay").clicked();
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
