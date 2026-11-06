//! The IPC socket's plumbing (T-063, D-132, DESIGN 15): bind, one listener thread, a reader and a
//! writer thread per client. Lines come in over a channel and wake the window; the window thread parses
//! and runs them (`blik_core::ipc` is the protocol) and hands replies and events back to the writers.
//! Nothing here touches the window's state.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use blik_core::ipc::{self as proto, IpcCommand, LoadMode, Prop, SetProp};
use blik_core::{KeyChord, Source};
use eframe::egui;
use serde_json::{json, Value};

#[cfg(feature = "video")]
use crate::video;
use crate::App;

/// What a client thread hands the window.
pub enum Incoming {
    Line { client: u64, line: String },
    Closed { client: u64 },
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
    done_rx: Receiver<()>,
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
        let (done_tx, done_rx) = mpsc::channel();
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
                    spawn_writer(write_half, line_rx, done_tx.clone());
                    spawn_reader(conn, id, tx.clone(), Arc::clone(&reg), Arc::clone(&wake));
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

    /// Queue a line for one client (dropped if it has gone).
    pub fn send(&self, client: u64, line: String) {
        if let Some(tx) = self.lock().get(&client) {
            let _ = tx.send(line);
        }
    }

    /// Queue a line for every client.
    pub fn broadcast(&self, line: &str) {
        for tx in self.lock().values() {
            let _ = tx.send(line.to_string());
        }
    }

    /// Send `shutdown` to every client, let the writers drain (at most `wait`), and remove the socket
    /// file if it is still the one this blik bound.
    pub fn shutdown(&self, wait: Duration) {
        let n = {
            let mut clients = self.lock();
            let line = blik_core::ipc::event_shutdown();
            for tx in clients.values() {
                let _ = tx.send(line.clone());
            }
            let n = clients.len();
            clients.clear(); // drops the senders: each writer ends after its queue
            n
        };
        let deadline = Instant::now() + wait;
        for _ in 0..n {
            let left = deadline.saturating_duration_since(Instant::now());
            if self.done_rx.recv_timeout(left).is_err() {
                break;
            }
        }
        let ours =
            std::fs::symlink_metadata(&self.path).is_ok_and(|m| (m.dev(), m.ino()) == self.ident);
        if ours {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u64, Sender<String>>> {
        self.clients.lock().unwrap_or_else(|p| p.into_inner())
    }
}

fn spawn_writer(mut conn: UnixStream, rx: Receiver<String>, done: Sender<()>) {
    // A controller that stops reading must not hold the writer forever (its own lines only).
    let _ = conn.set_write_timeout(Some(Duration::from_secs(2)));
    let _ = std::thread::Builder::new()
        .name("blik-ipc-write".into())
        .spawn(move || {
            for mut line in rx {
                line.push('\n');
                if conn.write_all(line.as_bytes()).is_err() {
                    break;
                }
            }
            let _ = conn.flush();
            let _ = done.send(());
        });
}

fn spawn_reader(
    conn: UnixStream,
    id: u64,
    tx: Sender<Incoming>,
    clients: Arc<Mutex<HashMap<u64, Sender<String>>>>,
    wake: Arc<impl Fn() + Send + Sync + 'static>,
) {
    let _ = std::thread::Builder::new()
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
            clients
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(&id);
            let _ = tx.send(Incoming::Closed { client: id });
            wake();
        });
}

/// One `observe_property`: whose, its id, and the value last sent (None = not sent yet).
struct Observer {
    client: u64,
    id: i64,
    prop: Prop,
    last: Option<Value>,
}

/// What the window keeps for its controllers.
pub struct IpcState {
    pub server: Server,
    observers: Vec<Observer>,
    /// `keybind`: a chord's command string while bound (it wins over blik's own key).
    binds: HashMap<KeyChord, String>,
    /// `--http-header-fields`: what a URL from `loadlist` / `loadfile` carries.
    headers: Arc<[(String, String)]>,
}

impl IpcState {
    pub fn new(server: Server, headers: Arc<[(String, String)]>) -> IpcState {
        IpcState {
            server,
            observers: Vec::new(),
            binds: HashMap::new(),
            headers,
        }
    }
}

/// At most this many lines per frame; the rest wait one repaint (a flood cannot freeze the window).
const LINES_PER_FRAME: usize = 256;

impl App {
    /// Run what the controllers sent, reply to each, then send the property changes (`App::logic`).
    pub(crate) fn ipc_logic(&mut self, ctx: &egui::Context) {
        for _ in 0..LINES_PER_FRAME {
            let Some(incoming) = self.ipc.as_ref().and_then(|st| st.server.try_recv()) else {
                self.ipc_sync(ctx);
                return;
            };
            match incoming {
                Incoming::Line { client, line } => {
                    let req = proto::parse_request(&line);
                    // a video takes what blik does not answer itself (T-116, D-180)
                    #[cfg(feature = "video")]
                    let passed = self.video_ipc(&line, &req.cmd);
                    #[cfg(not(feature = "video"))]
                    let passed: Option<Result<Value, String>> = None;
                    let result = match (passed, req.cmd) {
                        (Some(r), _) => r,
                        (None, Ok(cmd)) => self.ipc_run(cmd, Some(client), ctx),
                        (None, Err(e)) => Err(e),
                    };
                    if let Some(st) = &self.ipc {
                        st.server.send(client, proto::reply(req.id, result));
                    }
                }
                Incoming::Closed { client } => {
                    if let Some(st) = &mut self.ipc {
                        st.observers.retain(|o| o.client != client);
                    }
                }
            }
        }
        ctx.request_repaint();
        self.ipc_sync(ctx);
    }

    /// A `property-change` for every observed property whose value moved since it was last sent (the
    /// first one at once, as mpv does on `observe_property`).
    pub(crate) fn ipc_sync(&mut self, ctx: &egui::Context) {
        let Some(st) = &self.ipc else { return };
        if st.observers.is_empty() {
            return;
        }
        let values: Vec<Value> = st
            .observers
            .iter()
            .map(|o| self.prop_value(&o.prop, ctx))
            .collect();
        let Some(st) = &mut self.ipc else { return };
        let IpcState {
            server, observers, ..
        } = st;
        for (o, v) in observers.iter_mut().zip(values) {
            if o.last.as_ref() != Some(&v) {
                server.send(o.client, proto::event_property(o.id, o.prop.name(), &v));
                o.last = Some(v);
            }
        }
    }

    /// A key a controller bound: run its command and report true (the key is used up).
    pub(crate) fn ipc_key(&mut self, chord: &KeyChord, repeat: bool, ctx: &egui::Context) -> bool {
        let Some(cmd) = self
            .ipc
            .as_ref()
            .and_then(|st| st.binds.get(chord))
            .cloned()
        else {
            return false;
        };
        let words = proto::split_words(&cmd);
        if repeat || words.is_empty() || cmd.trim() == "ignore" {
            return true;
        }
        let outcome = proto::parse_command(&words).and_then(|c| self.ipc_run(c, None, ctx));
        if let Err(e) = outcome {
            self.alert(format!("keybind {}: {e}", chord.config_name()));
        }
        true
    }

    /// One command, from a client (`Some(client)`) or a bound key (`None`).
    fn ipc_run(
        &mut self,
        cmd: IpcCommand,
        client: Option<u64>,
        ctx: &egui::Context,
    ) -> Result<Value, String> {
        match cmd {
            IpcCommand::LoadList { path, mode } => {
                let text =
                    std::fs::read_to_string(&path).map_err(|e| format!("loadlist {path}: {e}"))?;
                let base = Path::new(&path).parent().map(Path::to_path_buf);
                let sources = proto::playlist_lines(&text)
                    .iter()
                    .map(|l| self.ipc_source(l, base.as_deref()))
                    .collect();
                self.ipc_load(sources, mode)
            }
            IpcCommand::LoadFile { target, mode } => {
                if mode == LoadMode::ComparePairs {
                    return Err("loadfile: compare-pairs takes a list (loadlist)".to_string());
                }
                let source = self.ipc_source(&target, None);
                self.ipc_load(vec![source], mode)
            }
            IpcCommand::PlaylistNext => self.ipc_step(1),
            IpcCommand::PlaylistPrev => self.ipc_step(-1),
            IpcCommand::Set(set) => self.ipc_set(set),
            IpcCommand::CyclePause => self.ipc_set(SetProp::Pause(!self.paused)),
            IpcCommand::Get(Prop::Other(name)) => match self.video_prop(&name) {
                Some(v) => Ok(v),
                None => Err(proto::ERR_UNAVAILABLE.to_string()),
            },
            IpcCommand::Get(prop) => Ok(self.prop_value(&prop, ctx)),
            IpcCommand::Observe { id, prop } => {
                if let (Some(client), Some(st)) = (client, &mut self.ipc) {
                    st.observers.push(Observer {
                        client,
                        id,
                        prop,
                        last: None,
                    });
                }
                Ok(Value::Null)
            }
            IpcCommand::Unobserve { id } => {
                if let Some(st) = &mut self.ipc {
                    st.observers
                        .retain(|o| !(Some(o.client) == client && o.id == id));
                }
                Ok(Value::Null)
            }
            IpcCommand::KeyBind { key, cmd } => {
                if let Some(st) = &mut self.ipc {
                    st.binds.insert(key, cmd);
                }
                Ok(Value::Null)
            }
            IpcCommand::ScriptMessage(args) => {
                if let Some(st) = &self.ipc {
                    st.server.broadcast(&proto::event_client_message(&args));
                }
                Ok(Value::Null)
            }
            IpcCommand::ShowText { text, ms } => {
                let ms = Duration::from_millis(ms);
                self.osd_text = Some((text, Instant::now() + ms));
                ctx.request_repaint_after(ms);
                Ok(Value::Null)
            }
            IpcCommand::OsdOverlay { id, text } => {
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
        }
    }

    /// A playlist entry: a URL with the `--http-header-fields`, else a path (relative to the
    /// playlist file's folder when it came from one, as mpv resolves them).
    fn ipc_source(&self, entry: &str, base: Option<&Path>) -> Source {
        let headers = self
            .ipc
            .as_ref()
            .map(|st| Arc::clone(&st.headers))
            .unwrap_or_else(|| Arc::from(Vec::new()));
        match Source::from_arg(entry, &headers) {
            Source::File(p) if p.is_relative() => {
                Source::File(base.map_or(p.clone(), |b| b.join(&p)))
            }
            other => other,
        }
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
                self.prefetch.clear();
                self.thumbs.clear();
                self.grid_tex.clear();
                self.tex = None;
                self.tex_key = None;
                self.history.detach_all();
                self.grid_scroll_y = 0.0;
                self.grid_scroll_to_cursor = true;
                self.on_current_changed();
                if mode == LoadMode::ComparePairs {
                    self.compare_pairs_start()?;
                }
            }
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
        self.go(next as usize);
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
        }
        Ok(Value::Null)
    }

    /// A property's current value, in mpv's JSON types.
    fn prop_value(&self, prop: &Prop, ctx: &egui::Context) -> Value {
        // Video tiles (T-161, D-226): the window socket answers for the focused tile, whose mpv has
        // its own list; only `focused` (the window's) and the collage's cells stay blik's.
        #[cfg(feature = "video")]
        if self.video_tiles.is_some() && !matches!(prop, Prop::Focused | Prop::Collage) {
            return self
                .tiles_focused_video()
                .and_then(|v| v.get_json(prop.name()))
                .unwrap_or(Value::Null);
        }
        match prop {
            Prop::PlaylistPos if self.playlist.is_empty() => json!(-1),
            Prop::PlaylistPos => json!(self.playlist.cursor()),
            Prop::PlaylistCount => json!(self.playlist.len()),
            Prop::Path => self
                .playlist
                .current()
                .map_or(Value::Null, |it| json!(it.source.location())),
            Prop::Pause => match self.video_prop("pause") {
                Some(v) => v,
                None => json!(self.paused),
            },
            Prop::Focused => json!(ctx.input(|i| i.focused)),
            Prop::ImageDisplayDuration if self.slideshow => json!(self.slideshow_secs),
            Prop::ImageDisplayDuration => json!("inf"),
            Prop::ForceMediaTitle => json!(self.forced_title.clone().unwrap_or_default()),
            Prop::LoopFile if self.loop_hold => json!("inf"),
            Prop::LoopFile => json!(false),
            Prop::Collage => json!(self.collage_indexes()),
            Prop::Other(name) => self.video_prop(name).unwrap_or(Value::Null),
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
        line: &str,
        parsed: &Result<IpcCommand, String>,
    ) -> Option<Result<Value, String>> {
        // Video tiles (T-161, D-226): every line goes to the focused tile's mpv (its list, its
        // playback), except what is the window's: `focused`, observing, key bindings, messages, the
        // OSD text blik draws, `quit` and blik's own commands.
        let tiles = self.video_tiles.is_some();
        let v = if tiles {
            self.tiles_focused_video()?
        } else {
            self.video_shown()?;
            self.video.as_ref()?
        };
        let code = |r: i32| {
            if r < 0 {
                Err(video::error_text(r))
            } else {
                Ok(Value::Null)
            }
        };
        match parsed {
            Ok(IpcCommand::Set(SetProp::Pause(p))) => {
                return Some(code(v.set("pause", if *p { "yes" } else { "no" })))
            }
            Ok(IpcCommand::CyclePause) => return Some(code(v.command(&["cycle", "pause"]))),
            Ok(
                IpcCommand::Get(Prop::Focused | Prop::Collage)
                | IpcCommand::Observe { .. }
                | IpcCommand::Unobserve { .. }
                | IpcCommand::KeyBind { .. }
                | IpcCommand::ScriptMessage(_)
                | IpcCommand::ShowText { .. }
                | IpcCommand::OsdOverlay { .. }
                | IpcCommand::Quit
                | IpcCommand::Blik(_),
            ) => return None,
            Ok(_) if tiles => {}
            Ok(_) => return None,
            Err(_) => {}
        }
        let req: Value = serde_json::from_str(line).ok()?;
        let words: Vec<String> = req
            .get("command")?
            .as_array()?
            .iter()
            .map(|w| match w {
                Value::String(s) => s.clone(),
                Value::Bool(b) => if *b { "yes" } else { "no" }.to_string(),
                other => other.to_string(),
            })
            .collect();
        let name = words.first()?.as_str();
        Some(match name {
            "set_property" | "set" | "set_property_string" if words.len() >= 3 => {
                code(v.set(&words[1], &words[2]))
            }
            "get_property" if words.len() >= 2 => v
                .get_json(&words[1])
                .ok_or_else(|| proto::ERR_UNAVAILABLE.to_string()),
            "get_property_string" if words.len() >= 2 => v
                .get(&words[1])
                .map(Value::String)
                .ok_or_else(|| proto::ERR_UNAVAILABLE.to_string()),
            _ => {
                let args: Vec<&str> = words.iter().map(String::as_str).collect();
                code(v.command(&args))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Under the temp dir like main's tests: a socket path must stay under 108 bytes.
    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("blik-ipc-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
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
        let _ = std::fs::remove_dir_all(&d);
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
            assert!(t.elapsed() < Duration::from_secs(5), "no line arrived");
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
        let _ = std::fs::remove_dir_all(&d);
    }
}
