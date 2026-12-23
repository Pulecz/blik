//! T-526 (D-439, DESIGN 30.2, spike S37): when a video is drawn as HDR.
//!
//! mpv draws PQ in BT.2020 while two options say so, and the window must carry the tag in the same frame.
//! mpv's core takes options at its own time and says what a file is at its own time, so:
//! - the options are asked for, never waited for; the tag follows mpv's answer;
//! - until then a new frame is taken undrawn (mpv's core answers nothing while its frame waits for a draw,
//!   S37: 600 ms), and the window keeps what it shows.

use std::time::{Duration, Instant};

/// The longest a frame waits for mpv's word; then it is drawn as the last one was.
const HOLD: Duration = Duration::from_millis(500);

/// What mpv has said of the file it plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Unknown,
    Sdr,
    Hdr,
}

impl Kind {
    /// From `video-params/gamma`; `None` while there is no video.
    pub(super) fn of(gamma: Option<&str>) -> Kind {
        match gamma {
            None | Some("") => Kind::Unknown,
            Some("pq" | "hlg") => Kind::Hdr,
            Some(_) => Kind::Sdr,
        }
    }

    pub(super) fn code(self) -> u8 {
        self as u8
    }

    pub(super) fn from_code(code: u8) -> Kind {
        [Kind::Unknown, Kind::Sdr, Kind::Hdr]
            .into_iter()
            .find(|k| k.code() == code)
            .unwrap_or(Kind::Unknown)
    }
}

/// What a frame does about it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Step {
    /// Ask mpv for HDR (true) or for what it drew before (false).
    pub(super) ask: Option<bool>,
    /// Draw nothing new yet.
    pub(super) hold: bool,
    /// Draw mpv's current frame again, new or not.
    pub(super) redraw: bool,
}

#[derive(Debug, Default)]
pub(super) struct Switch {
    /// The window can be in HDR for this video.
    pub(super) may: bool,
    /// What mpv was asked for last, and how many times it was asked.
    asked: bool,
    asks: u64,
    /// The texture is PQ: the window needs the tag.
    pub(super) on: bool,
    held: Option<Instant>,
    /// A video frame was taken undrawn meanwhile.
    pub(super) took: bool,
}

impl Switch {
    /// A new file is asked for: its own wait begins.
    pub(super) fn new_file(&mut self) {
        self.held = None;
    }

    /// `answered`: how many of the asks mpv has carried out.
    pub(super) fn step(&mut self, kind: Kind, answered: u64, now: Instant) -> Step {
        let mut step = Step::default();
        let want = match kind {
            Kind::Unknown => self.asked,
            Kind::Sdr => false,
            Kind::Hdr => self.may,
        };
        if want != self.asked {
            (self.asked, self.asks) = (want, self.asks + 1);
            step.ask = Some(want);
        }
        let switching = answered < self.asks;
        // on a screen without HDR nothing ever waits
        if switching || (kind == Kind::Unknown && (self.may || self.asked)) {
            let since = *self.held.get_or_insert(now);
            step.hold = now.duration_since(since) < HOLD;
            if step.hold {
                return step;
            }
        } else {
            step.redraw = self.held.take().is_some();
        }
        if !switching && self.on != self.asked {
            self.on = self.asked;
            step.redraw = true;
        }
        step.redraw |= self.took;
        step
    }

    /// How long the wait may still last.
    pub(super) fn left(&self, now: Instant) -> Duration {
        self.held.map_or(Duration::ZERO, |t| {
            HOLD.saturating_sub(now.duration_since(t))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t0: Instant, ms: u64) -> Instant {
        t0 + Duration::from_millis(ms)
    }

    #[test]
    fn a_plain_screen_never_waits_and_never_asks() {
        let (mut s, t) = (Switch::default(), Instant::now());
        for kind in [Kind::Unknown, Kind::Hdr, Kind::Sdr, Kind::Unknown] {
            assert_eq!(s.step(kind, 0, t), Step::default(), "{kind:?}");
        }
        assert!(!s.on);
    }

    #[test]
    fn an_hdr_file_is_drawn_once_mpv_has_answered() {
        let (mut s, t) = (Switch::default(), Instant::now());
        s.may = true;
        assert!(
            s.step(Kind::Unknown, 0, t).hold,
            "what the file is comes first"
        );
        let asks = s.step(Kind::Hdr, 0, at(t, 10));
        assert_eq!((asks.ask, asks.hold, s.on), (Some(true), true, false));
        assert_eq!(s.step(Kind::Hdr, 0, at(t, 11)).ask, None, "asked once");
        let drawn = s.step(Kind::Hdr, 1, at(t, 12));
        assert_eq!((drawn.hold, drawn.redraw, s.on), (false, true, true));
        assert_eq!(
            s.step(Kind::Hdr, 1, at(t, 30)),
            Step::default(),
            "then as ever"
        );
    }

    #[test]
    fn an_sdr_file_after_it_takes_hdr_off_and_the_next_one_asks_nothing() {
        let (mut s, t) = (Switch::default(), Instant::now());
        s.may = true;
        s.step(Kind::Hdr, 0, t);
        s.step(Kind::Hdr, 1, t);
        s.new_file();
        assert!(s.step(Kind::Unknown, 1, at(t, 100)).hold && s.on);
        assert_eq!(s.step(Kind::Sdr, 1, at(t, 110)).ask, Some(false));
        assert!(
            s.on,
            "the window keeps the last picture and its tag until mpv has answered"
        );
        let drawn = s.step(Kind::Sdr, 2, at(t, 111));
        assert_eq!((drawn.redraw, s.on), (true, false));
        s.new_file();
        assert!(s.step(Kind::Unknown, 2, at(t, 200)).hold);
        let next = s.step(Kind::Sdr, 2, at(t, 201));
        assert_eq!((next.ask, next.hold, next.redraw), (None, false, true));
    }

    #[test]
    fn hdr_switched_off_on_the_screen_ends_it() {
        let (mut s, t) = (Switch::default(), Instant::now());
        s.may = true;
        s.step(Kind::Hdr, 0, t);
        s.step(Kind::Hdr, 1, t);
        s.may = false;
        assert_eq!(s.step(Kind::Hdr, 1, t).ask, Some(false));
        s.step(Kind::Hdr, 2, t);
        assert!(!s.on);
    }

    #[test]
    fn a_silent_core_holds_no_frame_for_long() {
        let (mut s, t) = (Switch::default(), Instant::now());
        s.may = true;
        assert!(s.step(Kind::Unknown, 0, t).hold);
        assert!(s.left(at(t, 100)) == Duration::from_millis(400));
        s.took = true;
        let late = s.step(Kind::Unknown, 0, at(t, 501));
        assert!(
            !late.hold && late.redraw,
            "the frame taken is drawn: {late:?}"
        );
        s.took = false;
        assert_eq!(s.step(Kind::Unknown, 0, at(t, 900)), Step::default());
    }

    #[test]
    fn mpvs_words_and_the_codes_between_threads() {
        assert_eq!(Kind::of(None), Kind::Unknown);
        assert_eq!(Kind::of(Some("pq")), Kind::Hdr);
        assert_eq!(Kind::of(Some("hlg")), Kind::Hdr);
        assert_eq!(Kind::of(Some("bt.1886")), Kind::Sdr);
        for k in [Kind::Unknown, Kind::Sdr, Kind::Hdr] {
            assert_eq!(Kind::from_code(k.code()), k);
        }
    }
}
