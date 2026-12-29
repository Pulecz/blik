//! What stands on the screen and since when: the log, the socket and the bench read it from here.

use super::video_view::{video_path, Host};
#[cfg(feature = "video")]
use crate::video;
use crate::{App, STALL};
use blik_core::{ItemId, Mode, Source};
use std::time::Instant;

impl App {
    /// Whether the picture under the cursor is not on screen yet (D-240): neither its texture nor
    /// its error line is up.
    pub(crate) fn picture_pending(&self) -> bool {
        self.playlist.current_id().is_some_and(|id| {
            self.tex_key.map(|(k, _, _)| k) != Some(id)
                && self.prefetch.error(id).is_none()
                && !self.video_fails()
        })
    }

    /// The current picture is still decoding (no entry, no error yet); never a video or the collage.
    pub(crate) fn current_decoding(&self) -> bool {
        if self.collage.is_some() {
            return false;
        }
        let Some(it) = self.playlist.current() else {
            return false;
        };
        video_path(&it.source).is_none()
            && self.prefetch.get(it.id).is_none()
            && self.prefetch.error(it.id).is_none()
    }

    /// T-399 (DESIGN 43.2): the event log's `shown` line for picture `id`, once, at its first upload:
    /// ms from the start of the frame that took its key, its format's word, its megapixels, and
    /// whether the read-ahead had it decoded in that frame (`ahead=1`). `first=1` on the first picture
    /// of the process, whose ms count from main().
    /// T-418: a new current item starts its `shown` line's wait at this frame's start. Called before
    /// the video's load and before the picture's upload, so a move by a socket command (taken before
    /// the frame) and one by a key (taken in it) both count from the frame they landed in.
    /// T-486 (D-405): a view tile notes its items whatever `--verbose`, its lines going to its helper.
    pub(crate) fn note_ask(&mut self) {
        if !self.verbose && self.host == Host::Window {
            return;
        }
        let Some(it) = self.playlist.current() else {
            return;
        };
        if self.shown_ask.is_some_and(|a| a.id == it.id) {
            return;
        }
        let video = it.source.path().is_some_and(blik_core::scan::is_video);
        self.shown_ask = Some(ShownAsk {
            id: it.id,
            index: self.playlist.cursor(),
            asked_ms: unix_ms_now().saturating_sub(self.frame_start.elapsed().as_millis()),
            video,
            loads: None,
            done: false,
        });
    }

    /// T-418: the asked picture `id` was uploaded this frame.
    pub(crate) fn note_shown_picture(&mut self, id: ItemId, animated: bool) {
        let Some(a) = self
            .shown_ask
            .as_mut()
            .filter(|a| a.id == id && !a.done && !a.video)
        else {
            return;
        };
        a.done = true;
        let kind = if animated { "animated" } else { "picture" };
        let (index, asked_ms) = (a.index, a.asked_ms);
        self.shown_out(index, kind, asked_ms, unix_ms_now());
    }

    /// T-418: the window's `shown` line on its stdout; T-486: a view tile's queued for its helper.
    fn shown_out(&mut self, index: usize, kind: &'static str, asked_ms: u128, shown_ms: u128) {
        if self.host == Host::Window {
            println!("{}", shown_line(index, kind, asked_ms, shown_ms));
        } else {
            self.shown_queue.push(Shown {
                index,
                kind,
                asked_ms,
                shown_ms,
            });
        }
    }

    /// T-418: the viewer core drew the asked video's first frame (a load counted after the ask's).
    #[cfg(feature = "video")]
    pub(crate) fn note_shown_video(&mut self) {
        let first = self.video.as_ref().and_then(video::Video::first_frame);
        let Some(a) = self.shown_ask.as_mut().filter(|a| a.video && !a.done) else {
            return;
        };
        if let (Some(before), Some((loads, ms))) = (a.loads, first) {
            if loads > before {
                a.done = true;
                let (index, asked_ms) = (a.index, a.asked_ms);
                self.shown_out(index, "video", asked_ms, ms);
            }
        }
    }

    pub(crate) fn note_shown(&mut self, id: ItemId, src: &Source, dims: Option<(u32, u32)>) {
        let Some(ev) = self.ev_shown.as_mut().filter(|e| e.0 == id && !e.3) else {
            return;
        };
        ev.3 = true;
        let (at, ahead) = (ev.1, ev.2);
        if !blik_core::events::on() {
            return;
        }
        use blik_core::events::{format_word, Event, Val};
        let first = !self.ev_first_shown;
        self.ev_first_shown = true;
        let ms = if first { self.started } else { at }.elapsed().as_millis() as i64;
        let fmt = match src.path() {
            Some(p) => format_word(p.extension().and_then(|e| e.to_str())),
            None => "url",
        };
        let mut fields = vec![("ms", Val::Int(ms)), ("fmt", Val::Word(fmt))];
        if let Some((w, h)) = dims {
            fields.push(("mp", Val::Num(f64::from(w) * f64::from(h) / 1e6)));
        }
        fields.push(("ahead", Val::Int(i64::from(ahead))));
        if first {
            fields.push(("first", Val::Int(1)));
        }
        blik_core::events::emit(Event::Shown, &fields);
    }

    /// T-399: the event log's word for what the window shows now (a `stall` line's `screen`).
    fn screen_word(&self) -> &'static str {
        if self.tiles_on() {
            "tiles"
        } else if self.collage_on() {
            "collage"
        } else if self.compare.is_some() {
            "compare"
        } else if self.mode == Mode::Grid {
            "grid"
        } else if self.tiles.is_some() {
            "strip"
        } else {
            "view"
        }
    }

    /// T-399 (DESIGN 43.2): one window pass done; a pass over `STALL` is a `stall` line.
    pub(crate) fn note_pass(&self, t0: Instant) {
        blik_core::events::painted();
        let took = t0.elapsed();
        if took >= STALL && blik_core::events::on() {
            use blik_core::events::{emit, Event, Val};
            emit(
                Event::Stall,
                &[
                    ("ms", Val::Int(took.as_millis() as i64)),
                    ("screen", Val::Word(self.screen_word())),
                ],
            );
        }
    }

    pub(crate) fn note_first_paint(&mut self, stamps: Option<(f32, f32, f32, f32)>) {
        if self.first_paint_done {
            return;
        }
        self.first_paint_done = true;
        if self.verbose {
            let unix_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let (decode_ms, read_ms, scale_ms, upload_ms) = stamps.unwrap_or((0.0, 0.0, 0.0, 0.0));
            // T-371: read_ms is the part of decode_ms spent reading the file; with the early read
            // taken (T-386) it is the wait left for that read
            println!(
                "blik: first-paint unix_ms={unix_ms} mono_ms={} decode_ms={decode_ms:.1} \
                 read_ms={read_ms:.1} scale_ms={scale_ms:.1} upload_ms={upload_ms:.1} preread={}",
                self.started.elapsed().as_millis(),
                blik_core::source::preread_state().name()
            );
        }
        // D-176: a bench build holds this frame X ms after its stamp, before it is presented.
        #[cfg(feature = "bench-knobs")]
        if let Some(d) =
            bench_present_delay(std::env::var("BLIK_BENCH_PRESENT_DELAY_MS").ok().as_deref())
        {
            std::thread::sleep(d);
        }
    }
}

/// T-418 (the media library organizer's timing ask): an item of the window's list asked for, until
/// its first frame is drawn; `--verbose` then prints its `shown` line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShownAsk {
    id: ItemId,
    index: usize,
    /// Unix ms of the start of the frame the cursor moved in (a socket command or a key).
    asked_ms: u128,
    pub(crate) video: bool,
    /// A video: the viewer core's `loads()` read right before its load.
    #[cfg_attr(not(feature = "video"), allow(dead_code))]
    pub(crate) loads: Option<u64>,
    pub(crate) done: bool,
}

/// T-418: the `--verbose` line of an item's first drawn frame: its index in the list, its kind
/// (`picture`, `animated`, `video`), when it was asked for and when its frame was drawn, both unix
/// ms; that frame is presented one refresh later, as with `first-paint`.
pub(crate) fn shown_line(index: usize, kind: &str, asked_ms: u128, shown_ms: u128) -> String {
    format!(
        "blik: shown {}",
        shown_fields(index, kind, asked_ms, shown_ms)
    )
}

/// The `shown` line's fields, the window's line and a tile's (T-486, `blik: tile N shown ...`).
pub(crate) fn shown_fields(index: usize, kind: &str, asked_ms: u128, shown_ms: u128) -> String {
    format!(
        "index={index} kind={kind} asked_unix_ms={asked_ms} shown_unix_ms={shown_ms} ms={}",
        shown_ms.saturating_sub(asked_ms)
    )
}

/// T-486 (D-405): a view tile's `shown` line, queued by its view for the window to send to the
/// tile's helper (a view has no stdout of its own to print it on).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Shown {
    pub(crate) index: usize,
    pub(crate) kind: &'static str,
    pub(crate) asked_ms: u128,
    pub(crate) shown_ms: u128,
}

/// Milliseconds since the Unix epoch, for the `--verbose` lines a bench lines up across processes.
pub(crate) fn unix_ms_now() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// `BLIK_BENCH_PRESENT_DELAY_MS` (D-176): whole milliseconds, 1-5000; anything else is no delay.
#[cfg(any(feature = "bench-knobs", test))]
fn bench_present_delay(v: Option<&str>) -> Option<std::time::Duration> {
    let ms: u64 = v?.trim().parse().ok()?;
    (1..=5000)
        .contains(&ms)
        .then(|| std::time::Duration::from_millis(ms))
}

#[cfg(test)]
mod tests {

    /// T-418: the `shown` line names the index, the kind and both unix ms, and its `ms` never wraps.
    #[test]
    fn shown_line_names_index_kind_and_both_clocks() {
        assert_eq!(
            super::shown_line(3, "video", 1_000, 1_042),
            "blik: shown index=3 kind=video asked_unix_ms=1000 shown_unix_ms=1042 ms=42"
        );
        // a frame stamped before its ask (the wall clock stepped back) reads 0
        assert!(super::shown_line(0, "picture", 50, 40).ends_with(" ms=0"));
    }

    #[test]
    fn bench_present_delay_parses_whole_milliseconds_only() {
        use std::time::Duration;
        assert_eq!(
            super::bench_present_delay(Some("200")),
            Some(Duration::from_millis(200))
        );
        assert_eq!(
            super::bench_present_delay(Some(" 50 ")),
            Some(Duration::from_millis(50))
        );
        for bad in ["0", "-5", "1.5", "x", "", "5001"] {
            assert_eq!(super::bench_present_delay(Some(bad)), None, "{bad}");
        }
        assert_eq!(super::bench_present_delay(None), None);
    }
}
