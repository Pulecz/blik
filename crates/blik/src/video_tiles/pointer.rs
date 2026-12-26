//! The pointer over the tiles: what a press landed on, when a tile's row wakes, when the focus outline goes, and how the
//! reorder mode keeps the pointer from the players.

use eframe::egui;

/// T-271 (D-313): the tile the pointer focuses as it moves over tile `under`: that tile, when focus
/// follows the pointer, the pointer `moved` inside the window (it was in the window before and its
/// place changed: a window mapped under a still pointer gets an enter, which is no move), no button
/// is held (a drag, a press going to one tile) and it is not the focused one already. A layout
/// moving under a still pointer sends no move at all; a filled window shows one tile, the focused one.
pub(crate) fn pointer_focus(
    by_pointer: bool,
    focus: usize,
    under: Option<usize>,
    held: bool,
    moved: bool,
) -> Option<usize> {
    let i = under?;
    (by_pointer && moved && !held && i != focus).then_some(i)
}

/// T-447 (D-397): whether a move to `p` over tile `i` counts as one for the row: a move into another
/// tile always; inside the tile, `WAKE_MOVE` or more from `from`, where the last counted move ended.
pub(crate) fn row_wakes(
    last: Option<usize>,
    from: Option<egui::Pos2>,
    i: usize,
    p: egui::Pos2,
) -> bool {
    last != Some(i) || from.is_none_or(|q| q.distance(p) >= crate::glyph::WAKE_MOVE)
}

/// T-344, T-448 (loupe#1): whether this frame's events hold input that keeps the outline: a key
/// press, a button, the wheel, or a motion onto another device pixel than the one before it (the
/// first against `last`, the pointer's place before this frame). A sub-pixel step or a repeat at
/// the same pixel is no pointer at work.
pub(crate) fn input_active(events: &[egui::Event], last: Option<egui::Pos2>, ppp: f32) -> bool {
    let px = |p: egui::Pos2| ((p.x * ppp).round(), (p.y * ppp).round());
    let mut last = last;
    for e in events {
        match e {
            egui::Event::Key { pressed: true, .. }
            | egui::Event::PointerButton { .. }
            | egui::Event::MouseWheel { .. } => return true,
            egui::Event::PointerMoved(p) => {
                if last.is_none_or(|q| px(q) != px(*p)) {
                    return true;
                }
                last = Some(*p);
            }
            _ => {}
        }
    }
    false
}

/// T-447 (D-397): when the row's 2 s count from: the last move `at`, or `now` while the pointer `p`
/// rests on the row or the strip as last drawn, so a row under a resting pointer stays.
pub(crate) fn row_since(
    at: std::time::Instant,
    p: egui::Pos2,
    held_on: [Option<egui::Rect>; 3],
    now: std::time::Instant,
) -> std::time::Instant {
    if held_on.iter().flatten().any(|r| r.contains(p)) {
        now
    } else {
        at
    }
}

/// T-471: the rects a press is told against: this frame's row with its tile's number, the row's
/// rect in the frame before (egui hit-tests a press against the widgets of the frame before, so a
/// row new this frame takes no press), the timeline, the open more list and the bar.
#[derive(Clone, Copy)]
pub(crate) struct PressRects {
    pub(crate) row: Option<(usize, egui::Rect)>,
    pub(crate) row_last: Option<egui::Rect>,
    pub(crate) line: Option<egui::Rect>,
    /// T-480: the strip's raised volume slider.
    pub(crate) column: Option<egui::Rect>,
    pub(crate) list: Option<egui::Rect>,
    pub(crate) bar: Option<egui::Rect>,
}

impl PressRects {
    /// Whether a press at `p` is blik's own: the row, the strip, its slider, an open list, the bar.
    pub(crate) fn covers(&self, p: egui::Pos2) -> bool {
        let row = self.row.map(|(_, r)| r);
        [row, self.line, self.column, self.list, self.bar]
            .into_iter()
            .flatten()
            .any(|r| r.contains(p))
    }
}

/// T-471: what a press or release at `p` lands on, said under `--verbose` so a lost row click names
/// where it went: `under` the tile under it, `moved` the tile the pointer last moved over and how
/// many ms ago (the row shows `SHOWN_FOR` after a move).
pub(crate) fn press_target(
    p: egui::Pos2,
    at: PressRects,
    under: Option<usize>,
    moved: Option<(usize, u128)>,
) -> String {
    if at.list.is_some_and(|r| r.contains(p)) {
        return "list".to_string();
    }
    if let Some((n, _)) = at.row.filter(|(_, r)| r.contains(p)) {
        return if at.row_last.is_some_and(|q| q.contains(p)) {
            format!("row {n}")
        } else {
            format!("row {n}, not drawn there the frame before")
        };
    }
    if let Some((n, _)) = at.row.filter(|_| at.line.is_some_and(|r| r.contains(p))) {
        return format!("strip {n}");
    }
    if let Some((n, _)) = at.row.filter(|_| at.column.is_some_and(|r| r.contains(p))) {
        return format!("slider {n}");
    }
    if at.bar.is_some_and(|r| r.contains(p)) {
        return "bar".to_string();
    }
    let Some(n) = under else {
        return "no tile".to_string();
    };
    let row = match at.row {
        Some((m, _)) => format!("the row on tile {m}"),
        None => "no row".to_string(),
    };
    match moved {
        Some((m, ms)) => format!("tile {n} ({row}; moved {ms} ms ago over tile {m})"),
        None => format!("tile {n} ({row}; no move yet)"),
    }
}

/// The focus outline's timeout (T-344, D-336): with `hides` set it hides after that long without a
/// focus change, a key or a pointer move, and the next one shows it again; None keeps it shown.
#[derive(Debug, Clone)]
pub(crate) struct OutlineTimer {
    hides: Option<std::time::Duration>,
    since: std::time::Instant,
    focus: usize,
    shown: bool,
}

impl OutlineTimer {
    pub(crate) fn new(hides: Option<std::time::Duration>, now: std::time::Instant) -> OutlineTimer {
        OutlineTimer {
            hides,
            since: now,
            focus: 0,
            shown: true,
        }
    }

    /// At `now`, with tile `focus` focused and `active` (a key or the pointer this frame): whether the
    /// outline shows, whether that changed, and how long until it hides (None: it shows for good or
    /// is hidden).
    pub(crate) fn update(
        &mut self,
        now: std::time::Instant,
        focus: usize,
        active: bool,
    ) -> (bool, bool, Option<std::time::Duration>) {
        if active || focus != self.focus {
            self.since = now;
            self.focus = focus;
        }
        let (shown, wait) = match self.hides {
            None => (true, None),
            Some(h) => {
                let gone = now.saturating_duration_since(self.since);
                if gone >= h {
                    (false, None)
                } else {
                    (true, Some(h - gone))
                }
            }
        };
        let changed = shown != self.shown;
        self.shown = shown;
        (shown, changed, wait)
    }
}

/// T-600 (D-498): two clicks of the left button on one tile are a double click. It is known at the second press, where
/// egui tells it at the release: mpv must not see that press, or its own double click toggles the window's fullscreen.
#[derive(Debug)]
pub(crate) struct Pairs<T> {
    /// The tile's number, where and when the first press was, and what the tile showed.
    first: Option<(usize, egui::Pos2, f64, T)>,
    second: Option<(usize, egui::Pos2, T)>,
}

/// From press to press. mpv counts 0.3 s, so a pair for mpv is one here too, the time to its thread included.
const PAIR_SECS: f64 = 0.35;
/// How far the hand may move, in points: egui's own for a click.
const PAIR_MOVE: f32 = 6.0;

impl<T> Default for Pairs<T> {
    fn default() -> Self {
        Pairs {
            first: None,
            second: None,
        }
    }
}

impl<T> Pairs<T> {
    /// A press at `at`, on a tile (its number, what it shows) or beside them: whether it is the second of two.
    pub(crate) fn press(&mut self, on: Option<(usize, T)>, at: egui::Pos2, now: f64) -> bool {
        let first = self.first.take();
        let Some((n, shows)) = on else {
            return false;
        };
        match first {
            Some((m, was, then, showed))
                if m == n && now - then <= PAIR_SECS && was.distance(at) <= PAIR_MOVE =>
            {
                self.second = Some((n, at, showed));
                true
            }
            _ => {
                self.first = Some((n, at, now, shows));
                false
            }
        }
    }

    /// The release: None when the press before it was not the second of two, else that tile and what it showed at the
    /// first press; `Some(None)` when the hand has dragged since.
    pub(crate) fn release(&mut self, at: egui::Pos2) -> Option<Option<(usize, T)>> {
        let (n, was, showed) = self.second.take()?;
        Some((was.distance(at) <= PAIR_MOVE).then_some((n, showed)))
    }
}

/// The pointer's part of egui's input, taken out while the view tiles draw in the reorder mode
/// (T-384).
pub(crate) struct HiddenPointer {
    pointer: egui::PointerState,
    scroll: egui::Vec2,
    events: Vec<egui::Event>,
}

/// T-384: an event of the pointer (a move, a button, the wheel, a pinch, a touch).
fn pointer_event(e: &egui::Event) -> bool {
    matches!(
        e,
        egui::Event::PointerMoved(_)
            | egui::Event::MouseMoved(_)
            | egui::Event::PointerButton { .. }
            | egui::Event::PointerGone
            | egui::Event::MouseWheel { .. }
            | egui::Event::Zoom(_)
            | egui::Event::Rotate(_)
            | egui::Event::Touch { .. }
    )
}

/// T-384: the pointer's events, its state and the scroll out of this frame's input, so the code
/// that runs until `show_pointer` sees no pointer at all.
pub(crate) fn hide_pointer(ctx: &egui::Context) -> HiddenPointer {
    ctx.input_mut(|i| {
        let (events, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut i.events)
            .into_iter()
            .partition(pointer_event);
        i.events = rest;
        HiddenPointer {
            pointer: std::mem::take(&mut i.pointer),
            scroll: std::mem::take(&mut i.smooth_scroll_delta),
            events,
        }
    })
}

/// T-390: the presses and wheel turns over `rects` out of this frame's input (the moves stay), so a view
/// drawn before the row or a list over it never hands them to its mpv; put back after the views.
pub(crate) fn take_presses_in(ctx: &egui::Context, rects: &[egui::Rect]) -> Vec<egui::Event> {
    ctx.input_mut(|i| {
        let hover = i.pointer.hover_pos();
        let inside = |p: egui::Pos2| rects.iter().any(|r| r.contains(p));
        let (taken, rest): (Vec<_>, Vec<_>) =
            std::mem::take(&mut i.events)
                .into_iter()
                .partition(|e| match e {
                    egui::Event::PointerButton { pos, .. } => inside(*pos),
                    egui::Event::MouseWheel { .. } => hover.is_some_and(inside),
                    _ => false,
                });
        i.events = rest;
        taken
    })
}

/// T-384: the pointer `hide_pointer` took out, back in this frame's input.
pub(crate) fn show_pointer(ctx: &egui::Context, h: HiddenPointer) {
    ctx.input_mut(|i| {
        i.pointer = h.pointer;
        i.smooth_scroll_delta = h.scroll;
        i.events.extend(h.events);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_presses_on_one_tile_are_a_pair() {
        let at = |x: f32| egui::pos2(x, 100.0);
        let mut p = Pairs::default();
        assert!(!p.press(Some((2, "a")), at(100.0), 1.0));
        assert_eq!(
            p.release(at(100.0)),
            None,
            "the first release is the tile's"
        );
        // the hand moved 3 points; what counts is what the first press was on
        assert!(p.press(Some((2, "b")), at(103.0), 1.13));
        assert_eq!(p.release(at(103.0)), Some(Some((2, "a"))));
        // a third press begins anew
        assert!(!p.press(Some((2, "b")), at(103.0), 1.26));
        assert_eq!(p.release(at(103.0)), None);
        // too late, too far, another tile, a button between them
        assert!(!p.press(Some((2, "b")), at(103.0), 1.7));
        assert!(!p.press(Some((2, "b")), at(110.0), 1.8));
        assert!(!p.press(Some((3, "c")), at(110.0), 1.9));
        assert!(!p.press(None, at(110.0), 2.0));
        assert!(!p.press(Some((3, "c")), at(110.0), 2.1));
        // the second press dragged: nobody's click
        assert!(p.press(Some((3, "c")), at(110.0), 2.2));
        assert_eq!(p.release(at(150.0)), Some(None));
    }

    // T-384: the reorder mode's views draw with no pointer at all, and the reorder's own sense after
    // them gets every pointer event back
    // T-471: a press names what it landed on; a row new this frame says so (egui hit-tests the frame
    // before), a press beside the row names its tile, the row's state and the last move
    #[test]
    fn a_press_names_what_it_landed_on() {
        let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
            egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
        };
        let row = rect(100.0, 0.0, 200.0, 30.0);
        let at = PressRects {
            row: Some((2, row)),
            row_last: Some(row),
            line: Some(rect(0.0, 280.0, 300.0, 300.0)),
            column: Some(rect(280.0, 150.0, 300.0, 280.0)),
            list: None,
            bar: Some(rect(0.0, 300.0, 600.0, 340.0)),
        };
        let p = egui::pos2(150.0, 10.0);
        assert_eq!(press_target(p, at, Some(2), Some((2, 300))), "row 2");
        let fresh = PressRects {
            row_last: None,
            ..at
        };
        assert_eq!(
            press_target(p, fresh, Some(2), Some((2, 300))),
            "row 2, not drawn there the frame before"
        );
        assert_eq!(
            press_target(egui::pos2(10.0, 290.0), at, Some(2), None),
            "strip 2"
        );
        assert_eq!(
            press_target(egui::pos2(290.0, 200.0), at, Some(2), None),
            "slider 2"
        );
        assert_eq!(
            press_target(egui::pos2(400.0, 320.0), at, None, None),
            "bar"
        );
        let hidden = PressRects {
            row: None,
            line: None,
            column: None,
            ..at
        };
        assert_eq!(
            press_target(p, hidden, Some(2), Some((2, 2140))),
            "tile 2 (no row; moved 2140 ms ago over tile 2)"
        );
        assert_eq!(
            press_target(egui::pos2(50.0, 100.0), at, Some(1), None),
            "tile 1 (the row on tile 2; no move yet)"
        );
        assert_eq!(
            press_target(egui::pos2(900.0, 900.0), hidden, None, None),
            "no tile"
        );
    }

    // T-447 (D-397): a move under 3 points inside the tile is a resting hand's; into another tile or
    // 3 points and more, it counts
    #[test]
    fn a_small_move_inside_a_tile_does_not_wake_its_row() {
        let from = Some(egui::pos2(100.0, 100.0));
        assert!(!row_wakes(Some(1), from, 1, egui::pos2(102.0, 100.0)));
        assert!(!row_wakes(Some(1), from, 1, egui::pos2(101.5, 101.5)));
        assert!(row_wakes(Some(1), from, 1, egui::pos2(103.0, 100.0)));
        assert!(row_wakes(Some(1), from, 1, egui::pos2(104.0, 100.0)));
        assert!(row_wakes(Some(0), from, 1, egui::pos2(101.0, 100.0)));
        assert!(row_wakes(None, None, 1, egui::pos2(101.0, 100.0)));
    }

    // T-448 (loupe#1): a motion that moved no device pixel keeps no outline; a pixel step, a key,
    // a button or the wheel does; each motion is told against the one before it in the frame
    #[test]
    fn a_motion_that_moved_no_pixel_keeps_no_outline() {
        let at = |x: f32| egui::Event::PointerMoved(egui::pos2(x, 100.0));
        let last = Some(egui::pos2(100.0, 100.0));
        assert!(!input_active(&[], last, 1.0));
        assert!(!input_active(&[at(100.0)], last, 1.0), "the same place");
        assert!(!input_active(&[at(100.25)], last, 1.0), "a quarter pixel");
        assert!(input_active(&[at(101.0)], last, 1.0), "a pixel on");
        assert!(
            input_active(&[at(100.25)], last, 2.0),
            "half a device pixel at scale 2"
        );
        assert!(
            !input_active(&[at(100.25), at(100.4)], last, 1.0),
            "steps inside one pixel"
        );
        assert!(
            input_active(&[at(100.25), at(100.75)], last, 1.0),
            "steps onto the next"
        );
        assert!(input_active(&[at(100.0)], None, 1.0), "the first motion");
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, 1.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        };
        assert!(input_active(&[at(100.0), wheel], last, 1.0), "the wheel");
    }

    // T-447 (D-397): the row's 2 s start again while the pointer rests on the row or the strip
    #[test]
    fn a_row_under_a_resting_pointer_counts_from_now() {
        let now = std::time::Instant::now();
        let at = now - std::time::Duration::from_secs(5);
        let row = egui::Rect::from_min_max(egui::pos2(100.0, 0.0), egui::pos2(200.0, 30.0));
        let strip = egui::Rect::from_min_max(egui::pos2(0.0, 270.0), egui::pos2(300.0, 300.0));
        assert_eq!(
            row_since(at, egui::pos2(150.0, 10.0), [Some(row), None, None], now),
            now
        );
        assert_eq!(
            row_since(
                at,
                egui::pos2(50.0, 280.0),
                [Some(row), Some(strip), None],
                now
            ),
            now
        );
        assert_eq!(
            row_since(
                at,
                egui::pos2(50.0, 100.0),
                [Some(row), Some(strip), None],
                now
            ),
            at
        );
        assert_eq!(
            row_since(at, egui::pos2(150.0, 10.0), [None, None, None], now),
            at
        );
    }

    #[test]
    fn the_reorder_mode_hides_the_pointer_from_the_views_and_gives_it_back() {
        let ctx = egui::Context::default();
        let pos = egui::pos2(10.0, 10.0);
        let raw = egui::RawInput {
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::Text("a".to_string()),
            ],
            ..Default::default()
        };
        let mut checked = false;
        let mut output = ctx.run_pass(raw, |ctx| {
            let h = hide_pointer(ctx);
            ctx.input(|i| {
                assert_eq!(i.events.len(), 1, "only the text stays: {:?}", i.events);
                assert!(!i.events.iter().any(pointer_event));
                assert!(!i.pointer.any_down());
                assert_eq!(i.pointer.hover_pos(), None);
            });
            show_pointer(ctx, h);
            ctx.input(|i| {
                assert_eq!(i.events.iter().filter(|e| pointer_event(e)).count(), 2);
                assert!(i.pointer.secondary_down());
                assert_eq!(i.pointer.hover_pos(), Some(pos));
            });
            checked = true;
        });
        // the font atlas's upload, which no painter takes here (epaint asserts it was handled)
        output.textures_delta.clear();
        assert!(checked);
    }

    #[test]
    fn the_pointer_focuses_another_tile_only_when_asked_and_no_button_is_held() {
        // T-271 (D-313): moving into tile 2 with tile 0 focused
        assert_eq!(pointer_focus(true, 0, Some(2), false, true), Some(2));
        // the focused tile, no tile (a gap, outside), a held button, the click mode, the window's
        // enter under a still pointer (no move): nothing
        assert_eq!(pointer_focus(true, 2, Some(2), false, true), None);
        assert_eq!(pointer_focus(true, 0, None, false, true), None);
        assert_eq!(pointer_focus(true, 0, Some(2), true, true), None);
        assert_eq!(pointer_focus(false, 0, Some(2), false, true), None);
        assert_eq!(pointer_focus(true, 0, Some(2), false, false), None);
    }
}
