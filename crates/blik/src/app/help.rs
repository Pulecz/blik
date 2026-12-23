//! The help over the picture: every key of the mode, from the live key table.

use crate::{style, App};
use blik_core::{Command, Mode};
use eframe::egui;

impl App {
    /// The key help (T-028): every live binding of the mode it was opened in, one row per command
    /// (its config name, then its keys), in sections; scrolls when taller than the window.
    pub(crate) fn show_help(&mut self, ctx: &egui::Context) {
        let Some(mode) = self.help else {
            self.help_said = false;
            self.help_frames = 0;
            return;
        };
        // the help's lines, built before any is laid out: a group's name, or a key row (its keys, a
        // phrase, the config id dimmed after it); the key column's width is then known in the first
        // pass, as egui's Grid knows it only from the frame before (T-321)
        enum Line {
            Group(&'static str),
            Key(String, String, &'static str),
        }
        let mut lines: Vec<Line> = Vec::new();
        let rows = self.keymap.bindings(mode);
        for group in Command::GROUPS {
            let mut cmds: Vec<(Command, Vec<&str>)> = Vec::new();
            for (chord, cmd) in rows.iter().filter(|(_, c)| c.group() == group) {
                match cmds.last_mut() {
                    Some((c, keys)) if c == cmd => keys.push(chord),
                    _ => cmds.push((*cmd, vec![chord.as_str()])),
                }
            }
            if cmds.is_empty() {
                continue;
            }
            lines.push(Line::Group(group));
            for (cmd, keys) in cmds {
                lines.push(Line::Key(keys.join("  "), cmd.phrase(), cmd.name()));
            }
        }
        if matches!(mode, Mode::Viewer | Mode::Grid) {
            let free = mode == Mode::Viewer && self.right_is_free();
            let click = if free {
                "right click"
            } else {
                "ctrl + right click"
            };
            lines.push(Line::Group("with the mouse"));
            let what = "a menu: move, copy, edit, open with, information, trash";
            lines.push(Line::Key(click.to_string(), what.to_string(), ""));
        }
        #[cfg(feature = "video")]
        if self.help_video {
            // D-245: the keys a video hands to mpv, after blik's own
            lines.push(Line::Group(
                "on a video, mpv's keys (its defaults and input.conf)",
            ));
            for (keys, what) in self.keymap.mpv_video_keys(self.cull_armed) {
                lines.push(Line::Key(keys.join("  "), what.to_string(), ""));
            }
            for (what_in, what) in blik_core::input::video_pointer(self.vid_strip.has) {
                lines.push(Line::Key(what_in.to_string(), what.to_string(), ""));
            }
        }
        let max_h = ctx.content_rect().height() * 0.75;
        // each key cell's left edge, to say that the help keeps one key column (T-305)
        let mut key_x: Vec<f32> = Vec::new();
        let mut shown = 0usize;
        let mut scrolls = false;
        // the modal's first frame only measures (egui's sizing pass); its places are not the shown ones
        let mut sizing = false;
        // one box per mode (and with or without mpv's keys), so a reopen starts at its own size
        let id = self.ui_id("key_help").with(mode.name());
        #[cfg(feature = "video")]
        let id = id.with(self.help_video);
        let modal = style::modal(ctx, id, |ui| {
            sizing = ui.is_sizing_pass();
            ui.heading(format!(
                "Keys - {} (config: [keys.{}])",
                mode.name(),
                mode.name()
            ));
            // a scroll bar that shows before the pointer moves (egui's default floats, unseen)
            ui.style_mut().spacing.scroll = egui::style::ScrollStyle::thin();
            let weak = ui.visuals().weak_text_color();
            let mono = egui::TextStyle::Monospace.resolve(ui.style());
            let key_w = lines
                .iter()
                .filter_map(|l| match l {
                    Line::Key(keys, _, _) => Some(
                        ui.painter()
                            .layout_no_wrap(keys.clone(), mono.clone(), weak)
                            .size()
                            .x,
                    ),
                    Line::Group(_) => None,
                })
                .fold(0.0_f32, f32::max);
            // the bar's room decided from the lines' count, not from last frame's overflow: the
            // first pass otherwise left the bar's width out and the box opened a few pixels off
            // its centre for a frame (T-321)
            let row_h = ui
                .text_style_height(&egui::TextStyle::Body)
                .max(ui.text_style_height(&egui::TextStyle::Monospace))
                + ui.spacing().item_spacing.y;
            let bar = if lines.len() as f32 * row_h > max_h {
                egui::scroll_area::ScrollBarVisibility::AlwaysVisible
            } else {
                egui::scroll_area::ScrollBarVisibility::AlwaysHidden
            };
            let out = egui::ScrollArea::vertical()
                .max_height(max_h)
                .scroll_bar_visibility(bar)
                // the cap from the first pass: an auto-sized box sizes its content inside last
                // frame's size, so a scroll area that took the height left grew a line a frame
                // (the line under it) until it met the cap (T-321); a short list still shrinks
                .min_scrolled_height(max_h)
                .show(ui, |ui| {
                    for line in &lines {
                        match line {
                            Line::Group(name) => {
                                // a row's height, as the key rows (egui's Grid gave each the same)
                                ui.horizontal(|ui| ui.strong(*name));
                            }
                            Line::Key(keys, what, id) => {
                                ui.horizontal(|ui| {
                                    // the key, then space up to the column's width, so every
                                    // phrase starts at one x (egui's Grid kept the column so)
                                    let r = ui.monospace(keys.as_str()).rect;
                                    key_x.push(r.min.x);
                                    ui.add_space((key_w - r.width()).max(0.0));
                                    ui.label(what.as_str());
                                    if !id.is_empty() {
                                        ui.label(egui::RichText::new(*id).monospace().color(weak));
                                    }
                                });
                                shown += 1;
                            }
                        }
                    }
                });
            scrolls = out.content_size.y > out.inner_rect.height() + 0.5;
            ui.add_space(6.0);
            ui.label(
                "Esc or ? closes. Rebind any of these in the config file (blik init writes it).",
            );
        });
        if self.verbose && !self.help_said && !sizing && !ctx.will_discard() && !key_x.is_empty() {
            let ppp = ctx.pixels_per_point();
            let (lo, hi) = key_x
                .iter()
                .fold((f32::MAX, f32::MIN), |(lo, hi), &x| (lo.min(x), hi.max(x)));
            let at = if (hi - lo).abs() < 0.5 {
                format!("x={}", (lo * ppp).round())
            } else {
                format!("x={}..{}", (lo * ppp).round(), (hi * ppp).round())
            };
            println!(
                "blik: help {shown} rows, key column at {at}, scroll bar {}",
                if scrolls { "shown" } else { "none" }
            );
            self.help_said = true;
        }
        // the box's place and size in each frame it is shown, so a box that moves or grows after
        // it opened is seen in the log (T-321); the first 12 frames of an opening
        if self.verbose && !sizing && !ctx.will_discard() && self.help_frames < 12 {
            let ppp = ctx.pixels_per_point();
            let r = modal.response.rect;
            self.help_frames += 1;
            println!(
                "blik: help frame {} {}x{} at {},{}",
                self.help_frames,
                (r.width() * ppp).round(),
                (r.height() * ppp).round(),
                (r.min.x * ppp).round(),
                (r.min.y * ppp).round()
            );
        }
        if modal.should_close() {
            self.help = None;
        }
    }
}
