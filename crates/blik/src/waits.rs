//! What the window waits for, and since when (T-450, DESIGN 35.2).
//!
//! A picture that decodes in 40 ms used to flash its "decoding N of M ..." line on the way. The first
//! second is silent now; then the line (or a cell's mark) shows until the picture is on screen. The
//! mark is still: while it waits the window draws one frame, at the end of the silent second.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use blik_core::ItemId;

/// How long a wait stays unsaid.
pub(crate) const SILENT: Duration = Duration::from_secs(1);

/// The items the last frame asked for that were not in yet: the viewer's picture, compare's panes, the
/// grid's cells. A frame asks again for each; one it no longer asks for is forgotten.
#[derive(Default)]
pub(crate) struct Waits {
    since: HashMap<ItemId, (Instant, u64)>,
    frame: u64,
    now: Option<Instant>,
    /// The shortest silence still running this frame.
    next: Option<Duration>,
}

impl Waits {
    /// A frame starts at `now`: what the last one did not ask for is no longer waited for.
    pub(crate) fn begin(&mut self, now: Instant) {
        let last = self.frame;
        self.since.retain(|_, (_, asked)| *asked == last);
        self.frame += 1;
        self.now = Some(now);
        self.next = None;
    }

    /// `id` is not in yet. True once it has waited `SILENT`: its mark shows.
    pub(crate) fn note(&mut self, id: ItemId) -> bool {
        let Some(now) = self.now else {
            return false;
        };
        let since = self.since.entry(id).or_insert((now, self.frame));
        since.1 = self.frame;
        let left = SILENT.saturating_sub(now.saturating_duration_since(since.0));
        if !left.is_zero() {
            self.next = Some(self.next.map_or(left, |n| n.min(left)));
        }
        left.is_zero()
    }

    /// Whether `id`, noted earlier this frame, has its mark.
    pub(crate) fn shows(&self, id: ItemId) -> bool {
        match (self.since.get(&id), self.now) {
            (Some((since, asked)), Some(now)) => {
                *asked == self.frame && now.saturating_duration_since(*since) >= SILENT
            }
            _ => false,
        }
    }

    /// When the window has to wake to show the next mark; `None` with no silence running.
    pub(crate) fn wake(&self) -> Option<Duration> {
        self.next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn a_wait_is_silent_for_a_second_and_wakes_the_window_once() {
        let t0 = Instant::now();
        let mut w = Waits::default();
        w.begin(t0);
        assert!(!w.note(1));
        assert_eq!(w.wake(), Some(SILENT));
        w.begin(t0 + MS(400));
        assert!(!w.note(1));
        assert_eq!(w.wake(), Some(MS(600)));
        assert!(!w.shows(1));
        w.begin(t0 + MS(1000));
        assert!(w.note(1));
        assert!(w.shows(1));
        assert_eq!(w.wake(), None, "a mark on screen asks for no frame");
    }

    #[test]
    fn a_picture_that_came_in_or_left_the_screen_starts_over() {
        let t0 = Instant::now();
        let mut w = Waits::default();
        w.begin(t0);
        w.note(1);
        // on screen: the frame does not ask for it
        w.begin(t0 + MS(500));
        assert!(!w.shows(1));
        assert_eq!(w.wake(), None);
        w.begin(t0 + MS(1500));
        assert!(!w.note(1), "asked again: a new second");
        assert_eq!(w.wake(), Some(SILENT));
    }

    #[test]
    fn the_wake_is_the_first_silence_that_ends() {
        let t0 = Instant::now();
        let mut w = Waits::default();
        w.begin(t0);
        w.note(1);
        w.begin(t0 + MS(700));
        w.note(1);
        w.note(2);
        assert_eq!(w.wake(), Some(MS(300)));
        w.begin(t0 + MS(1000));
        assert!(w.note(1));
        assert!(!w.note(2));
        assert_eq!(w.wake(), Some(MS(700)));
    }

    #[test]
    fn a_frame_drawn_twice_keeps_its_waits() {
        // egui may run a frame's passes twice; both ask, and the second pass is a frame of its own here
        let t0 = Instant::now();
        let mut w = Waits::default();
        for pass in 0..4 {
            w.begin(t0 + MS(pass / 2 * 1000));
            w.note(7);
        }
        assert!(w.shows(7));
    }
}
