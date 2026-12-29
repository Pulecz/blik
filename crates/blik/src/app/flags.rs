//! The command line read into [`Flags`], refused where two flags do not go together, and the starts that open no window: the
//! subcommands, `init`, `--tile-into` and the self-tests.

use super::args::{
    features_line, key_profile, parse_tile_sound, tiles_layout, usage_error, MpvFlags,
};
use super::selftests::{
    run_selftest_collage, run_selftest_cull, run_selftest_decode, run_selftest_thumbs,
};
use crate::cli;
#[cfg(all(feature = "ipc", feature = "video"))]
use crate::tile_into;
use crate::usage;
use crate::words::{self, Word, Words};
use blik_core::KeyProfile;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// What the command line asks for.
#[derive(Default)]
pub(crate) struct Flags {
    pub(crate) init: bool,
    /// `--selftest`: the browse benchmark. The four after it have their own folder rules.
    pub(crate) selftest: bool,
    selftest_cull: bool,
    selftest_thumbs: bool,
    selftest_collage: bool,
    selftest_decode: bool,
    pub(crate) single: bool,
    pub(crate) recursive: bool,
    pub(crate) grid: bool,
    pub(crate) compare_pairs: bool,
    /// `--tiles[=LAYOUT]` (T-161, D-226): `Some(None)` = the config's `[video] tiles_layout`.
    pub(crate) tiles: Option<Option<blik_core::collage::Layout>>,
    /// `--tile-into=SOCK` (T-169, D-227): a helper asking the tiles window on SOCK for a tile.
    tile_into: Option<PathBuf>,
    /// `--clip-screens FILE` (T-216, D-291): ffmpegger's screens of labelled clips, as tiles.
    pub(crate) clip_screens: Option<PathBuf>,
    /// `--clips-by-time[=SECONDS]` (T-530).
    pub(crate) clips_by_time: Option<f64>,
    /// `--clip-picks FILE` (T-219): each pick on clip screens appended to FILE, made new.
    pub(crate) clip_picks: Option<PathBuf>,
    /// `--tile-view` (T-208, D-260): the helper's tile is a blik view, not a bare mpv.
    tile_view: bool,
    /// `--tile-sound=all|focused` (T-176, D-230): over `[video] tile_sound` for this window.
    pub(crate) tile_sound: Option<blik_core::config::TileSound>,
    /// `--tiles-bar-hidden` (T-403, D-383): the tiles window starts with its bar away.
    pub(crate) tiles_bar_hidden: bool,
    /// `--tile-starter=PID` (T-251): the `--tile-into` helper that started this tiles window.
    pub(crate) tile_starter: Option<u32>,
    pub(crate) verbose: bool,
    pub(crate) no_gpu: bool,
    pub(crate) keys: Option<KeyProfile>,
    pub(crate) config: Option<PathBuf>,
    pub(crate) paths: Vec<PathBuf>,
    /// `--playlist=FILE` (T-553): the list's files, as `loadlist` takes them.
    pub(crate) playlist: Option<PathBuf>,
    pub(crate) mpv: MpvFlags,
    /// The first flag on the line that is not `--config`.
    first: Option<String>,
}

/// What a command runs: its name, the words after it, the file of `--config`; back comes the exit code.
type Command = fn(&str, &mut Words, Option<&Path>) -> i32;

/// A subcommand (`blik shrink ...`, v0.7), `init` apart: that one needs no more than its name.
fn command(word: &str) -> Option<Command> {
    Some(match word {
        "shrink" | "convert" | "strip" | "orient" | "optimize" | "recompress" => cli::run,
        // organize in place (D-074)
        "rename" | "datefolders" | "fixext" | "rawsplit" => cli::run_organize,
        // read-only folder inspection (D-076)
        "check" | "stats" | "dupes" => cli::run_inspect,
        "pack" => |_, rest, config| cli::run_pack(rest, config),
        "sheet" => |_, rest, config| cli::run_sheet(rest, config),
        "theme" => |_, rest, _| cli::run_theme(&rest.rest_as_text()),
        "undo" => |_, rest, _| cli::run_undo(&rest.rest_as_text()),
        // a web page's link, from the desktop (T-620)
        "link" => |_, rest, config| cli::run_link(&rest.rest_as_text(), config),
        _ => return None,
    })
}

impl Flags {
    /// The command line, a wrong one refused. None when it asked a question that is answered (`--help`,
    /// `--version`); a subcommand runs here and ends the process.
    pub(crate) fn read() -> Option<Flags> {
        let mut f = Flags::default();
        let mut args = Words::new(std::env::args_os().skip(1).collect());
        while let Some(word) = args.next().unwrap_or_else(|e| usage_error(&e)) {
            if let Word::Flag(a, _) = &word {
                if a != "--config" && f.first.is_none() {
                    f.first = Some(a.clone());
                }
            }
            let a = match word {
                Word::Flag(a, None) => a,
                Word::Flag(a, Some(value)) => {
                    f.with_value(&a, value);
                    continue;
                }
                Word::Name(name) => {
                    f.name(name, &mut args);
                    continue;
                }
            };
            // the value of a flag spelled in two words
            let mut value = |missing: &str| args.value().unwrap_or_else(|| usage_error(missing));
            let text = |v| words::text(&a, v).unwrap_or_else(|e| usage_error(&e));
            match a.as_str() {
                "--help" | "-h" => {
                    let all = args.value().is_some_and(|w| w == "all");
                    print_text!("{}", if all { usage::full() } else { usage::short() });
                    return None;
                }
                "--version" | "-V" => {
                    println!("blik {} ({})", env!("CARGO_PKG_VERSION"), features_line());
                    return None;
                }
                "--selftest" => f.selftest = true,
                "--selftest-cull" => f.selftest_cull = true,
                "--selftest-thumbs" => f.selftest_thumbs = true,
                "--selftest-collage" => f.selftest_collage = true,
                "--selftest-decode" => f.selftest_decode = true,
                "--single" => f.single = true,
                "--recursive" | "-r" => f.recursive = true,
                "--grid" => f.grid = true,
                "--compare-pairs" => f.compare_pairs = true,
                "--tiles" => f.tiles = Some(None),
                "--tiles-bar-hidden" => f.tiles_bar_hidden = true,
                "--tile-view" => f.tile_view = true,
                "--clip-screens" => {
                    let file = value("--clip-screens needs the screens' list file");
                    f.clip_screens = Some(PathBuf::from(file));
                }
                "--playlist" => {
                    let file = value("--playlist needs the list file");
                    f.playlist = Some(PathBuf::from(file));
                }
                "--clips-by-time" => f.clips_by_time = Some(0.0),
                "--clip-picks" => {
                    let file = value("--clip-picks needs the file the picks go to");
                    f.clip_picks = Some(PathBuf::from(file));
                }
                "--tile-into" => {
                    let window = value("--tile-into needs the tiles window's socket");
                    f.tile_into = Some(PathBuf::from(window));
                }
                "--tile-sound" => {
                    let name = value("--tile-sound needs all or focused");
                    f.tile_sound = Some(parse_tile_sound(&text(name)));
                }
                "--verbose" | "-v" => f.verbose = true,
                "--no-gpu" => f.no_gpu = true,
                "--keys" => {
                    let name = value(&format!(
                        "--keys needs a profile name ({})",
                        KeyProfile::NAMES.join(", ")
                    ));
                    f.keys = Some(key_profile(&text(name)));
                }
                "--config" => f.config = Some(PathBuf::from(value("--config needs a PATH"))),
                "--input-ipc-server"
                | "--image-display-duration"
                | "--http-header-fields"
                | "--mpv-config"
                | "--mpv-profile"
                | "--log-file" => {
                    let v = value(&format!("{a} needs a value"));
                    f.mpv.set(&a, v);
                }
                flag => usage_error(&words::unknown(flag, None)),
            }
        }
        if f.init && (f.first.is_some() || f.config.is_some() || !f.paths.is_empty()) {
            usage_error("init takes no flag and no name: it writes the settings file blik reads at every start");
        }
        Some(f)
    }

    /// A word that is no flag. A command is the first of them; `--config` may precede it, and any other flag there is the
    /// window's and refused (T-622: `blik -r check DIR` looked at DIR alone). A file literally named init opens as
    /// `./init`, or after `--`.
    fn name(&mut self, name: OsString, rest: &mut Words) {
        let first = self.paths.is_empty() && !self.init && !rest.names_only();
        if let Some(word) = name.to_str().filter(|_| first) {
            let run = command(word);
            let known = run.is_some() || word == "init";
            if let Some(flag) = self.first.as_ref().filter(|_| known) {
                usage_error(&format!(
                    "{flag} stands before {word}, where only --config may: a command's own flags come after it. A \
                     picture named {word} opens as ./{word}"
                ));
            }
            if word == "init" {
                self.init = true;
                return;
            }
            if let Some(run) = run {
                std::process::exit(run(word, rest, self.config.as_deref()));
            }
        }
        self.paths.push(PathBuf::from(name));
    }

    /// `--name=value`: blik's own flags first, then mpv's (T-063), as a controller that drives mpv passes them.
    fn with_value(&mut self, name: &str, value: OsString) {
        let text = |v| words::text(name, v).unwrap_or_else(|e| usage_error(&e));
        match name {
            // a key profile over the config's keys (T-080, D-154)
            "--keys" => self.keys = Some(key_profile(&text(value))),
            "--tiles" => self.tiles = Some(Some(tiles_layout(&text(value)))),
            "--tile-into" => self.tile_into = Some(PathBuf::from(value)),
            "--clip-screens" => self.clip_screens = Some(PathBuf::from(value)),
            "--playlist" => self.playlist = Some(PathBuf::from(value)),
            "--config" => self.config = Some(PathBuf::from(value)),
            "--clips-by-time" => match text(value).parse() {
                Ok(s) if f64::is_finite(s) && s >= 0.0 => self.clips_by_time = Some(s),
                _ => usage_error("--clips-by-time=SECONDS: a number of seconds, 0 or more"),
            },
            "--clip-picks" => self.clip_picks = Some(PathBuf::from(value)),
            "--tile-sound" => self.tile_sound = Some(parse_tile_sound(&text(value))),
            "--tile-starter" => {
                let value = text(value);
                match value.parse::<u32>() {
                    Ok(p) if p > 0 => self.tile_starter = Some(p),
                    _ => usage_error(&format!("--tile-starter: '{value}' is not a pid")),
                }
            }
            _ => self.mpv.set(name, value),
        }
    }

    /// Any of the five, which open no window.
    fn any_selftest(&self) -> bool {
        self.selftest
            || self.selftest_cull
            || self.selftest_thumbs
            || self.selftest_collage
            || self.selftest_decode
    }

    /// An IPC socket with nothing named waits for its controller's `loadlist`, like mpv's --idle (T-063);
    /// clip screens show their own files over an empty list (T-216), no session resumed.
    pub(crate) fn idle(&self) -> bool {
        (self.mpv.ipc.is_some() || self.clip_screens.is_some())
            && self.paths.is_empty()
            && self.playlist.is_none()
    }

    /// URLs on the command line (T-074): one list in the given order, files among them as named.
    pub(crate) fn names_urls(&self) -> bool {
        (self.paths.iter()).any(|p| p.to_str().is_some_and(blik_core::source::is_url))
    }

    /// T-386 (D-370, DESIGN 42): the shown picture's bytes read on a thread from here, so a network
    /// mount's read overlaps the config, the folder scan and the window; the first decode takes them.
    /// Only a plain viewer start on one picture file (a usage error later exits with the thread).
    pub(crate) fn preread(&self) {
        let headless = self.init || self.any_selftest() || self.tile_into.is_some();
        let other_view =
            self.grid || self.compare_pairs || self.tiles.is_some() || self.clip_screens.is_some();
        if headless || other_view || self.names_urls() {
            return;
        }
        if let [picture] = self.paths.as_slice() {
            if blik_core::scan::is_image(picture) {
                blik_core::source::preread(picture);
            }
        }
    }

    /// The flags of the tiles, for a tiles window and for the helper alike.
    pub(crate) fn check_tile_flags(&self) {
        let video = cfg!(feature = "video");
        let (tiles, into) = (self.tiles.is_some(), self.tile_into.is_some());
        if self.tile_sound.is_some() && !video {
            usage_error("--tile-sound: videos not compiled in (cargo feature `video`)");
        }
        if self.tiles_bar_hidden && !video {
            usage_error("--tiles-bar-hidden: videos not compiled in (cargo feature `video`)");
        }
        if self.tiles_bar_hidden && !tiles && !into {
            usage_error("--tiles-bar-hidden goes with --tiles or --tile-into=SOCK");
        }
        // D-383: the flag needs the bar's hide mode; checked by the helper too, whose window's errors
        // go nowhere
        if self.tiles_bar_hidden
            && blik_core::config::load(self.config.as_deref()).video_tiles_bar_hide_secs <= 0.0
        {
            usage_error(
                "--tiles-bar-hidden needs the bar's hide mode: [video] tiles_bar_hide_secs is 0",
            );
        }
        if self.tile_view && !into {
            usage_error("--tile-view goes with --tile-into=SOCK");
        }
        if self.tile_starter.is_some() && (!tiles || into) {
            usage_error("--tile-starter goes with --tiles (a --tile-into helper sets it)");
        }
    }

    /// `--tile-into` (T-169, D-227): the helper; no window, no player of its own. Ends the process.
    pub(crate) fn run_tile_into(&self) {
        let Some(window) = self.tile_into.as_ref() else {
            return;
        };
        if window.as_os_str().is_empty() {
            usage_error("--tile-into needs the tiles window's socket");
        }
        if self.playlist.is_some() {
            usage_error(
                "--tile-into takes no --playlist: send the list to the tile's socket (loadlist)",
            );
        }
        if self.tiles.is_some()
            || self.clip_screens.is_some()
            || self.clip_picks.is_some()
            || self.grid
            || self.compare_pairs
            || self.single
            || self.init
            || self.any_selftest()
        {
            usage_error(
                "--tile-into takes no --tiles, --clip-screens, --clip-picks, --grid, --compare-pairs, --single or selftest",
            );
        }
        #[cfg(all(feature = "ipc", feature = "video"))]
        {
            let all: Vec<OsString> = std::env::args_os().skip(1).collect();
            // the tile's own header fields and duration go with its open (D-232)
            let flags = blik_core::ipc::TileFlags {
                headers: blik_core::source::ServerFields::new(self.mpv.headers.clone()),
                duration: self.mpv.duration,
                log_file: (self.mpv.log_file.as_ref()).map(|p| p.to_string_lossy().into_owned()),
                view: self.tile_view,
            };
            std::process::exit(tile_into::run(
                window,
                self.mpv.ipc.as_deref(),
                &self.paths,
                &flags,
                &all,
                self.verbose,
            ));
        }
        #[cfg(not(all(feature = "ipc", feature = "video")))]
        usage_error("--tile-into: needs the cargo features `ipc` and `video`");
    }

    /// What a window shows beside a plain list: compare pairs, tiles, clip screens. Each names its files.
    pub(crate) fn check_views(&self) {
        let video = cfg!(feature = "video");
        if self.paths.is_empty() && self.any_selftest() {
            usage_error("a self-test needs the folder or the file to test on");
        }
        if self.playlist.is_some()
            && (!self.paths.is_empty()
                || self.tiles.is_some()
                || self.clip_screens.is_some()
                || self.compare_pairs
                || self.single
                || self.recursive
                || self.any_selftest())
        {
            usage_error("--playlist takes no other file, --tiles, --clip-screens, --compare-pairs, --single, --recursive or self-test");
        }
        // `--compare-pairs` (T-159, D-217): every argument one picture, in pairs, nothing scanned.
        if self.compare_pairs {
            let n = self.paths.len();
            if n < 2 || !n.is_multiple_of(2) {
                usage_error(&format!(
                    "--compare-pairs needs an even count of pictures, got {n}"
                ));
            }
            if self.grid || self.single || self.recursive {
                usage_error("--compare-pairs takes no --grid, --single or --recursive");
            }
            if let Some(dir) = self.paths.iter().find(|p| p.is_dir()) {
                usage_error(&format!(
                    "--compare-pairs: {} is a folder - name its pictures",
                    dir.display()
                ));
            }
        }
        if self.tiles.is_some() {
            if !video {
                usage_error("--tiles: videos not compiled in (cargo feature `video`)");
            }
            if self.compare_pairs || self.grid {
                usage_error("--tiles takes no --compare-pairs or --grid");
            }
            // with a socket and no file the window waits for `blik --tile-into` (T-169)
            if self.paths.is_empty() && self.mpv.ipc.is_none() {
                usage_error(
                    "--tiles needs the videos to play (or --input-ipc-server=SOCK to wait for tiles)",
                );
            }
        }
        if self.clip_screens.is_some() {
            if !video {
                usage_error("--clip-screens: videos not compiled in (cargo feature `video`)");
            }
            if self.tiles.is_some() || self.compare_pairs || self.grid || !self.paths.is_empty() {
                usage_error(
                    "--clip-screens takes no other file, --tiles, --compare-pairs or --grid",
                );
            }
        }
        if self.clips_by_time.is_some() && self.clip_screens.is_none() {
            usage_error("--clips-by-time needs --clip-screens FILE");
        }
        if self.clip_picks.is_some() {
            if !video {
                usage_error("--clip-picks: videos not compiled in (cargo feature `video`)");
            }
            // the screens come from the command line or a controller's `loadlist FILE clip-screens`
            if self.clip_screens.is_none() && self.mpv.ipc.is_none() {
                usage_error("--clip-picks needs --clip-screens FILE or --input-ipc-server=SOCK");
            }
        }
        // a self-test names its folder; only a window resumes the last session
        if self.paths.is_empty()
            && !self.idle()
            && (self.selftest || self.selftest_cull || self.selftest_thumbs || self.selftest_decode)
        {
            usage_error("no file or directory given");
        }
    }

    /// The headless self-tests that want a folder and no list (`--selftest` runs on the start's list). Ends
    /// the process when one was asked for.
    pub(crate) fn run_selftests(&self) {
        let config = self.config.as_deref();
        let dir = |refusal: &str| -> &Path {
            let dir = &self.paths[0];
            if !dir.is_dir() {
                usage_error(refusal);
            }
            dir
        };
        // an optional second word, a number
        let number = |refusal: &str| -> Option<usize> {
            let word = self.paths.get(1)?;
            match word.to_str().and_then(|s| s.parse().ok()) {
                Some(n) => Some(n),
                None => usage_error(refusal),
            }
        };
        // Destructive cull smoke on a throwaway sandbox (guarded by a sentinel inside run_selftest_cull).
        if self.selftest_cull {
            let dir = dir("--selftest-cull needs a directory (a .blik-cull-sandbox)");
            std::process::exit(run_selftest_cull(dir));
        }
        // READ ONLY: every image in a folder through the viewer's decoder.
        if self.selftest_decode {
            let dir = dir("--selftest-decode needs a directory");
            std::process::exit(run_selftest_decode(dir, config));
        }
        // READ ONLY (T-065): two pages decode at cell size inside cache_mb.
        if self.selftest_collage {
            let dir = dir("--selftest-collage needs a directory [count]");
            let refusal = "--selftest-collage [count] must be 1 to 24";
            let count = number(refusal).unwrap_or(6);
            if !(1..=24).contains(&count) {
                usage_error(refusal);
            }
            std::process::exit(run_selftest_collage(dir, count, config));
        }
        // READ ONLY: scan + decode throughput + flat RSS on a big folder. The second word caps the images
        // traversed (a bounded run still shows the RSS plateau).
        if self.selftest_thumbs {
            let dir = dir("--selftest-thumbs needs a directory [max_images]");
            let max = number("--selftest-thumbs [max] must be a number");
            std::process::exit(run_selftest_thumbs(dir, max, config));
        }
    }
}

/// `blik init` seeds the user config with the complete defaults (explicit, opt-in - never automatic).
pub(crate) fn init_config() {
    use blik_core::config::InitResult;
    match blik_core::config::init() {
        InitResult::Written(p) => println!("blik: wrote {}", p.display()),
        InitResult::Exists(p) => {
            println!(
                "blik: config already exists at {} (not overwritten)",
                p.display()
            )
        }
        InitResult::Failed(e) => {
            eprintln!("blik: init failed: {e}");
            std::process::exit(1);
        }
    }
}
