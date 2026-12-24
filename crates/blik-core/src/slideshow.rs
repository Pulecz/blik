//! Slideshow logic (T-065, D-133, D-138, D-141, DESIGN 16): the order pictures come in (in order or
//! shuffled, each picture once per round) and the timer of the current picture or page (pause keeps the
//! elapsed time, `fraction` feeds the progress bar). Toolkit-agnostic: times are passed in.

use std::time::{Duration, Instant};

/// The slideshow's interval range in seconds (`[view] slideshow_secs`).
pub const SECS_RANGE: std::ops::RangeInclusive<f32> = 0.1..=86400.0;

/// Seconds from the command line or the socket (T-573): what is below the range counts as its lower end, as it always did;
/// `None` for what is no time to wait, or longer than a day.
pub fn seconds(secs: f64) -> Option<f32> {
    let secs = Some(secs as f32).filter(|s| *s > 0.0 && s <= SECS_RANGE.end())?;
    Some(secs.max(*SECS_RANGE.start()))
}

/// The interval after one `[` (slower) or `]` (faster) press: `step` seconds more or less, kept inside
/// [`SECS_RANGE`].
pub fn stepped(secs: f32, step: f32, faster: bool) -> f32 {
    let s = if faster { secs - step } else { secs + step };
    // Round to the step's grid of tenths so repeated steps do not drift (0.1 + 0.2 ...).
    ((s * 10.0).round() / 10.0).clamp(*SECS_RANGE.start(), *SECS_RANGE.end())
}

/// When the slideshow's progress bar shows (`[view] slideshow_progress`, D-138; uosc's `progress`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Windowed,
    Fullscreen,
    Always,
    Never,
}

impl Progress {
    pub const NAMES: [&'static str; 4] = ["windowed", "fullscreen", "always", "never"];

    pub fn from_name(s: &str) -> Option<Progress> {
        match s {
            "windowed" => Some(Progress::Windowed),
            "fullscreen" => Some(Progress::Fullscreen),
            "always" => Some(Progress::Always),
            "never" => Some(Progress::Never),
            _ => None,
        }
    }

    /// Whether the bar shows in a window that is (`true`) or is not fullscreen.
    pub fn shows(self, fullscreen: bool) -> bool {
        match self {
            Progress::Windowed => !fullscreen,
            Progress::Fullscreen => fullscreen,
            Progress::Always => true,
            Progress::Never => false,
        }
    }
}

/// The order of a slideshow over a list of `len` positions.
#[derive(Debug, Clone, Default)]
pub struct Order {
    pub shuffle: bool,
    /// The current round's permutation (shuffle only).
    perm: Vec<usize>,
    rng: u64,
}

impl Order {
    pub fn new(shuffle: bool, seed: u64) -> Order {
        Order {
            shuffle,
            perm: Vec::new(),
            rng: seed | 1,
        }
    }

    /// Switch shuffle on or off; a new round starts.
    pub fn set_shuffle(&mut self, on: bool) {
        self.shuffle = on;
        self.perm.clear();
    }

    /// The position after `pos` in this order, or `None` at the end of a round when `wrap` is off. In
    /// order: `pos + 1`. Shuffled: the next of this round's permutation; a new round is a new
    /// permutation that does not start with `pos` (no picture twice in a row).
    pub fn after(&mut self, pos: usize, len: usize, wrap: bool) -> Option<usize> {
        if len == 0 {
            return None;
        }
        if !self.shuffle {
            return if pos + 1 < len {
                Some(pos + 1)
            } else {
                wrap.then_some(0)
            };
        }
        if self.perm.len() != len {
            self.new_round(len, Some(pos));
            // The round starts at the shown picture; the next one is the permutation's second.
            return self.perm.get(1).copied().or(wrap.then_some(pos));
        }
        let i = self.perm.iter().position(|p| *p == pos).unwrap_or(len - 1);
        if i + 1 < len {
            return Some(self.perm[i + 1]);
        }
        if !wrap {
            return None;
        }
        self.new_round(len, None);
        if len > 1 && self.perm[0] == pos {
            self.perm.swap(0, 1);
        }
        Some(self.perm[0])
    }

    /// A new permutation of `0..len` (Fisher-Yates); `first` is put at its start.
    fn new_round(&mut self, len: usize, first: Option<usize>) {
        self.perm = (0..len).collect();
        for i in (1..len).rev() {
            let j = (self.next_u64() % (i as u64 + 1)) as usize;
            self.perm.swap(i, j);
        }
        if let Some(f) = first.filter(|f| *f < len) {
            let at = self.perm.iter().position(|p| *p == f).unwrap_or(0);
            self.perm.swap(0, at);
        }
    }

    /// splitmix64: enough for an order, no dependency.
    fn next_u64(&mut self) -> u64 {
        self.rng = self.rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

/// The time of the current picture or page. A pause keeps the elapsed time; resume continues from it
/// (mpv's way).
#[derive(Debug, Clone, Copy)]
pub struct Timer {
    started: Instant,
    /// `Some(elapsed)` while paused.
    held: Option<Duration>,
}

impl Timer {
    pub fn new(now: Instant) -> Timer {
        Timer {
            started: now,
            held: None,
        }
    }

    /// A new picture or page: the time starts again (still paused if it was).
    pub fn restart(&mut self, now: Instant) {
        self.started = now;
        if self.held.is_some() {
            self.held = Some(Duration::ZERO);
        }
    }

    pub fn pause(&mut self, now: Instant) {
        if self.held.is_none() {
            self.held = Some(now.saturating_duration_since(self.started));
        }
    }

    pub fn resume(&mut self, now: Instant) {
        if let Some(e) = self.held.take() {
            self.started = now.checked_sub(e).unwrap_or(now);
        }
    }

    pub fn paused(&self) -> bool {
        self.held.is_some()
    }

    pub fn elapsed(&self, now: Instant) -> Duration {
        self.held
            .unwrap_or_else(|| now.saturating_duration_since(self.started))
    }

    /// Whether `interval` has run out (never while paused).
    pub fn due(&self, now: Instant, interval: Duration) -> bool {
        self.held.is_none() && self.elapsed(now) >= interval
    }

    /// How much of `interval` has run, 0..=1 (the progress bar).
    pub fn fraction(&self, now: Instant, interval: Duration) -> f32 {
        if interval.is_zero() {
            return 1.0;
        }
        (self.elapsed(now).as_secs_f32() / interval.as_secs_f32()).clamp(0.0, 1.0)
    }

    /// The time left until `interval` runs out (zero when due; the next wake while running).
    pub fn left(&self, now: Instant, interval: Duration) -> Duration {
        interval.saturating_sub(self.elapsed(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_order_steps_and_wraps() {
        let mut o = Order::new(false, 1);
        assert_eq!(o.after(0, 3, true), Some(1));
        assert_eq!(o.after(2, 3, true), Some(0));
        assert_eq!(o.after(2, 3, false), None);
        assert_eq!(o.after(0, 0, true), None);
    }

    #[test]
    fn shuffle_shows_each_picture_once_per_round() {
        for seed in [1, 7, 42, 0xdead_beef] {
            let mut o = Order::new(true, seed);
            let len = 9;
            let mut pos = 4;
            let mut seen = vec![pos];
            for _ in 1..len {
                pos = o.after(pos, len, true).unwrap();
                seen.push(pos);
            }
            let mut sorted = seen.clone();
            sorted.sort_unstable();
            assert_eq!(
                sorted,
                (0..len).collect::<Vec<_>>(),
                "seed {seed}: {seen:?}"
            );
            // The next round starts with a different picture than the last one shown.
            let next = o.after(pos, len, true).unwrap();
            assert_ne!(next, pos);
            // Without wrap the round ends.
            let mut o2 = Order::new(true, seed);
            let mut p = 0;
            let mut n = 1;
            while let Some(q) = o2.after(p, len, false) {
                p = q;
                n += 1;
            }
            assert_eq!(n, len);
        }
    }

    #[test]
    fn shuffle_is_not_the_list_order() {
        let mut o = Order::new(true, 3);
        let mut pos = 0;
        let mut seen = vec![0];
        for _ in 1..20 {
            pos = o.after(pos, 20, true).unwrap();
            seen.push(pos);
        }
        assert_ne!(seen, (0..20).collect::<Vec<_>>());
    }

    #[test]
    fn the_timer_holds_on_pause_and_continues() {
        let t0 = Instant::now();
        let s = Duration::from_secs;
        let iv = s(4);
        let mut t = Timer::new(t0);
        assert!(!t.due(t0 + s(3), iv));
        assert!((t.fraction(t0 + s(2), iv) - 0.5).abs() < 1e-6);
        t.pause(t0 + s(2));
        assert!(t.paused());
        assert!(!t.due(t0 + s(10), iv), "never due while paused");
        assert!(
            (t.fraction(t0 + s(10), iv) - 0.5).abs() < 1e-6,
            "stands still"
        );
        t.resume(t0 + s(10));
        assert!(
            (t.fraction(t0 + s(11), iv) - 0.75).abs() < 1e-6,
            "continues"
        );
        assert_eq!(t.left(t0 + s(11), iv), s(1));
        assert!(t.due(t0 + s(12), iv));
        t.restart(t0 + s(12));
        assert_eq!(t.fraction(t0 + s(12), iv), 0.0);
        t.pause(t0 + s(13));
        t.restart(t0 + s(14));
        assert!(t.paused() && t.fraction(t0 + s(20), iv) == 0.0);
    }

    #[test]
    fn progress_shows_by_window_state() {
        assert!(Progress::Windowed.shows(false) && !Progress::Windowed.shows(true));
        assert!(Progress::Fullscreen.shows(true) && !Progress::Fullscreen.shows(false));
        assert!(Progress::Always.shows(true) && !Progress::Never.shows(false));
        for n in Progress::NAMES {
            assert!(Progress::from_name(n).is_some());
        }
        assert_eq!(Progress::from_name("sometimes"), None);
    }

    #[test]
    fn steps_stay_in_range_without_drift() {
        assert_eq!(stepped(4.0, 0.5, true), 3.5);
        assert_eq!(stepped(4.0, 0.5, false), 4.5);
        assert_eq!(stepped(0.3, 0.5, true), 0.1);
        let mut s = 0.1;
        for _ in 0..3 {
            s = stepped(s, 0.1, false);
        }
        assert_eq!(s, 0.4);
    }

    #[test]
    fn seconds_from_outside_are_a_time_to_wait() {
        assert_eq!((seconds(5.0), seconds(0.01)), (Some(5.0), Some(0.1)));
        assert_eq!(seconds(86_400.0), Some(86_400.0));
        for odd in [0.0, -1.0, 86_401.0, 1e300, f64::NAN, f64::INFINITY] {
            assert_eq!(seconds(odd), None, "{odd}");
        }
    }
}
