//! A tile's own socket (T-169, D-227): what blik answers for one tile.

use std::path::{Path, PathBuf};

use blik_core::ipc::{self as proto, IpcCommand, LoadMode, Prop, SetProp, TileFlags};
use eframe::egui;
use serde_json::{json, Value};

use super::{edl_ok, OwnFlags, Tile, NO_TILES};
use crate::ipc::{IpcState, Server, Target};
use crate::{video, App};

/// A playlist line for a tile: a URL as it is, a path relative to the list's folder (mpv's rule).
fn entry(line: &str, base: Option<&Path>) -> String {
    if blik_core::source::is_url(line) || Path::new(line).is_absolute() {
        return line.to_string();
    }
    base.map_or_else(
        || line.to_string(),
        |b| b.join(line).to_string_lossy().into_owned(),
    )
}

/// A list's lines as the names of files.
fn names(lines: Vec<String>) -> Vec<std::ffi::OsString> {
    lines.into_iter().map(Into::into).collect()
}

/// A blik property write as mpv's name and string value (a tile's binding, T-169). None for the login, which is no
/// property of a core's (`Video::set_login`).
fn mpv_set(set: &SetProp) -> Option<(&'static str, String)> {
    Some(match set {
        SetProp::PlaylistPos(i) => ("playlist-pos", i.to_string()),
        SetProp::Pause(p) => ("pause", if *p { "yes" } else { "no" }.to_string()),
        SetProp::ImageDisplayDuration(None) => ("image-display-duration", "inf".to_string()),
        SetProp::ImageDisplayDuration(Some(s)) => ("image-display-duration", s.to_string()),
        SetProp::ForceMediaTitle(t) => ("force-media-title", t.clone()),
        SetProp::LoopFile(hold) => ("loop-file", if *hold { "inf" } else { "no" }.to_string()),
        // blik's own (tile_run sets it), never a core's
        SetProp::TilesLayout(name) => ("blik-tiles-layout", name.clone()),
        SetProp::ClipScreen(k) => ("blik-clip-screen", k.to_string()),
        SetProp::TilesOrder(paths) => ("blik-tiles-order", paths.join(",")),
        SetProp::HttpHeaderFields(_) => return None,
    })
}

fn code(r: i32) -> Result<Value, String> {
    if r < 0 {
        Err(video::error_text(r))
    } else {
        Ok(Value::Null)
    }
}

impl App {
    fn tile_mut(&mut self, n: usize) -> Option<&mut Tile> {
        self.video_tiles
            .as_mut()?
            .tiles
            .iter_mut()
            .find(|x| x.n == n)
    }

    pub(crate) fn tile_ipc(&self, n: usize) -> Option<&IpcState> {
        let t = self.video_tiles.as_ref()?;
        t.tiles.iter().find(|x| x.n == n)?.ipc.as_ref()
    }

    pub(crate) fn tile_ipc_mut(&mut self, n: usize) -> Option<&mut IpcState> {
        self.tile_mut(n)?.ipc.as_mut()
    }

    /// The tiles whose own socket answers now: its core is up and it is not closing.
    pub(crate) fn tiles_sockets_up(&self) -> Vec<usize> {
        self.video_tiles.as_ref().map_or_else(Vec::new, |t| {
            t.tiles
                .iter()
                .filter(|x| x.ipc.is_some() && x.video.is_some() && !x.closing)
                .map(|x| x.n)
                .collect()
        })
    }

    /// `blik-tile-open SOCK FILE...` on the window's socket: a new tile (its core starts in the next
    /// frame, its socket's lines wait until then); the reply's data is its number. `owner` is the
    /// client that asked (a `--tile-into` helper), told when the tile closes.
    pub(crate) fn tiles_add(
        &mut self,
        socket: &str,
        flags: TileFlags,
        files: Vec<String>,
        owner: Option<u64>,
        ctx: &egui::Context,
    ) -> Result<Value, String> {
        // the tile's own header fields, never the window's (D-232: the controller revokes a
        // credential at its player's end); its socket's URLs carry the same
        let view_wanted = flags.view;
        let own = OwnFlags {
            headers: flags.headers,
            duration: flags.duration,
            log_file: flags.log_file.map(std::path::PathBuf::from),
        };
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_ref() else {
            return Err(NO_TILES.to_string());
        };
        if t.quitting {
            return Err("blik-tile-open: the window is closing".to_string());
        }
        blik_core::tiles::room(t.tiles.len())?;
        // T-417 (D-393): the tile past the open files limit took the whole window down
        if let Some((in_use, limit)) = crate::open_files() {
            blik_core::tiles::files_room(in_use, limit)?;
        }
        let n = t.next_n;
        let total = files.len();
        let files: Vec<String> = files.into_iter().filter(|f| edl_ok(f.as_ref())).collect();
        if files.len() < total {
            return Err(format!(
                "blik-tile-open: {} EDL file(s) refused",
                total - files.len()
            ));
        }
        let ipc = if socket.is_empty() {
            None
        } else {
            let path = PathBuf::from(socket);
            let listener = crate::ipc::bind(&path)
                .map_err(|e| e.replacen("--input-ipc-server", "blik-tile-open", 1))?;
            let wake = ctx.clone();
            let server = Server::start(listener, path, move || wake.request_repaint());
            Some(IpcState::new(server, own.headers.clone()))
        };
        // a view tile (T-208, D-260): a whole blik view, its socket the view's own
        let (ipc, view) = if view_wanted {
            (None, Some(Box::new(self.new_view(n, &files, ipc, &own))))
        } else {
            (ipc, None)
        };
        let Some(t) = self.video_tiles.as_mut() else {
            return Err(NO_TILES.to_string());
        };
        t.next_n += 1;
        t.had_tiles = true;
        if verbose {
            let sock = if socket.is_empty() {
                String::new()
            } else {
                format!(", socket {socket}")
            };
            println!(
                "blik: tile {n} added, {} files{sock}, {} header field(s), duration {}{}",
                files.len(),
                own.headers.len(),
                match own.duration {
                    Some(Some(s)) => format!("{s} s"),
                    Some(None) => "inf".to_string(),
                    None => "mpv's".to_string(),
                },
                if view.is_some() { ", view" } else { "" }
            );
        }
        let mut tile = Tile::new(n, names(files));
        if view.is_some() {
            // a view draws itself from the next frame; it has no core of its own to start
            tile.pending = false;
        }
        tile.view = view;
        tile.ipc = ipc;
        tile.owner = owner;
        tile.opened_ms = Some(crate::unix_ms_now());
        tile.flags = own;
        t.tiles.push(tile);
        ctx.request_repaint();
        Ok(json!(n))
    }

    /// A view tile's blik view (T-208, D-260): the window's config, keys and OpenGL, its own list,
    /// socket, header fields, duration and log; no tree, no recent folders, no session.
    fn new_view(&self, n: usize, files: &[String], ipc: Option<IpcState>, own: &OwnFlags) -> App {
        let (seed, cfg) = self
            .view_seed
            .as_ref()
            .expect("App::new keeps the view seed in every video build");
        let sources: Vec<blik_core::Source> = files
            .iter()
            .map(|f| blik_core::Source::from_arg(f, &own.headers))
            .collect();
        let cur_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
        let mut view = App::build(
            seed.clone(),
            crate::Host::Tile(n),
            blik_core::Playlist::new(sources, 0),
            (**cfg).clone(),
            cur_dir,
            self.verbose,
            false,
            std::time::Instant::now(),
        );
        view.session_resume = false;
        view.tree.open = false;
        view.mpv_cfg = video::MpvConfig {
            // D-255: a helper's own log, else beside the window's
            log_file: own.log_file.clone().or_else(|| {
                self.mpv_cfg
                    .log_file
                    .as_deref()
                    .map(|p| video::tile_log(p, n))
            }),
            ..self.mpv_cfg.clone()
        };
        // D-244: a controller drives it, so the last video holds its last frame
        view.controlled = ipc.is_some();
        if let Some(d) = own.duration {
            view.set_display_duration(d);
        }
        view.ipc = ipc;
        if self.verbose {
            println!("blik: tile {n} view up, {} files", files.len());
        }
        view
    }

    /// The view tiles' sockets (T-208): each view answers its own, as a blik window does.
    pub(crate) fn tiles_views_logic(&mut self, ctx: &egui::Context) {
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        // T-402: a view's socket may grey the window's tile buttons too, so it knows their IDs
        let outer: Vec<String> = self
            .ctl_buttons
            .iter()
            .filter(|b| !b.bar())
            .map(|b| b.id.clone())
            .collect();
        let mut asked = Vec::new();
        for tile in &mut t.tiles {
            if let Some(v) = tile.view.as_mut() {
                v.ctl_outer.clone_from(&outer);
                v.ipc_logic(ctx);
                let menus = std::mem::take(&mut v.menus_asked);
                asked.extend(menus.into_iter().map(|m| (tile.n, m)));
            }
        }
        for (n, menu) in asked {
            self.menu_put(n, menu, ctx);
        }
    }

    /// The window socket's client `client` went: the tiles it asked for close (T-169).
    pub(crate) fn tiles_owner_gone(&mut self, client: u64) {
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        for tile in t.tiles.iter_mut().filter(|x| x.owner == Some(client)) {
            tile.owner = None;
            tile.closing = true;
            if verbose {
                println!("blik: tile {} owner gone", tile.n);
            }
        }
    }

    /// Tell the helpers of closed tiles (their connection gets `shutdown`).
    pub(crate) fn tiles_release_owners(&mut self) {
        let owners = self
            .video_tiles
            .as_mut()
            .map(|t| std::mem::take(&mut t.gone_owners))
            .unwrap_or_default();
        self.release_owners(owners);
    }

    pub(crate) fn release_owners(&self, owners: Vec<u64>) {
        if let Some(st) = &self.ipc {
            for c in owners {
                st.server.close(c);
            }
        }
    }

    /// T-486 (D-405): a tile's `shown` line as a `blik-shown` event to its helper `client`.
    pub(crate) fn send_shown(&self, client: u64, s: &crate::Shown) {
        if let Some(st) = &self.ipc {
            let line = blik_core::ipc::event_shown(
                s.index,
                s.kind,
                u64::try_from(s.asked_ms).unwrap_or(u64::MAX),
                u64::try_from(s.shown_ms).unwrap_or(u64::MAX),
            );
            st.server.send(client, line);
        }
    }

    /// What blik answers on tile `n`'s socket (a socket line, or a binding's words): its list,
    /// `quit`, its properties; the rest of mpv's commands its core runs.
    pub(crate) fn tile_run(
        &mut self,
        n: usize,
        cmd: IpcCommand,
        client: Option<u64>,
        ctx: &egui::Context,
    ) -> Result<Value, String> {
        let target = Target::Tile(n);
        match cmd {
            IpcCommand::LoadList { path, mode } => {
                let text = blik_core::os::read_text(Path::new(&path))
                    .map_err(|e| format!("loadlist {path}: {e}"))?;
                let base = Path::new(&path).parent().map(Path::to_path_buf);
                let folder = base.as_deref().unwrap_or(Path::new(""));
                let lines = blik_core::turns::list_lines(&text, folder)
                    .map_err(|e| format!("loadlist {path}: {e}"))?;
                self.tile_turns_nothing(n, &lines);
                let files = (lines.iter())
                    .map(|l| entry(&l.target, base.as_deref()))
                    .collect();
                self.tile_load(n, files, mode, true)
            }
            IpcCommand::LoadFile { target: f, mode } => self.tile_load(n, vec![f], mode, false),
            // the window's own, never one tile's
            IpcCommand::ClipsByTime { .. } => Err(proto::ERR_COMMAND.to_string()),
            IpcCommand::Get(Prop::Other(name)) => self
                .tile_video(n)
                .and_then(|v| v.get_json(&name))
                .ok_or_else(|| proto::ERR_UNAVAILABLE.to_string()),
            IpcCommand::Get(prop) => Ok(self.prop_value(target, &prop, ctx)),
            c @ (IpcCommand::Observe { .. }
            | IpcCommand::Unobserve { .. }
            | IpcCommand::KeyBind { .. }
            | IpcCommand::ScriptMessage(_)) => Ok(self.ipc_local(c, target, client)),
            IpcCommand::Quit => {
                if let Some(tile) = self.tile_mut(n) {
                    tile.closing = true;
                }
                if self.verbose {
                    println!("blik: tile {n} quit");
                }
                ctx.request_repaint();
                Ok(Value::Null)
            }
            // the tiles' order on a tile's own socket acts on that tile (T-225, D-275)
            IpcCommand::Blik(
                c @ (blik_core::Command::TileBig
                | blik_core::Command::TileMoveLeft
                | blik_core::Command::TileMoveRight
                | blik_core::Command::TileMoveUp
                | blik_core::Command::TileMoveDown
                | blik_core::Command::TileGrow
                | blik_core::Command::TileShrink),
            ) => {
                if let Some(t) = self.video_tiles.as_mut() {
                    if let Some(i) = t.tiles.iter().position(|x| x.n == n) {
                        t.focus = i;
                        t.sound_for = None;
                    }
                }
                self.tiles_command(c, ctx);
                Ok(Value::Null)
            }
            IpcCommand::Blik(c) => {
                self.execute(c, ctx);
                Ok(Value::Null)
            }
            IpcCommand::TileOpen { .. } => {
                Err("blik-tile-open: send it to the window's socket, not a tile's".to_string())
            }
            // a tile's binding in blik's words (a socket line went to the core whole)
            IpcCommand::PlaylistNext => self.tile_cmd(n, &["playlist-next"]),
            IpcCommand::PlaylistPrev => self.tile_cmd(n, &["playlist-prev"]),
            IpcCommand::CyclePause => self.tile_cmd(n, &["cycle", "pause"]),
            IpcCommand::Set(SetProp::TilesLayout(name)) => self.tiles_layout_set(&name, ctx),
            // the window's order on a tile's socket too, as its layout (T-367)
            IpcCommand::Set(SetProp::TilesOrder(paths)) => self.tiles_order_set(&paths, ctx),
            // a tile's socket adds that tile's buttons (T-367, D-361)
            IpcCommand::ButtonAdd(words) => self.button_add(target, &words, ctx),
            IpcCommand::ButtonRemove(id) => self.button_remove(target, &id, ctx),
            IpcCommand::ButtonState { id, state } => self.button_state(target, &id, state, ctx),
            // T-481 (D-404): the answer to a click of a button on this tile
            IpcCommand::ButtonDone { id, text, fail } => {
                self.button_done(target, &id, &text, fail, ctx)
            }
            IpcCommand::MenuOpen { id, title, path } => {
                self.menu_open(target, &id, &title, &path, ctx)
            }
            // the window's screens on a tile's socket too, as its layout (T-216)
            IpcCommand::Set(SetProp::ClipScreen(k)) => {
                let r = self.clip_screen_set(k);
                ctx.request_repaint();
                r
            }
            IpcCommand::Set(set) => {
                let v = self.tile_video(n).ok_or(proto::ERR_UNAVAILABLE)?;
                match (mpv_set(&set), set) {
                    (Some((name, value)), _) => code(v.set(name, &value)),
                    (None, SetProp::HttpHeaderFields(fields)) => {
                        v.set_login(fields);
                        Ok(Value::Null)
                    }
                    (None, _) => Err(proto::ERR_UNAVAILABLE.to_string()),
                }
            }
            IpcCommand::ShowText { text, ms } => {
                self.tile_cmd(n, &["show-text", &text, &ms.to_string()])
            }
            IpcCommand::OsdOverlay { .. } => {
                Err("osd-overlay: send it on the tile's socket, not from a binding".to_string())
            }
        }
    }

    fn tile_cmd(&self, n: usize, args: &[&str]) -> Result<Value, String> {
        let v = self.tile_video(n).ok_or(proto::ERR_UNAVAILABLE)?;
        code(v.command(args))
    }

    /// A tile's binding that names an mpv command blik does not know (`seek 5`): its core runs it.
    pub(crate) fn tile_words(&self, target: Target, words: &[Value]) -> Result<Value, String> {
        let Target::Tile(n) = target else {
            return Err(proto::ERR_COMMAND.to_string());
        };
        let words: Vec<String> = words.iter().map(proto::text_of).collect();
        let v = self.tile_video(n).ok_or(proto::ERR_UNAVAILABLE)?;
        proto::for_core(&words)?;
        let ask = match proto::adds_track(&words) {
            Some((cmd, track)) => video::Ask::Track(cmd, track.to_vec()),
            None => video::Ask::Command(words.clone()),
        };
        // the window waits for no server, and which login the core holds is known where it runs (T-585)
        if ask.minds_logins() {
            let asker = v.asker().ok_or(proto::ERR_UNAVAILABLE)?;
            asker.ask(
                ask,
                video::Answering::new(move |a| {
                    if let Err(e) = crate::ipc::answer_code(a) {
                        eprintln!("blik: tile {n}: a key's command: {e}");
                    }
                }),
            );
            return Ok(Value::Null);
        }
        let args: Vec<&str> = words.iter().map(String::as_str).collect();
        self.tile_cmd(n, &args)
    }

    /// Tile `n`'s list from a `loadlist` / `loadfile`: an EDL blik's check refuses stays out
    /// (D-211); replace plays the first, append adds to mpv's own playlist.
    /// A plain tile is libmpv's own window: it shows a picture as its file is, and says so of a turned one (T-553).
    fn tile_turns_nothing(&mut self, n: usize, lines: &[blik_core::turns::ListLine]) {
        let turned = (lines.iter())
            .filter(|l| l.turn != blik_core::Orient::IDENTITY)
            .filter(|l| !blik_core::scan::is_video(Path::new(&l.target)))
            .count();
        if turned > 0 {
            let why =
                format!("tile {n}: {turned} picture(s) not turned: only a --tile-view tile does");
            if self.verbose {
                println!("blik: {why}");
            }
            self.alert(why);
        }
    }

    /// `listed`: a list named them, so it is no choice of the server that gets the login (`ServerFields::for_list`).
    fn tile_load(
        &mut self,
        n: usize,
        files: Vec<String>,
        mode: LoadMode,
        listed: bool,
    ) -> Result<Value, String> {
        if mode == LoadMode::ComparePairs {
            return Err("compare pairs: not in a video tile".to_string());
        }
        if mode == LoadMode::ClipScreens {
            return Err("clip screens: send them to the window's socket, not a tile's".to_string());
        }
        let total = files.len();
        let files: Vec<String> = files.into_iter().filter(|f| edl_ok(f.as_ref())).collect();
        let refused = total - files.len();
        if refused > 0 {
            let why = format!("tile {n}: {refused} EDL file(s) refused");
            if self.verbose {
                println!("blik: {why}");
            }
            self.alert(why);
        }
        let own = self.tile_video(n).map(video::Video::login);
        let (mut fields, mut nobody) = (own.unwrap_or_default(), None);
        if listed {
            (fields, nobody) = fields.for_list(files.iter().map(String::as_str));
        }
        if let Some(why) = nobody {
            self.alert(format!("tile {n}: {why}"));
        }
        let tile = self.tile_mut(n).ok_or(proto::ERR_UNAVAILABLE)?;
        let replace = mode == LoadMode::Replace;
        let files = names(files);
        match tile.video.as_mut() {
            Some(_) if files.is_empty() => {}
            Some(v) if replace => {
                if !v.load_with(&files, &fields) {
                    return Err(proto::ERR_COMMAND.to_string());
                }
                tile.new_list(files);
            }
            Some(v) => {
                v.append_list(&files, mode == LoadMode::AppendPlay, &fields);
                tile.files.extend(files);
            }
            None if replace => tile.files = files,
            None => tile.files.extend(files),
        }
        // what `i` shows is the old list's
        if let Some(t) = self.video_tiles.as_mut() {
            t.info = None;
        }
        if refused > 0 && total == refused {
            return Err(format!("{refused} EDL file(s) refused"));
        }
        Ok(Value::Null)
    }
}
