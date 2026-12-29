//! The two threads of a player: one hears libmpv's events and writes them down in the [`Mirror`], one makes the calls that
//! may have to wait, so the window thread never does (T-192, D-243).

use super::calls::{
    add_track, append_files, before_opening, bound_keys, command, get, get_json, get_name,
    loadfile, node_json, run_all, set, Call, INVALID_PARAMETER,
};
use super::mirror::{
    is_screenshot, Mirror, Wake2, ASPECT_ID, CLOSE_ACK_ID, DROPS_ID, DURATION_ID, EOF_ID,
    FULLSCREEN_ID, HDR_ID, INFO_BASE, INFO_PROPS, MUTE_ID, OBSERVE_BASE, PAUSE_ID, PLAYLIST_POS_ID,
    SEEKING_ID, TIME_POS_ID, VOLUME_ID, VO_ID,
};
use super::render::held_aspect;
use super::{err, ffi, hdr, Handle};
use blik_core::source::ServerFields;
use eframe::egui;
use std::cell::Cell;
use std::ffi::{c_int, CStr, CString, OsString};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;

/// What the event thread writes to and the window reads.
pub(crate) struct Heard {
    pub(crate) h: Arc<Handle>,
    pub(crate) ctx: egui::Context,
    pub(crate) mirror: Arc<Mirror>,
    /// The core is gone.
    pub(crate) shutdown: Arc<AtomicBool>,
    /// The current file plays: its first frames are there.
    pub(crate) started: Arc<AtomicBool>,
    /// The video's own shape (`held_aspect`), the bits of an f32.
    pub(crate) aspect: Arc<AtomicU32>,
    /// How many seeks began.
    pub(crate) seeks: Arc<AtomicU64>,
    /// Whether mpv's scaler is kept from ringing now, as an HDR video needs it (`rings`); None: the user's own setting.
    pub(crate) antiring: Cell<Option<bool>>,
}

/// mpv's option against the ringing of its scaler, `core`'s value of it: off as long as nobody set it. mpv enlarges an
/// HDR video in its own values, where one step less than grey is black: a bright edge got a black line on both sides (D-519).
pub(crate) fn rings(core: &Handle) -> Option<bool> {
    let value = get(core.0, ANTIRING)?.parse::<f64>().ok()?;
    (value == 0.0).then_some(false)
}

const ANTIRING: &str = "scale-antiring";

impl Heard {
    /// The thread: it ends with the core.
    pub(crate) fn listen(self) -> Result<JoinHandle<()>, String> {
        std::thread::Builder::new()
            .name("blik-mpv-events".into())
            .spawn(move || loop {
                // SAFETY: the only thread that waits on this handle
                let ev = unsafe { &*ffi::mpv_wait_event(self.h.0, -1.0) };
                if ev.event_id == ffi::EVENT_SHUTDOWN {
                    self.shutdown.store(true, Ordering::Release);
                    // T-415: a close waiting on the vo (`vo_first`) learns the core is gone
                    self.mirror.nudge();
                    self.ctx.request_repaint();
                    return;
                }
                let wake = self.event(ev);
                if ev.event_id != ffi::EVENT_NONE {
                    self.wake(wake);
                }
            })
            .map_err(|e| format!("libmpv: event thread: {e}"))
    }

    fn wake(&self, wake: Wake2) {
        let ctx = &self.ctx;
        // a seek, a pause, the end: the OSC and the end-of-file check redraw
        match wake {
            Wake2::Twice => ctx.request_repaint(),
            Wake2::Once => {
                ctx.request_repaint_after(std::time::Duration::from_millis(1));
            }
            Wake2::No => {}
        }
    }

    /// One event written down. The window wakes for every event, twice (egui's settle frame), except
    /// `time-pos` (each frame: the frame wakes it already) and a socket's properties (once, T-126's
    /// way).
    fn event(&self, ev: &ffi::mpv_event) -> Wake2 {
        let (h, heard, playing) = (&self.h, &self.mirror, &self.started);
        let mut wake = Wake2::Twice;
        match ev.event_id {
            ffi::EVENT_START_FILE => {
                playing.store(false, Ordering::Release);
                heard.eof.store(false, Ordering::Release);
                heard
                    .kind
                    .store(hdr::Kind::Unknown.code(), Ordering::Release);
                // T-486: when, before the path's read below calls into the core
                let now = crate::unix_ms_now();
                heard.started_unix.store(now as u64, Ordering::Release);
                // T-353: which file started; this thread may call into the core
                let path = get_name(h.0, "path");
                // SAFETY: a START_FILE event's data is an mpv_event_start_file
                let entry =
                    unsafe { (*ev.data.cast::<ffi::mpv_event_start_file>()).playlist_entry_id };
                heard.note_entry(entry, path.clone());
                heard.note_start(path);
                if let Ok(mut at) = heard.started.lock() {
                    *at = Some(Instant::now());
                }
            }
            ffi::EVENT_END_FILE => {
                // SAFETY: an END_FILE event's data is an mpv_event_end_file
                let end = unsafe { &*ev.data.cast::<ffi::mpv_event_end_file>() };
                if end.reason == ffi::END_FILE_ERROR {
                    heard.note_broken(end.playlist_entry_id, err(end.error));
                }
            }
            ffi::EVENT_FILE_LOADED => {
                heard.loads.fetch_add(1, Ordering::AcqRel);
            }
            ffi::EVENT_LOG_MESSAGE => {
                // SAFETY: a LOG_MESSAGE event's data is an mpv_event_log_message whose
                // NUL-terminated strings stay valid until the next mpv_wait_event
                let (prefix, text) = unsafe {
                    let m = &*(ev.data as *const ffi::mpv_event_log_message);
                    (CStr::from_ptr(m.prefix), CStr::from_ptr(m.text))
                };
                if is_screenshot(&prefix.to_string_lossy(), &text.to_string_lossy()) {
                    heard.screenshots.fetch_add(1, Ordering::AcqRel);
                } else {
                    wake = Wake2::No;
                }
            }
            ffi::EVENT_HOOK => {
                before_opening(h.0, heard);
                // SAFETY: a HOOK event's data is an mpv_event_hook; its hook goes on once, here
                unsafe { ffi::mpv_hook_continue(h.0, (*ev.data.cast::<ffi::mpv_event_hook>()).id) };
                wake = Wake2::No;
            }
            // a script's message to its own clients: nothing of blik's
            ffi::EVENT_CLIENT_MESSAGE => wake = Wake2::No,
            // T-526: sent once the new file's video is set up, before its first frame
            ffi::EVENT_VIDEO_RECONFIG => {
                let kind = hdr::Kind::of(get(h.0, "video-params/gamma").as_deref());
                heard.kind.store(kind.code(), Ordering::Release);
                let hdr = kind == hdr::Kind::Hdr;
                if kind != hdr::Kind::Unknown && self.antiring.get() == Some(!hdr) {
                    set(h.0, ANTIRING, if hdr { "1" } else { "0" });
                    self.antiring.set(Some(hdr));
                }
            }
            ffi::EVENT_COMMAND_REPLY if ev.reply_userdata == HDR_ID => {
                heard.hdr_done.fetch_add(1, Ordering::AcqRel);
            }
            ffi::EVENT_PLAYBACK_RESTART => {
                playing.store(true, Ordering::Release);
                heard.seeks_ended.fetch_add(1, Ordering::AcqRel);
                heard.nudge();
            }
            ffi::EVENT_COMMAND_REPLY if ev.reply_userdata == CLOSE_ACK_ID => {
                heard.close_ack.store(true, Ordering::Release);
                heard.nudge();
            }
            ffi::EVENT_PROPERTY_CHANGE => {
                // SAFETY: a PROPERTY_CHANGE event's data is an mpv_event_property
                let prop = unsafe { &*(ev.data as *const ffi::mpv_event_property) };
                wake = self.property(ev.reply_userdata, prop);
            }
            _ => {}
        }
        wake
    }

    /// A property that blik watches changed; `id` is the number it was asked for with.
    fn property(&self, id: u64, prop: &ffi::mpv_event_property) -> Wake2 {
        let (h, heard) = (&self.h, &self.mirror);
        let mut wake = Wake2::Twice;
        match id {
            EOF_ID | PLAYLIST_POS_ID | PAUSE_ID | TIME_POS_ID | FULLSCREEN_ID | DURATION_ID
            | VOLUME_ID | MUTE_ID | DROPS_ID | VO_ID => {
                // SAFETY: the format says what the data points at (NONE: unavailable)
                unsafe { heard.store(id, prop) };
                if matches!(id, TIME_POS_ID | DURATION_ID | DROPS_ID) {
                    wake = Wake2::No;
                }
            }
            // the `i` overlay's values (T-211): the window reads them each frame it
            // shows them, so none of them wakes it
            _ if (INFO_BASE..INFO_BASE + INFO_PROPS.len() as u64).contains(&id) => {
                // a changed value is read again as mpv's OSD prints it; NONE means
                // unavailable now (this thread may call into the core, D-243 is the
                // window's)
                let text = (prop.format != ffi::FORMAT_NONE && !prop.name.is_null())
                    .then(|| {
                        // SAFETY: valid handle; the event's name is NUL-terminated
                        // and valid until the next mpv_wait_event
                        let c = unsafe { ffi::mpv_get_property_osd_string(h.0, prop.name) };
                        (!c.is_null()).then(|| {
                            // SAFETY: libmpv's NUL-terminated string, ours to free
                            let t = unsafe { CStr::from_ptr(c) }.to_string_lossy().into_owned();
                            // SAFETY: allocated by libmpv for this call
                            unsafe { ffi::mpv_free(c.cast()) };
                            t
                        })
                    })
                    .flatten()
                    .filter(|t| !t.is_empty());
                heard.set_info((id - INFO_BASE) as usize, text);
                wake = Wake2::No;
            }
            _ if id >= OBSERVE_BASE => {
                let v = if prop.format == ffi::FORMAT_NODE && !prop.data.is_null() {
                    // SAFETY: a NODE's data points at an mpv_node, valid until the
                    // next mpv_wait_event
                    unsafe { node_json(&*(prop.data as *const ffi::Node)) }
                } else {
                    serde_json::Value::Null
                };
                if let Ok(mut o) = heard.observed.lock() {
                    o.store(id, v);
                }
                wake = Wake2::Once;
            }
            ASPECT_ID => {
                let reported = (prop.format == ffi::FORMAT_DOUBLE_OBSERVE && !prop.data.is_null())
                    // SAFETY: a DOUBLE's data points at a double
                    .then(|| unsafe { *(prop.data as *const f64) });
                // the only writer: a load and a store on this thread never race
                let held = f32::from_bits(self.aspect.load(Ordering::Acquire));
                self.aspect
                    .store(held_aspect(held, reported).to_bits(), Ordering::Release);
            }
            SEEKING_ID => {
                // SAFETY: a FLAG's data points at an int
                let on = prop.format == ffi::FORMAT_FLAG_OBSERVE
                    && !prop.data.is_null()
                    && unsafe { *(prop.data as *const c_int) } != 0;
                // T-192: the value before the count, so a reader that sees the count
                // sees this value or a later one (`Video::seeking`)
                heard.seeking.store(on, Ordering::Release);
                if on {
                    self.seeks.fetch_add(1, Ordering::AcqRel);
                }
            }
            _ => {}
        }
        wake
    }
}

/// The thread that makes the calls sent to it, in their order; it ends when the sender is dropped.
pub(crate) fn call_later(
    h: Arc<Handle>,
    m: Arc<Mirror>,
    ask: egui::Context,
    verbose: bool,
) -> Result<(Sender<Call>, JoinHandle<()>), String> {
    let (calls, inbox) = std::sync::mpsc::channel::<Call>();
    std::thread::Builder::new()
        .name("blik-mpv-calls".into())
        .spawn(move || make_calls(&h, &m, &ask, inbox, verbose))
        .map(|caller| (calls, caller))
        .map_err(|e| format!("libmpv: calls thread: {e}"))
}

fn make_calls(h: &Handle, m: &Mirror, ask: &egui::Context, inbox: Receiver<Call>, verbose: bool) {
    // T-197, T-524: the keys that seek ahead or change the volume, from mpv's own bindings
    // (its defaults and input.conf), read here once, off the window thread (D-243)
    let bound = get_json(h.0, "input-bindings")
        .map(|b| bound_keys(&b))
        .unwrap_or_default();
    if verbose {
        println!("blik: video keys that seek ahead {}", bound.ahead.len());
    }
    #[expect(
        let_underscore_drop,
        reason = "set once per core: a second list keeps the first"
    )]
    let _ = m.bound.set(bound);
    for call in inbox {
        match call {
            Call::Command(args) => {
                let r = command(h.0, &args);
                if verbose && r < 0 {
                    println!(
                        "blik: video call {}: {}",
                        args.first().map_or("".into(), |a| a.to_string_lossy()),
                        err(r)
                    );
                }
            }
            Call::AddTrack(cmd, path) => {
                let added = add_track(h.0, m, cmd, &path, &[]).unwrap_or(INVALID_PARAMETER);
                if added < 0 {
                    if let Ok(mut r) = m.refused.lock() {
                        *r = Some(path.to_string_lossy().into_owned());
                    }
                }
                // the window reads the refusal, or the new track, in a frame of its own
                ask.request_repaint();
            }
            Call::Append {
                files,
                mode,
                epoch,
                fields,
            } => {
                append(h.0, m, &files, (mode, &fields), epoch, verbose);
            }
            Call::PlayAt(at) => {
                std::thread::sleep(at.saturating_duration_since(std::time::Instant::now()));
                command(h.0, &["set", "pause", "no"]);
            }
            Call::Observe(id, name) => {
                if let Ok(n) = CString::new(name) {
                    // SAFETY: valid handle, a NUL-terminated name
                    unsafe { ffi::mpv_observe_property(h.0, id, n.as_ptr(), ffi::FORMAT_NODE) };
                }
            }
            #[cfg(feature = "ipc")]
            Call::Ask(ask, answering) => answering.answer(ask.run(h.0, m)),
        }
    }
}

/// Files at the end of a tile's list (T-169), in their order, while list `epoch` is the current one.
fn append(
    h: *mut ffi::mpv_handle,
    m: &Mirror,
    files: &[OsString],
    (mode, fields): (&str, &ServerFields),
    epoch: u64,
    verbose: bool,
) {
    let t0 = std::time::Instant::now();
    let (added, refused) = append_files(&m.list_epoch, epoch, files, |f| {
        loadfile(f, mode, "-1", fields, &m.logins).map_or(-1, |all| run_all(h, &all))
    });
    if verbose {
        println!(
            "blik: tile list appended {added} ({mode}) in {} ms{}{}",
            t0.elapsed().as_millis(),
            if refused > 0 {
                format!(", {refused} refused")
            } else {
                String::new()
            },
            if added + refused < files.len() {
                ", the rest dropped: a later list replaced it"
            } else {
                ""
            }
        );
    }
}
