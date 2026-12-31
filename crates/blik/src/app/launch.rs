//! From the flags to the window: the config, the list it opens on, the control socket, the renderer, and what the new
//! [`App`] is told.

use super::args::{absolute_dir, resolve_sources, usage_error};
use super::books::{book_sources, BookReturn};
use super::flags::Flags;
use super::selftests::{run_race, run_selftest};
use super::start::{cpu_renderer, gpu_renderer};
#[cfg(feature = "ipc")]
use crate::{app::args::auto_socket_path, ipc};
use crate::{config_stop, App};
#[cfg(feature = "video")]
use crate::{video, video_path, video_tiles};
use blik_core::config::Renderer;
use blik_core::session::Session;
use blik_core::{LoadedConfig, Playlist, Source};
use eframe::egui;
use std::path::{Path, PathBuf};

/// `--http-header-fields`.
pub(crate) type Headers = blik_core::source::ServerFields;

/// The list a start opens on.
pub(crate) struct Opened {
    pub(crate) sources: Vec<Source>,
    pub(crate) start: usize,
    pub(crate) cur_dir: PathBuf,
    /// One folder was named (or resumed), so the list may hold its subfolders.
    pub(crate) on_dir: bool,
    /// The list is a folder's own (a folder, or a file's folder): it follows the folder (T-326).
    pub(crate) folder_list: bool,
    /// A comic archive, and its own reading order (T-181).
    pub(crate) book: Option<(PathBuf, Result<bool, String>)>,
}

/// The config with the command line's word over it, and what the lists and the event log take from it. A
/// refused config stops here.
pub(crate) fn load_config(flags: &Flags) -> LoadedConfig {
    let mut loaded = blik_core::config::load(flags.config.as_deref());
    // rule 32 (T-355, D-340): a refused config stops here, in a window of its own as well, its
    // warnings printed first (a start that goes on prints them below)
    if !loaded.errors.is_empty() {
        for w in &loaded.warnings {
            eprintln!("blik: {w}");
        }
    }
    config_stop::stop_in_window(&loaded, flags.verbose);
    if flags.no_gpu {
        loaded.perf_gpu = false;
    }
    // The key profile goes over the config's tables, which the first start writes in full (D-154).
    if let Some(profile) = flags.keys {
        let w = loaded.keymap.apply_profile(profile);
        loaded.warnings.extend(w);
    }
    // Videos (T-116, D-180): lists hold them beside the pictures when this build plays them.
    blik_core::scan::set_list_videos(cfg!(feature = "video") && loaded.plugins_video);
    // Comic books (T-182, D-237): a folder's list holds them, shown by their first page.
    blik_core::scan::set_list_books(cfg!(feature = "comics"));
    // Camera RAWs (T-053, D-286): a RAW without a same-named picture is listed, shown by its preview.
    blik_core::scan::set_list_raws(true);
    // URL pictures (T-064, D-134, D-128): `[plugins] http` and `[http] max_mb`, before any list is read.
    blik_core::source::configure_http(loaded.plugins_http, loaded.http_max_mb as u64);
    // Runtime targets saved from the tree (v0.5) sit OVER the config [targets], slot by slot.
    blik_core::config::overlay_targets_state(&mut loaded.targets, &mut loaded.warnings);
    for w in &loaded.warnings {
        eprintln!("blik: {w}");
    }
    // T-399 (D-380, DESIGN 43): the event log, `[log] events`
    blik_core::events::open(loaded.log_events, blik_core::config::state_dir());
    loaded
}

/// Bare `blik` resumes the last session (T-012, D-088): its folder goes into `flags` as if it had been
/// named; the file it was on comes back.
fn resume(flags: &mut Flags, loaded: &LoadedConfig, session: &Session) -> PathBuf {
    if !loaded.session_resume {
        usage_error("no file or directory given ([session] resume = false)");
    }
    match &session.last {
        Some(spot) if spot.dir.is_dir() => {
            flags.paths.push(spot.dir.clone());
            flags.recursive |= spot.recursive;
            spot.path()
        }
        Some(spot) => usage_error(&format!(
            "no file or directory given (the last folder {} is gone)",
            spot.dir.display()
        )),
        None => usage_error("no file or directory given (no earlier session to resume)"),
    }
}

/// The list the paths make: a book's pages, URLs and files as named, or a folder's pictures. `named_only`:
/// URLs are among them, or a controller names them later.
pub(crate) fn open_list(
    flags: &mut Flags,
    loaded: &LoadedConfig,
    named_only: bool,
    headers: &Headers,
) -> Opened {
    let session = if loaded.session_resume {
        blik_core::session::load()
    } else {
        Default::default()
    };
    if let Some(list) = &flags.playlist {
        return open_playlist(list, flags, headers);
    }
    let bare = flags.paths.is_empty() && !flags.idle();
    let resumed = bare.then(|| resume(flags, loaded, &session));
    flags.recursive |= loaded.view_recursive;
    // A comic archive (T-086, DESIGN 26): one argument named .cbz / .cbr / .cbt / .cb7, its pages
    // in natural order, read from the book (the format from its content).
    let book = (flags.paths.iter()).any(|p| blik_core::archive::is_book_name(p) && p.is_file());
    if book && flags.paths.len() > 1 {
        usage_error("a comic archive opens alone (one book, no other files)");
    }
    if book {
        open_book(&flags.paths[0], flags.verbose)
    } else if named_only {
        open_named(flags, headers)
    } else {
        open_files(flags, loaded, &session, resumed)
    }
}

fn open_book(path: &Path, verbose: bool) -> Opened {
    if !cfg!(feature = "comics") {
        usage_error(blik_core::archive::NOTE_NO_COMICS);
    }
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let (sources, order) = book_sources(&path).unwrap_or_else(|e| blik_core::os::end_start(&e, 1));
    if verbose {
        println!("blik: book {} pages {}:", path.display(), sources.len());
        for (i, p) in sources.iter().enumerate() {
            if let Source::Archive { name, .. } = p {
                println!("  {i}: {name}");
            }
        }
    }
    Opened {
        sources,
        start: 0,
        cur_dir: absolute_dir(path.parent().unwrap_or(Path::new("."))),
        on_dir: false,
        folder_list: false,
        book: Some((path, order)),
    }
}

/// `--playlist=FILE`: what the list names, in its order; a relative path is one beside the list, as mpv has it.
fn list_sources(list: &Path, headers: &Headers) -> Result<Vec<Source>, String> {
    let text = blik_core::os::read_text_given(list).map_err(|e| e.to_string())?;
    let beside = list.parent().unwrap_or(Path::new(""));
    let lines = blik_core::turns::list_lines(&text, beside)?;
    let (fields, nobody) = headers.for_list(lines.iter().map(|l| &*l.target));
    if let Some(why) = nobody {
        eprintln!("blik: --http-header-fields: {why}");
    }
    let source = |l: &blik_core::turns::ListLine| match Source::from_arg(&l.target, &fields) {
        Source::File(p) => Source::File(beside.join(p)),
        url => url,
    };
    let sources: Vec<Source> = lines.iter().map(|l| source(l).turned(l.turn)).collect();
    if sources.is_empty() {
        return Err("no item in it".to_string());
    }
    if !cfg!(feature = "http") && sources.iter().any(|s| s.path().is_none()) {
        return Err(blik_core::source::NOTE_NO_HTTP.to_string());
    }
    Ok(sources)
}

/// Says it when addresses of further servers go without the header fields (D-469).
fn say_who_gets(headers: &Headers, sources: &[Source]) {
    let without =
        |s: &&Source| matches!(s.plain(), Source::Url { headers, .. } if headers.is_empty());
    let n = sources.iter().filter(without).count();
    if let Some(server) = headers.server().filter(|_| n > 0) {
        eprintln!(
            "blik: --http-header-fields go to {server} only, {n} address(es) are of another server"
        );
    }
}

fn open_playlist(list: &Path, flags: &Flags, headers: &Headers) -> Opened {
    let sources = list_sources(list, headers)
        .unwrap_or_else(|e| usage_error(&format!("--playlist {}: {e}", list.display())));
    say_who_gets(headers, &sources);
    if flags.verbose {
        println!(
            "blik: {} items of the list {}",
            sources.len(),
            list.display()
        );
    }
    let first = sources.iter().find_map(|s| s.path()?.parent());
    Opened {
        cur_dir: absolute_dir(first.unwrap_or(Path::new("."))),
        sources,
        start: 0,
        on_dir: false,
        folder_list: false,
        book: None,
    }
}

fn open_named(flags: &Flags, headers: &Headers) -> Opened {
    if flags.names_urls() && !cfg!(feature = "http") {
        usage_error(blik_core::source::NOTE_NO_HTTP);
    }
    let mut sources = Vec::new();
    for p in &flags.paths {
        match p.to_str() {
            Some(u) if blik_core::source::is_url(u) => sources.push(Source::from_arg(u, headers)),
            _ if p.is_dir() => usage_error(&format!(
                "{}: a folder cannot be listed with URLs - name its files",
                p.display()
            )),
            _ => sources.push(Source::File(p.clone())),
        }
    }
    say_who_gets(headers, &sources);
    if flags.verbose {
        println!(
            "blik: {} items (a URL list or an idle IPC start)",
            sources.len()
        );
    }
    Opened {
        sources,
        start: 0,
        cur_dir: absolute_dir(Path::new(".")),
        on_dir: false,
        folder_list: false,
        book: None,
    }
}

fn open_files(
    flags: &Flags,
    loaded: &LoadedConfig,
    session: &Session,
    resumed: Option<PathBuf>,
) -> Opened {
    let (paths, single) = (&flags.paths, flags.single);
    let (mut files, mut start) =
        resolve_sources(paths, single, flags.recursive).unwrap_or_else(|e| usage_error(&e));
    let alone = paths.len() == 1 && !single;
    let folder_list = alone && blik_core::scan::image_set(&paths[0]).is_none();
    // A pair is two arguments: one that blik does not list (not a picture, missing) would shift
    // every pair after it, so it refuses instead.
    if flags.compare_pairs && files != *paths {
        usage_error(&format!(
            "--compare-pairs: {} of {} arguments are pictures blik lists",
            files.len(),
            paths.len()
        ));
    }
    // A DIRECTORY with no images is a legal start (v0.5: the tree is how the user leaves it); anything
    // else that resolved to nothing is an error as before.
    let on_dir = alone && paths[0].is_dir();
    if files.is_empty() && !on_dir {
        blik_core::os::end_start(&format!("no images in {}", paths[0].display()), 1);
    }
    let cur_dir = if on_dir {
        absolute_dir(&paths[0])
    } else {
        absolute_dir((files.first().and_then(|f| f.parent())).unwrap_or(Path::new(".")))
    };
    // Sort a SCANNED folder (a single dir, or a single file's folder) by the configured order. An explicit
    // multi-file playlist keeps its given order; --single is a one-item list. Keep `start` on the opened file.
    if alone {
        let anchor = files.get(start).cloned();
        blik_core::sort_paths(&mut files, loaded.sort, loaded.sort_reverse);
        start = anchor
            .and_then(|a| files.iter().position(|f| *f == a))
            .unwrap_or(0);
    }
    // A folder opened by itself returns to its remembered file (T-012): the bare resume's last
    // file, else this folder's entry. A file named on the command line always wins (not a dir).
    if on_dir && loaded.session_resume {
        let want = resumed.or_else(|| session.cursor_for(&cur_dir).map(|rel| paths[0].join(rel)));
        start = want
            .and_then(|w| files.iter().position(|f| *f == w))
            .unwrap_or(start);
    }
    if flags.verbose {
        println!("blik: {} images (start {}):", files.len(), start);
        for (i, f) in files.iter().enumerate() {
            let mark = if i == start { '>' } else { ' ' };
            println!("{mark} {i}: {}", f.display());
        }
    }
    Opened {
        sources: files.into_iter().map(Source::File).collect(),
        start,
        cur_dir,
        on_dir,
        folder_list,
        book: None,
    }
}

/// `--selftest`: the browse benchmark on the start's own list.
pub(crate) fn browse_selftest(sources: &[Source], start: usize, cache_mb: usize) {
    if sources.is_empty() {
        eprintln!("blik: --selftest needs a folder with images");
        std::process::exit(1);
    }
    let cache_bytes = cache_mb * 1024 * 1024;
    let list = || Playlist::new(sources.to_vec(), start);
    println!("=== browse (dwell 150ms: prefetch runs ahead -> should be near-zero) ===");
    run_selftest(list(), 20, 150, cache_bytes);
    println!("=== scrub (no dwell: worst case ~ one decode each) ===");
    run_selftest(list(), 20, 0, cache_bytes);
    println!("=== race (rapid focus jumps: in-flight handoff, newest wins) ===");
    run_race(list(), cache_bytes);
}

/// `[plugins] ipc = false` (T-066, D-128) refuses `--input-ipc-server` loudly, as a build without it does.
pub(crate) fn check_ipc(flags: &Flags, loaded: &LoadedConfig) {
    if flags.mpv.ipc.is_some() && !loaded.plugins_ipc {
        eprintln!(
            "blik: --input-ipc-server: the socket is off in the config ([plugins] ipc = false)"
        );
        std::process::exit(2);
    }
}

/// The IPC socket (T-063) before the window: a controller polls for the file right after it starts blik.
/// After every usage error, so a bad command line leaves no socket behind.
#[cfg(feature = "ipc")]
pub(crate) fn ipc_socket(
    flags: &Flags,
    loaded: &LoadedConfig,
) -> Option<(std::os::unix::net::UnixListener, PathBuf)> {
    if let Some(path) = &flags.mpv.ipc {
        return match ipc::bind(path) {
            Ok(l) => Some((l, path.clone())),
            Err(e) => {
                eprintln!("blik: {e}");
                std::process::exit(1);
            }
        };
    }
    // `[ipc] server = "auto"` (T-066): a socket on every start, no flag needed; a failure warns and
    // blik starts without one (a convenience, not a controller waiting on it).
    if !loaded.ipc_server_auto || !loaded.plugins_ipc {
        return None;
    }
    match auto_socket_path().and_then(|p| ipc::bind(&p).map(|l| (l, p))) {
        Ok((l, p)) => {
            if flags.verbose {
                println!("blik: ipc socket {}", p.display());
            }
            Some((l, p))
        }
        Err(e) => {
            eprintln!("blik: {e}");
            None
        }
    }
}

/// Whether this build and this PC can play videos, which needs OpenGL.
pub(crate) fn plays_videos() -> bool {
    #[cfg(windows)]
    {
        static ENOUGH: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        cfg!(feature = "video")
            && *ENOUGH.get_or_init(|| {
                blik_core::os::opengl_version().is_some_and(|v| blik_core::os::opengl_is_enough(&v))
            })
    }
    #[cfg(not(windows))]
    cfg!(feature = "video")
}

/// The renderer the window gets, when the graphics card draws.
fn renderer_of(loaded: &LoadedConfig) -> Renderer {
    // D-179, T-117 (journal 0170): glow is the default only in builds that play videos.
    loaded.perf_renderer.unwrap_or(if plays_videos() {
        Renderer::Glow
    } else if cfg!(windows) {
        Renderer::Dx12
    } else {
        Renderer::Vulkan
    })
}

fn on_glow(loaded: &LoadedConfig) -> bool {
    loaded.perf_gpu && renderer_of(loaded) == Renderer::Glow
}

pub(crate) fn native_options(loaded: &LoadedConfig) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_app_id("blik")
            .with_title("blik")
            .with_icon(crate::cats::picture(blik_core::icon::picked()))
            // an HDR video lies beneath the window there
            .with_transparent(cfg!(target_os = "macos") && on_glow(loaded) && loaded.view_hdr),
        renderer: if on_glow(loaded) {
            eframe::Renderer::Glow
        } else {
            eframe::Renderer::Wgpu
        },
        wgpu_options: if loaded.perf_gpu {
            gpu_renderer(renderer_of(loaded))
        } else {
            cpu_renderer()
        },
        // D-318 (T-245): no dither noise by screen position; an in-between value of a scaled picture or
        // a video tile rounds to nearest, the same at every place on screen
        dithering: false,
        ..Default::default()
    }
}

/// What the tiles of a start show, checked before a window opens.
#[cfg(feature = "video")]
pub(crate) struct TilesStart {
    /// The videos among the files (`--tiles`).
    files: Vec<std::ffi::OsString>,
    screens: Option<Vec<blik_core::clip_screens::Screen>>,
    how: blik_core::clip_screens::Match,
    picks_out: Option<(PathBuf, std::fs::File)>,
}

#[cfg(feature = "video")]
impl TilesStart {
    pub(crate) fn of(flags: &Flags, loaded: &LoadedConfig, playlist: &Playlist) -> TilesStart {
        use blik_core::clip_screens::Match;
        let files: Vec<_> = playlist
            .items()
            .iter()
            .filter_map(|it| video_path(&it.source))
            .map(|p| p.as_os_str().to_owned())
            .collect();
        // `--tiles` (T-161, D-226)
        if flags.tiles.is_some() {
            let why = if !loaded.plugins_video {
                Some("videos are off ([plugins] video = false)")
            } else if !on_glow(loaded) {
                Some(video_tiles::need_glow())
            } else if files.is_empty() && !flags.idle() {
                Some("none of the files is a video")
            } else {
                None
            };
            if let Some(why) = why {
                eprintln!("blik: --tiles: {why}");
                std::process::exit(2);
            }
        }
        let how = (flags.clips_by_time).map_or(Match::Frame, |start| Match::Time { start });
        TilesStart {
            files,
            screens: (flags.clip_screens.as_ref()).map(|f| clip_screens(f, how, loaded)),
            how,
            picks_out: flags.clip_picks.as_ref().map(|f| clip_picks_file(f)),
        }
    }
}

/// `--clip-screens FILE` (T-216): the list checked whole before a window opens, a fault with its line.
#[cfg(feature = "video")]
fn clip_screens(
    f: &Path,
    how: blik_core::clip_screens::Match,
    loaded: &LoadedConfig,
) -> Vec<blik_core::clip_screens::Screen> {
    use blik_core::clip_screens::{parse, LEAST, MOST};
    let refuse = |why: &str| -> ! {
        eprintln!("blik: --clip-screens {}: {why}", f.display());
        std::process::exit(2)
    };
    if !loaded.plugins_video {
        refuse("videos are off ([plugins] video = false)");
    }
    if !on_glow(loaded) {
        refuse(video_tiles::need_glow());
    }
    let text = blik_core::os::read_text_given(f).unwrap_or_else(|e| refuse(&e.to_string()));
    let most = loaded.video_tiles.clamp(LEAST, MOST);
    parse(&text, how, f.parent(), most, |p| Path::new(p).is_file()).unwrap_or_else(|e| refuse(&e))
}

/// `--clip-picks FILE` (T-219): made new before a window opens; an existing file is refused (D-019).
#[cfg(feature = "video")]
fn clip_picks_file(f: &Path) -> (PathBuf, std::fs::File) {
    let made = std::fs::OpenOptions::new()
        .append(true)
        .create_new(true)
        .open(f);
    match made {
        Ok(file) => (f.to_path_buf(), file),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            eprintln!(
                "blik: --clip-picks {}: already there; blik never overwrites a file (D-019)",
                f.display()
            );
            std::process::exit(2)
        }
        Err(e) => {
            eprintln!("blik: --clip-picks {}: {e}", f.display());
            std::process::exit(2)
        }
    }
}

impl App {
    /// The list this start opened: whether it follows its folder, a book's way back, and nothing to
    /// remember when a controller or URLs made it.
    pub(crate) fn told_list(
        &mut self,
        named_only: bool,
        recursive: bool,
        folder_list: bool,
        book: Option<(PathBuf, Result<bool, String>)>,
    ) {
        self.cur_recursive = recursive;
        if folder_list {
            if let Some(why) = self.start_watch() {
                let line = format!("{}: {why}", self.cur_dir.display());
                self.status = Some(match self.status.take() {
                    Some(s) => format!("{s} ({why})"),
                    None => line,
                });
            }
        }
        // alt+Up from a book on the command line loads its folder (T-182, D-237), and the
        // line says so (T-189, D-239).
        if let Some((book, order)) = book {
            let n = self.playlist.items().len();
            self.book_opened(&book, n, order);
            self.book_return = Some(BookReturn {
                dir: self.cur_dir.clone(),
                recursive: false,
                book,
            });
        }
        if named_only {
            // A controller's list or URLs: no folder to remember or show in the tree.
            self.session_resume = false;
            self.tree.open = false;
        }
    }

    /// The flags a window follows once it is there.
    pub(crate) fn told_flags(&mut self, flags: &Flags, ask_chrome: bool) {
        self.first_run = ask_chrome;
        self.icon = blik_core::icon::picked();
        self.cats.pick = self.icon;
        self.cats.ask = ask_chrome && blik_core::icon::can_pick();
        if ask_chrome && flags.verbose {
            println!("blik: first-run: asking the chrome mode");
        }
        if let Some(secs) = flags.mpv.duration {
            self.set_display_duration(secs);
        }
        if flags.compare_pairs {
            // the count was checked before; a refusal here still shows its line
            if let Err(e) = self.compare_pairs_start() {
                self.alert(e);
            }
        }
        // D-244: a controller's socket (the flag, never `[ipc] server = "auto"`) keeps the last video's
        // last frame
        self.controlled = flags.mpv.ipc.is_some();
        self.take_last_view();
    }

    /// mpv's own folder, profile and log, and the tiles; their cores start in the first frame (T-161).
    #[cfg(feature = "video")]
    pub(crate) fn told_tiles(&mut self, flags: &Flags, tiles: TilesStart, headers: &Headers) {
        self.mpv_cfg = video::MpvConfig {
            dir: flags.mpv.mpv_config.clone(),
            profile: flags.mpv.mpv_profile.clone(),
            log_file: flags.mpv.log_file.clone(),
        };
        if let Some(sound) = flags.tile_sound {
            self.tiles_cfg.sound = sound;
        }
        self.tile_starter = flags.tile_starter;
        self.tiles_cfg.bar_start_hidden = flags.tiles_bar_hidden;
        self.tiles_flags = video_tiles::OwnFlags {
            headers: headers.clone(),
            duration: flags.mpv.duration,
            // the window's own tiles log at PATH-tileN (D-255)
            log_file: None,
        };
        self.clip_picks_out = tiles.picks_out;
        if let Some(layout) = flags.tiles {
            if let Some(l) = layout {
                self.tiles_cfg.layout = l;
            }
            self.tiles_open(tiles.files, false);
        }
        if let Some(screens) = tiles.screens {
            if let Err(e) = self.clip_screens_open(screens, tiles.how, false) {
                self.alert(e);
            }
        }
    }
}
