//! The decode INPUT abstraction (DESIGN.md section 4). blik must NOT assume a filesystem path: the
//! controller's packed images are `/blob/<blake3>` HTTP URLs needing an `Authorization: Bearer` header, and
//! stdin / raw-bytes pipelines exist too. `File` and `Url` (T-074, D-135: `http://`; T-064, D-134:
//! `https://`; fetched into memory, never written to disk) and `Archive` (a page of a comic archive, T-086,
//! DESIGN 26: read into memory from the book, never written to disk) are wired; bytes and stdin are the
//! declared seam.

use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex};

use crate::edit::Orient;

/// The default cap on a URL picture, `[http] max_mb = 200` (D-134).
pub const HTTP_MAX_MB_DEFAULT: u64 = 200;

/// What a URL picture says when blik was built without the `http` feature.
pub const NOTE_NO_HTTP: &str = "http pictures not compiled in (cargo feature `http`)";

/// What a URL picture says with `[plugins] http = false` (D-128).
pub const NOTE_HTTP_OFF: &str = "http pictures are off ([plugins] http = false)";

/// `[plugins] http` and `[http] max_mb`, set once from the config before the first URL is read.
static HTTP_ON: AtomicBool = AtomicBool::new(true);
static HTTP_MAX_BYTES: AtomicU64 = AtomicU64::new(HTTP_MAX_MB_DEFAULT * 1024 * 1024);

/// Apply the config's `[plugins] http` and `[http] max_mb` (process-wide: the prefetch workers read
/// URLs, not the window).
pub fn configure_http(on: bool, max_mb: u64) {
    HTTP_ON.store(on, Ordering::Relaxed);
    HTTP_MAX_BYTES.store(max_mb.saturating_mul(1024 * 1024), Ordering::Relaxed);
}

/// What became of the early read of the shown file (T-386, D-370), for `--verbose`'s first-paint line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreReadState {
    /// Not started (not a start on one picture file, or its thread did not spawn).
    Off,
    /// Its thread runs or has read; no file read since.
    Started,
    /// The first file read was this file and took its bytes.
    Taken,
    /// The first file read was another file (or the reading thread died): the bytes were dropped.
    Unused,
}

impl PreReadState {
    /// The word in the first-paint line.
    pub fn name(self) -> &'static str {
        match self {
            PreReadState::Off => "off",
            PreReadState::Started => "started",
            PreReadState::Taken => "taken",
            PreReadState::Unused => "unused",
        }
    }
}

/// The early read's slot (T-386, D-370, DESIGN 42): a file read on its own thread from `main()`, so a
/// network mount's read overlaps blik's own start, taken by the first file read if that names the same
/// file. Consulted once: after the first file read it is empty and costs one atomic load. An instance,
/// not only a `static`, so tests keep their own (rust_lesson_learned: parallel tests share a static).
pub struct PreReadSlot {
    slot: Mutex<Option<PendingRead>>,
    state: AtomicU8,
}

/// The file's name as compared (absolute, no `.` parts) and its reading thread's answer.
type PendingRead = (PathBuf, mpsc::Receiver<std::io::Result<Vec<u8>>>);

impl PreReadSlot {
    pub const fn new() -> Self {
        PreReadSlot {
            slot: Mutex::new(None),
            state: AtomicU8::new(PreReadState::Off as u8),
        }
    }

    /// Read `path` on a new thread (as the decode would). A thread that cannot spawn
    /// leaves the slot off, and the decode reads the file itself.
    pub fn start(&self, path: &Path) {
        let (tx, rx) = mpsc::sync_channel(1);
        let p = path.to_path_buf();
        let spawned = std::thread::Builder::new()
            .name("blik-preread".into())
            .spawn(move || {
                // a slot that dropped its receiver (another file read first) wants nothing: the send
                // fails and the bytes go with this thread (a picture file is mmapped under blik's
                // pinned 1 MiB threshold, app/args.rs `pin_malloc_mmap_threshold`, so no arena keeps them)
                if tx.send(crate::os::read_file(&p)).is_err() {}
            });
        if spawned.is_ok() {
            if let Ok(mut s) = self.slot.lock() {
                *s = Some((compare_name(path), rx));
                self.state
                    .store(PreReadState::Started as u8, Ordering::Release);
            }
        }
    }

    /// The early read's result when `path` names the file read early (waiting for its thread if it
    /// still reads); None, and the slot dropped, for any other file. Only the first call looks.
    pub fn take_for(&self, path: &Path) -> Option<std::io::Result<Vec<u8>>> {
        if self.state() != PreReadState::Started {
            return None;
        }
        // lock once, take the entry out, then compare (rust_lesson_learned: no two guards in one statement)
        let pending = self.slot.lock().ok()?.take()?;
        let (name, rx) = pending;
        let got = if name == compare_name(path) {
            rx.recv().ok()
        } else {
            None
        };
        let state = if got.is_some() {
            PreReadState::Taken
        } else {
            PreReadState::Unused
        };
        self.state.store(state as u8, Ordering::Release);
        got
    }

    pub fn state(&self) -> PreReadState {
        match self.state.load(Ordering::Acquire) {
            x if x == PreReadState::Started as u8 => PreReadState::Started,
            x if x == PreReadState::Taken as u8 => PreReadState::Taken,
            x if x == PreReadState::Unused as u8 => PreReadState::Unused,
            _ => PreReadState::Off,
        }
    }
}

impl Default for PreReadSlot {
    fn default() -> Self {
        Self::new()
    }
}

/// A path as the slot compares it: absolute against the working folder, its `.` parts dropped, no
/// filesystem call (a stat on a network mount costs a round trip). `x.jpg` and `./x.jpg` match;
/// two names through a symlink do not, and the decode then reads the file itself.
fn compare_name(path: &Path) -> PathBuf {
    std::path::absolute(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .components()
        .filter(|c| !matches!(c, Component::CurDir))
        .collect()
}

/// The process's early read (T-386): started by `main()`, taken by the first file read.
static PREREAD: PreReadSlot = PreReadSlot::new();

/// Read the shown file on a thread from `main()`, before the config, the folder scan and the window
/// (T-386, D-370).
pub fn preread(path: &Path) {
    PREREAD.start(path);
}

/// What became of [`preread`], for the first-paint line.
pub fn preread_state() -> PreReadState {
    PREREAD.state()
}

/// Where the encoded bytes of an image come from.
#[derive(Debug, Clone)]
pub enum Source {
    /// A local filesystem path.
    File(PathBuf),
    /// An `http://` or `https://` picture (T-074, T-064): read into memory on each read, never written to
    /// disk; the viewer's read-ahead keeps the bytes with the picture's cache entry, so its refit and
    /// full-size decodes fetch no second time (T-297, prefetch.rs `Ready::source`). `headers` are
    /// the `--http-header-fields` (an `Authorization` for the controller's `/blob` URLs), none when they are
    /// another server's.
    Url { url: String, headers: ServerFields },
    /// A page of a comic archive (T-086, DESIGN 26): entry number `entry` of `book`, named `name`
    /// inside it; read into memory on each read (D-236), never written to disk. View-only: no path.
    Archive {
        book: Arc<PathBuf>,
        entry: u32,
        name: Arc<str>,
    },
    /// One of the above that its list shows turned (T-553): made by [`Source::turned`] only, so `of` is never one
    /// itself and `turn` never nothing.
    Turned { of: Box<Source>, turn: Orient },
    // Planned, not yet wired (pipelines):
    //   Bytes(std::sync::Arc<[u8]>),
    //   Stdin,
}

impl Source {
    /// A command-line or playlist entry: a URL when it starts with `http://` or `https://`, else a path.
    pub fn from_arg(s: &str, headers: &ServerFields) -> Source {
        if is_url(s) {
            Source::Url {
                url: s.to_string(),
                headers: headers.of(s),
            }
        } else {
            Source::File(PathBuf::from(s))
        }
    }

    /// The same picture shown with `turn`, after its own EXIF one. A video stays as it is.
    pub fn turned(self, turn: Orient) -> Source {
        let of = match self {
            Source::Turned { of, .. } => of,
            plain => Box::new(plain),
        };
        let video = |ext: String| crate::scan::VIDEO_EXTS.contains(&ext.as_str());
        if turn == Orient::IDENTITY || of.ext().is_some_and(video) {
            return *of;
        }
        Source::Turned { of, turn }
    }

    /// How its list shows it (T-553); nothing for most.
    pub fn turn(&self) -> Orient {
        match self {
            Source::Turned { turn, .. } => *turn,
            _ => Orient::IDENTITY,
        }
    }

    /// Where the bytes come from, without the turn.
    pub fn plain(&self) -> &Source {
        match self {
            Source::Turned { of, .. } => of,
            plain => plain,
        }
    }

    /// This picture's file is at `to` now; how it is shown stays.
    pub fn moved(&self, to: PathBuf) -> Source {
        Source::File(to).turned(self.turn())
    }

    /// Read the raw encoded bytes for this source: the file contents, or the URL's body.
    ///
    /// Reading fully into memory (rather than streaming from the path) keeps the URL / bytes variants on
    /// the same code path; the streaming/scaled-decode fast path is O-8, deferred.
    pub fn read_bytes(&self) -> std::io::Result<Vec<u8>> {
        match self {
            Source::Turned { of, .. } => of.read_bytes(),
            // A comic book in a folder's list (T-182): its cover, the first page.
            Source::File(p) if crate::archive::is_book_name(p) => crate::archive::cover(p),
            // the shown file's early read when this is it (T-386, D-370)
            Source::File(p) => PREREAD
                .take_for(p)
                .unwrap_or_else(|| crate::os::read_file(p)),
            Source::Url { url, headers } => {
                if !HTTP_ON.load(Ordering::Relaxed) {
                    return Err(std::io::Error::other(NOTE_HTTP_OFF));
                }
                http_get(url, &headers.fields, HTTP_MAX_BYTES.load(Ordering::Relaxed))
            }
            Source::Archive { book, entry, name } => crate::archive::read_page(book, *entry, name),
        }
    }

    /// A short human label (the file name, a URL's last path segment) for window titles and status.
    pub fn label(&self) -> String {
        match self {
            Source::Turned { of, .. } => of.label(),
            Source::File(p) => p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("?")
                .to_string(),
            Source::Url { url, .. } => url_last_segment(url).to_string(),
            Source::Archive { name, .. } => name.rsplit('/').next().unwrap_or(name).to_string(),
        }
    }

    /// Where it is, to show or to log: the file's path, or the URL without its login (auditer 2b78bc36) and without what is
    /// behind its `?`, where a key can stand (D-528).
    pub fn location(&self) -> String {
        match self {
            Source::Turned { of, .. } => of.location(),
            Source::Url { url, .. } => open_part(url),
            other => other.address(),
        }
    }

    /// Where it is, for a program: the URL as it was given, its login included. Never on the screen or
    /// in a log.
    pub fn address(&self) -> String {
        match self {
            Source::Turned { of, .. } => of.address(),
            Source::File(p) => p.display().to_string(),
            Source::Url { url, .. } => url.clone(),
            Source::Archive { book, name, .. } => format!("{}:{name}", book.display()),
        }
    }

    /// The filesystem path, if this is a `File` source - needed by cull file operations (move/trash).
    /// `None` for a URL (view-only, D-134: nothing to move, trash or write back) and a page of a comic
    /// archive (DESIGN 26).
    pub fn path(&self) -> Option<&std::path::Path> {
        match self {
            Source::Turned { of, .. } => of.path(),
            Source::File(p) => Some(p.as_path()),
            Source::Url { .. } | Source::Archive { .. } => None,
        }
    }

    /// The file whose rights a copy of this picture gets: itself, a page's book (T-580).
    pub fn made_of(&self) -> Option<&std::path::Path> {
        match self.plain() {
            Source::Archive { book, .. } => Some(book),
            other => other.path(),
        }
    }

    /// Whether this is a page inside a comic archive (T-086): the cull keys and Delete refuse it with
    /// [`crate::archive::VIEW_ONLY`].
    pub fn is_page(&self) -> bool {
        matches!(self.plain(), Source::Archive { .. })
    }

    /// Whether this is a comic book file in a folder's list (T-182, D-237): shown by its cover,
    /// opened by Enter, culled as a file, refused by the picture tools.
    pub fn is_book(&self) -> bool {
        matches!(self.plain(), Source::File(p) if crate::archive::is_book_name(p))
    }

    /// The lowercase file extension, if any - a hint for decode-backend dispatch (decode sniffs the
    /// bytes too, so a controller `/blob/<hash>` URL with none decodes all the same).
    pub fn ext(&self) -> Option<String> {
        match self {
            Source::Turned { of, .. } => of.ext(),
            Source::File(p) => p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase()),
            Source::Url { url, .. } => {
                let seg = url_last_segment(url);
                seg.rsplit_once('.')
                    .map(|(_, e)| e.to_ascii_lowercase())
                    .filter(|e| !e.is_empty() && e.len() <= 5)
            }
            Source::Archive { name, .. } => std::path::Path::new(&**name)
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase()),
        }
    }
}

impl Source {
    /// A URL's host (and port), without any `user:password@` part; `None` for a file or a book page.
    /// The `user:password@` goes first (T-375): a password may hold `?` or `#`, so cutting at those
    /// before the `@` painted the user and part of the password in the waiting line.
    pub fn host(&self) -> Option<&str> {
        let Source::Url { url, .. } = self.plain() else {
            return None;
        };
        url_host(url)
    }

    /// The viewer's line while this picture is not on screen yet (T-313): a URL whose bytes are not
    /// in (`bytes_in` false) is still being fetched, from its host; anything else is decoding.
    /// `position` is the "N of M" of the list.
    pub fn waiting_line(&self, bytes_in: bool, position: &str) -> String {
        match (self.plain(), self.host()) {
            (Source::Url { .. }, Some(host)) if !bytes_in => {
                format!("fetching {position} from {host} ...")
            }
            (Source::Url { .. }, None) if !bytes_in => format!("fetching {position} ..."),
            _ => format!("decoding {position} ..."),
        }
    }
}

/// Whether a command-line or playlist entry is a URL (http or https).
pub fn is_url(s: &str) -> bool {
    let lower = s.get(..8).unwrap_or(s).to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// Whether an entry of a list in `folder` names what blik opens: a file of this computer, or an http address.
pub fn may_name(entry: &str, folder: &Path) -> Result<(), String> {
    match scheme(entry) {
        Some(_) if is_url(entry) => Ok(()),
        Some(name) => Err(format!(
            "{name}:// is not opened, only files, http and https"
        )),
        None if crate::os::elsewhere(entry.as_ref(), folder) => {
            Err(format!("{entry}: a place outside this computer"))
        }
        None => Ok(()),
    }
}

/// The protocol an entry begins with (`smb` of `smb://h/a`), as libmpv finds it; `None` for a file's name.
pub fn scheme(s: &str) -> Option<&str> {
    let (name, _) = s.split_once("://")?;
    let known = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.' | '_');
    (name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.chars().all(known)).then_some(name)
}

/// Header fields (a login, an API key) and the one server they are for: the one of the first address that asks (T-571,
/// D-469). libmpv, curl and ffmpeg carry a field to whatever server a list or a redirect names. Copies share the server.
#[derive(Clone, Default)]
pub struct ServerFields {
    fields: Arc<[(String, String)]>,
    home: Arc<std::sync::OnceLock<(String, String)>>,
}

impl ServerFields {
    pub fn new(fields: Vec<(String, String)>) -> ServerFields {
        ServerFields {
            fields: fields.into(),
            home: Arc::default(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    pub fn len(&self) -> usize {
        self.fields.len()
    }

    /// Whether the address `url` gets them. The first one asked about does.
    pub fn go_to(&self, url: &str) -> bool {
        let asked = origin(url);
        !self.is_empty() && *self.home.get_or_init(|| asked.clone()) == asked
    }

    /// These for `url`, or none.
    fn of(&self, url: &str) -> ServerFields {
        if self.go_to(url) {
            self.clone()
        } else {
            ServerFields::default()
        }
    }

    /// These for the entries of a list, and why not, when they stay out. An address that somebody typed has decided whose
    /// they are, else the list does, if all its addresses are of one server: whoever wrote it would decide otherwise (D-474).
    pub fn for_list<'a>(
        &self,
        entries: impl Iterator<Item = &'a str>,
    ) -> (ServerFields, Option<String>) {
        if self.is_empty() || self.home.get().is_some() {
            return (self.clone(), None);
        }
        let servers: std::collections::BTreeSet<_> =
            entries.filter(|e| is_url(e)).map(origin).collect();
        if servers.len() < 2 {
            return (self.clone(), None);
        }
        let why = format!(
            "the header fields go to nobody: the list names {} servers",
            servers.len()
        );
        (ServerFields::default(), Some(why))
    }

    /// Whether `word` names an address, anywhere in it, that must not be asked while a player holds these: one of
    /// another server, or any at all while no address has chosen theirs (T-585, D-480).
    pub fn kept_from(&self, word: &str) -> bool {
        !self.is_empty() && servers_in(word).iter().any(|s| self.home.get() != Some(s))
    }

    /// The server they are for, once an address asked.
    pub fn server(&self) -> Option<&str> {
        self.home.get().map(|(_, host)| host.as_str())
    }

    /// As one word of mpv's or blik's command line; a comma of a value is marked, since the fields end at one.
    pub fn as_word(&self) -> String {
        let field =
            |(name, value): &(String, String)| format!("{name}: {value}").replace(',', "\\,");
        let all: Vec<String> = self.fields.iter().map(field).collect();
        all.join(",")
    }
}

/// The names only: a value is a secret.
impl std::fmt::Debug for ServerFields {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.fields.iter().map(|(name, _)| name))
            .finish()
    }
}

impl PartialEq for ServerFields {
    fn eq(&self, other: &ServerFields) -> bool {
        self.fields == other.fields
    }
}

impl Eq for ServerFields {}

/// The logins of one player: what each address in its queue is asked with (T-578, D-474). The player has one value for all
/// that it opens, so blik puts in the right one before each address is opened (`of`).
#[derive(Default)]
pub struct Logins {
    /// For what is loaded from now on.
    given: ServerFields,
    /// The addresses in the queue, each with its place in `kinds`.
    queue: std::collections::HashMap<String, usize>,
    /// The servers in the queue, each with what it is asked with: mostly one.
    kinds: Vec<((String, String), ServerFields)>,
    /// A file of this computer is in the queue: it is played without any.
    local: bool,
}

impl Logins {
    pub fn new(given: ServerFields) -> Logins {
        Logins {
            given,
            ..Logins::default()
        }
    }

    /// Fields for what is loaded from now on; what is in the queue keeps its own.
    pub fn give(&mut self, fields: ServerFields) {
        self.given = fields;
    }

    pub fn given(&self) -> ServerFields {
        self.given.clone()
    }

    /// An address joins the queue with `fields`, or a file of this computer (`None`), or it is all of it (`alone`). Whether
    /// it gets them.
    pub fn queue(&mut self, address: Option<&str>, fields: &ServerFields, alone: bool) -> bool {
        if alone {
            self.queue.clear();
            self.kinds.clear();
            self.local = false;
        }
        let Some(entry) = address else {
            self.local = true;
            return false;
        };
        let kind = (origin(entry), fields.of(entry));
        let gets = !kind.1.is_empty();
        let place = (self.kinds.iter().position(|k| *k == kind)).unwrap_or_else(|| {
            self.kinds.push(kind);
            self.kinds.len() - 1
        });
        self.queue.insert(entry.to_string(), place);
        gets
    }

    /// What the address `url` is asked with: nothing, when blik did not put it into the queue.
    pub fn of(&self, url: &str) -> ServerFields {
        let place = self.queue.get(url);
        place.map_or_else(ServerFields::default, |i| self.kinds[*i].1.clone())
    }

    /// Whether a login is among them and not all are asked with the same: nothing may be opened ahead of its turn then,
    /// with the fields of the one before.
    pub fn mixed(&self) -> bool {
        (self.kinds.len() > 1 || self.local) && self.kinds.iter().any(|(_, f)| !f.is_empty())
    }
}

/// mpv's `--http-header-fields`: `Name: value` fields separated by commas, `\\,` for a comma in a value. Anything else is
/// an error (fail loudly: a typo would otherwise send no login at all) that says which field, never its text: a typo does
/// not make a token less secret.
pub fn parse_header_fields(s: &str) -> Result<Vec<(String, String)>, String> {
    let mut texts = vec![String::new()];
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.next_if_eq(&',').is_some() => {
                texts.last_mut().expect("never empty").push(',')
            }
            ',' => texts.push(String::new()),
            c => texts.last_mut().expect("never empty").push(c),
        }
    }
    let texts = texts.iter().map(|t| t.trim()).filter(|t| !t.is_empty());
    let fields = texts.enumerate().map(|(n, text)| {
        header_field(text)
            .ok_or_else(|| format!("--http-header-fields: field {} is not 'Name: value'", n + 1))
    });
    fields.collect()
}

/// One `Name: value` in its two parts, or none.
pub fn header_field(text: &str) -> Option<(String, String)> {
    let (name, value) = text.split_once(':')?;
    let name = name.trim();
    // a line break would begin a header, or a request, of its own
    let wrong =
        name.is_empty() || name.contains(char::is_whitespace) || text.contains(char::is_control);
    (!wrong).then(|| (name.to_string(), value.trim().to_string()))
}

/// The name of an entry of a list as it may be shown or logged: a file's, or an address's last part. The file name of an
/// address as if it were a path can be its login, and holds the key behind its `?` (D-528).
pub fn entry_name(entry: &std::ffi::OsStr) -> String {
    match entry.to_str() {
        Some(url) if is_url(url) => url_last_segment(url).to_string(),
        _ => {
            let name = Path::new(entry).file_name().unwrap_or(entry);
            name.to_string_lossy().into_owned()
        }
    }
}

/// mpv's `--image-display-duration`: seconds (> 0, finite) per picture, or `inf` (hold) = `None`.
pub fn parse_display_duration(s: &str) -> Result<Option<f32>, String> {
    if s == "inf" {
        return Ok(None);
    }
    match s.parse().ok().and_then(crate::slideshow::seconds) {
        Some(secs) => Ok(Some(secs)),
        None => {
            Err("--image-display-duration needs seconds (> 0) or inf, a day at most".to_string())
        }
    }
}

/// The host (and port) of `url` without its login; `None` when it cannot be told from the login.
fn url_host(url: &str) -> Option<&str> {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = authority_of(rest);
    // An `@` past the authority's end and before the path: a login whose password holds `?` or `#`
    // (T-375), or a query built to look like one (T-469). The request goes to the authority, so a
    // host named from past it is wrong, and one named from before it shows part of the login: no
    // host then.
    // With a `:` in the authority the `/` may be the password's own (auditer 08aee62e): an `@`
    // anywhere after it, then. `medium.com/@name` has none and keeps its host.
    let past = rest.strip_prefix(authority).unwrap_or_default();
    let to_path = past.split('/').next().unwrap_or(past);
    if to_path.contains('@') || (authority.contains(':') && past.contains('@')) {
        return None;
    }
    Some(authority.rsplit_once('@').map_or(authority, |(_, h)| h))
}

/// The label of a URL whose host cannot be told from its login (T-520).
const NAMELESS_URL: &str = "picture from the web";

/// `url` as anybody may read it: without its login, and `...` for what is behind its `?`; [`NAMELESS_URL`] when the login
/// cannot be told from the host.
fn open_part(url: &str) -> String {
    let Some(host) = url_host(url) else {
        return NAMELESS_URL.to_string();
    };
    let (scheme, rest) = match url.split_once("://") {
        Some((scheme, rest)) => (format!("{scheme}://"), rest),
        None => (String::new(), url),
    };
    let path = rest.strip_prefix(authority_of(rest)).unwrap_or_default();
    let path = path.split('#').next().unwrap_or_default();
    match path.split_once('?') {
        Some((path, _)) => format!("{scheme}{host}{path}?..."),
        None => format!("{scheme}{host}{path}"),
    }
}

/// The last non-empty path segment of a URL (query and fragment dropped), else its host. No part of
/// a login is ever in it: it goes into the window's title (T-520).
fn url_last_segment(url: &str) -> &str {
    let Some(host) = url_host(url) else {
        return NAMELESS_URL;
    };
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let path = rest.strip_prefix(authority_of(rest)).unwrap_or_default();
    let path = path.split(['?', '#']).next().unwrap_or_default();
    path.rsplit('/').find(|p| !p.is_empty()).unwrap_or(host)
}

/// The cap check on a declared `Content-Length`, before any byte of the body is read.
#[cfg_attr(not(feature = "http"), allow(dead_code))]
fn check_length(declared: Option<u64>, max: u64) -> std::io::Result<()> {
    match declared {
        Some(n) if n > max => Err(std::io::Error::other(format!(
            "the picture is {} MB, more than the {} MB cap",
            n.div_ceil(1024 * 1024),
            max / (1024 * 1024)
        ))),
        _ => Ok(()),
    }
}

#[cfg(feature = "http")]
fn http_get(url: &str, headers: &[(String, String)], max: u64) -> std::io::Result<Vec<u8>> {
    use std::sync::OnceLock;
    use std::time::Duration;
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    // One agent for the process, made on the first URL (a local-file start never sets up TLS): its
    // connection pool keeps loopback connections to the controller open. https verifies against the
    // system's certificates (rustls-platform-verifier; `SSL_CERT_FILE` / `SSL_CERT_DIR` override
    // them).
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    let agent = AGENT.get_or_init(|| {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .root_certs(RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_global(Some(Duration::from_secs(60)))
            // blik follows redirects itself (T-374): ureq would carry every header to any host
            .max_redirects(0)
            .user_agent(concat!("blik/", env!("CARGO_PKG_VERSION")))
            .build()
            .into()
    });
    let err = |e: ureq::Error| match e {
        // its text quotes the whole address
        ureq::Error::BadUri(_) => std::io::Error::other("the address has no host to ask"),
        e => std::io::Error::other(e.to_string()),
    };
    // T-374: the `--http-header-fields` (a login, an API key) go only to the first URL's scheme, host
    // and port; once a redirect leaves them they stay off, even when a later hop comes back
    let mut current = url.to_string();
    let mut send = true;
    let mut hops = 0;
    let mut resp = loop {
        send = send && same_origin(&current, url);
        let mut req = agent.get(&current);
        if send {
            for (name, value) in headers {
                req = req.header(name, value);
            }
        }
        let resp = req.call().map_err(err)?;
        if !matches!(resp.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
            break resp;
        }
        hops += 1;
        if hops > MAX_REDIRECTS {
            return Err(std::io::Error::other(format!(
                "more than {MAX_REDIRECTS} redirects from {}",
                url_host(url).unwrap_or("the URL")
            )));
        }
        let location = resp
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| {
                std::io::Error::other(format!("a redirect ({}) without a Location", resp.status()))
            })?;
        current = next_hop(&current, location)?;
    };
    let declared = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok());
    check_length(declared, max)?;
    resp.body_mut()
        .with_config()
        .limit(max)
        .read_to_vec()
        .map_err(|e| match e {
            ureq::Error::BodyExceedsLimit(_) => check_length(Some(max + 1), max).unwrap_err(),
            other => err(other),
        })
}

/// The address a redirect of `current` leads to. From https to http is refused: everybody on the way could read the picture
/// and put another in its place, and the address the user gave says that nobody can (auditer e9c69137).
#[cfg_attr(not(feature = "http"), allow(dead_code))]
fn next_hop(current: &str, location: &str) -> std::io::Result<String> {
    let next = resolve(current, location);
    if origin(current).0 == "https" && origin(&next).0 != "https" {
        return Err(std::io::Error::other(
            "the server sends this https address on to one without encryption: not followed",
        ));
    }
    Ok(next)
}

/// Redirects blik follows for one picture, as ureq did before T-374.
#[cfg(feature = "http")]
const MAX_REDIRECTS: u32 = 5;

/// A URL's scheme and authority (host and port, any login dropped), lower case: the origin a
/// header was given for.
#[cfg_attr(not(feature = "http"), allow(dead_code))]
fn origin(url: &str) -> (String, String) {
    let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
    let authority = authority_of(rest);
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    (scheme.to_ascii_lowercase(), host.to_ascii_lowercase())
}

/// The servers of the addresses in `word`, wherever they stand: mpv's lists hold several in one word, with a `\` before
/// a separator, and other names before an address (`lavf://http://...`). Whatever the scheme (auditer 303f5b8c): mpv asks
/// `dav://` and others over http too, with the same login, and which ones depends on its build.
fn servers_in(word: &str) -> Vec<(String, String)> {
    let word = word.replace('\\', "").to_ascii_lowercase();
    let parts: Vec<&str> = word.split("://").collect();
    let server = |two: &[&str]| {
        let other = |c: char| !(c.is_ascii_alphanumeric() || "+.-".contains(c));
        let scheme = two[0].rsplit(other).next().unwrap_or_default();
        let here = ["file", "memory"].contains(&scheme);
        // only hands on the address right behind it; `lavf://http:host` has none, and asks that host
        let hands_on = ["lavf", "ffmpeg"].contains(&scheme) && ["http", "https"].contains(&two[1]);
        (!here && !hands_on).then(|| origin(&format!("{scheme}://{}", two[1])))
    };
    parts.windows(2).filter_map(server).collect()
}

/// Whether an address stands anywhere in `word`.
pub fn names_address(word: &str) -> bool {
    !servers_in(word).is_empty()
}

/// The authority of `rest` (a URL after its `://`), ended at the first `/`, `?` or `#` as RFC 3986
/// and the HTTP client end it (T-469, auditer 91e4f53a5a9a1005). Ended at `/` only, a redirect to
/// `http://evil.example?x@trusted:9997/` read as host `trusted:9997` while the request went to
/// `evil.example`, and the header fields went with it.
fn authority_of(rest: &str) -> &str {
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

#[cfg_attr(not(feature = "http"), allow(dead_code))]
fn same_origin(a: &str, b: &str) -> bool {
    origin(a) == origin(b)
}

/// A redirect's `Location` against the URL that answered it: absolute, scheme-relative
/// (`//host/path`), absolute-path (`/path`) or relative to the answering URL's folder; a query or
/// fragment of the base never carries over.
#[cfg_attr(not(feature = "http"), allow(dead_code))]
fn resolve(base: &str, location: &str) -> String {
    let location = location.trim();
    if is_url(location) {
        return location.to_string();
    }
    let (scheme, rest) = base.split_once("://").unwrap_or(("http", base));
    if let Some(net) = location.strip_prefix("//") {
        return format!("{scheme}://{net}");
    }
    let authority = authority_of(rest);
    // the path after the authority; none when a query or fragment follows it directly
    let path = rest
        .strip_prefix(authority)
        .and_then(|r| r.strip_prefix('/'))
        .unwrap_or("");
    if location.starts_with('/') {
        return format!("{scheme}://{authority}{location}");
    }
    // the answering URL's folder, without its leading `/`; empty at the server's root
    let path = path.split(['?', '#']).next().unwrap_or("");
    match path.rsplit_once('/') {
        Some((folder, _)) => format!("{scheme}://{authority}/{folder}/{location}"),
        None => format!("{scheme}://{authority}/{location}"),
    }
}

#[cfg(not(feature = "http"))]
fn http_get(_url: &str, _headers: &[(String, String)], _max: u64) -> std::io::Result<Vec<u8>> {
    Err(std::io::Error::other(NOTE_NO_HTTP))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch folder of this test's own in the temp folder (never the owner's files).
    fn preread_dir(name: &str) -> PathBuf {
        let d = crate::testutil::temp_root().join(format!("preread-{name}"));
        drop(std::fs::remove_dir_all(&d));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_early_read_is_taken_by_the_same_file_under_another_spelling() {
        let d = preread_dir("same");
        let f = d.join("x.jpg");
        std::fs::write(&f, b"early bytes").unwrap();
        let slot = PreReadSlot::new();
        assert_eq!(slot.state(), PreReadState::Off);
        slot.start(&f);
        assert_eq!(slot.state(), PreReadState::Started);
        // the same file through a `.` part
        let other_spelling = d.join(".").join("x.jpg");
        let got = slot.take_for(&other_spelling).expect("taken");
        assert_eq!(got.unwrap(), b"early bytes");
        assert_eq!(slot.state(), PreReadState::Taken);
        // consulted once: a second read of the file reads it itself
        assert!(slot.take_for(&f).is_none());
        drop(std::fs::remove_dir_all(&d));
    }

    #[test]
    fn a_relative_name_matches_its_absolute_one() {
        assert_eq!(
            compare_name(Path::new("./a/b.jpg")),
            compare_name(Path::new("a/b.jpg"))
        );
        assert_eq!(
            compare_name(Path::new("a/b.jpg")),
            std::env::current_dir().unwrap().join("a/b.jpg")
        );
        assert_ne!(
            compare_name(Path::new("a/b.jpg")),
            compare_name(Path::new("a/c.jpg"))
        );
    }

    #[test]
    fn another_file_read_first_drops_the_early_read() {
        let d = preread_dir("other");
        let (shown, next) = (d.join("a.jpg"), d.join("b.jpg"));
        std::fs::write(&shown, b"a").unwrap();
        std::fs::write(&next, b"b").unwrap();
        let slot = PreReadSlot::new();
        slot.start(&shown);
        assert!(slot.take_for(&next).is_none());
        assert_eq!(slot.state(), PreReadState::Unused);
        // dropped: the shown file's own read later reads it itself
        assert!(slot.take_for(&shown).is_none());
        drop(std::fs::remove_dir_all(&d));
    }

    #[test]
    fn a_missing_file_gives_the_reads_own_error() {
        let d = preread_dir("missing");
        let gone = d.join("gone.jpg");
        let slot = PreReadSlot::new();
        slot.start(&gone);
        let got = slot.take_for(&gone).expect("taken");
        let want = std::fs::read(&gone).unwrap_err();
        assert_eq!(got.unwrap_err().kind(), want.kind());
        drop(std::fs::remove_dir_all(&d));
    }

    fn no_headers() -> ServerFields {
        ServerFields::default()
    }

    /// T-313: a URL picture says "fetching" from its host until its bytes are in, then "decoding"; a
    /// file only ever says "decoding"; a password in the URL never reaches the screen.
    #[test]
    fn the_waiting_line_says_fetching_until_a_urls_bytes_are_in() {
        let url = Source::from_arg(
            "https://upload.wikimedia.org/wikipedia/commons/a/a1/x.jpg?w=1",
            &no_headers(),
        );
        assert_eq!(url.host(), Some("upload.wikimedia.org"));
        assert_eq!(
            url.waiting_line(false, "1 of 3"),
            "fetching 1 of 3 from upload.wikimedia.org ..."
        );
        assert_eq!(url.waiting_line(true, "1 of 3"), "decoding 1 of 3 ...");
        let file = Source::from_arg("/pics/a.jpg", &no_headers());
        assert_eq!(file.host(), None);
        assert_eq!(file.waiting_line(false, "2 of 3"), "decoding 2 of 3 ...");
        let secret = Source::from_arg("http://me:pw@127.0.0.1:9997/blob/ab", &no_headers());
        assert_eq!(secret.host(), Some("127.0.0.1:9997"));
        assert!(!secret.waiting_line(false, "1 of 1").contains("pw"));
    }

    /// T-375: a password holding `?` or `#` never reaches the waiting line, and an `@` in the path is
    /// not taken for the end of a login.
    #[test]
    fn a_password_with_query_or_fragment_marks_stays_off_the_screen() {
        // T-469: the request's authority ends at that `?` or `#` (RFC 3986), so neither reading
        // names the host: the line says fetching, with no host and no part of the login
        for url in [
            "https://me:p?ss@example.org/a.jpg",
            "https://me:p#ss@example.org/a.jpg",
            "https://me:p?s#s@example.org:8443/a.jpg?w=1#top",
        ] {
            let s = Source::from_arg(url, &no_headers());
            assert_eq!(s.host(), None, "{url}");
            let line = s.waiting_line(false, "1 of 1");
            assert_eq!(line, "fetching 1 of 1 ...", "{url}");
        }
        let s = Source::from_arg("https://example.org/u/@name/a.jpg?x=@y", &no_headers());
        assert_eq!(s.host(), Some("example.org"));
        let s = Source::from_arg("https://example.org?q=1", &no_headers());
        assert_eq!(s.host(), Some("example.org"));
    }

    /// T-374: a redirect's Location in its four forms.
    #[test]
    fn a_redirect_location_resolves_against_the_answering_url() {
        let base = "http://127.0.0.1:9997/blob/ab?fit=1#x";
        assert_eq!(
            resolve(base, "https://cdn.example.org/a.jpg"),
            "https://cdn.example.org/a.jpg"
        );
        assert_eq!(
            resolve(base, "//cdn.example.org/a.jpg"),
            "http://cdn.example.org/a.jpg"
        );
        assert_eq!(
            resolve(base, "/other/b.jpg"),
            "http://127.0.0.1:9997/other/b.jpg"
        );
        assert_eq!(resolve(base, "c.jpg"), "http://127.0.0.1:9997/blob/c.jpg");
        assert_eq!(resolve("http://h", "d.jpg"), "http://h/d.jpg");
        assert_eq!(resolve("http://h?q=1", "d.jpg"), "http://h/d.jpg");
        assert_eq!(
            resolve("http://h/a/b/c", "../d.jpg"),
            "http://h/a/b/../d.jpg"
        );
        assert!(same_origin("http://U:p@H:1/a", "http://h:1/b?c"));
        assert!(!same_origin("https://h/a", "http://h/a"));
        assert!(!same_origin("http://h:1/a", "http://h:2/a"));
        // a base with a query and no path: the query is no folder
        assert_eq!(resolve("http://h?q/a/b", "d.jpg"), "http://h/d.jpg");
    }

    #[test]
    fn a_redirect_never_leaves_https() {
        for (from, to, ok) in [
            ("https://h/a", "http://h/a", false),
            ("HTTPS://h/a", "HTTP://other/a", false),
            ("https://h/a", "//other/b", true),
            ("https://h/a", "/b", true),
            ("https://h/a", "HTTPS://other/b", true),
            ("http://h/a", "https://h/a", true),
            ("http://h/a", "http://192.168.1.2/a", true),
        ] {
            assert_eq!(next_hop(from, to).is_ok(), ok, "{from} to {to}");
        }
    }

    /// T-469 (auditer 91e4f53a5a9a1005): the authority ends at the first `/`, `?` or `#`, where the
    /// request blik sends ends it. Cut at `/` only, a redirect to `evil.example?x@trusted:9997/`
    /// read as the first URL's origin, and the header fields went to `evil.example`.
    #[test]
    fn a_redirect_past_a_query_at_sign_is_another_origin() {
        let first = "http://trusted:9997/a.jpg";
        for evil in [
            "http://evil.example?x@trusted:9997/",
            "http://evil.example#x@trusted:9997/",
            "http://evil.example?x@trusted:9997",
        ] {
            assert_eq!(origin(evil).1, "evil.example", "{evil}");
            assert!(!same_origin(first, evil), "{evil}");
            let s = Source::from_arg(evil, &no_headers());
            assert_eq!(s.host(), None, "{evil}: never the trusted host");
        }
        assert!(same_origin(first, "http://trusted:9997?x@evil.example/"));
    }

    /// T-374: the `--http-header-fields` reach the first URL's server and a redirect to the same
    /// server, never a redirect to another host and port.
    #[cfg(feature = "http")]
    #[test]
    fn the_header_fields_stay_with_the_first_urls_host() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;
        use std::sync::mpsc;
        // One request a connection: whether the key came, then the reply `answer` gives for the path.
        fn serve(
            listener: TcpListener,
            n: usize,
            seen: mpsc::Sender<(String, bool)>,
            answer: impl Fn(&str) -> String + Send + 'static,
        ) -> std::thread::JoinHandle<()> {
            std::thread::spawn(move || {
                for conn in listener.incoming().take(n) {
                    let mut conn = conn.unwrap();
                    let mut reader = BufReader::new(conn.try_clone().unwrap());
                    let (mut path, mut key) = (String::new(), false);
                    loop {
                        let mut line = String::new();
                        reader.read_line(&mut line).unwrap();
                        if path.is_empty() {
                            path = line.split(' ').nth(1).unwrap_or("").to_string();
                        }
                        key |= line.to_ascii_lowercase().starts_with("x-api-key: s3cret");
                        if line == "\r\n" || line.is_empty() {
                            break;
                        }
                    }
                    conn.write_all(answer(&path).as_bytes()).unwrap();
                    seen.send((path, key)).unwrap();
                }
            })
        }
        let ok = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_string();
        let other = TcpListener::bind("127.0.0.1:0").unwrap();
        let other_port = other.local_addr().unwrap().port();
        let first = TcpListener::bind("127.0.0.1:0").unwrap();
        let first_port = first.local_addr().unwrap().port();
        let (to_first, from_first) = mpsc::channel();
        let (to_other, from_other) = mpsc::channel();
        let ok2 = ok.clone();
        // /away goes to the other server, /here to the same one, /pic is the picture
        let a = serve(first, 3, to_first, move |path| match path {
            "/away" => format!(
                "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{other_port}/pic\r\n\
                 Content-Length: 0\r\nConnection: close\r\n\r\n"
            ),
            "/here" => "HTTP/1.1 307 Temporary Redirect\r\nLocation: /pic\r\nContent-Length: 0\r\n\
                        Connection: close\r\n\r\n"
                .to_string(),
            _ => ok2.clone(),
        });
        let b = serve(other, 1, to_other, move |_| ok.clone());
        let key = ServerFields::new(parse_header_fields("X-Api-Key: s3cret").unwrap());
        let away = Source::from_arg(&format!("http://127.0.0.1:{first_port}/away"), &key);
        assert_eq!(away.read_bytes().unwrap(), b"ok".to_vec());
        assert_eq!(from_first.recv().unwrap(), ("/away".into(), true));
        assert_eq!(
            from_other.recv().unwrap(),
            ("/pic".into(), false),
            "the key went to another host"
        );
        let here = Source::from_arg(&format!("http://127.0.0.1:{first_port}/here"), &key);
        assert_eq!(here.read_bytes().unwrap(), b"ok".to_vec());
        assert_eq!(from_first.recv().unwrap(), ("/here".into(), true));
        assert_eq!(
            from_first.recv().unwrap(),
            ("/pic".into(), true),
            "a redirect on the same host keeps it"
        );
        a.join().unwrap();
        b.join().unwrap();
    }

    #[test]
    fn urls_are_told_from_paths() {
        assert!(is_url("http://127.0.0.1:9997/blob/ab"));
        assert!(is_url("HTTPS://example.org/a.jpg"));
        assert!(!is_url("/home/user/http://x.jpg"));
        assert!(!is_url("httpd.jpg"));
        assert!(!is_url("ftp://h/a.jpg"));
        assert!(!is_url(""));
        assert!(matches!(
            Source::from_arg("http://h/a.jpg", &no_headers()),
            Source::Url { .. }
        ));
        assert!(matches!(
            Source::from_arg("a.jpg", &no_headers()),
            Source::File(_)
        ));
    }

    #[test]
    fn url_sources_label_and_hint_but_have_no_path() {
        let s = Source::from_arg("http://h:1/blob/abc123?fit=1920", &no_headers());
        assert_eq!(s.label(), "abc123");
        assert_eq!(s.ext(), None);
        assert!(s.path().is_none());
        assert_eq!(s.location(), "http://h:1/blob/abc123?...");
        let s = Source::from_arg("http://h/p/Photo.JPG#x", &no_headers());
        assert_eq!(s.label(), "Photo.JPG");
        assert_eq!(s.ext().as_deref(), Some("jpg"));
        assert_eq!(
            Source::from_arg("http://host.example/", &no_headers()).label(),
            "host.example"
        );
    }

    /// T-520: the label (the window's title) never holds a part of a URL's login.
    #[test]
    fn a_urls_label_never_shows_its_login() {
        for (url, want) in [
            ("https://me:secret@example.org", "example.org"),
            ("https://me:secret@example.org:8443/", "example.org:8443"),
            ("https://me:se@cret@example.org/?w=1", "example.org"),
            ("https://me:secret@example.org/a/b.jpg?w=1#x", "b.jpg"),
            ("https://me:se?cret@example.org/a.jpg", NAMELESS_URL),
            ("https://me:se#cret@example.org", NAMELESS_URL),
            ("https://me:se/cret@example.org", NAMELESS_URL),
            ("https://me:se/cret@example.org/a.jpg", NAMELESS_URL),
            ("https://example.org/u/@name", "@name"),
        ] {
            let s = Source::from_arg(url, &no_headers());
            assert_eq!(s.label(), want, "{url}");
        }
    }

    /// auditer 2b78bc36: the info panel and the log show a URL without its login; a program that asks
    /// gets it as it was given.
    #[test]
    fn a_urls_location_never_shows_its_login() {
        for (url, want) in [
            (
                "https://me:secret@example.org/a/b.jpg?w=1#x",
                "https://example.org/a/b.jpg?...",
            ),
            (
                "https://example.org?token=secret",
                "https://example.org?...",
            ),
            ("http://me@example.org:8443", "http://example.org:8443"),
            (
                "https://example.org/u/@name/a.jpg",
                "https://example.org/u/@name/a.jpg",
            ),
            ("https://me:se/cret@example.org/a.jpg", NAMELESS_URL),
            ("https://me:se?cret@example.org/a.jpg", NAMELESS_URL),
        ] {
            let s = Source::from_arg(url, &no_headers());
            assert_eq!(s.location(), want, "{url}");
            assert_eq!(s.address(), url);
        }
    }

    /// D-528: a tile names what it plays, and that was the login where an address has nothing behind its host.
    #[test]
    fn an_entry_of_a_list_is_named_without_login_and_key() {
        for (entry, want) in [
            ("https://me:secret@example.org/", "example.org"),
            (
                "https://me:secret@example.org/v/a.mp4?token=secret",
                "a.mp4",
            ),
            ("HTTPS://me:se/cret@example.org/a.mp4", NAMELESS_URL),
            ("/v/a?b.mp4", "a?b.mp4"),
            ("b.mkv", "b.mkv"),
            ("/", "/"),
        ] {
            assert_eq!(entry_name(entry.as_ref()), want, "{entry}");
        }
    }

    #[cfg(feature = "http")]
    #[test]
    fn a_failed_request_never_quotes_a_login() {
        let s = Source::from_arg("http://me:secret@", &no_headers());
        let said = s.read_bytes().unwrap_err().to_string();
        assert!(!said.contains("secret"), "{said}");
    }

    #[test]
    fn header_fields_parse_mpv_style_and_refuse_typos() {
        assert_eq!(
            parse_header_fields("Authorization: Bearer abc"),
            Ok(vec![("Authorization".into(), "Bearer abc".into())])
        );
        assert_eq!(
            parse_header_fields("A: 1, B:2 ,"),
            Ok(vec![("A".into(), "1".into()), ("B".into(), "2".into())])
        );
        assert_eq!(parse_header_fields(""), Ok(vec![]));
        assert!(parse_header_fields("Authorization Bearer abc").is_err());
        assert!(parse_header_fields(": x").is_err());
        assert!(parse_header_fields("Bad Name: x").is_err());
        assert!(
            parse_header_fields("A: x\r\nB: y").is_err(),
            "a second header in the first"
        );
        // auditer 03f43a7d: the refusal quoted the token
        let e = parse_header_fields("A: 1, Bearer s3cret").unwrap_err();
        assert!(e.contains("field 2") && !e.contains("s3cret"), "{e}");
        // a comma in a value goes through mpv's form and back
        let fields = vec![("A".into(), "b, c".into()), ("D".into(), "e".into())];
        let word = ServerFields::new(fields.clone()).as_word();
        assert_eq!(word, "A: b\\, c,D: e");
        assert_eq!(parse_header_fields(&word), Ok(fields));
    }

    /// auditer 5f309c7b, 8be3eeb6, 9cda6682: a list's addresses on other servers got the login too.
    #[test]
    fn header_fields_go_to_the_server_of_the_first_address() {
        let fields = ServerFields::new(vec![("X-Key".into(), "s3cret".into())]);
        assert_eq!(fields.server(), None);
        let got = |url| match Source::from_arg(url, &fields.clone()) {
            Source::Url { headers, .. } => !headers.is_empty(),
            _ => panic!("an address"),
        };
        assert!(got("http://me:pw@Home:9/a.jpg"));
        assert_eq!(fields.server(), Some("home:9"));
        assert!(got("http://home:9/b.jpg"));
        for other in [
            "http://evil:9/",
            "http://home:8/",
            "https://home:9/",
            "http://evil?x@home:9/",
        ] {
            assert!(!got(other), "{other}");
        }
        assert!(!ServerFields::default().go_to("http://home:9/"));
        assert_eq!(
            format!("{fields:?}"),
            "[\"X-Key\"]",
            "no value in a debug line"
        );
    }

    /// auditer bb4bf35c (D-474): who writes a list does not choose the server that gets the login.
    #[test]
    fn a_list_gets_header_fields_only_when_it_names_one_server() {
        let new = || ServerFields::new(vec![("X-Key".into(), "s3cret".into())]);
        let two = ["/v/a.mp4", "http://evil/a", "http://mine/b"];
        let (got, why) = new().for_list(two.into_iter());
        assert!(got.is_empty() && why.unwrap().contains("2 servers"));
        let (got, why) = new().for_list(["http://mine/a", "b.jpg", "http://MINE/b"].into_iter());
        assert!(got.go_to("http://mine/c") && why.is_none());
        // an address that was typed decides for the lists after it
        let typed = new();
        assert!(typed.go_to("http://mine/a"));
        let (got, why) = typed.for_list(two.into_iter());
        assert!(!got.go_to("http://evil/a") && got.go_to("http://mine/b") && why.is_none());
        assert_eq!(ServerFields::default().for_list(two.into_iter()).1, None);
    }

    /// auditer 5bc5cb70, a85de42d (T-578): new fields for the files after them went to the server of those before.
    #[test]
    fn a_queue_keeps_each_login_with_its_server() {
        let key = |v: &str| ServerFields::new(vec![("X-Key".into(), v.into())]);
        let mut q = Logins::new(key("one"));
        let one = q.given();
        assert!(q.queue(Some("http://a/1"), &one, true) && !q.queue(None, &one, false));
        assert!(q.mixed(), "a file of this computer is played without one");
        assert!(
            q.queue(Some("http://a/1"), &one, true) && !q.mixed(),
            "one server"
        );
        q.give(key("two"));
        // the rest of the first list comes after the change
        assert!(q.queue(Some("http://a/3"), &one, false));
        let two = q.given();
        assert!(q.queue(Some("http://b/4"), &two, false));
        assert_eq!(q.of("http://a/1").as_word(), "X-Key: one");
        assert_eq!(q.of("http://b/4").as_word(), "X-Key: two");
        assert!(q.of("http://c/").is_empty(), "nobody queued it");
        assert!(q.mixed());
        // an address of another server between them is asked without
        assert!(!q.queue(Some("http://c/5"), &two, false));
        // the same server with another login, and with none
        q.give(ServerFields::default());
        assert!(!q.queue(Some("http://b/7"), &q.given(), false));
        assert_eq!(q.of("http://b/4").as_word(), "X-Key: two");
        assert!(q.of("http://b/7").is_empty());
        assert!(q.of("http://b/named-by-a-list").is_empty());
        assert!(q.queue(Some("http://b/6"), &two, true) && !q.mixed());
        assert!(
            q.of("http://a/1").is_empty(),
            "a new list forgets the old one"
        );
    }

    /// auditer fe733c43, a48132d4 (T-585): an address inside a word was not seen, and which login the player holds was asked
    /// of its queue.
    #[test]
    fn a_held_login_keeps_out_every_address_of_another_server() {
        let key = ServerFields::new(vec![("X-Key".into(), "v".into())]);
        assert!(
            key.kept_from("http://a/x.srt"),
            "nobody has chosen its server"
        );
        assert!(!key.kept_from("/v/x.srt") && !ServerFields::default().kept_from("http://b/"));
        assert!(key.go_to("http://a/1.mp4"));
        for own in [
            "http://a/x.srt",
            "/v/a.srt:http\\://A/x.srt",
            "[\"http://a/x\"]",
            "lavf://http://a/x",
            "/v/a.srt",
            "file:///v/a.srt",
            "memory://WEBVTT",
        ] {
            assert!(!key.kept_from(own), "{own}");
        }
        for other in [
            "http://b/x.srt",
            "https://a/x.srt",
            "/v/a.srt:http://b/x.srt",
            "/v/a.srt:http\\://b/x.srt",
            "http://a/x.srt:HTTP://b/x.srt",
            "[\"/v/a.srt\",\"http://b/x\"]",
            "lavf://http://b/x",
            "http://a@b/x.srt",
            // auditer 303f5b8c: not http by name, and asked over http
            "dav://b/x",
            "/v/a.srt:webdavs\\://b/x.srt",
            "dav://a/x",
            "ftp://b/x",
            "lavf://http:b/x",
            "lavf://dav://b/x",
            "file:///v/a.srt:dav://b/x",
            "xhttp://a/x",
        ] {
            assert!(key.kept_from(other) && names_address(other), "{other}");
        }
    }

    #[test]
    fn display_duration_takes_seconds_or_inf() {
        assert_eq!(parse_display_duration("5"), Ok(Some(5.0)));
        assert_eq!(parse_display_duration("0.5"), Ok(Some(0.5)));
        assert_eq!(parse_display_duration("inf"), Ok(None));
        for bad in ["0", "-1", "nan", "infinity", "", "5s"] {
            assert!(parse_display_duration(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_cap_refuses_a_declared_length_over_it() {
        let max = HTTP_MAX_MB_DEFAULT * 1024 * 1024;
        assert!(check_length(None, max).is_ok());
        assert!(check_length(Some(max), max).is_ok());
        let e = check_length(Some(max + 1), max).unwrap_err().to_string();
        assert!(e.contains("201 MB, more than the 200 MB cap"), "{e}");
    }

    #[cfg(feature = "http")]
    #[test]
    fn https_reaches_tls_instead_of_a_refusal() {
        // Port 1 on loopback refuses the connection: the error is the connection's, not a note.
        let s = Source::from_arg("https://127.0.0.1:1/a.jpg", &no_headers());
        let e = s.read_bytes().unwrap_err().to_string();
        assert!(
            !e.contains("not compiled in") && !e.contains("[plugins]"),
            "{e}"
        );
    }

    #[cfg(feature = "http")]
    #[test]
    fn a_loopback_server_is_read_with_the_headers_and_capped() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;
        // A one-shot server per request: answers "ok" bytes if the Authorization header came, else 401;
        // the third request declares a body over the cap.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            for (n, conn) in listener.incoming().take(3).enumerate() {
                let mut conn = conn.unwrap();
                let mut auth = false;
                let mut reader = BufReader::new(conn.try_clone().unwrap());
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line
                        .to_ascii_lowercase()
                        .starts_with("authorization: bearer t0k")
                    {
                        auth = true;
                    }
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                }
                let reply = match (n, auth) {
                    (2, _) => format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        HTTP_MAX_MB_DEFAULT * 1024 * 1024 + 1
                    ),
                    (_, true) => {
                        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
                            .to_string()
                    }
                    (_, false) => {
                        "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            .to_string()
                    }
                };
                conn.write_all(reply.as_bytes()).unwrap();
            }
        });
        let url = format!("http://127.0.0.1:{port}/blob/ab");
        let auth = ServerFields::new(parse_header_fields("Authorization: Bearer t0k").unwrap());
        assert_eq!(
            Source::from_arg(&url, &auth).read_bytes().unwrap(),
            b"ok".to_vec()
        );
        let e = Source::from_arg(&url, &no_headers())
            .read_bytes()
            .unwrap_err()
            .to_string();
        assert!(e.contains("401"), "{e}");
        let e = Source::from_arg(&url, &auth)
            .read_bytes()
            .unwrap_err()
            .to_string();
        assert!(e.contains("more than the 200 MB cap"), "{e}");
        server.join().unwrap();
    }
}
