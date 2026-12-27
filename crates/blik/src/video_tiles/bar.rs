//! The tiles window's bar (T-364, DESIGN 40.2, D-358): a strip of its own at one edge of the window,
//! never over a tile, holding the window's buttons. Each button runs the command its key runs, shows
//! that key in its tooltip and carries its words as the label a screen reader reads.

use blik_core::collage::Layout;
use blik_core::config::{TileSound, TilesBar};
use blik_core::Command;
use eframe::egui;

use crate::video_tiles::more::{self, MoreAt, MoreItem, MoreOpen};
use crate::{chrome, color, style, App};

/// The strip's size across, in points (DESIGN 40.2), and a button's side.
const BAR: f32 = style::TILES_BAR;
const BUTTON: f32 = style::TILES_BAR_BUTTON;

/// The window's content `rect` split into the tiles' part and the bar's strip. None for the bar when
/// it is `off`, or when the window is too small to keep the strip and a tile beside it.
pub(crate) fn split(rect: egui::Rect, bar: TilesBar) -> (egui::Rect, Option<egui::Rect>) {
    let across = match bar {
        TilesBar::Off => return (rect, None),
        TilesBar::Bottom | TilesBar::Top => rect.height(),
        TilesBar::Left | TilesBar::Right => rect.width(),
    };
    if across <= 2.0 * BAR {
        return (rect, None);
    }
    let (min, max) = (rect.min, rect.max);
    let (tiles, strip) = match bar {
        TilesBar::Bottom => (
            egui::Rect::from_min_max(min, egui::pos2(max.x, max.y - BAR)),
            egui::Rect::from_min_max(egui::pos2(min.x, max.y - BAR), max),
        ),
        TilesBar::Top => (
            egui::Rect::from_min_max(egui::pos2(min.x, min.y + BAR), max),
            egui::Rect::from_min_max(min, egui::pos2(max.x, min.y + BAR)),
        ),
        TilesBar::Left => (
            egui::Rect::from_min_max(egui::pos2(min.x + BAR, min.y), max),
            egui::Rect::from_min_max(min, egui::pos2(min.x + BAR, max.y)),
        ),
        TilesBar::Right | TilesBar::Off => (
            egui::Rect::from_min_max(min, egui::pos2(max.x - BAR, max.y)),
            egui::Rect::from_min_max(egui::pos2(max.x - BAR, min.y), max),
        ),
    };
    (tiles, Some(strip))
}

/// One button: its name in the verbose lines, the command, the icon, its face without the icon font
/// (a build without `chrome-icons`), its words (tooltip and screen reader), lit or not.
struct Button {
    name: &'static str,
    cmd: Command,
    icon: &'static str,
    short: &'static str,
    words: &'static str,
    lit: bool,
}

impl App {
    /// The bar in its strip `rect`: the four layouts (the current one lit), the zoom (T-604), the reorder mode (T-365),
    /// pause / play every tile,
    /// the sound on every tile, the focused tile larger / smaller, the window's fullscreen. A click
    /// runs the button's command after the strip is drawn; `--verbose` prints each button's place
    /// whenever the set changes (`blik: tiles bar NAME at x,y,w,h`, pixels) and each click.
    pub(crate) fn tiles_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rect: egui::Rect) {
        let icons = self.load_icons(ctx);
        let fullscreen = ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
        let sound_all = self.tiles_cfg.sound == TileSound::All;
        let edge = self.tiles_cfg.bar;
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_ref() else {
            return;
        };
        let layout = t.share.is_none().then_some(t.layout);
        let playing = t.any_playing();
        let grown = t.share.is_some();
        let reordering = t.reorder.is_some();
        let zoomed = t.zoomed();
        let asked = t.close_all_asked;
        let groups: [&[Button]; 7] = [
            &[
                Button {
                    name: "grid",
                    short: "grid",
                    cmd: Command::TilesLayoutTo(Layout::Grid),
                    icon: "grid-four",
                    words: "layout: grid",
                    lit: layout == Some(Layout::Grid),
                },
                Button {
                    name: "centre",
                    short: "centre",
                    cmd: Command::TilesLayoutTo(Layout::Centre),
                    icon: "columns",
                    words: "layout: centre",
                    lit: layout == Some(Layout::Centre),
                },
                Button {
                    name: "best",
                    short: "best",
                    cmd: Command::TilesLayoutTo(Layout::Best),
                    icon: "layout",
                    words: "layout: best",
                    lit: layout == Some(Layout::Best),
                },
                Button {
                    name: "mosaic",
                    short: "mosaic",
                    cmd: Command::TilesLayoutTo(Layout::Mosaic),
                    icon: "wall",
                    words: "layout: mosaic",
                    lit: layout == Some(Layout::Mosaic),
                },
            ],
            &[
                Button {
                    name: "fewer",
                    short: "fewer",
                    cmd: Command::TilesFewer,
                    icon: "magnifying-glass-plus",
                    words: "fewer tiles, larger",
                    lit: zoomed,
                },
                Button {
                    name: "more",
                    short: "more",
                    cmd: Command::TilesMore,
                    icon: "magnifying-glass-minus",
                    words: "more tiles, up to all",
                    lit: false,
                },
            ],
            &[Button {
                name: "reorder",
                short: "order",
                cmd: Command::TilesReorder,
                icon: "list-numbers",
                words: "reorder the tiles: click them in their new order",
                lit: reordering,
            }],
            &[
                Button {
                    name: "pause_all",
                    short: if playing { "pause" } else { "play" },
                    cmd: Command::TilesPauseAll,
                    icon: if playing { "pause" } else { "play" },
                    words: if playing {
                        "pause every tile"
                    } else {
                        "play every tile"
                    },
                    lit: false,
                },
                Button {
                    name: "sound",
                    short: "sound",
                    cmd: Command::TilesSound,
                    icon: "speaker-high",
                    words: if sound_all {
                        "sound: every tile"
                    } else {
                        "sound: the focused tile"
                    },
                    lit: sound_all,
                },
            ],
            &[
                Button {
                    name: "grow",
                    short: "larger",
                    cmd: Command::TileGrow,
                    icon: "arrows-out-simple",
                    words: "the focused tile larger",
                    lit: grown,
                },
                Button {
                    name: "shrink",
                    short: "smaller",
                    cmd: Command::TileShrink,
                    icon: "arrows-in-simple",
                    words: "the focused tile smaller",
                    lit: false,
                },
            ],
            &[Button {
                name: "fullscreen",
                short: "full",
                cmd: Command::ToggleFullscreen,
                icon: if fullscreen {
                    "corners-in"
                } else {
                    "corners-out"
                },
                words: "fullscreen",
                lit: fullscreen,
            }],
            // T-388 (D-375): asks first unless `tiles_close_all_confirm = false`; lit while it asks
            &[Button {
                name: "close_all",
                short: "close all",
                cmd: Command::TilesCloseAll,
                icon: "x-square",
                words: "close every tile",
                lit: asked,
            }],
        ];
        ui.painter()
            .rect_filled(rect, 0.0, color(self.palette.panel_background));
        let across = matches!(edge, TilesBar::Bottom | TilesBar::Top);
        let flow = if across {
            egui::Layout::left_to_right(egui::Align::Center)
        } else {
            egui::Layout::top_down(egui::Align::Center)
        };
        let mut strip = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink((BAR - BUTTON) / 2.0))
                .layout(flow)
                .id_salt("blik-tiles-bar"),
        );
        strip.set_clip_rect(rect);
        // the controller's bar buttons (T-367, DESIGN 40.5), drawn at the strip's far end
        let ctls: Vec<crate::video_tiles::Ctl> = self
            .ctl_buttons
            .iter()
            .filter(|b| b.bar())
            .cloned()
            .collect();
        // a window too narrow for every button shows blik's first, then the controller's in add
        // order, and the rest in the more list at the far end (T-390, D-374)
        let spacing = if across {
            strip.spacing().item_spacing.x
        } else {
            strip.spacing().item_spacing.y
        };
        let along = if across { rect.width() } else { rect.height() } - (BAR - BUTTON);
        let sizes: Vec<usize> = groups.iter().map(|g| g.len()).collect();
        let (blik_n, ctl_n, more_button) = more::bar_fit(
            &sizes,
            ctls.len(),
            along,
            BUTTON + spacing,
            style::PAD + spacing,
        );
        let listed = more_button && t.more.is_some_and(|m| m.at == MoreAt::Bar);
        let mut hidden: Vec<&Button> = Vec::new();
        let mut drawn = 0;
        let mut picked = None;
        let mut placed: Vec<(String, egui::Rect)> = Vec::new();
        for (g, group) in groups.iter().enumerate() {
            if g > 0 && drawn < blik_n {
                strip.add_space(style::PAD);
            }
            for b in *group {
                if drawn >= blik_n {
                    hidden.push(b);
                    continue;
                }
                drawn += 1;
                let key = match b.cmd {
                    Command::TilesLayoutTo(_) => self.tile_key_of(Command::TilesLayout),
                    c => self.tile_key_of(c),
                };
                let tip = if key.is_empty() {
                    b.words.to_string()
                } else if matches!(b.cmd, Command::TilesLayoutTo(_)) {
                    format!("{} ({key} cycles)", b.words)
                } else {
                    format!("{} ({key})", b.words)
                };
                let resp = strip
                    .add(
                        egui::Button::new(chrome::face(b.icon, b.short, icons, style::LARGE))
                            .selected(b.lit)
                            .min_size(egui::vec2(BUTTON, BUTTON)),
                    )
                    .on_hover_text(tip);
                // the screen reader's label is the button's words, never the icon's code point
                let words = b.words;
                let lit = b.lit;
                resp.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Button, true, lit, words)
                });
                if resp.clicked() {
                    picked = Some((b.name, b.cmd));
                }
                placed.push((b.name.to_string(), resp.rect));
            }
        }
        let alert = style::alert(&self.palette);
        let mut ctl_picked = None;
        let mut more_rect = None;
        let mut more_clicked = false;
        if ctl_n > 0 || more_button {
            let far = if across {
                egui::Layout::right_to_left(egui::Align::Center)
            } else {
                egui::Layout::bottom_up(egui::Align::Center)
            };
            let mut end = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect.shrink((BAR - BUTTON) / 2.0))
                    .layout(far)
                    .id_salt("blik-tiles-bar-ctl"),
            );
            end.set_clip_rect(rect);
            if more_button {
                let resp = end
                    .add(
                        egui::Button::new(chrome::face("dots-three", "...", icons, style::LARGE))
                            .selected(listed)
                            .min_size(egui::vec2(BUTTON, BUTTON)),
                    )
                    .on_hover_text("more buttons");
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, "more buttons")
                });
                more_clicked = resp.clicked();
                more_rect = Some(resp.rect);
                placed.push(("more".to_string(), resp.rect));
            }
            // T-481 (D-404): lit in the bar's own lit look, as its layouts' buttons
            let now = std::time::Instant::now();
            let answers = &self.ctl_answers;
            let room = ui.clip_rect();
            let above = rect.center().y > room.center().y;
            let painter = ui.painter().clone();
            for b in ctls[..ctl_n].iter().rev() {
                let lit = answers.lit.contains(&b.id);
                let mut face = b.face(icons, style::LARGE);
                if let Some(ink) = b.ink(alert) {
                    face = face.color(ink);
                }
                let resp = end
                    .add(
                        egui::Button::new(face)
                            .selected(lit)
                            .min_size(egui::vec2(BUTTON, BUTTON)),
                    )
                    .on_hover_text(b.label.as_str());
                let label = b.label.clone();
                resp.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Button, true, lit, &label)
                });
                if resp.clicked() {
                    ctl_picked = Some(b.clone());
                }
                // its ring while it waits, its answer's plate toward the tiles
                let (ring, plate) = (answers.ring(&b.id, now), answers.plate(&b.id, now));
                crate::video_tiles::draw_answer(&painter, resp.rect, ring, plate, room, above);
                placed.push((format!("ctl:{}", b.id), resp.rect));
            }
        }
        // the more list (T-390): the hidden ones, blik's first; above a bottom bar, below a top one,
        // beside a side one
        let mut listed = listed;
        if more_clicked {
            listed = !listed;
            if verbose {
                println!(
                    "blik: tiles bar more {}",
                    if listed { "open" } else { "closed" }
                );
            }
        }
        let ppp = ctx.pixels_per_point();
        let mut list = None;
        if let (true, Some(anchor)) = (listed, more_rect) {
            let mut items: Vec<MoreItem> = hidden
                .iter()
                .map(|b| MoreItem {
                    name: b.name.to_string(),
                    face: chrome::face(b.icon, b.short, icons, style::BODY),
                    label: b.words.to_string(),
                    ink: None,
                    off: false,
                })
                .collect();
            items.extend(ctls[ctl_n..].iter().map(|b| MoreItem {
                name: format!("ctl:{}", b.id),
                face: b.face(icons, style::BODY),
                label: b.label.clone(),
                ink: b.ink(alert),
                off: false,
            }));
            let gap = egui::vec2(style::STEP, style::STEP);
            let (pos, pivot) = match edge {
                TilesBar::Top => (
                    anchor.right_bottom() + egui::vec2(0.0, gap.y),
                    egui::Align2::RIGHT_TOP,
                ),
                TilesBar::Left => (
                    anchor.right_bottom() + egui::vec2(gap.x, 0.0),
                    egui::Align2::LEFT_BOTTOM,
                ),
                TilesBar::Right => (
                    anchor.left_bottom() - egui::vec2(gap.x, 0.0),
                    egui::Align2::RIGHT_BOTTOM,
                ),
                TilesBar::Bottom | TilesBar::Off => (
                    anchor.right_top() - egui::vec2(0.0, gap.y),
                    egui::Align2::RIGHT_BOTTOM,
                ),
            };
            let d = more::draw(ctx, "bar", pos, pivot, anchor, &items);
            if let Some(k) = d.picked {
                if verbose {
                    println!("blik: tiles bar click {} (more)", items[k].name);
                }
                match hidden.get(k) {
                    Some(b) => picked = Some((b.name, b.cmd)),
                    None => ctl_picked = ctls.get(ctl_n + k - hidden.len()).cloned(),
                }
                listed = false;
            } else if d.outside {
                listed = false;
                if verbose {
                    println!("blik: tiles bar more closed");
                }
            }
            if listed {
                list = Some((d.rect, more::lines_text(&d.lines, ppp)));
            }
        }
        let names: Vec<String> = hidden
            .iter()
            .map(|b| b.name.to_string())
            .chain(ctls[ctl_n..].iter().map(|b| format!("ctl:{}", b.id)))
            .collect();
        let more_line = match (&list, names.is_empty()) {
            (_, true) => String::new(),
            (None, false) => format!("blik: tiles bar hidden {}", names.join(",")),
            (Some((_, l)), false) => format!(
                "blik: tiles bar hidden {}\nblik: tiles bar list {l}",
                names.join(",")
            ),
        };
        let px: Vec<(String, [i32; 4])> = placed
            .iter()
            .map(|(n, r)| {
                (
                    n.clone(),
                    [
                        (r.min.x * ppp).round() as i32,
                        (r.min.y * ppp).round() as i32,
                        (r.width() * ppp).round() as i32,
                        (r.height() * ppp).round() as i32,
                    ],
                )
            })
            .collect();
        if let Some(t) = self.video_tiles.as_mut() {
            t.bar_rect = Some(rect);
            let close_all_hidden = hidden.iter().any(|b| b.name == "close_all");
            t.close_all_ok = placed
                .iter()
                .filter(|(n, _)| n == "close_all" || (close_all_hidden && n == "more"))
                .map(|(_, r)| *r)
                .chain(list.as_ref().map(|(r, _)| *r).filter(|_| close_all_hidden))
                .collect();
            if verbose && t.bar_logged != px {
                for (n, [x, y, w, h]) in &px {
                    println!("blik: tiles bar {n} at {x},{y},{w},{h}");
                }
                t.bar_logged = px;
            }
            if verbose && t.bar_more_logged != more_line {
                for l in more_line.lines() {
                    println!("{l}");
                }
                t.bar_more_logged = more_line;
            }
            if listed {
                t.more = Some(MoreOpen {
                    at: MoreAt::Bar,
                    rect: list.map(|(r, _)| r),
                });
            } else if t.more.is_some_and(|m| m.at == MoreAt::Bar) {
                t.more = None;
            }
        }
        if let Some(b) = ctl_picked {
            self.ctl_click(crate::video_tiles::To::Window, &b);
        }
        if let Some((name, cmd)) = picked {
            if verbose {
                println!("blik: tiles bar click {name}");
            }
            self.execute(cmd, ctx);
        }
    }

    /// The command's shortest key in the tiles' table (rebinds included), or "".
    fn tile_key_of(&self, cmd: Command) -> String {
        self.tile_key_text
            .get(cmd.name())
            .cloned()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r() -> egui::Rect {
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(800.0, 600.0))
    }

    #[test]
    fn the_bar_takes_its_strip_at_its_edge_and_the_tiles_keep_the_rest() {
        let (tiles, bar) = split(r(), TilesBar::Bottom);
        assert_eq!(
            bar,
            Some(egui::Rect::from_min_max(
                egui::pos2(0.0, 564.0),
                egui::pos2(800.0, 600.0)
            ))
        );
        assert_eq!(
            tiles,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(800.0, 564.0))
        );
        let (tiles, bar) = split(r(), TilesBar::Top);
        assert_eq!(bar.map(|b| (b.min.y, b.max.y)), Some((0.0, 36.0)));
        assert_eq!((tiles.min.y, tiles.max.y), (36.0, 600.0));
        let (tiles, bar) = split(r(), TilesBar::Left);
        assert_eq!(bar.map(|b| (b.min.x, b.max.x)), Some((0.0, 36.0)));
        assert_eq!((tiles.min.x, tiles.max.x), (36.0, 800.0));
        let (tiles, bar) = split(r(), TilesBar::Right);
        assert_eq!(bar.map(|b| (b.min.x, b.max.x)), Some((764.0, 800.0)));
        assert_eq!((tiles.min.x, tiles.max.x), (0.0, 764.0));
    }

    #[test]
    fn no_bar_when_off_or_when_the_window_cannot_keep_a_tile_beside_it() {
        assert_eq!(split(r(), TilesBar::Off), (r(), None));
        let flat = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(800.0, 72.0));
        assert_eq!(split(flat, TilesBar::Bottom), (flat, None));
        assert!(split(flat, TilesBar::Left).1.is_some());
        let thin = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(60.0, 600.0));
        assert_eq!(split(thin, TilesBar::Right), (thin, None));
    }
}
