//! Asking libmpv: commands, properties, its key list, and the questions a tile's socket sends ([`Asker`]).

use super::ffi;
use super::mirror::{BoundKeys, Mirror};
use blik_core::source::{Logins, ServerFields};
use std::ffi::{c_char, c_int, CStr, CString, OsStr, OsString};
#[cfg(feature = "ipc")]
use std::sync::atomic::Ordering;
#[cfg(feature = "ipc")]
use std::sync::Arc;
use std::sync::{Mutex, PoisonError};

/// No other address after this one: mpv's http, ffmpeg's, and yt-dlp, which mpv starts when both fail.
const ONLY_THIS: &str =
    "access-references=no,curl-max-redirects=0,stream-lavf-o-append=max_redirects=0,ytdl=no";

/// The words that put `file` into libmpv's queue, or why libmpv may not have it (`blik_core::playable`): `loadfile FILE HOW
/// INDEX [OPTIONS]`, and before it, when needed, one that stops libmpv from opening files ahead of their turn.
/// An address that gets `fields` is that one file, without what a list or a redirect in it leads to (T-571, D-469). The
/// fields themselves are no option here: libmpv writes the options of a file into its log (`before_opening`).
pub(crate) fn loadfile(
    file: &OsStr,
    how: &str,
    index: &str,
    fields: &ServerFields,
    logins: &Mutex<Logins>,
) -> Result<Vec<Vec<OsString>>, String> {
    let mut p = blik_core::playable::playable(file)?;
    let mut all = Vec::new();
    {
        let mut logins = logins.lock().unwrap_or_else(PoisonError::into_inner);
        if logins.queue(&file.to_string_lossy(), fields, how == "replace") {
            p.options = Some(ONLY_THIS.to_string());
        }
        // what libmpv opens ahead, it opens with the options of the file before (T-578)
        if logins.mixed() {
            all.push(["set", AHEAD, "no"].map(OsString::from).to_vec());
        }
    }
    let mut args = vec!["loadfile".into(), p.sent, how.into(), index.into()];
    args.extend(p.options.map(OsString::from));
    all.push(args);
    Ok(all)
}

/// libmpv's option to open the next file of its queue while one plays.
const AHEAD: &str = "prefetch-playlist";

/// mpv's options that name files it opens beside the one it plays, some of them long after they were set.
const BESIDE: [&str; 6] = [
    "sub-files",
    "audio-files",
    "external-files",
    "cover-art-files",
    "ordered-chapters-files",
    "glsl-shaders",
];

/// Runs `words` of a socket or a key by `run`, or says why the core does not get them (T-578, T-585, D-480). What is allowed
/// depends on the login the core holds at that moment, so it is asked here, where the call is made, and stays what it is
/// until the call has ended. A request that waited may meet another login than the one it was sent under.
fn with_login<T>(m: &Mirror, words: &[String], run: impl FnOnce() -> T) -> Result<T, String> {
    use blik_core::source::names_address;
    let ahead = words.iter().any(|w| w.contains(AHEAD));
    let logins = ahead.then(|| m.logins.lock().unwrap_or_else(PoisonError::into_inner));
    if logins.as_ref().is_some_and(|l| l.mixed()) {
        return Err(format!(
            "invalid parameter: {AHEAD} stays off: not all of the list is asked with the same header fields"
        ));
    }
    let asks = words.iter().any(|w| names_address(w));
    let held = asks.then(|| m.held.lock().unwrap_or_else(PoisonError::into_inner));
    if (held.as_ref()).is_some_and(|f| words.iter().any(|w| f.kept_from(w))) {
        return Err(
            "invalid parameter: an address of another server than the header fields are for".into(),
        );
    }
    Ok(run())
}

/// Called by libmpv's hook before it opens a file, while its core waits (T-578, D-474): an address is asked with its own
/// server's fields, and a file of this computer is played without any, since its tracks may come from anywhere (T-585).
pub(crate) fn before_opening(h: *mut ffi::mpv_handle, m: &Mirror) {
    let url = get(h, "stream-open-filename").unwrap_or_default();
    let its = if blik_core::source::is_url(&url) {
        (m.logins.lock().unwrap_or_else(PoisonError::into_inner)).of(&url)
    } else {
        ServerFields::default()
    };
    let mut held = m.held.lock().unwrap_or_else(PoisonError::into_inner);
    if its != *held {
        let code = set_fields(h, &its);
        if code < 0 {
            // the core may hold another server's: this file is not opened at all
            eprintln!("blik: header fields for libmpv: {}", super::err(code));
            set(h, "stream-open-filename", "");
            return;
        }
    }
    *held = its;
    // set at any time before, in an mpv.conf too, and opened with this file
    for option in BESIDE.into_iter().filter(|_| !held.is_empty()) {
        if get(h, option).is_some_and(|files| held.kept_from(&files)) {
            eprintln!(
                "blik: {option} is emptied: it names a server that must not get the header fields"
            );
            set(h, option, "");
        }
    }
}

/// An audio, picture or subtitle file for what plays, with mpv's words after it: libmpv's code, or why it may not have it.
/// What plays may name other files (a list, an address); the track may not.
pub(crate) fn add_track(
    h: *mut ffi::mpv_handle,
    m: &Mirror,
    cmd: &str,
    file: &OsStr,
    more: &[String],
) -> Result<c_int, String> {
    let words = [&[file.to_string_lossy().into_owned()], more].concat();
    with_login(m, &words, || add_file(h, cmd, file, more))
}

fn add_file(h: *mut ffi::mpv_handle, cmd: &str, file: &OsStr, more: &[String]) -> c_int {
    const FOLLOWS: &str = "access-references";
    let Ok(track) = blik_core::playable::playable(file) else {
        return INVALID_PARAMETER;
    };
    let before = get(h, FOLLOWS);
    set(h, FOLLOWS, "no");
    let mut words = vec![OsString::from(cmd), track.sent];
    words.extend(more.iter().map(OsString::from));
    let code = command(h, &words);
    if let Some(before) = before {
        set(h, FOLLOWS, &before);
    }
    code
}

/// A libmpv call the window thread hands over (T-192, D-243): it runs on `blik-mpv-calls`, which
/// may wait on the core, so the window thread never does.
pub(crate) enum Call {
    Command(Vec<OsString>),
    /// A tile's files after its first, `loadfile FILE MODE` each, in order, while list `epoch` is the
    /// current one (T-270): 50000 of them held the window thread 0.5 s.
    Append {
        files: Vec<OsString>,
        mode: &'static str,
        epoch: u64,
        /// The header fields of this list, whatever is set after it.
        fields: ServerFields,
    },
    Observe(u64, String),
    /// Play from this moment on (T-530): the thread waits for it.
    PlayAt(std::time::Instant),
    /// An audio or a subtitle file, by mpv's command for it (T-496): a refusal is kept for the window.
    AddTrack(&'static str, OsString),
    /// A socket request libmpv answers (T-264), answered from the calls thread.
    #[cfg(feature = "ipc")]
    Ask(Ask, Answering),
}

/// A socket request that libmpv answers (T-264, D-310): `get_property`, `get_property_string`,
/// `set_property` and a command passed to the core. It runs on `blik-mpv-calls`, never on the window
/// thread: mpv's core holds a reply until its first frame after a load or seek is shown, and that
/// frame needs the window thread's render (D-243).
#[cfg(feature = "ipc")]
pub enum Ask {
    Get(String),
    GetString(String),
    Set(String, String),
    Command(Vec<String>),
    /// `sub-add` and its sisters, the file and the words after it.
    Track(&'static str, Vec<String>),
}

/// libmpv's answer to an `Ask`, in the form of its call: a value, a string, a code.
#[cfg(feature = "ipc")]
pub enum Answer {
    Value(Option<serde_json::Value>),
    Text(Option<String>),
    Code(i32),
    /// blik did not hand it on, and why.
    Refused(String),
}

#[cfg(feature = "ipc")]
impl Ask {
    pub(crate) fn run(&self, h: *mut ffi::mpv_handle, m: &Mirror) -> Answer {
        let code = match self {
            Ask::Get(name) => return Answer::Value(get_json(h, name)),
            Ask::GetString(name) => return Answer::Text(get(h, name)),
            Ask::Set(name, value) => {
                let words = [name.clone(), value.clone()];
                with_login(m, &words, || set(h, name, value))
            }
            Ask::Track(cmd, words) => match words.split_first() {
                Some((file, more)) => add_track(h, m, cmd, file.as_ref(), more),
                None => Ok(INVALID_PARAMETER),
            },
            Ask::Command(args) => with_login(m, args, || command(h, args)),
        };
        code.map_or_else(Answer::Refused, Answer::Code)
    }

    /// Whether the login of the core decides if it may run, or it can wait for a server: for the calls thread alone.
    pub fn minds_logins(&self) -> bool {
        match self {
            Ask::Track(..) => true,
            Ask::Command(words) => {
                let minds = |w: &String| w.contains(AHEAD) || blik_core::source::names_address(w);
                words.iter().any(minds)
            }
            Ask::Get(_) | Ask::GetString(_) | Ask::Set(..) => false,
        }
    }
}

/// Header fields for a running core. libmpv writes every value it is told into its log, so the log stops for that moment.
/// It begins its file anew then: what it had goes to `PATH.1`. No fields are no secret.
fn set_fields(h: *mut ffi::mpv_handle, fields: &ServerFields) -> c_int {
    if fields.is_empty() {
        return set(h, "http-header-fields", "");
    }
    let log = get(h, "log-file").filter(|l| !l.is_empty());
    if log.is_some() {
        set(h, "log-file", "");
    }
    let code = set(h, "http-header-fields", &fields.as_word());
    if let Some(log) = log {
        let path = std::path::Path::new(&log);
        if path.symlink_metadata().is_ok_and(|m| m.is_file()) {
            let free = (1..).map(|n| std::path::PathBuf::from(format!("{log}.{n}")));
            let to = free.into_iter().find(|p| !blik_core::fileops::occupied(p));
            let moved = std::fs::rename(path, to.unwrap_or_default())
                .map_err(|e| e.to_string())
                .and_then(|()| blik_core::os::private_log(path));
            if let Err(e) = moved {
                eprintln!("blik: the video log {log} starts anew: {e}");
            }
        }
        set(h, "log-file", &log);
    }
    code
}

/// Who takes an `Ask`'s answer: called exactly once, with libmpv's answer, or with `unanswered`
/// when the call is dropped before it ran (a core closed with calls queued, the calls thread gone),
/// so a socket client never waits for a reply that cannot come.
#[cfg(feature = "ipc")]
pub struct Answering {
    take: Option<Box<dyn FnOnce(Answer) + Send>>,
    unanswered: fn() -> Answer,
}

#[cfg(feature = "ipc")]
impl Answering {
    pub fn new(take: impl FnOnce(Answer) + Send + 'static) -> Answering {
        Answering {
            take: Some(Box::new(take)),
            unanswered: || Answer::Code(UNINITIALIZED),
        }
    }

    pub(crate) fn answer(mut self, a: Answer) {
        if let Some(t) = self.take.take() {
            t(a);
        }
    }
}

#[cfg(feature = "ipc")]
impl Drop for Answering {
    fn drop(&mut self) {
        if let Some(t) = self.take.take() {
            t((self.unanswered)());
        }
    }
}

/// A handle on a core's calls thread for socket requests (T-264): taken on the window thread while
/// the video is there, used without borrowing it.
#[cfg(feature = "ipc")]
pub struct Asker {
    pub(crate) calls: std::sync::mpsc::Sender<Call>,
    pub(crate) mirror: Arc<Mirror>,
}

#[cfg(feature = "ipc")]
impl Asker {
    /// Hand `ask` to the core; `answering` takes libmpv's answer on the calls thread. A `pause` set
    /// is known to the window thread at once, as `Video::set` makes it (T-192).
    pub fn ask(&self, ask: Ask, mut answering: Answering) {
        if let Ask::Set(name, value) = &ask {
            if name == "pause" {
                self.mirror
                    .pause
                    .store(if value == "yes" { 2 } else { 1 }, Ordering::Release);
            }
        }
        // the answer of a core that is gone: unavailable, or mpv's "uninitialized"
        answering.unanswered = match ask {
            Ask::Get(_) => || Answer::Value(None),
            Ask::GetString(_) => || Answer::Text(None),
            Ask::Set(..) | Ask::Command(_) | Ask::Track(..) => || Answer::Code(UNINITIALIZED),
        };
        // a closed channel hands the call back: dropped here, its `Answering` answers `unanswered`
        #[expect(
            let_underscore_drop,
            reason = "a call the gone thread cannot take is answered by its Answering's drop"
        )]
        let _ = self.calls.send(Call::Ask(ask, answering));
    }
}

/// libmpv's MPV_ERROR_INVALID_PARAMETER: a word with a NUL in it (from the IPC socket) never reaches
/// libmpv.
pub(crate) const INVALID_PARAMETER: c_int = -4;

/// libmpv's MPV_ERROR_UNINITIALIZED: the answer to a socket request whose core closed first (T-264).
#[cfg(feature = "ipc")]
const UNINITIALIZED: c_int = -3;

/// A libmpv command queued without waiting for it (`mpv_command_async`); its reply event is ignored.
pub(crate) fn command_async(h: *mut ffi::mpv_handle, args: &[&str]) -> i32 {
    command_async_id(h, 0, args)
}

/// `command_async` whose reply event carries `id` (`CLOSE_ACK_ID`: a close waits for it, D-328).
pub(crate) fn command_async_id(h: *mut ffi::mpv_handle, id: u64, args: &[&str]) -> i32 {
    let Ok(owned) = args
        .iter()
        .map(|a| CString::new(*a))
        .collect::<Result<Vec<CString>, _>>()
    else {
        return INVALID_PARAMETER;
    };
    let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    // SAFETY: valid handle; a NULL-terminated array of NUL-terminated strings, which libmpv copies
    // before it returns
    unsafe { ffi::mpv_command_async(h, id, ptrs.as_mut_ptr()) }
}

/// T-270: `files` through `add` in order while list `epoch` is the current one, the lock held over each
/// add, so a `load_list` that takes the next number waits at most for one add, and none of this list's
/// lands after its replace. Returns (added, refused); the rest were dropped.
pub(crate) fn append_files(
    current: &Mutex<u64>,
    epoch: u64,
    files: &[OsString],
    mut add: impl FnMut(&OsStr) -> i32,
) -> (usize, usize) {
    let (mut added, mut refused) = (0, 0);
    for f in files {
        let now = current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *now != epoch {
            break;
        }
        if add(f) < 0 {
            refused += 1;
        } else {
            added += 1;
        }
        drop(now);
    }
    (added, refused)
}

/// Commands in their order, up to the first that libmpv refuses; its code.
pub(crate) fn run_all(h: *mut ffi::mpv_handle, all: &[Vec<OsString>]) -> i32 {
    let mut codes = all.iter().map(|args| command(h, args));
    codes.find(|r| *r < 0).unwrap_or(0)
}

/// [`run_all`] for a [`loadfile`]: the number libmpv gave the file in its playlist, or its code. The events of that file
/// carry the number, so a file that was asked for before never counts as this one.
pub(crate) fn run_load(h: *mut ffi::mpv_handle, all: &[Vec<OsString>]) -> Result<i64, i32> {
    let Some((load, before)) = all.split_last() else {
        return Err(INVALID_PARAMETER);
    };
    let r = run_all(h, before);
    if r < 0 {
        return Err(r);
    }
    with_words(load, |words| {
        let mut node = std::mem::MaybeUninit::<ffi::Node>::zeroed();
        // SAFETY: valid handle; a NULL-terminated array of NUL-terminated strings alive through the call; libmpv
        // fills the node on success
        let r = unsafe { ffi::mpv_command_ret(h, words, node.as_mut_ptr()) };
        if r < 0 {
            return Err(r);
        }
        // SAFETY: filled by libmpv above (r >= 0), read before it is freed, freed once
        let answer = unsafe {
            let mut node = node.assume_init();
            let answer = node_json(&node);
            ffi::mpv_free_node_contents(&mut node);
            answer
        };
        Ok(answer["playlist_entry_id"].as_i64().unwrap_or(-1))
    })
    .unwrap_or(Err(INVALID_PARAMETER))
}

pub(crate) fn command<S: AsRef<OsStr>>(h: *mut ffi::mpv_handle, args: &[S]) -> i32 {
    // SAFETY: valid handle; a NULL-terminated array of NUL-terminated strings alive through the call
    with_words(args, |words| unsafe { ffi::mpv_command(h, words) }).unwrap_or(INVALID_PARAMETER)
}

/// `run` with `args` as libmpv takes a command, a name's bytes as they are; None when one holds a NUL.
fn with_words<S: AsRef<OsStr>, T>(
    args: &[S],
    run: impl FnOnce(*mut *const c_char) -> T,
) -> Option<T> {
    let owned = args
        .iter()
        .map(|a| CString::new(blik_core::os::bytes(a.as_ref())))
        .collect::<Result<Vec<CString>, _>>()
        .ok()?;
    let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    Some(run(ptrs.as_mut_ptr()))
}

/// libmpv's flags for the frame the renderer has next (`mpv_render_frame_info`), 0 on a failure.
pub(crate) fn next_frame_flags(rc: *mut ffi::mpv_render_context) -> u64 {
    let mut info = ffi::mpv_render_frame_info {
        flags: 0,
        target_time: 0,
    };
    let param = ffi::mpv_render_param {
        type_: ffi::PARAM_NEXT_FRAME_INFO,
        data: (&mut info as *mut ffi::mpv_render_frame_info).cast(),
    };
    // SAFETY: a live render context; `info` outlives the call
    let r = unsafe { ffi::mpv_render_context_get_info(rc, param) };
    if r < 0 {
        0
    } else {
        info.flags
    }
}

pub(crate) fn set(h: *mut ffi::mpv_handle, name: &str, value: &str) -> i32 {
    let (Ok(n), Ok(v)) = (CString::new(name), CString::new(value)) else {
        return INVALID_PARAMETER;
    };
    // SAFETY: valid handle, NUL-terminated strings
    unsafe { ffi::mpv_set_property_string(h, n.as_ptr(), v.as_ptr()) }
}

pub(crate) fn get(h: *mut ffi::mpv_handle, name: &str) -> Option<String> {
    get_name(h, name).map(|s| s.to_string_lossy().into_owned())
}

/// [`get`] for a file's name: its bytes as they are.
pub(crate) fn get_name(h: *mut ffi::mpv_handle, name: &str) -> Option<OsString> {
    let n = CString::new(name).ok()?;
    // SAFETY: valid handle; the returned string is ours to free
    let p = unsafe { ffi::mpv_get_property_string(h, n.as_ptr()) };
    if p.is_null() {
        return None;
    }
    // SAFETY: a non-null answer is a NUL-terminated string that lives until mpv_free
    let s = given(unsafe { CStr::from_ptr(p) });
    // SAFETY: libmpv's own allocation, freed once, not read after (copied into `s` above)
    unsafe { ffi::mpv_free(p.cast()) };
    Some(s)
}

/// libmpv's text, a file in it by the name blik was given for it.
fn given(text: &CStr) -> OsString {
    let name = blik_core::os::name_of(text.to_bytes().to_vec());
    blik_core::playable::as_given(
        name.unwrap_or_else(|| text.to_string_lossy().into_owned().into()),
    )
}

/// A property in its own type, as mpv's JSON IPC answers it (`None` when it is unavailable now).
pub(crate) fn get_json(h: *mut ffi::mpv_handle, name: &str) -> Option<serde_json::Value> {
    let n = CString::new(name).ok()?;
    let mut node = std::mem::MaybeUninit::<ffi::Node>::uninit();
    // SAFETY: valid handle; libmpv fills the node on success and we free it once below
    let r =
        unsafe { ffi::mpv_get_property(h, n.as_ptr(), ffi::FORMAT_NODE, node.as_mut_ptr().cast()) };
    if r < 0 {
        return None;
    }
    // SAFETY: filled by libmpv above (r >= 0)
    let mut node = unsafe { node.assume_init() };
    // SAFETY: a node libmpv made, read before it is freed
    let v = unsafe { node_json(&node) };
    // SAFETY: freed once, by the library that made it
    unsafe { ffi::mpv_free_node_contents(&mut node) };
    Some(v)
}

/// What mpv's `input-bindings` (a list of `{key, cmd, priority, is_weak, section}`) says of the keys. Per key
/// the active binding wins (priority >= 0, the highest; a strong one, input.conf's, over mpv's weak
/// default); prefixes as `no-osd` do not count. It seeks ahead by N seconds (T-197) when its command is one
/// relative `seek N` with N > 0 (flags as `exact` allowed; `absolute` or a percent, a `;` list or any other
/// command never). It changes the volume (T-524) when one of its commands is an `add`, `set`, `multiply` or
/// `cycle` of `volume`.
pub(crate) fn bound_keys(bindings: &serde_json::Value) -> BoundKeys {
    let mut best: std::collections::HashMap<String, (i64, bool, String)> = Default::default();
    for b in bindings.as_array().into_iter().flatten() {
        let (Some(key), Some(cmd)) = (b["key"].as_str(), b["cmd"].as_str()) else {
            continue;
        };
        let priority = b["priority"].as_i64().unwrap_or(-1);
        if priority < 0 {
            continue; // an inactive section
        }
        let strong = !b["is_weak"].as_bool().unwrap_or(false);
        let better = best
            .get(key)
            .is_none_or(|(p, s, _)| (priority, strong) > (*p, *s));
        if better {
            best.insert(key.to_owned(), (priority, strong, cmd.to_owned()));
        }
    }
    const PREFIXES: [&str; 10] = [
        "no-osd",
        "osd-auto",
        "osd-bar",
        "osd-msg",
        "osd-msg-bar",
        "raw",
        "expand-properties",
        "repeatable",
        "async",
        "sync",
    ];
    let words_of = |cmd: &str| -> Vec<String> {
        let words = cmd.split_whitespace();
        words
            .skip_while(|w| PREFIXES.contains(w))
            .map(str::to_owned)
            .collect()
    };
    let mut out = BoundKeys::default();
    for (key, (_, _, cmd)) in best {
        let sets_volume = |one: &str| {
            let w = words_of(one);
            w.get(1).is_some_and(|x| x == "volume")
                && ["add", "set", "multiply", "cycle"].contains(&w[0].as_str())
        };
        if cmd.split(';').any(sets_volume) {
            out.volume.insert(key.clone());
        }
        if cmd.contains(';') {
            continue;
        }
        let words = words_of(&cmd);
        let mut words = words.iter().map(String::as_str);
        if words.next() != Some("seek") {
            continue;
        }
        let Some(secs) = words.next().and_then(|n| n.parse::<f64>().ok()) else {
            continue;
        };
        let flags = words.next().unwrap_or("relative");
        if secs > 0.0 && !flags.contains("absolute") && !flags.contains("percent") {
            out.ahead.insert(key, secs);
        }
    }
    out
}

/// An mpv_node as JSON, the way mpv's own IPC writes it.
///
/// # Safety
/// `node` is a node libmpv returned and has not freed yet.
pub(crate) unsafe fn node_json(node: &ffi::Node) -> serde_json::Value {
    use serde_json::Value;
    let text = |p: *const c_char| {
        if p.is_null() {
            String::new()
        } else {
            // SAFETY: a NUL-terminated string inside the node
            given(unsafe { CStr::from_ptr(p) })
                .to_string_lossy()
                .into_owned()
        }
    };
    // SAFETY: each union field is read only under its format
    unsafe {
        match node.format {
            ffi::FORMAT_STRING => Value::String(text(node.u.string)),
            ffi::FORMAT_FLAG => Value::Bool(node.u.flag != 0),
            ffi::FORMAT_INT64 => Value::from(node.u.int64),
            ffi::FORMAT_DOUBLE => {
                serde_json::Number::from_f64(node.u.double).map_or(Value::Null, Value::Number)
            }
            ffi::FORMAT_NODE_ARRAY | ffi::FORMAT_NODE_MAP if !node.u.list.is_null() => {
                let list = &*node.u.list;
                let n = usize::try_from(list.num).unwrap_or(0);
                let values = if n == 0 || list.values.is_null() {
                    &[][..]
                } else {
                    std::slice::from_raw_parts(list.values, n)
                };
                if node.format == ffi::FORMAT_NODE_ARRAY {
                    Value::Array(values.iter().map(|v| node_json(v)).collect())
                } else {
                    let keys = if n == 0 || list.keys.is_null() {
                        &[][..]
                    } else {
                        std::slice::from_raw_parts(list.keys, n)
                    };
                    Value::Object(
                        keys.iter()
                            .zip(values)
                            .map(|(k, v)| (text(*k), node_json(v)))
                            .collect(),
                    )
                }
            }
            _ => Value::Null,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An `Answering` that sends what it was given on a channel, so a test can read it.
    #[cfg(feature = "ipc")]
    fn answering() -> (Answering, std::sync::mpsc::Receiver<Answer>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let a = Answering::new(move |a| {
            tx.send(a).unwrap();
        });
        (a, rx)
    }

    #[test]
    fn a_login_goes_with_its_own_server_and_nowhere_after_it() {
        let key = ServerFields::new(vec![("X-Key".into(), "s3cret".into())]);
        let logins = Mutex::new(Logins::default());
        let words = |file: &str, how: &str, fields: &ServerFields| {
            let all = loadfile(file.as_ref(), how, "-1", fields, &logins).unwrap();
            assert!(!format!("{all:?}").contains("s3cret"), "libmpv logs these");
            let options = all.last().unwrap().get(4);
            (all.len(), options.map(|o| o.to_str().unwrap().to_string()))
        };
        let follow = Some("access-references=yes".to_string());
        assert_eq!(
            words("http://h/a.mp4", "replace", &ServerFields::default()),
            (1, follow.clone())
        );
        let only = Some(ONLY_THIS.to_string());
        assert_eq!(words("http://h/a.mp4", "replace", &key), (1, only.clone()));
        assert_eq!(words("http://h/b.mp4", "append", &key), (1, only.clone()));
        // from a file of this computer or a second server on, nothing is opened ahead of its turn
        assert_eq!(words("/v/a.mp4", "append", &key), (2, None), "asks nobody");
        assert_eq!(words("http://evil/a.mp4", "append", &key), (2, follow));
        assert_eq!(words("http://h/c.mp4", "append", &key), (2, only.clone()));
        assert_eq!(words("http://h/d.mp4", "replace", &key), (1, only));
    }

    /// auditer fe733c43, a48132d4 (T-585): what the core holds decides, at the moment the request runs.
    #[test]
    fn a_core_with_a_login_opens_no_other_server_s_track() {
        let key = ServerFields::new(vec![("X-Key".into(), "s3cret".into())]);
        let m = Mirror::new();
        let ask = |line: &str| {
            let words: Vec<String> = line.split(' ').map(String::from).collect();
            with_login(&m, &words, || ())
        };
        assert!(ask("sub-add http://evil/a.srt").is_ok(), "no login");
        let queue = |file: &str, alone: bool| m.logins.lock().unwrap().queue(file, &key, alone);
        assert!(queue("http://h/a.mp4", true));
        *m.held.lock().unwrap() = key.clone();
        // a new list is in the queue, the core still plays the old one
        queue("/v/b.mp4", true);
        for ok in [
            "sub-add http://h/a.srt",
            "seek 5",
            "set prefetch-playlist yes",
        ] {
            assert!(ask(ok).is_ok(), "{ok}");
        }
        for no in [
            "sub-add http://evil/a.srt",
            "change-list sub-files append http://evil/a.srt",
            "sub-files /v/a.srt:http\\://evil/a.srt",
        ] {
            assert!(ask(no).is_err(), "{no}");
        }
        queue("http://h/c.mp4", false);
        assert!(
            ask("set prefetch-playlist yes").is_err(),
            "a file and a login"
        );
        // a file of this computer plays: its core holds none
        *m.held.lock().unwrap() = ServerFields::default();
        assert!(ask("sub-add http://evil/a.srt").is_ok());
    }

    #[cfg(feature = "ipc")]
    #[test]
    fn a_socket_request_is_answered_once_even_when_its_core_is_gone() {
        // the calls thread is gone before the ask: the get is unavailable, the set uninitialized
        let (calls, inbox) = std::sync::mpsc::channel::<Call>();
        drop(inbox);
        let asker = Asker {
            calls,
            mirror: Arc::new(Mirror::new()),
        };
        let (a, rx) = answering();
        asker.ask(Ask::Get("time-pos".into()), a);
        assert!(matches!(rx.try_recv(), Ok(Answer::Value(None))));
        assert!(rx.try_recv().is_err(), "answered once");
        let (a, rx) = answering();
        asker.ask(Ask::Set("pause".into(), "yes".into()), a);
        assert!(matches!(rx.try_recv(), Ok(Answer::Code(UNINITIALIZED))));
        // the pause is known to the window thread at once, as `Video::set` makes it
        assert_eq!(asker.mirror.pause.load(Ordering::Acquire), 2);

        // queued, then the thread ends without running it: the queue's drop answers
        let (calls, inbox) = std::sync::mpsc::channel::<Call>();
        let asker = Asker {
            calls,
            mirror: Arc::new(Mirror::new()),
        };
        let (a, rx) = answering();
        asker.ask(Ask::GetString("path".into()), a);
        assert!(rx.try_recv().is_err(), "not answered while queued");
        drop(inbox);
        assert!(matches!(rx.try_recv(), Ok(Answer::Text(None))));

        // answered by the calls thread: the drop after it adds nothing
        let (a, rx) = answering();
        a.answer(Answer::Code(0));
        assert!(matches!(rx.try_recv(), Ok(Answer::Code(0))));
        assert!(rx.try_recv().is_err(), "answered once");
    }

    /// T-524: the keys that change the volume: mpv's own, one inside a list of commands, not mute and not a
    /// key input.conf gave another meaning.
    #[test]
    fn bound_keys_names_the_volumes_keys() {
        let line = |key: &str, cmd: &str, weak: bool| serde_json::json!({"key": key, "cmd": cmd, "is_weak": weak, "priority": 0, "section": "default"});
        let b = serde_json::Value::Array(vec![
            line("WHEEL_UP", "add volume 2", true),
            line("WHEEL_DOWN", "add volume -2", true),
            line("9", "add volume -2", true),
            line("0", "add volume 2", true),
            line("m", "cycle mute", true),
            line("v", "no-osd set volume 30; show-text quiet", false),
            // input.conf seeks with the wheel
            line("WHEEL_DOWN", "seek -5", false),
            line("x", "show-text volume", false),
        ]);
        let mut got: Vec<String> = bound_keys(&b).volume.into_iter().collect();
        got.sort();
        assert_eq!(got, ["0", "9", "WHEEL_UP", "v"]);
    }

    #[test]
    fn a_word_with_a_nul_is_refused_before_libmpv() {
        // the handle is never touched: the null pointer would crash libmpv
        assert_eq!(
            command(std::ptr::null_mut(), &["seek", "1\0"]),
            INVALID_PARAMETER
        );
    }
}
