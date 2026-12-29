//! A player in use: loading files, seeking, the keys and the mouse it is handed, what it answers about itself.

use super::calls::{command, get, loadfile, run_load, set, Call};
#[cfg(feature = "ipc")]
use super::calls::{get_json, Asker};
use super::mirror::{
    late_stray, move_waits, moved_dir, stray_of, Broken, INFO_PROPS, KEYS_SEEK, PAUSE_UNKNOWN,
    POS_UNKNOWN,
};
use super::{hdr, Video};
use blik_core::source::ServerFields;
use eframe::egui;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
#[cfg(feature = "ipc")]
use std::sync::Arc;
use std::sync::PoisonError;
use std::time::Instant;

impl Video {
    /// Hand a command to the calls thread (T-192): the window thread never waits on libmpv's core.
    pub(crate) fn call<S: AsRef<OsStr>>(&self, args: &[S]) {
        if let Some(c) = &self.calls {
            blik_core::besteffort::send(
                c,
                Call::Command(args.iter().map(|a| a.as_ref().to_owned()).collect()),
            );
        }
    }

    /// A list's files to the calls thread, appended there in order (T-270), behind every call before.
    fn append_soon(
        &self,
        files: &[OsString],
        mode: &'static str,
        epoch: u64,
        fields: &ServerFields,
    ) {
        if let (Some(c), false) = (&self.calls, files.is_empty()) {
            blik_core::besteffort::send(
                c,
                Call::Append {
                    files: files.to_vec(),
                    mode,
                    epoch,
                    fields: fields.clone(),
                },
            );
        }
    }

    /// A libmpv command without waiting (T-192), as a key's binding runs it.
    pub fn command_soon(&self, args: &[&str]) {
        self.call(args);
    }

    /// Add the audio or subtitle file `path` by mpv's `cmd` and select it (T-496), without waiting.
    pub fn add_track(&self, cmd: &'static str, path: &Path) {
        if let Some(c) = &self.calls {
            blik_core::besteffort::send(c, Call::AddTrack(cmd, path.as_os_str().to_owned()));
        }
    }

    /// The file mpv could not add, once.
    pub fn refused_track(&self) -> Option<String> {
        self.mirror.refused.lock().ok()?.take()
    }

    /// Set a property without waiting (T-192): `pause` is known at once to the window thread.
    pub fn set_soon(&self, name: &str, value: &str) {
        if name == "pause" {
            self.mirror
                .pause
                .store(if value == "yes" { 2 } else { 1 }, Ordering::Release);
        }
        self.call(&["set", name, value]);
    }

    /// Play from `at` on, a moment at most a few window frames away (T-530).
    pub fn play_at(&self, at: std::time::Instant) {
        self.mirror.pause.store(1, Ordering::Release);
        if let Some(c) = &self.calls {
            blik_core::besteffort::send(c, Call::PlayAt(at));
        }
    }

    /// The second a core playing at `speed` is at now, to the millisecond and not to the picture (T-530);
    /// None while its last picture is older than half a second.
    pub fn time_now(&self, speed: f64) -> Option<f64> {
        let (secs, at) = (*self.mirror.stood_at.lock().ok()?)?;
        let since = at.elapsed().as_secs_f64();
        (since < 0.5).then_some(secs + since * speed)
    }

    /// How many starts and seeks have ended on this core (T-530).
    pub fn seeks_ended(&self) -> u64 {
        self.mirror.seeks_ended.load(Ordering::Acquire)
    }

    /// `pause` as the event thread last heard it (T-192); None until libmpv said.
    pub fn paused(&self) -> Option<bool> {
        match self.mirror.pause.load(Ordering::Acquire) {
            PAUSE_UNKNOWN => None,
            p => Some(p == 2),
        }
    }

    /// `fullscreen` as the event thread last heard it (T-196); None until libmpv said.
    pub fn fullscreen(&self) -> Option<bool> {
        match self.mirror.fullscreen.load(Ordering::Acquire) {
            PAUSE_UNKNOWN => None,
            f => Some(f == 2),
        }
    }

    /// `mute` as the event thread last heard it (T-223); None until libmpv said.
    pub fn muted(&self) -> Option<bool> {
        match self.mirror.mute.load(Ordering::Acquire) {
            PAUSE_UNKNOWN => None,
            m => Some(m == 2),
        }
    }

    /// The `i` overlay's properties (T-211), as `INFO_PROPS`, from libmpv's own events.
    pub fn info(&self) -> [Option<String>; INFO_PROPS.len()] {
        self.mirror
            .info
            .lock()
            .map(|i| i.clone())
            .unwrap_or_default()
    }

    /// The core's place in its own list (`playlist-pos`) as the event thread last heard it (T-231);
    /// None while unknown.
    pub fn playlist_index(&self) -> Option<usize> {
        usize::try_from(self.mirror.playlist_pos.load(Ordering::Acquire)).ok()
    }

    /// `duration` as the event thread last heard it (T-197); None while unknown.
    pub fn duration(&self) -> Option<f64> {
        let t = f64::from_bits(self.mirror.duration.load(Ordering::Acquire));
        t.is_finite().then_some(t)
    }

    /// `volume` as the event thread last heard it (T-369); None while unknown.
    pub fn volume(&self) -> Option<f64> {
        let v = f64::from_bits(self.mirror.volume.load(Ordering::Acquire));
        v.is_finite().then_some(v)
    }

    /// `time-pos` as the event thread last heard it (T-192); None while unknown.
    pub fn time_pos(&self) -> Option<f64> {
        let t = f64::from_bits(self.mirror.time_pos.load(Ordering::Acquire));
        t.is_finite().then_some(t)
    }

    /// How much of the video has run, 0 ..= 1; None while its place or its length is unknown (a stream).
    pub fn share_done(&self) -> Option<f32> {
        let whole = self.duration().filter(|d| *d > 0.0)?;
        Some((self.time_pos()? / whole).clamp(0.0, 1.0) as f32)
    }

    /// A property a socket or blik's strip (T-495) observes, from libmpv's own events (T-192): the first read asks libmpv
    /// for them and returns None, as does every read until libmpv's first event; then the last
    /// value it sent (null while unavailable).
    pub fn observed(&self, name: &str) -> Option<serde_json::Value> {
        let mut o = self.mirror.observed.lock().ok()?;
        if let Some(id) = o.ask(name) {
            if let Some(c) = &self.calls {
                blik_core::besteffort::send(c, Call::Observe(id, name.to_owned()));
            }
            return None;
        }
        o.value(name).flatten()
    }

    /// The mpv scripts blik's strip left out (T-504), once.
    pub fn take_idle_scripts(&mut self) -> usize {
        std::mem::take(&mut self.idle_scripts)
    }

    /// How many seeks libmpv has started since this core came up (T-188).
    pub fn seek_starts(&self) -> u64 {
        self.seeks.load(Ordering::Acquire)
    }

    /// `frame-drop-count` as the event thread last heard it (T-217); None while unknown.
    pub fn drops(&self) -> Option<i64> {
        let d = self.mirror.drops.load(Ordering::Acquire);
        (d != POS_UNKNOWN).then_some(d)
    }

    /// Files this core has loaded (T-217): read before a load, a larger count later means the values
    /// read since belong to the new file.
    pub fn loads(&self) -> u64 {
        self.mirror.loads.load(Ordering::Acquire)
    }

    /// T-418: the last file's first drawn frame, as (`loads()` then, unix ms); a count above the one
    /// read when the file was asked for means the frame is that file's or a later one's.
    pub fn first_frame(&self) -> Option<(u64, u128)> {
        self.first_frame
    }

    /// T-486 (D-405): the unix ms of the core's `START_FILE` before `first_frame`'s frame, None when
    /// the core said none since the frame before (a seek's frame, a reload blik made).
    pub fn first_frame_asked(&self) -> Option<u128> {
        self.first_asked
    }

    /// `container-fps` (from the `i` overlay's values, T-211); None while unknown.
    pub fn fps(&self) -> Option<f64> {
        let i = INFO_PROPS.iter().position(|p| *p == "container-fps")?;
        self.info()[i]
            .as_deref()?
            .parse::<f64>()
            .ok()
            .filter(|f| *f > 0.0)
    }

    /// T-409 (D-387): whether the core wrote a screenshot since the last call (a key, uosc's menu or a
    /// socket's command). Under libmpv's render API mpv renders it in software, without HDR tone
    /// mapping, so an HDR video's file is brighter than the window (RESEARCH_libmpv section 2).
    pub fn take_screenshot(&mut self) -> bool {
        let n = self.mirror.screenshots.load(Ordering::Acquire);
        std::mem::replace(&mut self.screenshots_seen, n) != n
    }

    /// `video-params/gamma` (the transfer) as mpv's OSD prints it; None while unknown.
    pub fn transfer(&self) -> Option<String> {
        let i = INFO_PROPS.iter().position(|p| *p == "video-params/gamma")?;
        self.info()[i].clone()
    }

    /// The video's transfer is HDR (`video-params/gamma` pq or hlg; D-292); None while unknown.
    pub fn hdr(&self) -> Option<bool> {
        let i = INFO_PROPS.iter().position(|p| *p == "video-params/gamma")?;
        let g = self.info()[i].clone()?;
        Some(matches!(g.as_str(), "pq" | "hlg"))
    }

    /// `hwdec-current` as mpv's OSD prints it; None while unknown.
    pub fn hwdec_current(&self) -> Option<String> {
        let i = INFO_PROPS.iter().position(|p| *p == "hwdec-current")?;
        self.info()[i].clone()
    }

    /// T-217: whether `frame` drew since the last call (cleared by the read).
    pub fn take_drawn(&mut self) -> bool {
        std::mem::take(&mut self.drawn)
    }

    /// T-217: draw the current frame again at the next `frame`, new or not (a barrier makes sure the
    /// frame on screen is the one the position names).
    pub fn redraw(&mut self) {
        self.redraw = true;
    }

    /// T-266 (D-311): whether a render since the last call drew a new video frame.
    pub fn take_new_frame(&mut self) -> bool {
        std::mem::take(&mut self.new_frame_drawn)
    }

    /// T-277: whether this core's texture holds a video frame (a render drew one, ever); a texture
    /// shown before that is black.
    pub fn video_drawn(&self) -> bool {
        self.video_drawn
    }

    /// `seeking` as the event thread heard it (T-192). Read after `seek_starts`: a count that went up
    /// with this still false means a seek began and ended between the two reads of a poll.
    pub fn seeking(&self) -> bool {
        self.mirror.seeking.load(Ordering::Acquire)
    }

    /// The video's display aspect (width / height), None until mpv first reports it (T-161); between
    /// two files and while a video starts again, the last one (T-222).
    pub fn aspect(&self) -> Option<f32> {
        let a = f32::from_bits(self.aspect.load(Ordering::Acquire));
        (a.is_finite() && a > 0.0).then_some(a)
    }

    /// A tile's list (T-161, D-226): the first file replaces what plays, the rest follow in mpv's own
    /// playlist, which plays them through as mpv does. False when mpv refused the first.
    pub fn load_list(&mut self, files: &[OsString]) -> bool {
        self.load_with(files, &self.login())
    }

    /// The header fields for what is loaded now.
    pub fn login(&self) -> ServerFields {
        let logins = &self.mirror.logins;
        logins
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .given()
    }

    /// Header fields for what is loaded from now on (T-252, T-578). The core gets them before it opens an address of theirs.
    #[cfg(feature = "ipc")]
    pub fn set_login(&self, fields: ServerFields) {
        let logins = &self.mirror.logins;
        logins
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .give(fields);
    }

    /// `load_list` with these header fields.
    pub fn load_with(&mut self, files: &[OsString], fields: &ServerFields) -> bool {
        let Some(first) = files.first() else {
            return false;
        };
        // T-270: a new list number first, so an older list's files still queued are dropped (this
        // waits at most for the one `loadfile` the calls thread runs now)
        let epoch = {
            let mut e = self
                .mirror
                .list_epoch
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *e += 1;
            *e
        };
        if self.load_file(first, fields) < 0 {
            return false;
        }
        self.append_soon(&files[1..], "append", epoch, fields);
        self.current = Some(PathBuf::from(first));
        self.end_taken = false;
        self.near = None;
        self.inserted = None;
        if self.verbose {
            println!("blik: tile list of {} loaded", files.len());
        }
        true
    }

    /// `file` in place of what plays; libmpv's code. What blik does not hand over is kept in `refusal`.
    fn load_file(&mut self, file: &OsStr, fields: &ServerFields) -> i32 {
        let all = match loadfile(file, "replace", "-1", fields, &self.mirror.logins) {
            Ok(all) => all,
            Err(why) => {
                self.refusal = Some(why);
                return -1;
            }
        };
        let entry = self.timed("command", "loadfile", || run_load(self.h.0, &all));
        self.entry = entry.ok().filter(|e| *e >= 0);
        entry.err().unwrap_or(0)
    }

    /// A neighbour into libmpv's playlist, without waiting; one blik does not hand over stays out.
    fn join(&self, file: &OsStr, how: &str, index: &str) {
        match loadfile(file, how, index, &self.login(), &self.mirror.logins) {
            Ok(all) => all.iter().for_each(|args| self.call(args)),
            Err(why) if self.verbose => println!("blik: not in the playlist: {why}"),
            Err(_) => {}
        }
    }

    /// Why blik did not hand the last file over, once.
    pub fn refusal(&mut self) -> Option<String> {
        self.refusal.take()
    }

    /// More files at the end of a tile's list (`loadlist` / `loadfile` append on its socket, T-169);
    /// `play` starts the first when nothing plays (mpv's `append-play`).
    #[cfg(feature = "ipc")]
    pub fn append_list(&mut self, files: &[OsString], play: bool, fields: &ServerFields) {
        let mode = if play { "append-play" } else { "append" };
        let epoch = *self
            .mirror
            .list_epoch
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.append_soon(files, mode, epoch, fields);
        if self.verbose {
            println!("blik: tile list +{} ({mode})", files.len());
        }
    }

    /// Whether `path` is the file loaded now (a `load` of it would be a no-op).
    pub fn is_current(&self, path: &Path) -> bool {
        self.current.as_deref() == Some(path)
    }

    /// Play `path` (replacing what plays); a no-op when it is already loaded. True = a new load.
    /// blik's previous and next items stand around it in libmpv's playlist (T-129): uosc's prev /
    /// next / items act on a playlist, and blik follows the core's move (`moved`).
    pub fn load(&mut self, path: &Path, prev: Option<&OsStr>, next: Option<&OsStr>) -> bool {
        if self.current.as_deref() == Some(path) {
            return false;
        }
        let s = path.display();
        if self.adopt.take().as_deref() == Some(path) {
            // T-353: the core plays it already (its own load); blik's list followed it, so only
            // the neighbours are blik's to add, once it plays
            self.near = Some((prev.map(OsStr::to_owned), next.map(OsStr::to_owned)));
            self.inserted = None;
            self.pos = 0;
            self.pos_synced = false;
            self.passes = 0;
            self.end_taken = false;
            self.entry = None;
            self.current = Some(path.to_path_buf());
            if self.verbose {
                println!("blik: video adopted {s} unix_ms={}", crate::unix_ms_now());
            }
            return true;
        }
        if let Ok(mut starts) = self.mirror.starts.lock() {
            starts.clear();
        }
        let r = self.load_file(path.as_os_str(), &self.login());
        // the neighbours join once the file plays (`moved`): inserted before the core picked its
        // entry, the one at index 0 played instead (seen in video-test's uosc part)
        self.near = Some((prev.map(OsStr::to_owned), next.map(OsStr::to_owned)));
        self.inserted = None;
        self.pos = 0;
        if self.verbose {
            println!("blik: video load {s} {r} unix_ms={}", crate::unix_ms_now());
        }
        self.passes = 0;
        self.current = Some(path.to_path_buf());
        self.started.store(false, Ordering::Release);
        self.mirror.eof.store(false, Ordering::Release);
        self.mirror
            .kind
            .store(hdr::Kind::Unknown.code(), Ordering::Release);
        self.hdr.new_file();
        // the last file's position and length are not this one's (T-197)
        self.mirror
            .time_pos
            .store(f64::NAN.to_bits(), Ordering::Release);
        self.mirror
            .duration
            .store(f64::NAN.to_bits(), Ordering::Release);
        self.pos_synced = false;
        self.end_taken = false;
        self.wake.pending.store(true, Ordering::Release);
        true
    }

    /// Why the file loaded now cannot play, once: the core gave up on it (audit entry 11). Without this a slideshow
    /// waits for the end of a video that never begins.
    pub fn take_broken(&mut self) -> Option<String> {
        let all = self.mirror.take_broken();
        let current = self.current.as_deref()?;
        let this = |b: &Broken| match self.entry {
            Some(e) => b.entry == e,
            // a file the core went to by itself: blik has only its name
            None => b.file.as_deref() == Some(current.as_os_str()),
        };
        all.into_iter().rev().find(this).map(|b| b.why)
    }

    /// Every file of a tile's list that the core gave up on, once each; it goes on to the next one by itself. `only`
    /// the first of the list given last: a clip screen's core hears of the screen before's file after it got its new one.
    pub fn take_all_broken(&self, only: bool) -> Vec<Broken> {
        let mut all = self.mirror.take_broken();
        all.retain(|b| !only || Some(b.entry) == self.entry);
        all
    }

    /// T-353: the file the core started by itself before blik's neighbours were in (uosc's prev /
    /// next on a one-file playlist go through the folder), once. blik's list goes to it and the next
    /// `load` of it adopts what plays; a file the list does not hold is `reload`ed over.
    /// T-465: after the neighbours went in, a start of any file but them is the core's own load
    /// too (`late_stray`); its `loadfile` replaced the playlist blik built, so blik loads afresh
    /// instead of adopting: the file blik's list moved to, or blik's own file again.
    pub fn strayed(&mut self) -> Option<PathBuf> {
        let before = self.near.is_some();
        if !before && self.inserted.is_none() {
            return None;
        }
        let current = self.current.as_ref()?.as_os_str();
        let to = {
            let starts = self.mirror.starts.lock().ok()?;
            let to = match self.inserted.as_ref().filter(|_| !before) {
                Some(near) => late_stray(&starts, current, near),
                None => stray_of(&starts, current),
            };
            PathBuf::from(to?)
        };
        self.near = None;
        self.inserted = None;
        self.adopt = before.then(|| to.clone());
        Some(to)
    }

    /// The core plays a file blik's list does not hold (T-353): blik's own file again at the next
    /// `load`.
    pub fn reload(&mut self) {
        self.current = None;
        self.adopt = None;
    }

    /// The core moved to blik's previous (-1) or next (1) item by itself: uosc's prev / next or its
    /// playlist menu (T-129). blik moves its list the same way, and the next `load` replaces it.
    /// Once per move: the position it reports becomes the known one.
    pub fn moved(&mut self) -> Option<i64> {
        self.current.as_ref()?;
        if self.near.is_some() {
            if self.started.load(Ordering::Acquire) {
                let (prev, next) = self.near.take().unwrap_or_default();
                // through the calls thread (T-192): the file's first frames are when libmpv's vo
                // waits for a render
                if let Some(p) = prev.as_deref() {
                    self.join(p, "insert-at", "0");
                }
                if let Some(n) = next.as_deref() {
                    self.join(n, "append", "-1");
                }
                // the current file's index once both are in; `moved_dir` waits until the event
                // thread hears the core say it
                self.pos = i64::from(prev.is_some());
                self.pos_synced = false;
                self.inserted = Some((prev, next));
            }
            return None;
        }
        let seen = self.mirror.playlist_pos.load(Ordering::Acquire);
        if self.inserted.is_some() {
            let current = self.current.as_ref()?.as_os_str();
            let own_last = self
                .mirror
                .starts
                .lock()
                .ok()
                .is_some_and(|s| s.last().is_some_and(|l| l == current));
            if move_waits(seen, self.pos, self.pos_synced, own_last) {
                return None;
            }
        }
        moved_dir(seen, &mut self.pos, &mut self.pos_synced)
    }

    /// Stop playing (leaving a video for a picture); the core stays for the next video.
    pub fn stop(&mut self) {
        #[cfg(target_os = "macos")]
        drop(self.layer.take());
        if self.current.take().is_some() {
            self.command(&["stop"]);
        }
    }

    /// Run a synchronous libmpv call made on the window thread; under `--verbose` a call that waited
    /// over 5 ms prints `blik: mpv wait <what> <name> ms=<n> unix_ms=<its end>` (T-192: the window
    /// thread is libmpv's render thread, and a wait there on libmpv's core stalls the core's own
    /// wait for a render, D-243).
    pub(crate) fn timed<T>(&self, what: &str, name: &str, f: impl FnOnce() -> T) -> T {
        let t0 = std::time::Instant::now();
        let r = f();
        let ms = t0.elapsed().as_secs_f32() * 1000.0;
        if self.verbose && ms > 5.0 {
            println!(
                "blik: mpv wait {what} {name} ms={ms:.1} unix_ms={}",
                crate::unix_ms_now()
            );
        }
        r
    }

    /// A libmpv command; returns libmpv's code (negative = error).
    pub fn command(&self, args: &[&str]) -> i32 {
        // the command's name only: its arguments can be a path
        self.timed("command", args.first().copied().unwrap_or(""), || {
            command(self.h.0, args)
        })
    }

    /// A property as a string (`None` when it is unavailable now).
    pub fn get(&self, name: &str) -> Option<String> {
        self.timed("get", name, || get(self.h.0, name))
    }

    /// A property in its own type, as mpv's JSON IPC answers it (`None` when it is unavailable
    /// now): numbers stay numbers, strings strings, lists and maps (track-list, metadata) JSON.
    #[cfg(feature = "ipc")]
    pub fn get_json(&self, name: &str) -> Option<serde_json::Value> {
        self.timed("get_json", name, || get_json(self.h.0, name))
    }

    /// Set a property from its string form; libmpv's code.
    pub fn set(&self, name: &str, value: &str) -> i32 {
        if name == "pause" {
            // T-192: the window thread knows at once (`paused`), the event thread confirms
            self.mirror
                .pause
                .store(if value == "yes" { 2 } else { 1 }, Ordering::Release);
        }
        self.timed("set", name, || set(self.h.0, name, value))
    }

    /// The core's calls thread, for a socket request answered there (T-264); None once closed.
    #[cfg(feature = "ipc")]
    pub fn asker(&self) -> Option<Asker> {
        Some(Asker {
            calls: self.calls.clone()?,
            mirror: Arc::clone(&self.mirror),
        })
    }

    /// The video sits on its last frame (keep-open): Right moves on to the next file (D-180).
    pub fn at_end(&self) -> bool {
        // T-192: as the event thread heard it, never a wait on the core
        self.started.load(Ordering::Acquire) && self.mirror.eof.load(Ordering::Acquire)
    }

    /// mpv's binding of the key `name` (input.conf spelling) seeks past the end of the file playing
    /// now (T-197): mpv without keep-open ends there at once; under blik's keep-open the core first
    /// decodes its way to the last frame (0.3 to 2 s). From the event thread's values only.
    pub fn seek_past_end(&self, name: &str) -> bool {
        let Some(secs) = self.mirror.bound.get().and_then(|b| b.ahead.get(name)) else {
            return false;
        };
        let duration = f64::from_bits(self.mirror.duration.load(Ordering::Acquire));
        self.started.load(Ordering::Acquire)
            && duration.is_finite()
            && duration > 0.0
            && self.time_pos().is_some_and(|t| t + secs >= duration)
    }

    /// The end of this load, taken now by blik itself (T-197: a seek past the end): the core's own
    /// end afterwards is not a second one.
    pub fn end_now(&mut self) {
        self.end_taken = true;
    }

    /// The same file from its start, its end still to come (T-497: a list of one file looped).
    pub fn again(&mut self) {
        self.replays = true;
        if self.verbose {
            println!("blik: video again");
        }
        self.command_soon(&["seek", "0", "absolute"]);
    }

    /// The end of this load, once (D-184: `[video] at_end = "next"` moves on by itself).
    pub fn take_end(&mut self) -> bool {
        // played again: once it left its end, the next end counts
        if self.replays && !self.at_end() {
            self.replays = false;
            self.end_taken = false;
        }
        if self.end_taken || !self.at_end() {
            return false;
        }
        self.end_taken = true;
        true
    }

    /// Hand a key to mpv by its input.conf name (`keypress`): its bindings act on it.
    pub fn key(&self, name: &str) {
        let now = Instant::now();
        if (self.mirror.bound.get()).is_some_and(|b| b.volume.contains(name)) {
            self.volume_key.set(Some(now));
        }
        self.last_key.set(Some((self.seek_starts(), now)));
        self.call(&["keypress", name]);
        if self.verbose {
            println!("blik: video key {name}");
        }
    }

    /// When a key or the wheel last asked this core for another volume (T-524), at 0 and at the top too.
    pub fn volume_key(&self) -> Option<Instant> {
        self.volume_key.get()
    }

    /// Whether a seek started since the last key or wheel turn, said once per key (T-495).
    pub fn key_sought(&self) -> bool {
        let Some((before, at)) = self.last_key.get() else {
            return false;
        };
        let sought = self.seek_starts() > before;
        if sought || at.elapsed() > KEYS_SEEK {
            self.last_key.set(None);
        }
        sought
    }

    /// The pointer moved to (x, y) in the video area's pixels (mpv's OSD coordinates). T-448: a
    /// motion that moved no pixel (a sub-pixel step) sends nothing while the core has the pointer,
    /// so uosc's bar under a still pointer stays asleep; after a leave the same pixel enters again.
    pub fn mouse_move(&self, x: i32, y: i32) {
        let at = mouse_place(x, y);
        let was_in = self.mouse_in.swap(true, Ordering::Relaxed);
        let last = self.mouse_at.swap(at, Ordering::Relaxed);
        if !mouse_sends(was_in, last, at) {
            return;
        }
        self.call(&["mouse", &x.to_string(), &y.to_string()]);
    }

    /// The pointer left this core's area (another tile, out of the window; T-343): mpv's own leave key,
    /// as its VO sends it. mpv 0.41.0's `keypress` feeds the key with `force_mouse` (input.c
    /// `feed_key`), which clears `mouse-pos`'s `hover` and tells its observers, so uosc and mpv's OSC
    /// hide their bars there. Once per leave: the next `mouse` inside enters again (command.c
    /// `cmd_mouse`).
    pub fn mouse_leave(&self) {
        if self.mouse_in.swap(false, Ordering::Relaxed) {
            self.call(&["keypress", "MOUSE_LEAVE"]);
            if self.verbose {
                println!("blik: video mouse leave");
            }
        }
    }

    /// blik's pause for a click (`--keys=mpv`'s right click, D-337): mpv's `cycle pause`, off the
    /// window thread like every call.
    pub fn cycle_pause(&self) {
        self.call(&["cycle", "pause"]);
        if self.verbose {
            println!("blik: video mouse MBTN_RIGHT -> cycle pause (--keys=mpv)");
        }
    }

    /// A mouse button (MBTN_LEFT, MBTN_RIGHT ...) went down or up.
    pub fn button(&self, name: &str, down: bool) {
        self.call(&[if down { "keydown" } else { "keyup" }, name]);
        if self.verbose {
            println!(
                "blik: video mouse {name} {}",
                if down { "down" } else { "up" }
            );
        }
    }
}

/// T-448: a pixel (x, y) packed into one word, for `Video::mouse_at`.
fn mouse_place(x: i32, y: i32) -> u64 {
    (u64::from(x as u32) << 32) | u64::from(y as u32)
}

/// T-448 (loupe#1): whether a pointer place goes to the core as `mouse`: always when the core did
/// not have the pointer (`was_in` false, the first move or one after a leave), else only when the
/// pixel changed. A motion event at the last pixel (a sub-pixel step, a compositor's repeat) wakes
/// no script.
fn mouse_sends(was_in: bool, last: u64, at: u64) -> bool {
    !was_in || last != at
}

/// mpv's name for an egui pointer button.
pub fn button_name(b: egui::PointerButton) -> &'static str {
    match b {
        egui::PointerButton::Primary => "MBTN_LEFT",
        egui::PointerButton::Secondary => "MBTN_RIGHT",
        egui::PointerButton::Middle => "MBTN_MID",
        egui::PointerButton::Extra1 => "MBTN_BACK",
        egui::PointerButton::Extra2 => "MBTN_FORWARD",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::calls::bound_keys;
    use crate::video::mirror::OwnMute;

    #[test]
    fn a_motion_at_the_last_pixel_sends_no_mouse_until_a_leave() {
        let (a, b) = (mouse_place(1223, 706), mouse_place(1224, 706));
        assert!(mouse_sends(false, 0, a), "the first move enters");
        assert!(!mouse_sends(true, a, a), "the same pixel again: nothing");
        assert!(mouse_sends(true, a, b), "a pixel on: sent");
        assert!(
            mouse_sends(false, a, a),
            "after a leave the same pixel enters again"
        );
        assert_ne!(
            mouse_place(-1, 0),
            mouse_place(0, -1),
            "negative places stay apart"
        );
    }

    /// T-223: a tile's own mute holds through a focus move and libmpv's lagging events.
    #[test]
    fn own_mute_survives_a_focus_move_and_a_lagging_event() {
        // the window follows libmpv's value every frame while the tile has the sound
        let mut o = OwnMute::default();
        // focused: blik gives the sound, libmpv's event says so, then the user's m
        assert!(!o.set(true));
        o.follow(Some(false));
        o.follow(Some(true));
        // the focus leaves: muted; it returns before the leave's "yes" was heard: the user's mute
        assert!(o.set(false));
        assert!(o.set(true));
        o.follow(Some(true));
        // m again while focused: the sound back, and kept through the next leave and return
        o.follow(Some(false));
        assert!(o.set(false));
        assert!(!o.set(true));
        // a stale "yes" heard after blik's "no" is blik's own leave, not the user's: ignored
        o.follow(Some(true));
        o.follow(None);
        o.follow(Some(false));
        assert!(!o.set(true));
    }

    /// T-197: the keys that seek ahead, as mpv 0.41's `input-bindings` lists them; an input.conf
    /// binding (strong) wins over mpv's weak default, an inactive section never counts.
    #[test]
    fn bound_keys_reads_mpv_bindings() {
        let b = serde_json::json!([
            {"key": "RIGHT", "cmd": "seek  5", "is_weak": true, "priority": 0, "section": "default"},
            {"key": "LEFT", "cmd": "seek -5", "is_weak": true, "priority": 0, "section": "default"},
            {"key": "UP", "cmd": "seek  60", "is_weak": true, "priority": 0, "section": "default"},
            {"key": "Shift+RIGHT", "cmd": "no-osd seek  1 exact", "is_weak": true, "priority": 0,
             "section": "default"},
            {"key": "HOME", "cmd": "seek 0 absolute", "is_weak": true, "priority": 0, "section": "default"},
            {"key": "PGUP", "cmd": "add chapter 1", "is_weak": true, "priority": 0, "section": "default"},
            {"key": "KP6", "cmd": "seek 50 absolute-percent", "is_weak": false, "priority": 0,
             "section": "default"},
            {"key": "x", "cmd": "seek 10; show-text hi", "is_weak": false, "priority": 0,
             "section": "default"},
            // input.conf rebinds UP to a frame step: no longer a seek
            {"key": "UP", "cmd": "frame-step", "is_weak": false, "priority": 0, "section": "default"},
            // an inactive section (the OSC's, priority -1) never counts
            {"key": "DOWN", "cmd": "seek 30", "is_weak": false, "priority": -1, "section": "input"},
        ]);
        let f = bound_keys(&b).ahead;
        assert_eq!(f.get("RIGHT"), Some(&5.0));
        assert_eq!(f.get("Shift+RIGHT"), Some(&1.0));
        for k in ["LEFT", "UP", "HOME", "PGUP", "KP6", "x", "DOWN"] {
            assert_eq!(f.get(k), None, "{k}");
        }
        assert_eq!(f.len(), 2);
        assert!(bound_keys(&serde_json::json!(null)).ahead.is_empty());
    }
}
