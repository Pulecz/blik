//! The command palette's overlay (T-332, DESIGN 36, D-330 .. D-333): `:` in every mode, ctrl+p
//! too but on a video and in the tiles. The rows, the match, the order and the refusals are
//! blik-core's `palette`; this draws them on a plate as `?` does, at its full size from its first
//! frame (T-321), and runs the picked row through `execute`.

use std::collections::HashMap;
use std::time::Instant;

use eframe::egui;

use blik_core::input::{OrderPick, ThemePick};
use blik_core::palette::{self, Row};
use blik_core::{Command, Mode};

use crate::{style, App, Host, SortBy};

/// Rows shown at once; the list scrolls past them, and the box keeps this height whatever the
/// query leaves (T-321: a box that resizes as it is used moves under the pointer).
const VISIBLE: usize = 14;
/// At most this many of a command's keys on its row (the shortest first).
const KEYS_SHOWN: usize = 2;

/// The palette while it is up. The palette owns every key, so the state it reads at its opening
/// (what each row can do now) holds until it closes.
pub(crate) struct PaletteBox {
    /// The mode it opened in: whose keys the rows show.
    mode: Mode,
    query: String,
    rows: Vec<Row>,
    /// Each row's refusal now (`None`: it acts), by row.
    blocked: Vec<Option<String>>,
    /// A target row's folder, a toggle's "on": the words after the phrase, by row.
    extra: Vec<String>,
    /// The shown rows for `matched`, indices into `rows`.
    shown: Vec<usize>,
    /// The query `shown` was made for (`None` before the first match).
    matched: Option<String>,
    /// The selected line: 0 is the first shown, the digits' line when there is one.
    sel: usize,
    /// The selected line moved by a key: scroll it into view.
    reveal: bool,
    /// `--verbose`: the box's frames said so far (T-321's check, as the help's).
    frames: u32,
}

impl PaletteBox {
    /// The digits' line (go to picture N), when the query is a number.
    fn number(&self) -> Option<usize> {
        palette::number(&self.query)
    }

    /// The lines shown: the digits' line, then the rows.
    fn lines(&self) -> usize {
        usize::from(self.number().is_some()) + self.shown.len()
    }
}

/// What a click or Enter picked.
enum Pick {
    Picture(usize),
    Run(Command),
}

impl App {
    /// The keymap's mode for a key now: the command loop's choice, and the palette's rows' keys.
    pub(crate) fn key_mode(&self) -> Mode {
        if self.tiles_on() {
            Mode::Tiles
        } else if self.tree.focused() {
            Mode::Tree
        } else if self.video_shown().is_some() {
            Mode::Video
        } else if self.compare.is_some() && self.mode == Mode::Viewer {
            Mode::Compare
        } else if self.collage.is_some() && self.mode == Mode::Viewer {
            Mode::Collage
        } else {
            self.mode
        }
    }

    /// What the window shows, for the one refusal function `execute` and the palette read (D-333).
    pub(crate) fn palette_state(&self) -> palette::State {
        let current = self.playlist.current();
        #[cfg(feature = "video")]
        let (clip_screens, tile_video) = (
            self.clip_screen_number().is_some(),
            self.tiles_focused_video().is_some(),
        );
        #[cfg(not(feature = "video"))]
        let (clip_screens, tile_video) = (false, false);
        palette::State {
            view_tile: self.host != Host::Window,
            compare: self.compare.is_some(),
            collage: self.collage.is_some(),
            tiles: self.tiles_on(),
            clip_screens,
            grid: self.mode == Mode::Grid,
            page: current.is_some_and(|it| it.source.is_page()),
            book_return: self.book_return.is_some(),
            book: current.is_some_and(|it| it.source.is_book()),
            spread: self.spread_partner().is_some(),
            video: self.video_shown().is_some() || tile_video,
            time_order: blik_core::capture::group_of(
                &self.group_starts,
                self.playlist.len(),
                self.playlist.cursor(),
            )
            .is_some(),
            videos: cfg!(feature = "video"),
            sharp: cfg!(feature = "wasm") && self.show_assess,
            colours: cfg!(feature = "wasm") && self.show_assess && self.show_colours,
        }
    }

    /// Why `cmd` cannot act now, the line `execute` refuses it with (D-333), or `None`.
    pub(crate) fn refusal(&self, cmd: Command) -> Option<String> {
        let book = self
            .playlist
            .current()
            .filter(|it| it.source.is_book())
            .map(|it| it.source.label())
            .unwrap_or_default();
        palette::refusal(cmd, &self.palette_state(), &book)
    }

    /// `:` / ctrl+p (T-332): the palette over the window, every command with its key in the mode it
    /// opened in.
    pub(crate) fn open_palette(&mut self, ctx: &egui::Context) {
        let mode = self.key_mode();
        let mut keys: HashMap<&'static str, Vec<String>> = HashMap::new();
        for (chord, cmd) in self.keymap.bindings(mode) {
            let list = keys.entry(cmd.name()).or_default();
            if list.len() < KEYS_SHOWN {
                list.push(chord);
            }
        }
        let rows = palette::rows(|cmd| {
            keys.get(cmd.name())
                .map(|k| k.join("  "))
                .unwrap_or_default()
        });
        let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        let blocked: Vec<Option<String>> = rows.iter().map(|r| self.refusal(r.cmd)).collect();
        let extra: Vec<String> = rows
            .iter()
            .map(|r| match r.cmd {
                Command::MoveToTarget(_) | Command::CopyToTarget(_) => {
                    let (label, _) = self.entry_label(r.cmd);
                    let name = label.split_once(": ").map_or(label.as_str(), |(_, n)| n);
                    format!("({name})")
                }
                c if self.command_on(c, fullscreen) => "- on".to_string(),
                _ => String::new(),
            })
            .collect();
        if self.verbose {
            println!(
                "blik: palette opens in {}, {} rows, {} blocked",
                mode.name(),
                rows.len(),
                blocked.iter().filter(|b| b.is_some()).count()
            );
        }
        self.palette_box = Some(PaletteBox {
            mode,
            query: String::new(),
            rows,
            blocked,
            extra,
            shown: Vec::new(),
            matched: None,
            sel: 0,
            reveal: false,
            frames: 0,
        });
        ctx.request_repaint();
    }

    /// The palette's box each frame while it is up: its keys first (Up / Down / PageUp / PageDown,
    /// Enter, Esc; no `[keys]` table applies, as in the file dialogs), then the text line, the rows
    /// and the count.
    pub(crate) fn show_palette(&mut self, ctx: &egui::Context) {
        let Some(mut b) = self.palette_box.take() else {
            return;
        };
        let (up, down, page_up, page_down, enter, esc) = ctx.input(|i| {
            use egui::Key as K;
            (
                i.key_pressed(K::ArrowUp),
                i.key_pressed(K::ArrowDown),
                i.key_pressed(K::PageUp),
                i.key_pressed(K::PageDown),
                i.key_pressed(K::Enter),
                i.key_pressed(K::Escape),
            )
        });
        let lines = b.lines();
        if lines > 0 {
            let last = lines - 1;
            let at = b.sel.min(last);
            b.sel = if down {
                (at + 1).min(last)
            } else if up {
                at.saturating_sub(1)
            } else if page_down {
                (at + VISIBLE).min(last)
            } else if page_up {
                at.saturating_sub(VISIBLE)
            } else {
                at
            };
            b.reveal |= up || down || page_up || page_down;
        }
        let mut pick: Option<Pick> = None;
        if enter && !esc {
            pick = self.palette_line(&b, b.sel);
        }
        let width = (ctx.content_rect().width() * 0.8).min(640.0);
        let mut sizing = false;
        let mut text_changed = false;
        let mut clicked: Option<usize> = None;
        // one box per mode, as the help keeps
        let modal =
            egui::Modal::new(self.ui_id("command_palette").with(b.mode.name())).show(ctx, |ui| {
                sizing = ui.is_sizing_pass();
                ui.set_width(width);
                let out = egui::TextEdit::singleline(&mut b.query)
                    .hint_text("a command's words, or a picture's number")
                    .desired_width(f32::INFINITY)
                    .show(ui);
                if !out.response.has_focus() {
                    out.response.request_focus();
                }
                text_changed = out.response.changed();
                ui.add_space(4.0);
                // the scroll bar's room always kept, so no query moves the rows sideways (T-321)
                ui.style_mut().spacing.scroll = egui::style::ScrollStyle::thin();
                let body = egui::TextStyle::Body.resolve(ui.style());
                let mono = egui::TextStyle::Monospace.resolve(ui.style());
                let row_h = ui
                    .text_style_height(&egui::TextStyle::Body)
                    .max(ui.text_style_height(&egui::TextStyle::Monospace))
                    + 6.0;
                let list_h = VISIBLE as f32 * row_h;
                let visuals = ui.visuals().clone();
                egui::ScrollArea::vertical()
                    .max_height(list_h)
                    .min_scrolled_height(list_h)
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for line in 0..b.lines() {
                            let (text, id, keys, dim) = self.palette_line_text(&b, line);
                            let (rect, resp) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), row_h),
                                egui::Sense::click(),
                            );
                            resp.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Button, !dim, &text)
                            });
                            if resp.clicked() {
                                clicked = Some(line);
                            }
                            let selected = line == b.sel;
                            if selected && b.reveal {
                                ui.scroll_to_rect(rect, None);
                            }
                            let painter = ui.painter_at(rect);
                            if selected {
                                painter.rect_filled(rect, 2.0, visuals.selection.bg_fill);
                            } else if resp.hovered() {
                                painter.rect_filled(
                                    rect,
                                    2.0,
                                    visuals.widgets.hovered.weak_bg_fill,
                                );
                            }
                            let colour = match (dim, selected) {
                                (true, _) => visuals.weak_text_color(),
                                (false, true) => visuals.selection.stroke.color,
                                (false, false) => visuals.text_color(),
                            };
                            let left = rect.left_center() + egui::vec2(6.0, 0.0);
                            let galley = painter.layout_no_wrap(text, body.clone(), colour);
                            let after = left.x + galley.size().x + 10.0;
                            painter.galley(
                                egui::pos2(left.x, rect.center().y - galley.size().y / 2.0),
                                galley,
                                colour,
                            );
                            if !id.is_empty() {
                                painter.text(
                                    egui::pos2(after, rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    id,
                                    mono.clone(),
                                    visuals.weak_text_color(),
                                );
                            }
                            if !keys.is_empty() {
                                painter.text(
                                    rect.right_center() - egui::vec2(6.0, 0.0),
                                    egui::Align2::RIGHT_CENTER,
                                    keys,
                                    mono.clone(),
                                    if dim {
                                        visuals.weak_text_color()
                                    } else {
                                        colour
                                    },
                                );
                            }
                        }
                    });
                b.reveal = false;
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{} of {} commands - Up / Down pick, Enter runs, a click too, Esc closes",
                        b.shown.len(),
                        b.rows.len()
                    ))
                    .color(visuals.weak_text_color()),
                );
            });
        // the match for a new query: off the keys' path, on the 200-odd rows in microseconds
        if b.matched.as_deref() != Some(b.query.as_str()) {
            let started = Instant::now();
            let blocked = &b.blocked;
            let rows = &b.rows;
            let is_blocked = |cmd: Command| {
                rows.iter()
                    .position(|r| r.cmd == cmd)
                    .is_some_and(|i| blocked[i].is_some())
            };
            b.shown = palette::order(&b.query, &b.rows, &self.palette_recent, &is_blocked);
            let took = started.elapsed();
            if self.verbose {
                // the first line shown: the digits' picture, else the first row's id
                let first = match b.number() {
                    Some(n) => format!("picture {n}"),
                    None => b.shown.first().map_or("-", |&i| b.rows[i].id).to_string(),
                };
                println!(
                    "blik: palette '{}' {} of {} rows in {} us, first {first}",
                    b.query,
                    b.shown.len(),
                    b.rows.len(),
                    took.as_micros()
                );
            }
            b.matched = Some(b.query.clone());
            if text_changed || b.sel >= b.lines() {
                b.sel = 0;
                b.reveal = true;
            }
        }
        if pick.is_none() {
            if let Some(line) = clicked {
                pick = self.palette_line(&b, line);
            }
        }
        if self.verbose && !sizing && !ctx.will_discard() && b.frames < 12 {
            let ppp = ctx.pixels_per_point();
            let r = modal.response.rect;
            b.frames += 1;
            println!(
                "blik: palette frame {} {}x{} at {},{}",
                b.frames,
                (r.width() * ppp).round(),
                (r.height() * ppp).round(),
                (r.min.x * ppp).round(),
                (r.min.y * ppp).round()
            );
        }
        let close = esc || modal.should_close() || pick.is_some() || (enter && b.lines() == 0);
        if !close {
            self.palette_box = Some(b);
            return;
        }
        if self.verbose && pick.is_none() {
            println!("blik: palette closed");
        }
        match pick {
            Some(Pick::Picture(n)) => self.palette_go(n),
            Some(Pick::Run(cmd)) => {
                self.palette_recent.retain(|c| *c != cmd);
                self.palette_recent.insert(0, cmd);
                self.palette_recent.truncate(palette::RECENT);
                if self.verbose {
                    println!("blik: palette runs {}", cmd.name());
                }
                self.execute(cmd, ctx);
            }
            None => {}
        }
        ctx.request_repaint();
    }

    /// The line `line` of the shown list: the digits' line first when there is one.
    fn palette_line(&self, b: &PaletteBox, line: usize) -> Option<Pick> {
        match b.number() {
            Some(n) if line == 0 => Some(Pick::Picture(n)),
            Some(_) => b.shown.get(line - 1).map(|&i| Pick::Run(b.rows[i].cmd)),
            None => b.shown.get(line).map(|&i| Pick::Run(b.rows[i].cmd)),
        }
    }

    /// A line's words: (the phrase with its extra, the config id, the keys, dimmed).
    fn palette_line_text(&self, b: &PaletteBox, line: usize) -> (String, String, String, bool) {
        let len = self.playlist.len();
        let page = self
            .playlist
            .current()
            .is_some_and(|it| it.source.is_page());
        let what = if page { "page" } else { "picture" };
        let row = match b.number() {
            Some(n) if line == 0 => {
                let text = format!("go to {what} {n} of {len}");
                return (text, String::new(), "Enter".to_string(), n > len);
            }
            Some(_) => b.shown.get(line - 1),
            None => b.shown.get(line),
        };
        let Some(&i) = row else {
            return (String::new(), String::new(), String::new(), true);
        };
        let r = &b.rows[i];
        let text = if b.extra[i].is_empty() {
            r.phrase.clone()
        } else {
            format!("{} {}", r.phrase, b.extra[i])
        };
        (
            text,
            r.id.to_string(),
            r.keys.clone(),
            b.blocked[i].is_some(),
        )
    }

    /// The digits' line: picture (or a book's page) `n`, 1-based.
    fn palette_go(&mut self, n: usize) {
        let len = self.playlist.len();
        if n == 0 || n > len {
            self.alert(format!("no picture {n}: the list has {len}"));
            return;
        }
        if self.verbose {
            println!("blik: palette goes to picture {n} of {len}");
        }
        self.go(n - 1);
    }

    /// `order_*` (T-332, DESIGN 36.3 item 1): shift+o's order by name, where shift+o cycles.
    pub(crate) fn order_to(&mut self, pick: OrderPick, ctx: &egui::Context) {
        let now = match (self.sharp_base.is_some(), self.sort_by) {
            (false, _) => OrderPick::List,
            (true, SortBy::Sharp) => OrderPick::Sharpest,
            (true, SortBy::Colour) => OrderPick::Colour,
            (true, SortBy::Time) => OrderPick::Time,
        };
        if now == pick && pick != OrderPick::List {
            let name = palette::order_pick_name(pick);
            self.status = Some(format!("order: {name} already"));
            if self.verbose {
                println!("blik: order {name} already");
            }
            return;
        }
        match pick {
            OrderPick::List => self.order_list_own(),
            OrderPick::Time => self.sort_by_time(ctx, ""),
            OrderPick::Sharpest | OrderPick::Colour => self.order_by_pass(pick, ctx),
        }
    }

    /// Sharpest first or by colour from any state: the folder pass starts once (it measures both),
    /// and a time order's base, the list's own order, is kept.
    fn order_by_pass(&mut self, pick: OrderPick, ctx: &egui::Context) {
        // the refusal (no assess plugin) keeps a build without plugins from here
        #[cfg(not(feature = "wasm"))]
        {
            let _ = ctx;
            self.alert(format!(
                "{}: needs a build with plugins (cargo feature `wasm`)",
                Command::OrderTo(pick).name()
            ));
        }
        #[cfg(feature = "wasm")]
        {
            if let Err(e) = self.start_sharp_pass(ctx) {
                self.alert(format!("sort by sharpness: {e}"));
                return;
            }
            if self.sharp_base.is_none() {
                // with a filter on, the hidden pictures keep their places in the base (T-200)
                self.sharp_base = Some(self.own_order_all());
            }
            let (by, words, line) = if pick == OrderPick::Colour {
                (SortBy::Colour, "order: by colour", "order by colour")
            } else {
                (SortBy::Sharp, "sharpest first", "order sharpest first")
            };
            self.sort_by = by;
            self.apply_sharp_order();
            self.status = Some(match self.sharp_state {
                blik_core::sharpness::PassState::Running { done, total } => {
                    format!("{words}, measuring {done} / {total} ...")
                }
                _ => words.to_string(),
            });
            if self.verbose {
                println!("blik: {line}");
            }
        }
    }

    /// `theme_*` (T-332): a shipped theme for the session, the `[colors]` roles kept over it.
    pub(crate) fn theme_to(&mut self, pick: ThemePick, ctx: &egui::Context) {
        let name = pick.theme();
        match blik_core::config::switch_theme(name, &self.palette, &self.colors_over) {
            Ok(p) => {
                self.palette = p;
                ctx.all_styles_mut(|s| style::apply_visuals(s, &p));
                self.status = Some(format!("theme: {name}"));
                if self.verbose {
                    println!("blik: theme {name} ({})", Command::Theme(pick).name());
                }
                ctx.request_repaint();
            }
            Err(e) => self.alert(format!("{}: {e}", Command::Theme(pick).name())),
        }
    }

    /// T-340: `[view] colour_management` on / off for the running session; the config file is not
    /// written, so the plate says "this session". The conversion runs at decode (T-052), so every
    /// decoded picture and thumbnail goes and the shown picture decodes again at once; the switch is
    /// the process's, so a tiles window's view tiles drop theirs too.
    pub(crate) fn colour_management_toggle(&mut self, ctx: &egui::Context) {
        let on = !blik_core::colour::enabled();
        blik_core::colour::set_enabled(on);
        self.forget_decoded();
        #[cfg(feature = "video")]
        if let Some(t) = self.video_tiles.as_mut() {
            t.views_forget_decoded();
        }
        let line = format!(
            "colour management {} (this session)",
            if on { "on" } else { "off" }
        );
        if self.verbose {
            println!("blik: {line}");
        }
        self.status = Some(line);
        ctx.request_repaint();
    }

    /// Every decoded picture, thumbnail and texture of this view (a colour switch, T-340): the ids
    /// stay, the pixels are decoded again for the current window.
    pub(crate) fn forget_decoded(&mut self) {
        self.prefetch.clear();
        self.thumbs.clear();
        self.grid_tex.clear();
        self.cell_tex.clear();
        self.tex = None;
        self.tiles = None;
        self.tex_key = None;
        self.spread_tex = None;
        self.spread_tex_key = None;
        self.ref_tex = None;
        self.ref_tex_key = None;
        // the picture decoded again is said again (`blik: showing`), the line a check waits on
        self.verbose_id = None;
        self.refocus();
    }

    /// T-340: `[video] tile_sound` for the running session: the tiles window's tiles and the collage's
    /// videos follow at once; the config file is not written.
    #[cfg(feature = "video")]
    pub(crate) fn tile_sound_to(
        &mut self,
        sound: blik_core::config::TileSound,
        ctx: &egui::Context,
    ) {
        self.tiles_cfg.sound = sound;
        self.cells_sound_to(sound);
        if let Some(t) = self.video_tiles.as_mut() {
            t.sound_to(sound);
        }
        let line = format!(
            "tile sound: {} (this session)",
            match sound {
                blik_core::config::TileSound::Focused => "the focused tile only",
                blik_core::config::TileSound::All => "every tile",
            }
        );
        if self.verbose {
            println!("blik: {line} ({})", Command::TileSoundTo(sound).name());
        }
        self.status = Some(line);
        ctx.request_repaint();
    }
}
