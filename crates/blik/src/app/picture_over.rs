//! What stands over the picture: the info panel with the plugins' results, the loupe, the lines at the bottom, the badges.

use super::picture_paint::Now;
use super::picture_view::Area;
use crate::{color, fmt_mtime_utc, format_line, info_panel, loupe, strip_parts, style, App};
use blik_core::colour::Space;
use blik_core::{base_scale, units, InfoField, ItemId, Source};
use eframe::egui;
#[cfg(feature = "wasm")]
use std::path::Path;

impl App {
    /// The info panel (`i`) and the loupe on it; the bottom edge of what they took, for the text below.
    pub(super) fn paint_info(
        &mut self,
        painter: &egui::Painter,
        ctx: &egui::Context,
        resp: &egui::Response,
        area: &Area,
        now: &Now,
    ) -> f32 {
        #[cfg(feature = "wasm")]
        {
            self.take_plugin_results();
            self.ask_plugins(ctx, now);
        }
        // the XMP sidecar (T-096) and the EXIF facts (T-106): once per picture, when a shown field needs them
        if self.show_info {
            self.info_wants(now.id, ctx);
        }
        let rect = area.rect;
        let mut info: Option<info_panel::Drawn> = None;
        let mut info_words = String::new();
        if let Some(src) = now.source.as_ref().filter(|_| self.show_info) {
            info_words = self.info_panel(painter, rect, now, src, &mut info);
        }
        // --- the loupe (T-461): one picture's pixels around the pointer, off the strip and the menus ---
        let one = area.is_plain() && self.spread_partner().is_none();
        if let (true, Some(_), Some(p), Some(f), Some(r)) =
            (one, self.loupe, resp.hover_pos(), &now.frames, &now.ready)
        {
            let kept = self.loupe_picture(now.id, r.is_full.then_some(f));
            let at = f.frame_at(self.elapsed_ms());
            let seen = loupe::Seen {
                img: kept.as_ref().map(|k| &k.frames[at].image),
                dims: r.full_dims,
                space: (kept.as_ref())
                    .and_then(|k| k.colour.as_ref())
                    .map_or(Space::Srgb, blik_core::colour::Colour::space),
            };
            self.draw_loupe(painter, rect, p, &mut info, &seen);
        }
        let Some(d) = info else {
            return rect.min.y;
        };
        let plate = d.finish(painter);
        if self.verbose && self.show_info {
            let at = strip_parts::px(plate, ctx.pixels_per_point());
            let line = format!("blik: info panel at {at}: {info_words}");
            if self.info_drawn.as_ref() != Some(&line) {
                println!("{line}");
                self.info_drawn = Some(line);
            }
        }
        plate.max.y
    }

    /// The overlay's plugins (T-210): asked once per picture on blik-core's two plugin lanes, off the
    /// window thread (B-68: 52-105 ms of it per picture before); each result is stored when it comes and
    /// its line drawn from the next frame (the plate says nothing meanwhile).
    #[cfg(feature = "wasm")]
    fn take_plugin_results(&mut self) {
        use blik_core::plugin_jobs::Value;
        let done = self
            .plugin_jobs
            .as_ref()
            .map(blik_core::plugin_jobs::Jobs::take)
            .unwrap_or_default();
        for d in done {
            if self.verbose {
                println!("blik: {}", d.log);
            }
            let id = d.id;
            match d.value {
                Value::Histogram(r) => self.histogram = Some((id, r)),
                Value::Colours(r) => self.colours = Some((id, r, None)),
                Value::Screenshot(r) => self.screenshot = Some((id, r)),
                Value::Tilt(r) => self.tilt = Some((id, r)),
                Value::Assess(r) => self.assess = Some((id, r)),
                Value::Brisque(r) => self.brisque = Some((id, r)),
                Value::Shake(r) => self.shake = Some((id, r)),
                Value::Phone(r) => self.phone = Some((id, r)),
            }
        }
    }

    /// Asks for what the info panel shows and this picture has not got yet.
    #[cfg(feature = "wasm")]
    fn ask_plugins(&mut self, ctx: &egui::Context, now: &Now) {
        use blik_core::plugin_jobs::Kind;
        let plugins_shown = self.show_info && self.info_fields_now().contains(&InfoField::Plugins);
        if let (true, Some(id)) = (plugins_shown, now.id) {
            let missing = |on: bool, have: Option<ItemId>| on && have != Some(id);
            let mut kinds = Vec::new();
            for (kind, on, have) in [
                (
                    Kind::Tilt,
                    self.show_tilt,
                    self.tilt.as_ref().map(|(i, _)| *i),
                ),
                (
                    Kind::Shake,
                    self.show_shake,
                    self.shake.as_ref().map(|(i, _)| *i),
                ),
                (
                    Kind::Phone,
                    self.show_phone,
                    self.phone.as_ref().map(|(i, _)| *i),
                ),
                (
                    Kind::Histogram,
                    self.show_histogram,
                    self.histogram.as_ref().map(|(i, _)| *i),
                ),
                (
                    Kind::Screenshot,
                    self.show_screenshot,
                    self.screenshot.as_ref().map(|(i, _)| *i),
                ),
                (
                    Kind::Colours,
                    self.show_colours,
                    self.colours.as_ref().map(|(i, _, _)| *i),
                ),
                (
                    Kind::Assess,
                    self.show_assess,
                    self.assess.as_ref().map(|(i, _)| *i),
                ),
                (
                    Kind::Brisque,
                    self.show_brisque,
                    self.brisque.as_ref().map(|(i, _)| *i),
                ),
            ] {
                if missing(on, have) {
                    kinds.push(kind);
                }
            }
            if !kinds.is_empty() {
                let path = self
                    .playlist
                    .current()
                    .and_then(|it| it.source.path().map(Path::to_path_buf));
                let jobs = self.plugin_jobs.get_or_insert_with(|| {
                    let ctx = ctx.clone();
                    blik_core::plugin_jobs::Jobs::new(move || ctx.request_repaint())
                });
                jobs.want(
                    id,
                    now.ready.as_ref().map(|r| &r.frames),
                    path.as_deref(),
                    &kinds,
                );
            }
        }
    }

    /// The panel's plate into `info`, unless no field has anything to say; its words for the log.
    fn info_panel(
        &mut self,
        painter: &egui::Painter,
        rect: egui::Rect,
        now: &Now,
        src: &Source,
        info: &mut Option<info_panel::Drawn>,
    ) -> String {
        let cur_id = now.id;
        let fields = self.info_fields_now();
        let lines = self.info_lines(rect, now, src, &fields);
        let mut info_words = String::new();
        let words = info_panel::said(&lines);
        if self.verbose && self.info_said.as_ref() != Some(&words) {
            println!("blik: picture info: {words}");
            self.info_said = Some(words);
        }
        let read = self.info_facts.as_ref().map(|(i, _)| *i) == cur_id;
        let reading = fields.contains(&InfoField::Taken) && !read;
        let panel = info_panel::Panel::of(&lines, Some(src), reading);
        if !panel.is_empty() {
            info_words = panel.said();
            let new = || info_panel::Drawn::new(painter, rect, &self.palette);
            info.get_or_insert_with(new).text(painter, &panel);
        }
        #[cfg(feature = "wasm")]
        if fields.contains(&InfoField::Plugins) {
            self.info_pictures(painter, rect, cur_id, info);
        }
        info_words
    }

    /// Under the words, on the same plate: the histogram and the colours.
    #[cfg(feature = "wasm")]
    fn info_pictures(
        &mut self,
        painter: &egui::Painter,
        rect: egui::Rect,
        cur_id: Option<ItemId>,
        info: &mut Option<info_panel::Drawn>,
    ) {
        let mine = |id: &ItemId| Some(*id) == cur_id;
        let new = || info_panel::Drawn::new(painter, rect, &self.palette);
        let hist = self.histogram.as_ref().filter(|(id, _)| mine(id));
        if let (true, Some((_, res))) = (self.show_histogram, hist) {
            info.get_or_insert_with(new).histogram(painter, res);
        }
        let colours = self.colours.as_mut().filter(|(id, _, _)| mine(id));
        if let (true, Some((_, res, told))) = (self.show_colours, colours) {
            let new = || info_panel::Drawn::new(painter, rect, &self.palette);
            let row = info.get_or_insert_with(new).swatches(painter, res);
            if let (true, Some((first, step))) = (self.verbose, row) {
                if *told != Some(first.min) {
                    *told = Some(first.min);
                    println!(
                        "blik: swatches drawn at {:.0} {:.0}, boxes {:.0} x {:.0} every {:.0}",
                        first.min.x,
                        first.min.y,
                        first.width(),
                        first.height(),
                        step
                    );
                }
            }
        }
    }

    fn info_lines(
        &mut self,
        rect: egui::Rect,
        now: &Now,
        src: &Source,
        fields: &[InfoField],
    ) -> info_panel::Lines {
        use info_panel::Of;
        use InfoField as F;
        // One stat for the whole overlay, only if a field needs it (Size / MTime).
        let needs_meta = fields.iter().any(|f| matches!(f, F::Size | F::MTime));
        let meta = needs_meta
            .then(|| src.path().and_then(|p| std::fs::metadata(p).ok()))
            .flatten();
        let mut lines = info_panel::Lines::new();
        for field in fields {
            if *field == F::Plugins {
                let said = self.plugin_lines(now.id, fields);
                lines.extend(said.into_iter().map(|(n, l)| (Of::Plugin(n), l)));
            } else if let Some(l) = self.info_line(*field, rect, now, src, meta.as_ref()) {
                lines.push((Of::Picture(*field), l));
            }
        }
        lines
    }

    /// One field's line, None when it has nothing to say.
    fn info_line(
        &mut self,
        field: InfoField,
        rect: egui::Rect,
        now: &Now,
        src: &Source,
        meta: Option<&std::fs::Metadata>,
    ) -> Option<String> {
        use InfoField as F;
        let (cur_id, frames) = (now.id, &now.frames);
        // Dims / zoom come from the CURRENT decoded image's ORIGINAL size (None while it is still
        // decoding), never from `tex_dims`, which still describes the previous image at that point.
        let cur_dims = now.ready.as_ref().map(|r| r.full_dims);
        match field {
            // its own lines, `info_lines`
            F::Plugins => None,
            f @ (F::Camera
            | F::Lens
            | F::Exposure
            | F::Aperture
            | F::Iso
            | F::Focal
            | F::Taken
            | F::Rating
            | F::Label) => self.file_info_line(f, cur_id),
            F::Name => Some(src.label()),
            F::Index => Some(self.position_text()),
            F::Path => Some(src.location()),
            F::Dims => cur_dims.map(|(w, h)| format!("{w} x {h} px")),
            F::Format => Some(format_line(src, cur_dims)),
            F::Colour => frames
                .as_ref()
                .and_then(|f| f.colour.as_ref())
                .map(blik_core::colour::Colour::line),
            F::Size => meta.map(|m| units::bytes(m.len())),
            F::MTime => meta.and_then(|m| m.modified().ok()).map(fmt_mtime_utc),
            // The EFFECTIVE on-screen scale (100% = one image pixel per point), not the bare
            // zoom multiplier - "Fit 100%" used to read as 1:1 while meaning "100% of fit".
            F::Zoom => Some(match cur_dims {
                Some((w, h)) => {
                    let (fw, fh) = if self.view.rotation_swaps_axes() {
                        (h, w)
                    } else {
                        (w, h)
                    };
                    let scale = base_scale(self.view.mode, fw, fh, rect.width(), rect.height())
                        * self.view.zoom;
                    format!("{:.0} % ({})", scale * 100.0, self.view.mode.words())
                }
                None => self.view.mode.words().to_string(),
            }),
            F::Rotation => {
                let listed = self
                    .playlist
                    .current()
                    .and_then(|it| it.source.turn().words());
                let here = blik_core::Orient::from(self.view.rotation_quarters).words();
                let words: Vec<String> = (listed.map(|w| format!("{w} by the list")).into_iter())
                    .chain(here)
                    .collect();
                (!words.is_empty()).then(|| words.join(", then "))
            }
            F::Frame => frames.as_ref().filter(|f| f.is_animated()).map(|f| {
                let paused = if self.playing { "" } else { " paused" };
                format!(
                    "frame {}/{}{paused}",
                    f.frame_at(self.elapsed_ms()) + 1,
                    f.frames.len()
                )
            }),
        }
    }

    /// What colour management did, for the log, and above the status line why a picture may look wrong.
    pub(super) fn colour_and_damage(
        &mut self,
        painter: &egui::Painter,
        overlay: egui::Rect,
        now: &Now,
    ) {
        let (cur_id, frames) = (now.id, &now.frames);
        // --- colour management (T-052): `--verbose` names what it did for each shown picture ---
        if let (Some(id), Some(c)) = (cur_id, frames.as_ref().and_then(|f| f.colour.as_ref())) {
            // said again when a wide window decoded the picture again (T-460)
            let said = (id, c.line());
            if self.verbose && self.colour_said.as_ref() != Some(&said) {
                println!("blik: {}", said.1);
                self.colour_said = Some(said);
            }
        }
        // --- a damaged file that still decoded (T-045): say so above the status line - the view
        // decoder fills a cut-off JPEG's missing part with grey and reports nothing (spike S12);
        // a colour profile shown as decoded (T-052, D-285) says so in the same place ---
        let note = frames.as_ref().and_then(|f| {
            f.damage
                .as_deref()
                .map(|why| format!("damaged JPEG: {why} - the missing part shows grey"))
                .or_else(|| f.colour.as_ref().and_then(blik_core::colour::Colour::note))
        });
        if let Some(msg) = note {
            // above the status line's plate, a step apart
            let lift = if self.status.is_some() {
                7.0 * style::STEP
            } else {
                0.0
            };
            style::plated(
                painter,
                overlay.left_bottom() + egui::vec2(style::MARGIN, -style::MARGIN - lift),
                egui::Align2::LEFT_BOTTOM,
                &msg,
                style::prop(style::BODY),
                style::NOTE,
                &self.palette,
            );
        }
    }

    /// The marks (a dot at the top right on a marked picture, their count at the bottom right), the armed
    /// cull keys, a slideshow.
    pub(super) fn badges(
        &self,
        painter: &egui::Painter,
        area: &Area,
        overlay: egui::Rect,
        cur_id: Option<ItemId>,
    ) {
        let rect = area.rect;
        let marked_count = self.playlist.marked_count();
        if cur_id.is_some_and(|id| self.playlist.is_marked(id)) {
            // on the active picture's pane while comparing (the window's corner is the reference's)
            painter.circle_filled(
                area.view.right_top() + egui::vec2(-16.0, 16.0),
                6.0,
                color(self.palette.mark),
            );
        }
        if marked_count > 0 {
            style::plated(
                painter,
                overlay.right_bottom() - egui::vec2(style::MARGIN, style::MARGIN),
                egui::Align2::RIGHT_BOTTOM,
                format!(
                    "{} selected",
                    units::count(marked_count, self.playlist.len())
                ),
                style::prop(style::BODY),
                color(self.palette.mark),
                &self.palette,
            );
        }

        // --- the plate of the keys 1 to 9 (top-center): the 1-9 keys are live and will move files ---
        if self.cull_armed {
            style::plated(
                painter,
                rect.center_top() + egui::vec2(0.0, 12.0),
                egui::Align2::CENTER_TOP,
                "KEYS 1-9 ON",
                style::prop(style::BODY),
                color(self.palette.armed),
                &self.palette,
            );
        }

        // --- slideshow badge (bottom-center; none for a controller's mpv-style slideshow) ---
        if self.slideshow && !self.slideshow_quiet {
            style::plated(
                painter,
                overlay.center_bottom() - egui::vec2(0.0, style::MARGIN),
                egui::Align2::CENTER_BOTTOM,
                "SLIDESHOW",
                style::prop(style::BODY),
                color(self.palette.ok),
                &self.palette,
            );
        }
    }
}
