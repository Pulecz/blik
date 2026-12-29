//! The IPC socket's plumbing (T-063, D-132, DESIGN 15): bind, one listener thread, a reader and a
//! writer thread per client. Lines come in over a channel and wake the window; the window thread parses
//! and runs them (`blik_core::ipc` is the protocol) and hands replies and events back to the writers.
//! Nothing here touches the window's state.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use blik_core::clip_screens::Match;
use blik_core::ipc::{self as proto, IpcCommand, LoadMode, Prop, SetProp};
use blik_core::source::ServerFields;
use blik_core::{KeyChord, Source};
use eframe::egui;
use serde_json::{json, Value};

#[cfg(feature = "video")]
use crate::video;
use crate::App;

/// T-188: whether `seeking` went true and back to false unseen between two polls: the video
/// started a seek since the last poll (`starts` past `seen`) while both reads said false.
fn seek_missed(seen: Option<u64>, starts: u64, last: Option<&Value>, now: &Value) -> bool {
    let off = Value::Bool(false);
    seen.is_some_and(|s| starts > s) && last == Some(&off) && *now == off
}

/// What a client thread hands the window.
pub enum Incoming {
    Line { client: u64, line: String },
    Closed { client: u64 },
}

impl Incoming {
    fn client(&self) -> u64 {
        match self {
            Incoming::Line { client, .. } | Incoming::Closed { client } => *client,
        }
    }
}

/// Each client's lines in their order (T-264, D-310). mpv answers a client's requests one after the
/// other; a request that waits for libmpv's answer off the window thread holds the client's later
/// lines (and its close) here until the answer is written, while other clients go on.
#[derive(Default)]
struct Turns {
    /// Clients with a request whose answer is not written yet.
    waiting: HashSet<u64>,
    /// Their later lines, in the order they came.
    held: VecDeque<Incoming>,
}

impl Turns {
    /// The next line to run: a held one whose client's answer came, else the next from `recv`
    /// (a waiting client's line is held instead).
    fn next(&mut self, mut recv: impl FnMut() -> Option<Incoming>) -> Option<Incoming> {
        if let Some(i) = self
            .held
            .iter()
            .position(|h| !self.waiting.contains(&h.client()))
        {
            return self.held.remove(i);
        }
        // here every held line is a waiting client's: a line of any other client runs now
        while let Some(incoming) = recv() {
            if !self.waiting.contains(&incoming.client()) {
                return Some(incoming);
            }
            self.held.push_back(incoming);
        }
        None
    }

    /// Only a libmpv answer (`Reply::Later`) holds a client's turn (T-383: no caller without `video`
    /// but the turn tests).
    #[cfg(any(feature = "video", test))]
    fn wait(&mut self, client: u64) {
        self.waiting.insert(client);
    }

    fn free(&mut self, client: u64) {
        self.waiting.remove(&client);
    }
}

/// A socket request's reply: now, or libmpv's answer when it comes (T-264).
enum Reply {
    Now(Result<Value, String>),
    #[cfg(feature = "video")]
    Later(Later),
}

/// A request a video's core answers on its calls thread (T-264, D-310), and how its answer becomes
/// the reply mpv would send.
#[cfg(feature = "video")]
struct Later {
    asker: video::Asker,
    ask: video::Ask,
    reply: Box<dyn FnOnce(video::Answer) -> Result<Value, String> + Send>,
}

#[cfg(feature = "video")]
impl Later {
    /// None once the core is closed (its calls thread gone).
    fn new(
        v: &video::Video,
        ask: video::Ask,
        reply: impl FnOnce(video::Answer) -> Result<Value, String> + Send + 'static,
    ) -> Option<Later> {
        Some(Later {
            asker: v.asker()?,
            ask,
            reply: Box::new(reply),
        })
    }

    /// The reply now, when the core is closed: mpv's "property unavailable".
    fn or_gone(later: Option<Later>) -> Reply {
        later.map_or_else(
            || Reply::Now(Err(proto::ERR_UNAVAILABLE.to_string())),
            Reply::Later,
        )
    }
}

/// libmpv's answer to a set or a command, as mpv's reply: its code (T-264).
#[cfg(feature = "video")]
pub(crate) fn answer_code(a: video::Answer) -> Result<Value, String> {
    match a {
        video::Answer::Code(r) if r < 0 => Err(video::error_text(r)),
        video::Answer::Code(_) => Ok(Value::Null),
        video::Answer::Refused(why) => Err(why),
        video::Answer::Value(_) | video::Answer::Text(_) => Err(proto::ERR_UNAVAILABLE.to_string()),
    }
}

/// libmpv's answer to a get, as mpv's reply: the value, or "property unavailable" (T-264).
#[cfg(feature = "video")]
fn answer_value(a: video::Answer) -> Result<Value, String> {
    match a {
        video::Answer::Value(Some(v)) => Ok(v),
        video::Answer::Text(Some(t)) => Ok(Value::String(t)),
        video::Answer::Refused(why) => Err(why),
        video::Answer::Value(None) | video::Answer::Text(None) | video::Answer::Code(_) => {
            Err(proto::ERR_UNAVAILABLE.to_string())
        }
    }
}

/// The bound socket and its clients.
pub struct Server {
    path: PathBuf,
    /// (device, inode) of the socket file blik bound: on exit it is removed only if it is still that
    /// file (a later blik may have replaced it after this one was declared dead).
    ident: (u64, u64),
    rx: Receiver<Incoming>,
    clients: Arc<Mutex<HashMap<u64, Sender<String>>>>,
    /// Each writer thread says here when it has written everything and ended (shutdown waits on it).
    done_rx: Receiver<u64>,
}

/// A line longer than this ends the connection (mpv has no limit; a sane controller sends < 1 KB).
const MAX_LINE: usize = 1 << 20;

/// Bind the socket at `path`, owner-only by the umask (never a chmod). An existing path: a socket that
/// answers is another program's (refused), a dead socket is replaced, anything else is refused.
///
/// The umask is 077, so the socket is 0700 (the x bit means nothing on a socket: only the owner can
/// connect). Not 177 for 0600: the umask is process-wide, and a directory another thread made in that
/// moment would come out 0600 and unusable (the unit tests hit exactly that).
pub fn bind(path: &Path) -> Result<UnixListener, String> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_socket() => {
            if UnixStream::connect(path).is_ok() {
                return Err(format!(
                    "--input-ipc-server: {} is in use (a running program answers on it)",
                    path.display()
                ));
            }
            std::fs::remove_file(path).map_err(|e| {
                format!(
                    "--input-ipc-server: cannot replace the dead socket {}: {e}",
                    path.display()
                )
            })?;
        }
        Ok(_) => {
            return Err(format!(
                "--input-ipc-server: {} exists and is not a socket - not replaced",
                path.display()
            ))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("--input-ipc-server: {}: {e}", path.display())),
    }
    // The umask is process-wide: two binds in two threads (the unit tests run in parallel) could
    // interleave, one saving the other's 077 as "old" while the other restores 022 first, and bind
    // under 022 (0755; makepkg's check() hit it, H-72). One lock serializes swap, bind and restore.
    static UMASK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _held = UMASK.lock().unwrap_or_else(|p| p.into_inner());
    // SAFETY: umask only swaps the process's file-creation mask, put back at once; with 077 a file or
    // folder another thread creates meanwhile is still its owner's to use.
    let old = unsafe { libc::umask(0o077) };
    let bound = UnixListener::bind(path);
    // SAFETY: as above; the mask the swap returned goes back
    unsafe { libc::umask(old) };
    bound.map_err(|e| format!("--input-ipc-server: cannot bind {}: {e}", path.display()))
}

impl Server {
    /// Start the listener thread. `wake` is called after every line or disconnect (the window's
    /// `request_repaint`, which runs `App::logic` even while the window is hidden).
    pub fn start(
        listener: UnixListener,
        path: PathBuf,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Server {
        let ident = std::fs::symlink_metadata(&path)
            .map(|m| (m.dev(), m.ino()))
            .unwrap_or((0, 0));
        let (tx, rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel::<u64>();
        let clients: Arc<Mutex<HashMap<u64, Sender<String>>>> = Arc::default();
        let wake = Arc::new(wake);
        let reg = Arc::clone(&clients);
        std::thread::Builder::new()
            .name("blik-ipc-listen".into())
            .spawn(move || {
                for (id, conn) in (1u64..).zip(listener.incoming()) {
                    let Ok(conn) = conn else { continue };
                    let Ok(write_half) = conn.try_clone() else {
                        continue;
                    };
                    let (line_tx, line_rx) = mpsc::channel::<String>();
                    reg.lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .insert(id, line_tx);
                    spawn_writer(write_half, line_rx, id, done_tx.clone());
                    spawn_reader(conn, id, tx.clone(), Arc::clone(&wake));
                }
            })
            .expect("spawn the IPC listener");
        Server {
            path,
            ident,
            rx,
            clients,
            done_rx,
        }
    }

    pub fn try_recv(&self) -> Option<Incoming> {
        self.rx.try_recv().ok()
    }

    /// Forget a client whose reader ended (`Incoming::Closed`): its writer ends after the replies
    /// already queued (T-408).
    pub fn forget(&self, client: u64) {
        self.lock().remove(&client);
    }

    /// Queue a line for one client (dropped if it has gone).
    pub fn send(&self, client: u64, line: String) {
        if let Some(tx) = self.lock().get(&client) {
            blik_core::besteffort::send(tx, line);
        }
    }

    /// The socket's path (`blik-tiles-order`, T-367; only the tiles window asks, T-383).
    #[cfg(feature = "video")]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Queue a line for every client.
    pub fn broadcast(&self, line: &str) {
        for tx in self.lock().values() {
            blik_core::besteffort::send(tx, line.to_string());
        }
    }

    /// Send `shutdown` to every client, let the writers drain (at most `wait`), and remove the socket
    /// file if it is still the one this blik bound.
    pub fn shutdown(&self, wait: Duration) {
        let mut told: std::collections::HashSet<u64> = {
            let mut clients = self.lock();
            let line = blik_core::ipc::event_shutdown();
            for tx in clients.values() {
                blik_core::besteffort::send(tx, line.clone());
            }
            // drops the senders: each writer ends after its queue
            clients.drain().map(|(id, _)| id).collect()
        };
        let deadline = Instant::now() + wait;
        // by their ids: the writers of clients that left before have said they are done too
        while !told.is_empty() {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.done_rx.recv_timeout(left) {
                Ok(id) => told.remove(&id),
                Err(_) => break,
            };
        }
        let ours =
            std::fs::symlink_metadata(&self.path).is_ok_and(|m| (m.dev(), m.ino()) == self.ident);
        if ours {
            blik_core::besteffort::remove_file(&self.path);
        }
    }

    /// Send `shutdown` to one client and end its writer (T-169: the helper that asked for a tile, its
    /// tile closed); the helper reads the line and exits, which ends its reader here.
    #[cfg(feature = "video")]
    /// The queue of one client's writer: libmpv's answer is written from the core's calls thread
    /// (T-264). None once the client has gone.
    #[cfg(feature = "video")]
    fn sender(&self, client: u64) -> Option<Sender<String>> {
        self.lock().get(&client).cloned()
    }

    /// Drop one client (a tile's own socket when its tile closes; T-383: only the tiles window).
    #[cfg(feature = "video")]
    pub fn close(&self, client: u64) {
        if let Some(tx) = self.lock().remove(&client) {
            blik_core::besteffort::send(&tx, blik_core::ipc::event_shutdown());
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u64, Sender<String>>> {
        self.clients.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// `id` goes to `done` when the client's last line is written, or cannot be.
fn spawn_writer(mut conn: UnixStream, rx: Receiver<String>, id: u64, done: Sender<u64>) {
    // A controller that stops reading must not hold the writer forever (its own lines only).
    if let Err(e) = conn.set_write_timeout(Some(Duration::from_secs(2))) {
        eprintln!("blik: ipc: no write timeout for a client: {e}");
    }
    let started = std::thread::Builder::new()
        .name("blik-ipc-write".into())
        .spawn(move || {
            for mut line in rx {
                line.push('\n');
                if conn.write_all(line.as_bytes()).is_err() {
                    break;
                }
            }
            #[expect(
                let_underscore_drop,
                reason = "a client that is gone cannot take the rest; its reader ends it"
            )]
            let _ = conn.flush();
            blik_core::besteffort::send(&done, id);
        });
    if let Err(e) = started {
        eprintln!("blik: ipc: cannot start a client's writer thread: {e}");
    }
}

/// The client's lines, then its close. The reader never drops the client's sender itself: a client
/// that wrote its line and closed its sending side (`echo ... | socat - SOCK`, mpv's own example)
/// still gets the reply, so the window drops the sender at `Incoming::Closed`, after the client's
/// earlier lines are answered (T-408).
fn spawn_reader(
    conn: UnixStream,
    id: u64,
    tx: Sender<Incoming>,
    wake: Arc<impl Fn() + Send + Sync + 'static>,
) {
    let started = std::thread::Builder::new()
        .name("blik-ipc-read".into())
        .spawn(move || {
            let mut reader = BufReader::new(conn);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                match (&mut reader)
                    .take(MAX_LINE as u64 + 1)
                    .read_until(b'\n', &mut buf)
                {
                    Ok(0) | Err(_) => break,
                    Ok(_) if buf.len() > MAX_LINE => break,
                    Ok(_) => {
                        let line = String::from_utf8_lossy(&buf).trim().to_string();
                        if line.is_empty() {
                            continue;
                        }
                        if tx.send(Incoming::Line { client: id, line }).is_err() {
                            break;
                        }
                        wake();
                    }
                }
            }
            blik_core::besteffort::send(&tx, Incoming::Closed { client: id });
            wake();
        });
    if let Err(e) = started {
        eprintln!("blik: ipc: cannot start a client's reader thread: {e}");
    }
}

/// One `observe_property`: whose, its id, and the value last sent (None = not sent yet).
struct Observer {
    client: u64,
    id: i64,
    prop: Prop,
    last: Option<Value>,
    /// For `seeking` (T-188): the video's seek starts already reported (None = not read yet).
    seeks: Option<u64>,
}

/// What the window keeps for its controllers.
pub struct IpcState {
    pub server: Server,
    observers: Vec<Observer>,
    /// `keybind`: a chord's command string while bound (it wins over blik's own key).
    binds: HashMap<KeyChord, String>,
    /// `--http-header-fields`: what a URL from `loadlist` / `loadfile` carries.
    headers: ServerFields,
    /// Each client's lines in order while one waits for libmpv's answer (T-264).
    turns: Turns,
    /// The clients whose answer was written, from the cores' calls threads.
    answered: (Sender<u64>, Receiver<u64>),
}

impl IpcState {
    pub fn new(server: Server, headers: ServerFields) -> IpcState {
        IpcState {
            server,
            observers: Vec::new(),
            binds: HashMap::new(),
            headers,
            turns: Turns::default(),
            answered: mpsc::channel(),
        }
    }

    /// The next line to run, in each client's order (T-264).
    fn next(&mut self) -> Option<Incoming> {
        while let Ok(client) = self.answered.1.try_recv() {
            self.turns.free(client);
        }
        let server = &self.server;
        self.turns.next(|| server.try_recv())
    }

    /// Send `reply` for request `id`: now, or from the core's calls thread when libmpv answers, the
    /// client's later lines held until then (T-264, D-310).
    // `ctx` wakes the window for a libmpv answer, which only a `video` build has (T-383)
    #[cfg_attr(not(feature = "video"), allow(unused_variables))]
    fn reply(&mut self, client: u64, id: i64, reply: Reply, ctx: &egui::Context) {
        match reply {
            Reply::Now(r) => self.server.send(client, proto::reply(id, r)),
            #[cfg(feature = "video")]
            Reply::Later(later) => {
                self.turns.wait(client);
                let out = self.server.sender(client);
                let answered = self.answered.0.clone();
                let ctx = ctx.clone();
                let Later { asker, ask, reply } = later;
                asker.ask(
                    ask,
                    video::Answering::new(move |a| {
                        // the reply first, then the window hears the client is free: its next line's
                        // reply always follows this one
                        if let Some(out) = out {
                            blik_core::besteffort::send(&out, proto::reply(id, reply(a)));
                        }
                        blik_core::besteffort::send(&answered, client);
                        ctx.request_repaint();
                    }),
                );
            }
        }
    }

    /// A controller bound `chord` on this socket (`keybind`; `ignore` too, which uses the key up);
    /// asked by a view tile's keys (T-254), so only in a `video` build (T-383).
    #[cfg(feature = "video")]
    pub(crate) fn bound(&self, chord: &KeyChord) -> bool {
        self.binds.contains_key(chord)
    }
}

/// Whom a request is for (T-169, D-227): the window's socket, or a video tile's own (its number).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    Window,
    #[cfg(feature = "video")]
    Tile(usize),
}

/// At most this many lines per frame per socket; the rest wait one repaint (a flood cannot freeze the
/// window).
const LINES_PER_FRAME: usize = 256;

impl App {
    /// The socket state of `target`: the window's, or a tile's own (T-169).
    pub(crate) fn ipc_at(&self, target: Target) -> Option<&IpcState> {
        match target {
            Target::Window => self.ipc.as_ref(),
            #[cfg(feature = "video")]
            Target::Tile(n) => self.tile_ipc(n),
        }
    }

    fn ipc_at_mut(&mut self, target: Target) -> Option<&mut IpcState> {
        match target {
            Target::Window => self.ipc.as_mut(),
            #[cfg(feature = "video")]
            Target::Tile(n) => self.tile_ipc_mut(n),
        }
    }

    /// Run what the controllers sent, reply to each, then send the property changes (`App::logic`):
    /// the window's socket first, then each tile's own whose core is up (T-169; a tile's lines wait in
    /// its socket until its core starts, in the frame after `blik-tile-open`).
    pub(crate) fn ipc_logic(&mut self, ctx: &egui::Context) {
        let window_full = self.ipc_drain(Target::Window, ctx);
        #[cfg(feature = "video")]
        let tiles_full = {
            let mut full = false;
            for n in self.tiles_sockets_up() {
                full |= self.ipc_drain(Target::Tile(n), ctx);
            }
            self.tiles_release_owners();
            full
        };
        #[cfg(not(feature = "video"))]
        let tiles_full = false;
        if window_full || tiles_full {
            ctx.request_repaint();
        }
        self.ipc_sync_all(ctx);
    }

    /// The property changes of every socket: the window's and each tile's own (T-169).
    pub(crate) fn ipc_sync_all(&mut self, ctx: &egui::Context) {
        self.ipc_sync(Target::Window, ctx);
        #[cfg(feature = "video")]
        for n in self.tiles_sockets_up() {
            self.ipc_sync(Target::Tile(n), ctx);
        }
    }

    /// Up to `LINES_PER_FRAME` lines of one socket; true = more may wait.
    fn ipc_drain(&mut self, target: Target, ctx: &egui::Context) -> bool {
        for _ in 0..LINES_PER_FRAME {
            let Some(incoming) = self.ipc_at_mut(target).and_then(IpcState::next) else {
                return false;
            };
            match incoming {
                Incoming::Line { client, line } => {
                    let req = proto::parse_request(&line);
                    // a video takes what blik does not answer itself (T-116, D-180)
                    #[cfg(feature = "video")]
                    let passed = self.video_ipc(target, &line, &req.cmd);
                    #[cfg(not(feature = "video"))]
                    let passed: Option<Reply> = None;
                    let reply = match (passed, req.cmd) {
                        (Some(r), _) => r,
                        (None, Ok(cmd)) => self.ipc_reply(cmd, target, Some(client), ctx),
                        (None, Err(e)) => Reply::Now(Err(e)),
                    };
                    if let Some(st) = self.ipc_at_mut(target) {
                        st.reply(client, req.id, reply, ctx);
                    }
                }
                Incoming::Closed { client } => {
                    if let Some(st) = self.ipc_at_mut(target) {
                        st.observers.retain(|o| o.client != client);
                        // its earlier lines are answered (`Turns` holds the close behind a libmpv
                        // answer), so its writer may end now (T-408)
                        st.server.forget(client);
                    }
                    // the helper that asked for a tile went: its tile closes (T-169)
                    #[cfg(feature = "video")]
                    if target == Target::Window {
                        self.tiles_owner_gone(client);
                    }
                }
            }
        }
        true
    }

    /// A `property-change` for every observed property whose value moved since it was last sent (the
    /// first one at once, as mpv does on `observe_property`).
    fn ipc_sync(&mut self, target: Target, ctx: &egui::Context) {
        let Some(st) = self.ipc_at(target) else {
            return;
        };
        if st.observers.is_empty() {
            return;
        }
        // T-192: the seek count before the values (`Video::seeking`): a count that went up with
        // `seeking` false is a seek that began and ended, never one whose true is not read yet
        let seek_starts = self.video_seek_starts(target);
        // T-192: a video's values from libmpv's events, never a wait on its core each frame; None =
        // libmpv has sent nothing yet, and the observer sends nothing either
        let values: Vec<Option<Value>> = st
            .observers
            .iter()
            .map(|o| self.prop_read(target, &o.prop, ctx, Reading::Events))
            .collect();
        let verbose = self.verbose;
        let Some(st) = self.ipc_at_mut(target) else {
            return;
        };
        let IpcState {
            server, observers, ..
        } = st;
        for (o, v) in observers.iter_mut().zip(values) {
            let Some(v) = v else {
                continue;
            };
            if o.prop.name() == "seeking" {
                // T-188: a seek that started and ended between two polls reads false both times;
                // mpv sent true then false, so blik does too
                let starts = seek_starts.unwrap_or(0);
                if seek_missed(o.seeks, starts, o.last.as_ref(), &v) {
                    if verbose {
                        println!("blik: socket: a seek began and ended between two polls (T-188)");
                    }
                    server.send(
                        o.client,
                        proto::event_property(o.id, "seeking", &json!(true)),
                    );
                    server.send(o.client, proto::event_property(o.id, "seeking", &v));
                }
                o.seeks = Some(starts);
            }
            if o.last.as_ref() != Some(&v) {
                server.send(o.client, proto::event_property(o.id, o.prop.name(), &v));
                o.last = Some(v);
            }
        }
    }

    /// The seeks the video behind `target` has started (T-188); None without a video.
    fn video_seek_starts(&self, target: Target) -> Option<u64> {
        #[cfg(feature = "video")]
        {
            if let Target::Tile(n) = target {
                return self.tile_video(n).map(video::Video::seek_starts);
            }
            if self.video_tiles.is_some() {
                return self.tiles_focused_video().map(video::Video::seek_starts);
            }
            if self.video_shown().is_some() {
                return self.video.as_ref().map(video::Video::seek_starts);
            }
        }
        let _ = target;
        None
    }

    /// A key a controller bound: run its command and report true (the key is used up). The focused
    /// tile's own bindings come first (T-169: a tile's `keybind` acts while it has the focus).
    pub(crate) fn ipc_key(&mut self, chord: &KeyChord, repeat: bool, ctx: &egui::Context) -> bool {
        let bound = |st: Option<&IpcState>| st.and_then(|st| st.binds.get(chord)).cloned();
        #[cfg(feature = "video")]
        let tile = self
            .tiles_focused_number()
            .and_then(|n| bound(self.ipc_at(Target::Tile(n))).map(|c| (Target::Tile(n), c)));
        #[cfg(not(feature = "video"))]
        let tile: Option<(Target, String)> = None;
        let Some((target, cmd)) =
            tile.or_else(|| bound(self.ipc.as_ref()).map(|c| (Target::Window, c)))
        else {
            return false;
        };
        let words = proto::split_words(&cmd);
        if repeat || words.is_empty() || cmd.trim() == "ignore" {
            return true;
        }
        let outcome = match proto::parse_command(&words) {
            Ok(c) => self.ipc_run(c, target, None, ctx),
            // a tile's binding may name any mpv command (`seek 5`): its core runs what blik does not know
            #[cfg(feature = "video")]
            Err(_) if matches!(target, Target::Tile(_)) => self.tile_words(target, &words),
            Err(e) => Err(e),
        };
        if let Err(e) = outcome {
            self.alert(format!("keybind {}: {e}", chord.config_name()));
        }
        true
    }

    /// One command, from a client (`Some(client)`) or a bound key (`None`), for `target`'s socket.
    /// A request blik runs (`ipc_run`), but a property read the video's core answers goes to its
    /// calls thread (T-264, `prop_ask`).
    fn ipc_reply(
        &mut self,
        cmd: IpcCommand,
        target: Target,
        client: Option<u64>,
        ctx: &egui::Context,
    ) -> Reply {
        #[cfg(feature = "video")]
        if let IpcCommand::Get(prop) = &cmd {
            if let Some(later) = self.prop_ask(target, prop) {
                return Reply::Later(later);
            }
        }
        Reply::Now(self.ipc_run(cmd, target, client, ctx))
    }

    /// A `get_property` on the window's socket without tiles that `ipc_run` would read from the
    /// video's core (T-264): a name blik does not know (`video_prop`), `pause` and `loop-file`
    /// (`prop_read`), as they read it. With tiles, and on a tile's own socket, `video_ipc` hands every such read to the
    /// core already (`mpv_line`).
    #[cfg(feature = "video")]
    fn prop_ask(&self, target: Target, prop: &Prop) -> Option<Later> {
        if target != Target::Window || self.video_tiles.is_some() {
            return None;
        }
        self.video_shown()?;
        let v = self.video.as_ref()?;
        match prop {
            Prop::Other(name) => Later::new(v, video::Ask::Get(name.clone()), answer_value),
            Prop::Pause | Prop::LoopFile => {
                let own = self.own_value(prop);
                Later::new(v, video::Ask::Get(prop.name().into()), move |a| match a {
                    video::Answer::Value(Some(p)) if !p.is_null() => Ok(p),
                    _ => Ok(own),
                })
            }
            _ => None,
        }
    }

    fn ipc_run(
        &mut self,
        cmd: IpcCommand,
        target: Target,
        client: Option<u64>,
        ctx: &egui::Context,
    ) -> Result<Value, String> {
        // A tile's own socket (T-169), and a list sent to the window's socket while tiles play (the
        // focused tile's list, through the same EDL check): blik answers for that tile.
        #[cfg(feature = "video")]
        if let Target::Tile(n) = target {
            return self.tile_run(n, cmd, client, ctx);
        }
        // a clip screens list replaces the tiles themselves (T-216): the window's, never a tile's
        #[cfg(feature = "video")]
        let screens_list = matches!(
            &cmd,
            IpcCommand::LoadList {
                mode: LoadMode::ClipScreens,
                ..
            }
        );
        #[cfg(feature = "video")]
        if let (true, false, IpcCommand::LoadList { .. } | IpcCommand::LoadFile { .. }) =
            (self.video_tiles.is_some(), screens_list, &cmd)
        {
            let n = self
                .tiles_focused_number()
                .ok_or_else(|| proto::ERR_UNAVAILABLE.to_string())?;
            return self.tile_run(n, cmd, client, ctx);
        }
        match cmd {
            IpcCommand::LoadList {
                path,
                mode: LoadMode::ClipScreens,
            } => {
                let r = self.clip_screens_load(&path, Match::Frame);
                ctx.request_repaint();
                r
            }
            IpcCommand::ClipsByTime { path, start } => {
                let r = self.clip_screens_load(&path, Match::Time { start });
                ctx.request_repaint();
                r
            }
            IpcCommand::LoadList { path, mode } => {
                let text = blik_core::os::read_text(Path::new(&path))
                    .map_err(|e| format!("loadlist {path}: {e}"))?;
                let base = Path::new(&path).parent().map(Path::to_path_buf);
                let folder = base.as_deref().unwrap_or(Path::new(""));
                let lines = blik_core::turns::list_lines(&text, folder)
                    .map_err(|e| format!("loadlist {path}: {e}"))?;
                let (fields, why) = (self.ipc_fields()).for_list(lines.iter().map(|l| &*l.target));
                let source = |l: &blik_core::turns::ListLine| {
                    ipc_source(&l.target, base.as_deref(), &fields).turned(l.turn)
                };
                let sources = lines.iter().map(source).collect();
                if let Some(why) = why {
                    self.alert(why);
                }
                self.ipc_load(sources, mode)
            }
            IpcCommand::LoadFile { target, mode } => {
                if mode == LoadMode::ComparePairs {
                    return Err("loadfile: compare-pairs takes a list (loadlist)".to_string());
                }
                if mode == LoadMode::ClipScreens {
                    return Err("loadfile: clip-screens takes a list (loadlist)".to_string());
                }
                let source = ipc_source(&target, None, &self.ipc_fields());
                self.ipc_load(vec![source], mode)
            }
            IpcCommand::PlaylistNext => self.ipc_step(1),
            IpcCommand::PlaylistPrev => self.ipc_step(-1),
            IpcCommand::Set(SetProp::TilesLayout(name)) => self.tiles_layout_set(&name, ctx),
            #[cfg(feature = "video")]
            IpcCommand::Set(SetProp::TilesOrder(paths)) => self.tiles_order_set(&paths, ctx),
            #[cfg(not(feature = "video"))]
            IpcCommand::Set(SetProp::TilesOrder(_)) => Err(proto::ERR_UNAVAILABLE.to_string()),
            // T-367 (D-361): a controller's own buttons
            #[cfg(feature = "video")]
            IpcCommand::ButtonAdd(words) => self.button_add(target, &words, ctx),
            #[cfg(feature = "video")]
            IpcCommand::ButtonRemove(id) => self.button_remove(target, &id, ctx),
            #[cfg(feature = "video")]
            IpcCommand::ButtonState { id, state } => self.button_state(target, &id, state, ctx),
            #[cfg(feature = "video")]
            IpcCommand::ButtonDone { id, text, fail } => {
                self.button_done(target, &id, &text, fail, ctx)
            }
            #[cfg(feature = "video")]
            IpcCommand::MenuOpen { id, title, path } => {
                self.menu_open(target, &id, &title, &path, ctx)
            }
            #[cfg(not(feature = "video"))]
            IpcCommand::MenuOpen { .. } => {
                Err("menu_open: videos not compiled in (cargo feature `video`)".to_string())
            }
            #[cfg(not(feature = "video"))]
            IpcCommand::ButtonAdd(_)
            | IpcCommand::ButtonRemove(_)
            | IpcCommand::ButtonState { .. }
            | IpcCommand::ButtonDone { .. } => {
                Err("button_add: videos not compiled in (cargo feature `video`)".to_string())
            }
            IpcCommand::Set(SetProp::ClipScreen(k)) => {
                let r = self.clip_screen_set(k);
                ctx.request_repaint();
                r
            }
            IpcCommand::Set(set) => self.ipc_set(set),
            IpcCommand::CyclePause => self.ipc_set(SetProp::Pause(!self.paused)),
            IpcCommand::Get(Prop::Other(name)) => match self.video_prop(&name) {
                Some(v) => Ok(v),
                None => Err(proto::ERR_UNAVAILABLE.to_string()),
            },
            IpcCommand::Get(prop) => Ok(self.prop_value(target, &prop, ctx)),
            c @ (IpcCommand::Observe { .. }
            | IpcCommand::Unobserve { .. }
            | IpcCommand::KeyBind { .. }
            | IpcCommand::ScriptMessage(_)) => Ok(self.ipc_local(c, target, client)),
            IpcCommand::ShowText { text, ms } => {
                let ms = Duration::from_millis(ms);
                self.log_missing_glyphs(ctx, "show-text", &text);
                self.osd_text = Some((text, Instant::now() + ms));
                ctx.request_repaint_after(ms);
                Ok(Value::Null)
            }
            IpcCommand::OsdOverlay { id, text } => {
                if let Some(t) = &text {
                    self.log_missing_glyphs(ctx, "osd-overlay", t);
                }
                match text {
                    Some(t) => self.osd_overlays.insert(id, t),
                    None => self.osd_overlays.remove(&id),
                };
                Ok(Value::Null)
            }
            IpcCommand::Quit => {
                self.request_quit(ctx);
                Ok(Value::Null)
            }
            IpcCommand::Blik(cmd) => {
                self.execute(cmd, ctx);
                Ok(Value::Null)
            }
            // T-169, D-227: a new tile; its socket's lines run from its core's start
            #[cfg(feature = "video")]
            IpcCommand::TileOpen {
                socket,
                flags,
                files,
            } => self.tiles_add(&socket, flags, files, client, ctx),
            #[cfg(not(feature = "video"))]
            IpcCommand::TileOpen { .. } => {
                Err("blik-tile-open: videos not compiled in (cargo feature `video`)".to_string())
            }
        }
    }

    /// A socket's own observers, bindings and messages: the window's, or a tile's (T-169).
    pub(crate) fn ipc_local(
        &mut self,
        cmd: IpcCommand,
        target: Target,
        client: Option<u64>,
    ) -> Value {
        let Some(st) = self.ipc_at_mut(target) else {
            return Value::Null;
        };
        match cmd {
            IpcCommand::Observe { id, prop } => {
                if let Some(client) = client {
                    st.observers.push(Observer {
                        client,
                        id,
                        prop,
                        last: None,
                        seeks: None,
                    });
                }
            }
            IpcCommand::Unobserve { id } => {
                st.observers
                    .retain(|o| !(Some(o.client) == client && o.id == id));
            }
            IpcCommand::KeyBind { key, cmd } => {
                st.binds.insert(key, cmd);
            }
            IpcCommand::ScriptMessage(args) => {
                st.server.broadcast(&proto::event_client_message(&args));
            }
            _ => {}
        }
        Value::Null
    }

    /// The header fields for what the window's socket loads now.
    fn ipc_fields(&self) -> ServerFields {
        let st = self.ipc.as_ref();
        st.map(|st| st.headers.clone()).unwrap_or_default()
    }

    fn ipc_load(&mut self, sources: Vec<Source>, mode: LoadMode) -> Result<Value, String> {
        if self.disk_busy() {
            return Err(proto::ERR_COMMAND.to_string());
        }
        let was_empty = self.playlist.is_empty();
        // Pairs (T-159): refused before the list changes, so a wrong list leaves the shown one
        if mode == LoadMode::ComparePairs {
            if sources.len() < 2 || !sources.len().is_multiple_of(2) {
                let why = format!(
                    "compare pairs need an even count of pictures, got {}",
                    sources.len()
                );
                self.alert(why.clone());
                return Err(why);
            }
            if self.collage.is_some() {
                let why = "compare pairs: close the collage first (w)".to_string();
                self.alert(why.clone());
                return Err(why);
            }
        }
        match mode {
            LoadMode::Replace | LoadMode::ComparePairs => {
                self.playlist.replace(sources, 0);
                self.forget_list();
                self.on_current_changed();
                if mode == LoadMode::ComparePairs {
                    self.compare_pairs_start()?;
                }
            }
            // ipc_run opens a clip screens list before it reaches here
            LoadMode::ClipScreens => return Err(proto::ERR_COMMAND.to_string()),
            LoadMode::Append | LoadMode::AppendPlay => {
                self.playlist.append(sources);
                if was_empty {
                    self.on_current_changed();
                } else {
                    self.refocus();
                }
            }
        }
        Ok(Value::Null)
    }

    /// `playlist-next` / `-prev`: mpv's "error running command" at either end (no wrap).
    fn ipc_step(&mut self, delta: isize) -> Result<Value, String> {
        let next = self.playlist.cursor() as isize + delta;
        if self.playlist.is_empty() || next < 0 || next as usize >= self.playlist.len() {
            return Err(proto::ERR_COMMAND.to_string());
        }
        // by a spread while spreads apply (T-180, D-241), as the keys move
        self.go(self.step_target(delta));
        Ok(Value::Null)
    }

    fn ipc_set(&mut self, set: SetProp) -> Result<Value, String> {
        match set {
            SetProp::PlaylistPos(n) => {
                if n < 0 || n as usize >= self.playlist.len() {
                    return Err(proto::ERR_PARAM.to_string());
                }
                self.go(n as usize);
            }
            SetProp::Pause(p) => self.set_paused(p),
            SetProp::ImageDisplayDuration(secs) => self.set_display_duration(secs),
            SetProp::ForceMediaTitle(t) => self.forced_title = (!t.is_empty()).then_some(t),
            SetProp::LoopFile(hold) => {
                self.loop_hold = hold;
                if !hold {
                    self.slide_timer.restart(Instant::now());
                }
            }
            // ipc_run sets it (it needs the frame's context)
            SetProp::TilesLayout(name) => return self.tiles_layout_set_later(&name),
            #[cfg(feature = "video")]
            SetProp::TilesOrder(paths) => return self.tiles_order_set_later(&paths),
            #[cfg(not(feature = "video"))]
            SetProp::TilesOrder(_) => return Err(proto::ERR_UNAVAILABLE.to_string()),
            SetProp::ClipScreen(k) => return self.clip_screen_set(k),
            // T-252: the next http:// entry of `loadlist` / `loadfile` carries these, never a log line
            SetProp::HttpHeaderFields(fields) => match self.ipc.as_mut() {
                Some(st) => st.headers = fields,
                None => return Err(proto::ERR_UNAVAILABLE.to_string()),
            },
        }
        Ok(Value::Null)
    }

    /// `loadlist FILE clip-screens` (T-216, D-291) or `clip-screens-by-time` (T-530): the list checked whole (a fault names its line and
    /// changes nothing), then screen 1 as tiles; a relative path is read from FILE's folder.
    fn clip_screens_load(&mut self, path: &str, how: Match) -> Result<Value, String> {
        #[cfg(feature = "video")]
        {
            let text = blik_core::os::read_text(Path::new(path))
                .map_err(|e| format!("loadlist {path}: {e}"))?;
            let base = Path::new(path).parent().map(Path::to_path_buf);
            let screens = blik_core::clip_screens::parse(
                &text,
                how,
                base.as_deref(),
                self.clip_screens_most(),
                |p| Path::new(p).is_file(),
            )
            .map_err(|e| format!("clip screens {path}: {e}"));
            let opened = screens.and_then(|s| self.clip_screens_open(s, how, true));
            if let Err(e) = &opened {
                self.alert(e.clone());
            }
            opened.map(|()| Value::Null)
        }
        #[cfg(not(feature = "video"))]
        {
            let _ = (path, how);
            Err("clip screens: this build plays no videos".to_string())
        }
    }

    /// `blik-clip-screen` (T-216): the screen shown, 1-based; null without clip screens.
    /// `blik-clip-pick` (T-219): the newest pick on the clip screens open; null before the first.
    fn clip_pick_value(&self) -> Value {
        #[cfg(feature = "video")]
        if let Some(v) = self.clip_pick_json() {
            return v;
        }
        Value::Null
    }

    /// `blik-clip-picks` (T-219): the last pick of each screen, null where none; null without screens.
    fn clip_picks_value(&self) -> Value {
        #[cfg(feature = "video")]
        if let Some(v) = self.clip_picks_json() {
            return v;
        }
        Value::Null
    }

    fn clip_screen_value(&self) -> Value {
        #[cfg(feature = "video")]
        if let Some(k) = self.clip_screen_number() {
            return json!(k);
        }
        Value::Null
    }

    /// A set of `blik-clip-screen`: that screen (1-based) from the next frame; outside 1..M "invalid
    /// parameter", without clip screens "property unavailable".
    pub(crate) fn clip_screen_set(&mut self, k: i64) -> Result<Value, String> {
        #[cfg(feature = "video")]
        {
            use crate::video_tiles::NoScreen;
            let to = usize::try_from(k - 1).map_err(|_| proto::ERR_PARAM.to_string())?;
            self.clip_screen_show(to).map_err(|e| {
                match e {
                    NoScreen::NoneOpen => proto::ERR_UNAVAILABLE,
                    NoScreen::OutOfRange => proto::ERR_PARAM,
                }
                .to_string()
            })?;
            Ok(Value::Null)
        }
        #[cfg(not(feature = "video"))]
        {
            let _ = k;
            Err(proto::ERR_UNAVAILABLE.to_string())
        }
    }

    /// `blik-tiles-layout` (T-170, D-229): the tiles' layout by name; null without tiles.
    fn tiles_layout_value(&self) -> Value {
        #[cfg(feature = "video")]
        if let Some(t) = self.video_tiles.as_ref() {
            return json!(t.layout.name());
        }
        Value::Null
    }

    /// A set of `blik-tiles-layout` from the window's or a tile's socket: the whole window's layout,
    /// from the next frame. A name outside grid / centre / best / mosaic is "invalid parameter"; without tiles
    /// the property is unavailable.
    pub(crate) fn tiles_layout_set(
        &mut self,
        name: &str,
        ctx: &egui::Context,
    ) -> Result<Value, String> {
        let r = self.tiles_layout_set_later(name);
        ctx.request_repaint();
        r
    }

    fn tiles_layout_set_later(&mut self, name: &str) -> Result<Value, String> {
        #[cfg(feature = "video")]
        {
            use blik_core::collage::Layout;
            let verbose = self.verbose;
            let Some(t) = self.video_tiles.as_mut() else {
                return Err(proto::ERR_UNAVAILABLE.to_string());
            };
            let layout = Layout::from_name(name)
                .filter(|l| Layout::TILES.contains(l))
                .ok_or_else(|| proto::ERR_PARAM.to_string())?;
            if let Some(line) = t.set_layout(layout, verbose) {
                self.status = Some(line);
            }
            Ok(Value::Null)
        }
        #[cfg(not(feature = "video"))]
        {
            let _ = name;
            Err(proto::ERR_UNAVAILABLE.to_string())
        }
    }

    /// A property's current value, in mpv's JSON types (a socket request: a video's from its core
    /// now).
    pub(crate) fn prop_value(&self, target: Target, prop: &Prop, ctx: &egui::Context) -> Value {
        self.prop_read(target, prop, ctx, Reading::Now)
            .unwrap_or(Value::Null)
    }

    /// A property's value, a video's read `how`; None only for `Reading::Events` while libmpv has
    /// sent nothing for it yet (T-192).
    fn prop_read(
        &self,
        target: Target,
        prop: &Prop,
        ctx: &egui::Context,
        how: Reading,
    ) -> Option<Value> {
        #[cfg(not(feature = "video"))]
        let _ = (target, how);
        // A tile's own socket (T-169, D-227): `focused` while the window has the keyboard and the tile
        // the outline, no collage, the rest its core's.
        #[cfg(feature = "video")]
        if let Target::Tile(n) = target {
            return match prop {
                Prop::Focused => Some(json!(
                    ctx.input(|i| i.focused) && self.tiles_focused_number() == Some(n)
                )),
                Prop::Collage => Some(Value::Null),
                Prop::TilesLayout => Some(self.tiles_layout_value()),
                Prop::TilesOrder => Some(self.tiles_order_value()),
                Prop::ClipScreen => Some(self.clip_screen_value()),
                Prop::ClipPick => Some(self.clip_pick_value()),
                Prop::ClipPicks => Some(self.clip_picks_value()),
                Prop::TileHeld => Some(json!(self.tile_held(n))),
                other => self
                    .tile_video(n)
                    .map_or(Some(Value::Null), |v| video_read(v, other.name(), how)),
            };
        }
        // Video tiles (T-161, D-226): the window socket answers for the focused tile, whose mpv has
        // its own list; only `focused` (the window's) and the collage's cells stay blik's.
        // clip screens (T-217): `time-pos` is the screen's, the reference's position
        #[cfg(feature = "video")]
        if matches!(prop, Prop::Other(n) if n == "time-pos") {
            if let Some(secs) = self.clip_time_pos() {
                return Some(json!(secs));
            }
        }
        #[cfg(feature = "video")]
        if self.video_tiles.is_some() && !prop.is_window_own() {
            return self
                .tiles_focused_video()
                .map_or(Some(Value::Null), |v| video_read(v, prop.name(), how));
        }
        Some(match prop {
            Prop::PlaylistPos if self.playlist.is_empty() => json!(-1),
            Prop::PlaylistPos => json!(self.playlist.cursor()),
            Prop::PlaylistCount => json!(self.playlist.len()),
            Prop::Path => self
                .playlist
                .current()
                .map_or(Value::Null, |it| json!(it.source.address())),
            // a video's own repeat, whoever set it; blik's hold is a picture's (T-610, D-507)
            Prop::Pause | Prop::LoopFile => match self.video_value(prop.name(), how) {
                VideoValue::Pending => return None,
                VideoValue::Is(v) if !v.is_null() => v,
                VideoValue::Is(_) | VideoValue::NoVideo => self.own_value(prop),
            },
            // a view tile (T-208): only while it also has the tiles window's focus
            Prop::Focused => json!(
                ctx.input(|i| i.focused) && (self.host == crate::Host::Window || self.tile_focused)
            ),
            Prop::ImageDisplayDuration if self.slideshow => json!(self.slideshow_secs),
            Prop::ImageDisplayDuration => json!("inf"),
            Prop::ForceMediaTitle => json!(self.forced_title.clone().unwrap_or_default()),
            Prop::Collage => json!(self.collage_indexes()),
            Prop::TilesLayout => self.tiles_layout_value(),
            #[cfg(feature = "video")]
            Prop::TilesOrder => self.tiles_order_value(),
            #[cfg(not(feature = "video"))]
            Prop::TilesOrder => Value::Null,
            Prop::ClipScreen => self.clip_screen_value(),
            Prop::ClipPick => self.clip_pick_value(),
            Prop::ClipPicks => self.clip_picks_value(),
            // a view tile's own; a window is never out of its own sight (D-506)
            Prop::TileHeld => json!(self.tile_hidden),
            Prop::Other(name) => match self.video_value(name, how) {
                VideoValue::Pending => return None,
                VideoValue::Is(v) => v,
                VideoValue::NoVideo => Value::Null,
            },
        })
    }

    /// What blik itself holds for `pause` and `loop-file`: a picture's, and a video's until its core has one.
    fn own_value(&self, prop: &Prop) -> Value {
        match prop {
            Prop::LoopFile if self.loop_hold => json!("inf"),
            Prop::LoopFile => json!(false),
            _ => json!(self.paused),
        }
    }

    /// A property of the video on screen (or the focused tile's), read `how` (T-192).
    fn video_value(&self, name: &str, how: Reading) -> VideoValue {
        match how {
            Reading::Now => self
                .video_prop(name)
                .map_or(VideoValue::NoVideo, VideoValue::Is),
            Reading::Events => {
                #[cfg(feature = "video")]
                {
                    let v = if self.video_tiles.is_some() {
                        self.tiles_focused_video()
                    } else if self.video_shown().is_some() {
                        self.video.as_ref()
                    } else {
                        None
                    };
                    if let Some(v) = v {
                        return video_read(v, name, how)
                            .map_or(VideoValue::Pending, VideoValue::Is);
                    }
                }
                let _ = name;
                VideoValue::NoVideo
            }
        }
    }

    /// A property of the video on screen (or the focused tile's, T-161), in mpv's JSON types; None
    /// without one (T-116).
    fn video_prop(&self, name: &str) -> Option<Value> {
        #[cfg(feature = "video")]
        if self.video_tiles.is_some() {
            return self.tiles_focused_video()?.get_json(name);
        }
        #[cfg(feature = "video")]
        if self.video_shown().is_some() {
            return self.video.as_ref()?.get_json(name);
        }
        let _ = name;
        None
    }

    /// A request while a video is on screen that libmpv answers (T-116, D-180): `pause` (set, cycle),
    /// a property blik does not know (get, set), a command blik does not know (seek, frame-step,
    /// ab-loop, add volume ...). None = blik's own handling.
    #[cfg(feature = "video")]
    fn video_ipc(
        &mut self,
        target: Target,
        line: &str,
        parsed: &Result<IpcCommand, String>,
    ) -> Option<Reply> {
        // A tile's own socket (T-169, D-227): every line goes to that tile's mpv, its OSD text too,
        // except what blik answers for the tile (`tile_run`): `focused`, observing, key bindings,
        // messages, its list (the EDL check), `quit` (that tile) and blik's own commands.
        let own = matches!(parsed, Ok(IpcCommand::Get(p)) if p.is_window_own());
        // T-481 (D-404): a refusal that carries blik's reason after mpv's word is blik's own
        // answer; a core would say only its bare word. So is a property blik knows and nobody sets: a
        // core has never heard of `blik-tile-held` (T-609)
        if matches!(parsed, Err(e) if e == proto::ERR_UNAVAILABLE
            || e.starts_with(&format!("{}: ", proto::ERR_PARAM)))
        {
            return None;
        }
        if let Target::Tile(n) = target {
            if own {
                return None;
            }
            if let Ok(
                IpcCommand::Set(
                    SetProp::TilesLayout(_) | SetProp::TilesOrder(_) | SetProp::ClipScreen(_),
                )
                | IpcCommand::ButtonAdd(_)
                | IpcCommand::ButtonRemove(_)
                | IpcCommand::ButtonState { .. }
                | IpcCommand::ButtonDone { .. }
                | IpcCommand::MenuOpen { .. }
                | IpcCommand::Observe { .. }
                | IpcCommand::Unobserve { .. }
                | IpcCommand::KeyBind { .. }
                | IpcCommand::ScriptMessage(_)
                | IpcCommand::LoadList { .. }
                | IpcCommand::LoadFile { .. }
                | IpcCommand::ClipsByTime { .. }
                | IpcCommand::Quit
                | IpcCommand::Blik(_)
                | IpcCommand::TileOpen { .. },
            ) = parsed
            {
                return None;
            }
            let v = self.tile_video(n)?;
            if let Ok(IpcCommand::Set(SetProp::HttpHeaderFields(fields))) = parsed {
                v.set_login(fields.clone());
                return Some(Reply::Now(Ok(Value::Null)));
            }
            return mpv_line(v, line);
        }
        // clip screens (T-217): pause, seek, steps and speed are the screen's, every tile at once
        if let Some(r) = self.clip_socket(line, parsed) {
            return Some(Reply::Now(r));
        }
        // Video tiles (T-161, D-226): every line goes to the focused tile's mpv (its list, its
        // playback), except what is the window's: `focused`, observing, key bindings, messages, the
        // OSD text blik draws, `quit`, blik's own commands and a list (the focused tile's, checked).
        let tiles = self.video_tiles.is_some();
        let v = if tiles {
            self.tiles_focused_video()?
        } else {
            // one that cannot play leaves `pause` and the rest to blik, as a picture does
            self.video_shown().filter(|_| !self.video_fails())?;
            self.video.as_ref()?
        };
        match parsed {
            Ok(IpcCommand::Set(SetProp::Pause(p))) => {
                let p = if *p { "yes" } else { "no" };
                let ask = video::Ask::Set("pause".into(), p.into());
                return Some(Later::or_gone(Later::new(v, ask, answer_code)));
            }
            Ok(IpcCommand::Set(SetProp::HttpHeaderFields(fields))) if tiles => {
                v.set_login(fields.clone());
                return Some(Reply::Now(Ok(Value::Null)));
            }
            Ok(IpcCommand::CyclePause) => {
                let ask = video::Ask::Command(vec!["cycle".into(), "pause".into()]);
                return Some(Later::or_gone(Later::new(v, ask, answer_code)));
            }
            _ if own => return None,
            Ok(
                IpcCommand::Set(
                    SetProp::TilesLayout(_) | SetProp::TilesOrder(_) | SetProp::ClipScreen(_),
                )
                | IpcCommand::ButtonAdd(_)
                | IpcCommand::ButtonRemove(_)
                | IpcCommand::ButtonState { .. }
                | IpcCommand::ButtonDone { .. }
                | IpcCommand::MenuOpen { .. }
                | IpcCommand::Observe { .. }
                | IpcCommand::Unobserve { .. }
                | IpcCommand::KeyBind { .. }
                | IpcCommand::ScriptMessage(_)
                | IpcCommand::ShowText { .. }
                | IpcCommand::OsdOverlay { .. }
                | IpcCommand::Quit
                | IpcCommand::Blik(_)
                | IpcCommand::TileOpen { .. },
            ) => return None,
            Ok(
                IpcCommand::LoadList { .. }
                | IpcCommand::LoadFile { .. }
                | IpcCommand::ClipsByTime { .. },
            ) if tiles => return None,
            Ok(_) if tiles => {}
            Ok(_) => return None,
            Err(_) => {}
        }
        mpv_line(v, line)
    }
}

/// A playlist entry: a URL with the header fields, else a path (relative to the playlist file's folder when it came from
/// one, as mpv resolves them).
fn ipc_source(entry: &str, base: Option<&Path>, fields: &ServerFields) -> Source {
    match Source::from_arg(entry, fields) {
        Source::File(p) if p.is_relative() => Source::File(base.map_or(p.clone(), |b| b.join(&p))),
        other => other,
    }
}

/// A request line run by a video's core as mpv runs it: `set_property` / `get_property` /
/// `get_property_string` by name, any other command by its words, each answered on the core's calls
/// thread (T-264). None = not a command line.
#[cfg(feature = "video")]
fn mpv_line(v: &video::Video, line: &str) -> Option<Reply> {
    let req: Value = serde_json::from_str(line).ok()?;
    let words: Vec<String> = req
        .get("command")?
        .as_array()?
        .iter()
        .map(proto::text_of)
        .collect();
    let name = words.first()?.as_str();
    if let Err(e) = proto::for_core(&words) {
        return Some(Reply::Now(Err(e)));
    }
    if let Some((cmd, track)) = proto::adds_track(&words) {
        let ask = video::Ask::Track(cmd, track.to_vec());
        return Some(Later::or_gone(Later::new(v, ask, answer_code)));
    }
    let later = match name {
        "set_property" | "set" | "set_property_string" if words.len() >= 3 => {
            let ask = video::Ask::Set(words[1].clone(), words[2].clone());
            Later::new(v, ask, answer_code)
        }
        "get_property" if words.len() >= 2 => {
            Later::new(v, video::Ask::Get(words[1].clone()), answer_value)
        }
        "get_property_string" if words.len() >= 2 => {
            Later::new(v, video::Ask::GetString(words[1].clone()), answer_value)
        }
        _ => Later::new(v, video::Ask::Command(words), answer_code),
    };
    Some(Later::or_gone(later))
}

/// How a property of a video is read (T-192, D-243).
#[derive(Clone, Copy)]
enum Reading {
    /// libmpv's answer now. A socket's `get_property` of the video on screen no longer comes here
    /// (T-264, D-310: `prop_ask` and `mpv_line` ask the core's calls thread); what is left here
    /// reads blik's own values when no video's core takes the request.
    Now,
    /// The last value libmpv's events sent: an observer, polled each frame on the window thread,
    /// which is libmpv's render thread and must never wait on its core.
    Events,
}

/// A video's property for `prop_read`.
enum VideoValue {
    /// No video on screen.
    NoVideo,
    /// libmpv has sent nothing for it yet (`Reading::Events`); only a `video` build has libmpv.
    #[cfg_attr(not(feature = "video"), allow(dead_code))]
    Pending,
    /// Its value (null while unavailable; with `Reading::Now` unavailable is NoVideo, as before).
    Is(Value),
}

/// A video's property read `how`; None while pending (T-192).
#[cfg(feature = "video")]
fn video_read(v: &video::Video, name: &str, how: Reading) -> Option<Value> {
    match how {
        Reading::Now => Some(v.get_json(name).unwrap_or(Value::Null)),
        // the seek count's own event (T-188, T-192)
        Reading::Events if name == "seeking" => Some(Value::Bool(v.seeking())),
        Reading::Events => v.observed(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Remove a test's scratch tree; gone already is fine, another failure is printed (T-112).
    fn remove_tree(d: &std::path::Path) {
        match std::fs::remove_dir_all(d) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => eprintln!("test: cannot remove {}: {e}", d.display()),
        }
    }

    fn line(client: u64, text: &str) -> Incoming {
        Incoming::Line {
            client,
            line: text.to_string(),
        }
    }

    /// (client, the line's text or "closed") of what `Turns::next` hands out, until it has nothing.
    fn run_order(turns: &mut Turns, incoming: &mut VecDeque<Incoming>) -> Vec<(u64, String)> {
        let mut out = Vec::new();
        while let Some(i) = turns.next(|| incoming.pop_front()) {
            out.push(match i {
                Incoming::Line { client, line } => (client, line),
                Incoming::Closed { client } => (client, "closed".to_string()),
            });
        }
        out
    }

    #[test]
    fn a_client_waiting_for_an_answer_keeps_its_order_and_others_go_on() {
        let mut turns = Turns::default();
        let mut q: VecDeque<Incoming> = VecDeque::from([line(1, "get time-pos")]);
        assert_eq!(
            run_order(&mut turns, &mut q),
            [(1, "get time-pos".to_string())]
        );
        // the get waits for libmpv: client 1's next lines and its close wait, client 2 goes on
        turns.wait(1);
        q.extend([
            line(1, "set pause"),
            line(2, "get path"),
            line(1, "get pause"),
        ]);
        q.push_back(Incoming::Closed { client: 1 });
        q.push_back(line(2, "get playlist-pos"));
        assert_eq!(
            run_order(&mut turns, &mut q),
            [
                (2, "get path".to_string()),
                (2, "get playlist-pos".to_string())
            ]
        );
        // the answer came: the held lines run in the order they came, the close last
        turns.free(1);
        q.push_back(line(2, "get pause"));
        assert_eq!(
            run_order(&mut turns, &mut q),
            [
                (1, "set pause".to_string()),
                (1, "get pause".to_string()),
                (1, "closed".to_string()),
                (2, "get pause".to_string())
            ]
        );
    }

    #[test]
    fn a_second_wait_holds_the_rest_of_the_held_lines() {
        let mut turns = Turns::default();
        turns.wait(1);
        let mut q = VecDeque::from([line(1, "a"), line(1, "b"), line(1, "c")]);
        assert!(run_order(&mut turns, &mut q).is_empty());
        turns.free(1);
        // "a" runs and waits for libmpv in its turn: "b" and "c" stay held
        let first = turns.next(|| q.pop_front());
        assert!(matches!(first, Some(Incoming::Line { ref line, .. }) if line == "a"));
        turns.wait(1);
        assert!(run_order(&mut turns, &mut q).is_empty());
        turns.free(1);
        assert_eq!(
            run_order(&mut turns, &mut q),
            [(1, "b".to_string()), (1, "c".to_string())]
        );
    }

    #[test]
    fn a_seek_between_two_polls_is_reported_once() {
        let off = json!(false);
        let on = json!(true);
        // a seek started since the last poll, both reads false: missed, reported
        assert!(seek_missed(Some(3), 4, Some(&off), &off));
        // no seek started
        assert!(!seek_missed(Some(4), 4, Some(&off), &off));
        // the poll saw it (true now, or true before): the ordinary change carries it
        assert!(!seek_missed(Some(3), 4, Some(&off), &on));
        assert!(!seek_missed(Some(3), 4, Some(&on), &off));
        // the first poll after observe_property, and a new core whose count restarted
        assert!(!seek_missed(None, 4, None, &off));
        assert!(!seek_missed(Some(9), 1, Some(&off), &off));
    }

    /// Under the temp dir like main's tests: a socket path must stay under 108 bytes.
    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("blik-ipc-{}-{name}", std::process::id()));
        remove_tree(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn bind_is_owner_only_refuses_a_live_socket_and_a_file_and_replaces_a_dead_one() {
        use std::os::unix::fs::PermissionsExt;
        let d = scratch("bind");
        let p = d.join("s.sock");
        let live = bind(&p).unwrap();
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        assert!(bind(&p).unwrap_err().contains("in use"));
        drop(live); // the file stays, nothing answers: a dead socket
        assert!(p.exists());
        let _again = bind(&p).unwrap();
        let f = d.join("plain");
        std::fs::write(&f, b"x").unwrap();
        assert!(bind(&f).unwrap_err().contains("not a socket"));
        assert_eq!(std::fs::read(&f).unwrap(), b"x");
        remove_tree(&d);
    }

    #[test]
    fn lines_round_trip_and_shutdown_removes_only_our_socket() {
        let d = scratch("serve");
        let p = d.join("s.sock");
        let server = Server::start(bind(&p).unwrap(), p.clone(), || {});
        let mut c = UnixStream::connect(&p).unwrap();
        c.write_all(b"{\"command\":[\"quit\"]}\n\n").unwrap();
        let t = Instant::now();
        let client = loop {
            if let Some(Incoming::Line { client, line }) = server.try_recv() {
                assert_eq!(line, "{\"command\":[\"quit\"]}");
                break client;
            }
            assert!(t.elapsed() < Duration::from_secs(120), "no line arrived");
            std::thread::sleep(Duration::from_millis(5));
        };
        server.send(client, "{\"request_id\":0,\"error\":\"success\"}".into());
        server.shutdown(Duration::from_secs(2));
        let mut got = String::new();
        let mut r = BufReader::new(c.try_clone().unwrap());
        r.read_line(&mut got).unwrap();
        assert!(got.contains("success"), "{got}");
        got.clear();
        r.read_line(&mut got).unwrap();
        assert!(got.contains("shutdown"), "{got}");
        assert!(!p.exists(), "the socket must be gone after shutdown");

        // A replaced socket (another blik bound the path after us) is left alone.
        let p2 = d.join("t.sock");
        let s2 = Server::start(bind(&p2).unwrap(), p2.clone(), || {});
        std::fs::remove_file(&p2).unwrap();
        let _other = bind(&p2).unwrap();
        s2.shutdown(Duration::from_millis(100));
        assert!(p2.exists(), "a successor's socket must not be removed");
        remove_tree(&d);
    }

    /// T-408: `echo LINE | socat - SOCK` writes its line and closes its sending side at once; its
    /// reply comes after blik's reader has already seen the end.
    /// Audit entry 32: a client that left before the quit has said it is done; that counted for one that is slow.
    #[test]
    fn a_quit_waits_for_a_slow_client_after_another_left() {
        let d = scratch("slow");
        let p = d.join("s");
        let server = Server::start(bind(&p).unwrap(), p.clone(), || ());
        let gone = UnixStream::connect(&p).unwrap();
        drop(gone);
        let left = loop {
            if let Incoming::Closed { client } = server.rx.recv().unwrap() {
                break client;
            }
        };
        server.forget(left);
        // it reads nothing: more is written to it than its socket holds
        let mut slow = UnixStream::connect(&p).unwrap();
        slow.write_all(b"{\"command\":[\"get_property\",\"pid\"]}\n")
            .unwrap();
        server.rx.recv().unwrap();
        server.broadcast(&"x".repeat(8 << 20));
        let (t0, wait) = (Instant::now(), Duration::from_millis(200));
        server.shutdown(wait);
        assert!(t0.elapsed() >= wait, "{:?}", t0.elapsed());
        drop(slow);
        remove_tree(&d);
    }

    #[test]
    fn a_client_that_closed_its_sending_side_still_gets_its_reply() {
        let d = scratch("halfclose");
        let p = d.join("s.sock");
        let server = Server::start(bind(&p).unwrap(), p.clone(), || {});
        let mut c = UnixStream::connect(&p).unwrap();
        c.write_all(b"{\"command\":[\"get_property\",\"path\"]}\n")
            .unwrap();
        c.shutdown(std::net::Shutdown::Write).unwrap();
        // the window runs the line only once the reader has seen the end too
        let t = Instant::now();
        let mut got_line = None;
        let mut closed = false;
        while !closed {
            match server.try_recv() {
                Some(Incoming::Line { client, .. }) => got_line = Some(client),
                Some(Incoming::Closed { client }) => {
                    assert_eq!(Some(client), got_line, "the close comes after the line");
                    closed = true;
                }
                None => {
                    assert!(
                        t.elapsed() < Duration::from_secs(120),
                        "no line or close arrived"
                    );
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        }
        let client = got_line.unwrap();
        server.send(client, "{\"request_id\":0,\"error\":\"success\"}".into());
        server.forget(client);
        let mut all = String::new();
        c.read_to_string(&mut all).unwrap();
        assert_eq!(all, "{\"request_id\":0,\"error\":\"success\"}\n");
        server.shutdown(Duration::from_secs(2));
        remove_tree(&d);
    }
}
