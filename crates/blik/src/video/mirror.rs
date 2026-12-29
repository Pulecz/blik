//! What libmpv last said: its events arrive on their own thread and are kept here ([`Mirror`]), so the window asks no
//! question that could wait.

use super::{ffi, hdr};
use blik_core::source::{Logins, ServerFields};
use std::ffi::{c_int, OsStr, OsString};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The observe id of `video-params/aspect` (the layout's shape of a tile).
pub(crate) const ASPECT_ID: u64 = 1;

/// `seeking`'s observe id on the event thread (T-188).
pub(crate) const SEEKING_ID: u64 = 2;

/// The observe ids of the values the window thread reads every frame (T-192, `Mirror`).
pub(crate) const EOF_ID: u64 = 3;

pub(crate) const PLAYLIST_POS_ID: u64 = 4;

pub(crate) const PAUSE_ID: u64 = 5;

pub(crate) const TIME_POS_ID: u64 = 6;

/// `fullscreen` (T-196): mpv's f and double click set it; the viewer's window follows.
pub(crate) const FULLSCREEN_ID: u64 = 7;

/// `duration` (T-197): a key that seeks past it ends the video at once, as mpv without keep-open.
pub(crate) const DURATION_ID: u64 = 8;

/// `mute` (T-223): the user's own mute (m, a script's button) a tile keeps across focus moves.
pub(crate) const MUTE_ID: u64 = 9;

/// `frame-drop-count` (T-217, D-296): clip screens report each core's drops per op.
pub(crate) const DROPS_ID: u64 = 10;

/// `vo-configured` (T-267): a close takes the vo's frames until mpv has let its vo go.
pub(crate) const VO_ID: u64 = 11;

/// A close's `set vid no`, its reply the proof the core still runs its loop (D-328): the reply id of
/// a `mpv_command_async`, apart from the property ids above.
pub(crate) const CLOSE_ACK_ID: u64 = 12;

/// `volume` (T-369, D-394): a tile's volume control shows it.
pub(crate) const VOLUME_ID: u64 = 13;

/// The last of the options an HDR switch sets (T-526), a reply id as `CLOSE_ACK_ID`.
pub(crate) const HDR_ID: u64 = 14;

/// The properties a video's `i` overlay shows (T-211, D-274), observed from `INFO_BASE` on, in
/// this order. libmpv refuses an OSD-string observe (MPV_ERROR_PROPERTY_FORMAT), so they are
/// observed as plain strings (an event only when the value changes) and the event thread reads each
/// changed one again in mpv's OSD form (`29.970`, `1830 kbps`).
pub const INFO_PROPS: [&str; 11] = [
    "file-format",
    "video-format",
    "video-params/w",
    "video-params/h",
    "container-fps",
    "video-bitrate",
    "audio-codec-name",
    "audio-params/hr-channels",
    "hwdec-current",
    "video-params/gamma",
    "video-params/primaries",
];

pub(crate) const INFO_BASE: u64 = 20;

/// A socket observer's observe ids start here (T-192), one per property name.
pub(crate) const OBSERVE_BASE: u64 = 1000;

/// `playlist-pos` before libmpv's first event for it.
pub(crate) const POS_UNKNOWN: i64 = i64::MIN;

/// `pause` before libmpv's first event for it (or while unavailable); then 1 playing, 2 paused.
pub(crate) const PAUSE_UNKNOWN: u8 = 0;

/// What the event thread last heard of the core, for the window thread (T-192, D-243). The window
/// thread is libmpv's render thread, and libmpv's render.h forbids any wait there on the core:
/// during a seek the core waits for a render, and a synchronous read on the window thread waited
/// for the core, until libmpv's vo gave up after 200 ms (B-63, every seek). So the values the
/// window reads every frame come from libmpv's own property events, read on the event thread.
pub(crate) struct Mirror {
    /// The header fields of the addresses in this core's queue (T-578).
    pub(crate) logins: Mutex<Logins>,
    /// The header fields the core has now. Locked by whoever sets them, and over every request that names an address (T-585);
    /// never by the window thread, which would wait for a server.
    pub(crate) held: Mutex<ServerFields>,
    /// `playlist-pos`, `POS_UNKNOWN` until the first event.
    pub(crate) playlist_pos: AtomicI64,
    /// `eof-reached` of the file loaded now (false again at each load and START_FILE).
    pub(crate) eof: AtomicBool,
    /// `pause`: `PAUSE_UNKNOWN`, 1 playing, 2 paused.
    pub(crate) pause: AtomicU8,
    /// `time-pos` as f64 bits, NaN while unknown.
    pub(crate) time_pos: AtomicU64,
    /// The last `time-pos` and when it came (T-530): between two pictures the clock goes on.
    pub(crate) stood_at: Mutex<Option<(f64, std::time::Instant)>>,
    /// `seeking`, from the same event as the seek count (T-188): a socket's observer reads this one,
    /// never a second observe of it, whose event can come before or after the count's.
    pub(crate) seeking: AtomicBool,
    /// `fullscreen` (T-196), as `pause`: `PAUSE_UNKNOWN`, 1 off, 2 on.
    pub(crate) fullscreen: AtomicU8,
    /// `mute` (T-223), as `pause`: `PAUSE_UNKNOWN`, 1 off, 2 on.
    pub(crate) mute: AtomicU8,
    /// `duration` as f64 bits, NaN while unknown (T-197).
    pub(crate) duration: AtomicU64,
    /// `volume` as f64 bits, NaN while unknown (T-369).
    pub(crate) volume: AtomicU64,
    /// `frame-drop-count`, `POS_UNKNOWN` while unknown (T-217).
    pub(crate) drops: AtomicI64,
    /// Files loaded (`FILE_LOADED` events, T-217): a value read after a new count is the new file's.
    pub(crate) loads: AtomicU64,
    /// T-530: how many starts and seeks have ended, their first frame shown.
    pub(crate) seeks_ended: AtomicU64,
    /// Screenshots the core wrote (its "Screenshot: 'PATH'" log line, T-409): a key, uosc's menu or a
    /// socket's command alike.
    pub(crate) screenshots: AtomicU64,
    /// What mpv's bindings say of its keys, read once on the calls thread from `input-bindings` (mpv's
    /// defaults and input.conf), never by the window thread.
    pub(crate) bound: std::sync::OnceLock<BoundKeys>,
    /// The `i` overlay's properties (T-211), as `INFO_PROPS`; None while unavailable.
    pub(crate) info: Mutex<[Option<String>; INFO_PROPS.len()]>,
    /// The properties a socket or blik's strip observes (T-192).
    pub(crate) observed: Mutex<Observed>,
    /// The file `Call::AddTrack` could not add (T-496), until the window says so.
    pub(crate) refused: Mutex<Option<String>>,
    /// A tile's list number (T-270): each `load_list` takes the next one before its `loadfile replace`,
    /// and the calls thread appends a list's files only while its number is the current one, holding
    /// the lock over each `loadfile`; mpv's replace clears its playlist, so an older list's files left
    /// in the queue would land in the new list.
    pub(crate) list_epoch: Mutex<u64>,
    /// `vo-configured` (T-267), as `pause`: `PAUSE_UNKNOWN`, 1 no, 2 yes.
    pub(crate) vo: AtomicU8,
    /// The core answered a close's `set vid no` (D-328, `CLOSE_ACK_ID`): it still runs its loop, so
    /// freeing the render context, which waits on that loop, returns.
    pub(crate) close_ack: AtomicBool,
    /// A count bumped by libmpv's update callback and by a `vo-configured` change, and the condition
    /// a close waits on between the frames it takes (T-267).
    nudges: Mutex<u64>,
    nudged: std::sync::Condvar,
    /// The paths of the core's `START_FILE`s since blik's own last load, at most `STARTS_KEPT`
    /// (T-353): a start after blik's own file's start is the core's own load (`stray_of`).
    pub(crate) starts: Mutex<Vec<OsString>>,
    /// The entry of libmpv's playlist that began last, and its file.
    entry: Mutex<Option<(i64, OsString)>>,
    /// The files the core could not play since the window last asked, at most `STARTS_KEPT`.
    broken: Mutex<Vec<Broken>>,
    /// T-399: when the core's last `START_FILE` came, for the event log's `video` line (the ms to
    /// that file's first drawn frame); taken by that line.
    pub(crate) started: Mutex<Option<Instant>>,
    /// T-486 (D-405): the core's last `START_FILE` in unix ms (0: none since the last first frame),
    /// a tile's `shown` line's `asked` for its list's next items.
    pub(crate) started_unix: AtomicU64,
    /// T-526: what mpv says the file is (`hdr::Kind::code`), unknown again at each load and START_FILE.
    pub(crate) kind: AtomicU8,
    /// T-526: the HDR switches the core has carried out.
    pub(crate) hdr_done: AtomicU64,
}

/// A file the core gave up on.
#[derive(Debug, Clone, PartialEq)]
pub struct Broken {
    /// Its number in libmpv's playlist (`run_load`).
    pub entry: i64,
    /// Its name, when its start was heard.
    pub file: Option<OsString>,
    pub why: String,
}

/// The keys blik knows the meaning of from mpv's own bindings (`bound_keys`).
#[derive(Debug, Default)]
pub(crate) struct BoundKeys {
    /// Seeks ahead by N seconds (T-197).
    pub(crate) ahead: std::collections::HashMap<String, f64>,
    /// Changes the volume (T-524).
    pub(crate) volume: std::collections::HashSet<String>,
}

/// A seek that starts within this of a key or a wheel turn is that key's.
pub(crate) const KEYS_SEEK: Duration = Duration::from_secs(1);

/// How many of the core's starts `Mirror::starts` keeps (T-353).
const STARTS_KEPT: usize = 8;

/// T-353: the file the core started by itself after blik's own `current`: uosc's prev / next on a
/// one-file playlist go through the folder (`loadfile PATH`, replace) when they come before blik's
/// neighbours are in. The last start after the last start of `current` that names another file;
/// starts before it (a riffle's older loads, heard late) are blik's own, never a stray.
pub(crate) fn stray_of<'a>(starts: &'a [OsString], current: &OsStr) -> Option<&'a OsStr> {
    let own = starts.iter().rposition(|s| s == current)?;
    starts[own + 1..]
        .iter()
        .rev()
        .find(|s| *s != current)
        .map(OsString::as_os_str)
}

/// T-409: mpv's line for a screenshot it wrote: "Screenshot: 'PATH'" under the prefix `cplayer` at
/// level info (probed on mpv 0.42.0 with a client's info logs); a failed one is "Taking screenshot
/// failed." at level error.
pub(crate) fn is_screenshot(prefix: &str, text: &str) -> bool {
    prefix == "cplayer" && text.starts_with("Screenshot: '")
}

/// T-465: the core's own load after blik's neighbours went into its playlist (`moved`'s inserts).
/// A start of a neighbour is uosc's prev / next on that playlist, which `moved` follows by the
/// core's position; a start of any other file is the core's own `loadfile`, which replaced the
/// playlist blik built.
pub(crate) fn late_stray<'a>(
    starts: &'a [OsString],
    current: &OsStr,
    near: &(Option<OsString>, Option<OsString>),
) -> Option<&'a OsStr> {
    stray_of(starts, current)
        .filter(|s| near.0.as_deref() != Some(*s) && near.1.as_deref() != Some(*s))
}

impl Mirror {
    pub(crate) fn new() -> Mirror {
        Mirror {
            logins: Mutex::default(),
            held: Mutex::default(),
            playlist_pos: AtomicI64::new(POS_UNKNOWN),
            eof: AtomicBool::new(false),
            pause: AtomicU8::new(PAUSE_UNKNOWN),
            time_pos: AtomicU64::new(f64::NAN.to_bits()),
            stood_at: Mutex::new(None),
            seeking: AtomicBool::new(false),
            fullscreen: AtomicU8::new(PAUSE_UNKNOWN),
            mute: AtomicU8::new(PAUSE_UNKNOWN),
            duration: AtomicU64::new(f64::NAN.to_bits()),
            volume: AtomicU64::new(f64::NAN.to_bits()),
            drops: AtomicI64::new(POS_UNKNOWN),
            loads: AtomicU64::new(0),
            seeks_ended: AtomicU64::new(0),
            screenshots: AtomicU64::new(0),
            bound: std::sync::OnceLock::new(),
            info: Mutex::new(Default::default()),
            observed: Mutex::new(Observed::default()),
            refused: Mutex::new(None),
            list_epoch: Mutex::new(0),
            vo: AtomicU8::new(PAUSE_UNKNOWN),
            close_ack: AtomicBool::new(false),
            nudges: Mutex::new(0),
            nudged: std::sync::Condvar::new(),
            starts: Mutex::new(Vec::new()),
            entry: Mutex::new(None),
            broken: Mutex::new(Vec::new()),
            started: Mutex::new(None),
            started_unix: AtomicU64::new(0),
            kind: AtomicU8::new(hdr::Kind::Unknown.code()),
            hdr_done: AtomicU64::new(0),
        }
    }

    /// A `START_FILE`'s path, on the event thread (T-353).
    pub(crate) fn note_start(&self, path: Option<OsString>) {
        let (Some(path), Ok(mut starts)) = (path, self.starts.lock()) else {
            return;
        };
        if starts.len() == STARTS_KEPT {
            starts.remove(0);
        }
        starts.push(path);
    }

    /// Entry `entry` of the playlist begins with the file `path`, on the event thread.
    pub(crate) fn note_entry(&self, entry: i64, path: Option<OsString>) {
        if let Ok(mut now) = self.entry.lock() {
            *now = path.map(|p| (entry, p));
        }
    }

    /// The core gave up on the file of `entry`, on the event thread.
    pub(crate) fn note_broken(&self, entry: i64, why: String) {
        let (Ok(now), Ok(mut broken)) = (self.entry.lock(), self.broken.lock()) else {
            return;
        };
        if broken.len() == STARTS_KEPT {
            broken.remove(0);
        }
        let file = now.as_ref().filter(|(e, _)| *e == entry);
        broken.push(Broken {
            entry,
            file: file.map(|(_, f)| f.clone()),
            why,
        });
    }

    /// The files the core gave up on, once each.
    pub(crate) fn take_broken(&self) -> Vec<Broken> {
        let broken = self.broken.lock();
        broken.map_or_else(|_| Vec::new(), |mut b| std::mem::take(&mut *b))
    }

    /// The `i` overlay's property `i` (an `INFO_PROPS` index) as mpv's OSD prints it (T-211).
    pub(crate) fn set_info(&self, i: usize, text: Option<String>) {
        if let Ok(mut info) = self.info.lock() {
            if let Some(slot) = info.get_mut(i) {
                *slot = text;
            }
        }
    }

    /// Wake a close waiting between the frames it takes (T-267).
    pub(crate) fn nudge(&self) {
        let mut n = self
            .nudges
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *n = n.wrapping_add(1);
        self.nudged.notify_all();
    }

    /// The nudge count now, read before the conditions a wait checks, so a nudge after it is seen.
    pub(crate) fn nudge_count(&self) -> u64 {
        *self
            .nudges
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Wait until a nudge after `seen` or `until`, whichever comes first.
    pub(crate) fn wait_nudge(&self, seen: u64, until: Instant) {
        let n = self
            .nudges
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let left = until.saturating_duration_since(Instant::now());
        #[expect(
            let_underscore_drop,
            reason = "the caller checks its conditions again either way"
        )]
        let _ = self
            .nudged
            .wait_timeout_while(n, left, |n| *n == seen)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
    }

    /// libmpv's event for one of the mirror's ids; an unavailable value (format NONE) is unknown.
    ///
    /// # Safety
    /// `prop` is the event's property, its data valid for its format until the next mpv_wait_event.
    pub(crate) unsafe fn store(&self, id: u64, prop: &ffi::mpv_event_property) {
        let have = |format| prop.format == format && !prop.data.is_null();
        match id {
            EOF_ID => {
                // SAFETY: a FLAG's data points at an int
                let eof =
                    have(ffi::FORMAT_FLAG_OBSERVE) && unsafe { *(prop.data as *const c_int) } != 0;
                self.eof.store(eof, Ordering::Release);
            }
            PLAYLIST_POS_ID | DROPS_ID => {
                let pos = if have(ffi::FORMAT_INT64_OBSERVE) {
                    // SAFETY: an INT64's data points at an int64
                    unsafe { *(prop.data as *const i64) }
                } else {
                    POS_UNKNOWN
                };
                let to = if id == DROPS_ID {
                    &self.drops
                } else {
                    &self.playlist_pos
                };
                to.store(pos, Ordering::Release);
            }
            PAUSE_ID | FULLSCREEN_ID | MUTE_ID | VO_ID => {
                let on = if have(ffi::FORMAT_FLAG_OBSERVE) {
                    // SAFETY: a FLAG's data points at an int
                    1 + u8::from(unsafe { *(prop.data as *const c_int) } != 0)
                } else {
                    PAUSE_UNKNOWN
                };
                let to = match id {
                    PAUSE_ID => &self.pause,
                    FULLSCREEN_ID => &self.fullscreen,
                    VO_ID => &self.vo,
                    _ => &self.mute,
                };
                to.store(on, Ordering::Release);
                if id == VO_ID {
                    self.nudge();
                }
            }
            TIME_POS_ID | DURATION_ID | VOLUME_ID => {
                let t = if have(ffi::FORMAT_DOUBLE_OBSERVE) {
                    // SAFETY: a DOUBLE's data points at a double
                    unsafe { *(prop.data as *const f64) }
                } else {
                    f64::NAN
                };
                let to = match id {
                    TIME_POS_ID => &self.time_pos,
                    DURATION_ID => &self.duration,
                    _ => &self.volume,
                };
                to.store(t.to_bits(), Ordering::Release);
                if id == TIME_POS_ID {
                    if let Ok(mut at) = self.stood_at.lock() {
                        *at = t.is_finite().then(|| (t, std::time::Instant::now()));
                    }
                }
            }
            _ => {}
        }
    }
}

/// A core's own mute under `tile_sound = "focused"` (T-223, D-269): what the user set while it had
/// the sound (m, a script's mute button), kept while blik mutes it for another tile's focus and given
/// back when the focus returns. The owner, 2026-11-10: "per-tile mute must work".
#[derive(Debug, Default)]
pub struct OwnMute {
    own: bool,
    /// blik's last set until libmpv's event says it took: the event thread's value lags a set.
    sent: Option<bool>,
}

impl OwnMute {
    /// While the core has the sound: libmpv's `mute` as heard is the user's own, once blik's own
    /// last set has been heard.
    pub fn follow(&mut self, heard: Option<bool>) {
        let Some(m) = heard else {
            return;
        };
        match self.sent {
            Some(s) if s != m => {}
            _ => {
                self.sent = None;
                self.own = m;
            }
        }
    }

    /// The mute blik sets now: on without the sound, the user's own with it.
    pub fn set(&mut self, has_sound: bool) -> bool {
        let m = !has_sound || self.own;
        self.sent = Some(m);
        m
    }

    /// The user's own mute, kept while blik mutes the core (T-340: `tile_sound` switched to "all"
    /// gives it back).
    pub fn own(&self) -> bool {
        self.own
    }

    /// The user's own mute cleared (T-488, D-406): a tile that takes the sound by its sound button
    /// is heard, whatever its own mute was.
    pub fn hear(&mut self) {
        self.own = false;
    }

    /// The core's mute as heard is the user's own from now (T-340: switched from "all", where blik
    /// set no mute, to "focused").
    pub fn take(&mut self, heard: Option<bool>) {
        if let Some(m) = heard {
            self.own = m;
        }
        self.sent = None;
    }
}

/// How the event thread wakes the window for an event (T-192).
pub(crate) enum Wake2 {
    /// `request_repaint`: this pass and egui's settle pass.
    Twice,
    /// One pass (T-126's `request_repaint_after`): a socket's observed property.
    Once,
    /// None: `time-pos` changes every frame, and each frame wakes the window already.
    No,
}

/// The properties a socket observes, by name: their observe ids and the last value libmpv sent
/// (T-192). A property asked for and not heard of yet has no value: an observer sends nothing for
/// it, never a null libmpv did not say.
#[derive(Default)]
pub(crate) struct Observed {
    ids: std::collections::HashMap<u64, String>,
    values: std::collections::HashMap<String, Option<serde_json::Value>>,
}

impl Observed {
    /// Start watching `name`: its new observe id, or None when it is watched already.
    pub(crate) fn ask(&mut self, name: &str) -> Option<u64> {
        if self.values.contains_key(name) {
            return None;
        }
        let id = OBSERVE_BASE + self.ids.len() as u64;
        self.ids.insert(id, name.to_owned());
        self.values.insert(name.to_owned(), None);
        Some(id)
    }

    /// libmpv's event for observe id `id`; an id not asked for is ignored.
    pub(crate) fn store(&mut self, id: u64, value: serde_json::Value) {
        if let Some(name) = self.ids.get(&id) {
            self.values.insert(name.clone(), Some(value));
        }
    }

    /// None: not watched; Some(None): watched, no event yet; Some(Some(v)): its last value.
    pub(crate) fn value(&self, name: &str) -> Option<Option<serde_json::Value>> {
        self.values.get(name).cloned()
    }
}

/// The core moved by itself, read from the `playlist-pos` the event thread last heard (`seen`,
/// T-129, T-192): -1 / +1 and `pos` follows it. Until the core has reported blik's own `pos` once
/// (`synced`), a value is stale (a file blik just inserted is not in it yet) and never a move.
pub(crate) fn moved_dir(seen: i64, pos: &mut i64, synced: &mut bool) -> Option<i64> {
    if seen < 0 {
        return None;
    }
    if !*synced {
        *synced = seen == *pos;
        return None;
    }
    if seen == *pos {
        return None;
    }
    let dir = (seen - *pos).signum();
    *pos = seen;
    Some(dir)
}

/// T-465: after blik's neighbours went in, a new position is a move only once the core started a
/// file other than blik's own. The core's own `loadfile` drops its playlist to that one file
/// (position 0) and the position can be heard before the file's start: read as uosc's prev, blik
/// would go to its previous item while the core plays the stray. Waiting a frame lets `strayed`
/// see the start first; uosc's prev / next start a neighbour, and `moved` follows them then.
pub(crate) fn move_waits(seen: i64, pos: i64, synced: bool, own_last: bool) -> bool {
    synced && seen >= 0 && seen != pos && own_last
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T-409: only mpv's line for a screenshot it wrote counts, not a failed one or another line.
    #[test]
    fn a_screenshot_is_mpv_s_written_line_only() {
        assert!(is_screenshot(
            "cplayer",
            "Screenshot: '/tmp/x/mpv-shot0001.jpg'\n"
        ));
        assert!(!is_screenshot("cplayer", "Taking screenshot failed.\n"));
        assert!(!is_screenshot(
            "screenshot",
            "Screenshot: '/tmp/x/mpv-shot0001.jpg'\n"
        ));
        assert!(!is_screenshot(
            "cplayer",
            "VO: [libmpv] 3840x2160 yuv420p10\n"
        ));
    }

    fn stray<'a>(starts: &'a [OsString], current: &str) -> Option<&'a str> {
        stray_of(starts, current.as_ref()).and_then(OsStr::to_str)
    }

    fn late<'a>(
        starts: &'a [OsString],
        current: &str,
        near: &(Option<OsString>, Option<OsString>),
    ) -> Option<&'a str> {
        late_stray(starts, current.as_ref(), near).and_then(OsStr::to_str)
    }

    /// Audit entry 11: a file libmpv gave up on is told once, by its number, with its name when that was heard.
    #[test]
    fn a_file_the_core_gave_up_on_is_told_once() {
        let m = Mirror::new();
        let broken = |entry, file: Option<&str>| Broken {
            entry,
            file: file.map(OsString::from),
            why: "loading failed".into(),
        };
        m.note_entry(3, Some("/v/a.mkv".into()));
        m.note_broken(3, "loading failed".into());
        // the core was at the next one already when it was asked for the name
        m.note_entry(5, Some("/v/c.mkv".into()));
        m.note_broken(4, "loading failed".into());
        assert_eq!(
            m.take_broken(),
            [broken(3, Some("/v/a.mkv")), broken(4, None)]
        );
        assert!(m.take_broken().is_empty());
        for n in 0..100 {
            m.note_broken(n, String::new());
        }
        assert_eq!(m.take_broken().len(), STARTS_KEPT);
    }

    /// T-192: the core's `playlist-pos` is a move only once it has reported blik's own position.
    #[test]
    fn a_start_after_blik_s_own_is_the_core_s_own_load() {
        let s = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
        // uosc's next before blik's neighbours: blik's b, then the folder's bb
        assert_eq!(
            stray(&s(&["/v/b.mkv", "/v/bb.mkv"]), "/v/b.mkv"),
            Some("/v/bb.mkv")
        );
        // a riffle's older load heard late comes before blik's own start: never a stray
        assert_eq!(stray(&s(&["/v/a.mkv", "/v/b.mkv"]), "/v/b.mkv"), None);
        // nothing of blik's own started yet, or only it (a loop restarts it)
        assert_eq!(stray(&s(&["/v/a.mkv"]), "/v/b.mkv"), None);
        assert_eq!(stray(&s(&["/v/b.mkv", "/v/b.mkv"]), "/v/b.mkv"), None);
        // two of the core's own after blik's: the last one plays
        assert_eq!(
            stray(&s(&["/v/b.mkv", "/v/c.mkv", "/v/d.mkv"]), "/v/b.mkv"),
            Some("/v/d.mkv")
        );
    }

    #[test]
    fn a_start_after_the_inserts_is_a_stray_unless_it_is_a_neighbour() {
        let s = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
        let near = (Some("/v/a.jpg".into()), Some("/v/bb.mkv".into()));
        // T-465: the core's own load of a file outside the three, heard after the inserts
        assert_eq!(
            late(&s(&["/v/b.mkv", "/v/x.mkv"]), "/v/b.mkv", &near),
            Some("/v/x.mkv")
        );
        // uosc's next and prev on the playlist blik built: `moved` follows them, never a stray
        assert_eq!(
            late(&s(&["/v/b.mkv", "/v/bb.mkv"]), "/v/b.mkv", &near),
            None
        );
        assert_eq!(late(&s(&["/v/b.mkv", "/v/a.jpg"]), "/v/b.mkv", &near), None);
        // back on blik's own file, or only it started (a loop restarts it)
        assert_eq!(
            late(
                &s(&["/v/b.mkv", "/v/bb.mkv", "/v/b.mkv"]),
                "/v/b.mkv",
                &near
            ),
            None
        );
        assert_eq!(late(&s(&["/v/b.mkv"]), "/v/b.mkv", &near), None);
        // with no neighbours (the list's only item) every other file is a stray
        assert_eq!(
            late(&s(&["/v/b.mkv", "/v/bb.mkv"]), "/v/b.mkv", &(None, None)),
            Some("/v/bb.mkv")
        );
    }

    #[test]
    fn a_new_position_waits_for_its_start_after_the_inserts() {
        // the core's own loadfile: position 0 heard while its last start is still blik's file
        assert!(move_waits(0, 1, true, true));
        // uosc's prev once the neighbour started: a move
        assert!(!move_waits(0, 1, true, false));
        // no new position, the core not caught up with the inserts, or no position known
        assert!(!move_waits(1, 1, true, true));
        assert!(!move_waits(0, 1, false, true));
        assert!(!move_waits(-1, 1, true, true));
    }

    #[test]
    fn moved_dir_waits_for_the_core() {
        let (mut pos, mut synced) = (1, false);
        // the core has not heard of the insert yet (it still says 0): no move
        assert_eq!(moved_dir(0, &mut pos, &mut synced), None);
        assert!(!synced);
        assert_eq!(moved_dir(POS_UNKNOWN, &mut pos, &mut synced), None);
        // the insert is in: synced, still no move
        assert_eq!(moved_dir(1, &mut pos, &mut synced), None);
        assert!(synced);
        assert_eq!(moved_dir(1, &mut pos, &mut synced), None);
        // uosc's next, then its prev
        assert_eq!(moved_dir(2, &mut pos, &mut synced), Some(1));
        assert_eq!(pos, 2);
        assert_eq!(moved_dir(2, &mut pos, &mut synced), None);
        assert_eq!(moved_dir(1, &mut pos, &mut synced), Some(-1));
        // the idle core (-1) is never a move
        assert_eq!(moved_dir(-1, &mut pos, &mut synced), None);
        assert_eq!(pos, 1);
    }

    /// T-192: a socket's property is pending until libmpv's first event; then its last value.
    #[cfg(feature = "ipc")]
    #[test]
    fn observed_pending_then_value() {
        let mut o = Observed::default();
        assert_eq!(o.value("volume"), None);
        let id = o.ask("volume").expect("a new id");
        assert_eq!(o.ask("volume"), None, "asked once");
        assert_eq!(o.value("volume"), Some(None), "pending");
        o.store(id + 7, serde_json::json!(1));
        assert_eq!(o.value("volume"), Some(None), "another id is ignored");
        o.store(id, serde_json::Value::Null);
        assert_eq!(
            o.value("volume"),
            Some(Some(serde_json::Value::Null)),
            "unavailable"
        );
        o.store(id, serde_json::json!(80.0));
        assert_eq!(o.value("volume"), Some(Some(serde_json::json!(80.0))));
        let id2 = o.ask("mute").expect("a second id");
        assert_ne!(id, id2);
        o.store(id2, serde_json::json!(true));
        assert_eq!(o.value("mute"), Some(Some(serde_json::json!(true))));
        assert_eq!(o.value("volume"), Some(Some(serde_json::json!(80.0))));
    }
}
