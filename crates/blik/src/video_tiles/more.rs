//! The more menu (T-390, DESIGN 40.9, D-374): a tile row or the bar that cannot draw every button ends
//! with a more button; a click on it opens a list of the hidden buttons, one line each (its icon and its
//! label), and a click on a line runs that button. Esc or a press outside closes the list. The owner,
//! 2026-11-25: "blik buttons first, a media library organizer keys don't have priority, so some kind of drop down menu if the
//! buttons won't fit".

use eframe::egui;

use crate::style;

/// The list's width: a 40-character label (DESIGN 40.5's longest) at the body size, its icon before it.
const WIDTH: f32 = 64.0 * style::STEP;

/// Whose more button opened the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MoreAt {
    /// The row of the tile with this number (`Tile::n`, stable across reorders).
    Tile(usize),
    /// The tiles window's bar.
    Bar,
}

/// The open list: whose, and where it was drawn last (its presses reach no tile).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MoreOpen {
    pub(crate) at: MoreAt,
    pub(crate) rect: Option<egui::Rect>,
}

/// One line of the list: its name in the verbose lines, its face and its words.
pub(crate) struct MoreItem {
    pub(crate) name: String,
    pub(crate) face: egui::RichText,
    pub(crate) label: String,
    /// A colour of its own for the icon and the words (T-445: a controller's trash).
    pub(crate) ink: Option<egui::Color32>,
    /// Greyed by its controller (T-402, D-382): drawn grey, a click on it does nothing.
    pub(crate) off: bool,
}

/// What a drawn list gives back.
pub(crate) struct Drawn {
    /// Its rect this frame.
    pub(crate) rect: egui::Rect,
    /// The line clicked, if any.
    pub(crate) picked: Option<usize>,
    /// A press outside it and outside its more button: it closes.
    pub(crate) outside: bool,
    /// Each line's name and rect, for the verbose line.
    pub(crate) lines: Vec<(String, egui::Rect)>,
}

/// The list at `pos`, its corner `pivot` there (below a tile's more button, above a bottom bar's).
/// `anchor` is the more button: a press on it is the button's own (it closes the list), not outside.
pub(crate) fn draw(
    ctx: &egui::Context,
    salt: impl std::hash::Hash + std::fmt::Debug,
    pos: egui::Pos2,
    pivot: egui::Align2,
    anchor: egui::Rect,
    items: &[MoreItem],
) -> Drawn {
    let shown = egui::Area::new(egui::Id::unique(("blik-more", salt)))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .pivot(pivot)
        .constrain(true)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .show(ui, |ui| {
                    ui.set_max_width(WIDTH);
                    ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                        let mut picked = None;
                        let mut lines = Vec::with_capacity(items.len());
                        for (k, it) in items.iter().enumerate() {
                            let mut job = egui::text::LayoutJob::default();
                            let inked = |t: egui::RichText| match it.ink {
                                Some(c) => t.color(c),
                                None => t,
                            };
                            inked(it.face.clone()).append_to(
                                &mut job,
                                ui.style(),
                                egui::FontSelection::Default,
                                egui::Align::Center,
                            );
                            inked(egui::RichText::new(format!("  {}", it.label))).append_to(
                                &mut job,
                                ui.style(),
                                egui::FontSelection::Default,
                                egui::Align::Center,
                            );
                            let resp = ui.add_enabled(
                                !it.off,
                                egui::Button::new(job)
                                    .frame(false)
                                    .wrap_mode(egui::TextWrapMode::Truncate)
                                    .min_size(egui::vec2(0.0, style::TILES_BAR_BUTTON)),
                            );
                            let label = it.label.clone();
                            let enabled = !it.off;
                            resp.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Button, enabled, &label)
                            });
                            if resp.clicked() {
                                picked = Some(k);
                            }
                            lines.push((it.name.clone(), resp.rect));
                        }
                        (picked, lines)
                    })
                    .inner
                })
                .inner
        });
    let rect = shown.response.rect;
    let (picked, lines) = shown.inner;
    let outside = ctx.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !rect.contains(p) && !anchor.contains(p))
    });
    Drawn {
        rect,
        picked,
        outside,
        lines,
    }
}

/// The list's lines as one verbose line's text: `NAME at x,y,w,h; ...` in pixels.
pub(crate) fn lines_text(lines: &[(String, egui::Rect)], ppp: f32) -> String {
    lines
        .iter()
        .map(|(name, r)| {
            format!(
                "{name} at {},{},{},{}",
                (r.min.x * ppp).round(),
                (r.min.y * ppp).round(),
                (r.width() * ppp).round(),
                (r.height() * ppp).round()
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// The bar's fit (DESIGN 40.2, 40.9): `groups` are blik's buttons per group, `ctls` the controller's,
/// `along` the strip's length, `unit` one button with its spacing, `gap` the space between groups. blik's
/// buttons take the room first, in order, then the controller's in add order; when not all fit, a more
/// button at the far end takes one unit. Returns how many of blik's and of the controller's show, and
/// whether the more button does.
pub(crate) fn bar_fit(
    groups: &[usize],
    ctls: usize,
    along: f32,
    unit: f32,
    gap: f32,
) -> (usize, usize, bool) {
    let blik: usize = groups.iter().sum();
    let gaps = groups.len().saturating_sub(1) + usize::from(ctls > 0);
    let all = (blik + ctls) as f32 * unit + gaps as f32 * gap;
    if all <= along {
        return (blik, ctls, false);
    }
    // the more button's unit first, then blik's buttons with the gaps before their groups
    let mut left = along - unit;
    let mut shown = 0;
    'groups: for (g, n) in groups.iter().enumerate() {
        if g > 0 {
            left -= gap;
        }
        for _ in 0..*n {
            if left < unit {
                break 'groups;
            }
            left -= unit;
            shown += 1;
        }
    }
    let ctl_shown = if shown == blik && ctls > 0 {
        (((left - gap) / unit).floor().max(0.0) as usize).min(ctls)
    } else {
        0
    };
    (shown, ctl_shown, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_keeps_blik_first_then_the_controllers_then_a_more_button() {
        // 3 + 1 + 2 + 2 + 2 of blik's, 4 of the controller's, 10 px a button, 2 px a gap
        let groups = [3, 1, 2, 2, 2];
        // everything: 14 buttons, 5 gaps
        assert_eq!(bar_fit(&groups, 4, 150.0, 10.0, 2.0), (10, 4, false));
        // short by one: the more button, blik's ten, two of the controller's
        assert_eq!(bar_fit(&groups, 4, 140.0, 10.0, 2.0), (10, 2, true));
        // room for the more button and blik's first six only (with their gaps)
        assert_eq!(bar_fit(&groups, 4, 80.0, 10.0, 2.0), (6, 0, true));
        // no controller's buttons and enough room: no more button
        assert_eq!(bar_fit(&groups, 0, 108.0, 10.0, 2.0), (10, 0, false));
    }
}
