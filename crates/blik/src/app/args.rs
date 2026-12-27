//! The command line before the window: the help text, mpv's own flags, what the arguments open, and what the process sets for
//! itself first (memory, open files, the display's key).

use blik_core::{scan_dir_with, KeyProfile};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Resolve CLI paths into (image list, start index):
/// - many paths -> exactly those, images only, in arg order (mpv-style playlist);
/// - one dir -> its images (immediate folder, non-recursive);
/// - one file -> its folder's images, positioned at the file (the riffle design);
/// - one file + `single` -> just that file, skipping the folder scan (fast on huge/slow dirs).
pub(crate) fn resolve_sources(
    paths: &[PathBuf],
    single: bool,
    recursive: bool,
) -> Result<(Vec<PathBuf>, usize), String> {
    // An image set file (`SET.toml`, T-065): its listed pictures, in its order.
    if paths.len() == 1 {
        if let Some(set) = blik_core::scan::image_set(&paths[0]) {
            return set.map(|files| (files, 0));
        }
    }
    if paths.len() > 1 {
        // An explicit playlist in the given order; a DIRECTORY among the arguments (`blik *`) expands to
        // its images in place (with `recursive`, its subfolders too) - v0.5.1: they used to be dropped.
        let mut imgs: Vec<PathBuf> = Vec::new();
        for p in paths {
            if let Some(set) = blik_core::scan::image_set(p) {
                imgs.extend(set?);
            } else if p.is_dir() {
                imgs.extend(scan_dir_with(p, recursive));
            } else if blik_core::scan::is_listed(p) {
                imgs.push(p.clone());
            }
        }
        if imgs.is_empty() {
            return Err("no image files among the given arguments".into());
        }
        return Ok((imgs, 0));
    }
    let p = &paths[0];
    if single {
        return if p.is_file() {
            Ok((vec![p.clone()], 0))
        } else if p.is_dir() {
            Err(format!(
                "--single needs a file, not a directory: {}",
                p.display()
            ))
        } else {
            Err(format!("not found: {}", p.display()))
        };
    }
    if p.is_dir() {
        Ok((scan_dir_with(p, recursive), 0))
    } else if p.is_file() {
        let parent = p
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut files = scan_dir_with(parent, false);
        let found = files
            .iter()
            .position(|f| f.as_path() == p.as_path())
            .or_else(|| {
                let cp = p.canonicalize().ok()?;
                files
                    .iter()
                    .position(|f| f.canonicalize().ok().as_deref() == Some(cp.as_path()))
            });
        let start = match found {
            Some(i) => i,
            None => {
                // The named file is ALWAYS in the list: the folder scan admits only known extensions (the
                // decoder sniffs magic bytes, so `shot.jpeg.bak` still decodes) and may come back empty
                // (an unreadable folder) - either way the user asked for THIS file, never for "the first
                // image of the folder" instead.
                let name = p
                    .file_name()
                    .ok_or_else(|| format!("no file name: {}", p.display()))?;
                files.push(parent.join(name));
                files.len() - 1
            }
        };
        Ok((files, start))
    } else {
        Err(format!("not found: {}", p.display()))
    }
}

pub(crate) fn absolute_dir(dir: &Path) -> PathBuf {
    std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf())
}

/// The command-line usage (`--help`, and the tail of every usage error).
pub(crate) const USAGE: &str = "usage: blik [OPTIONS] [--] <file...|dir|http://URL...>
       blik init            write the complete default config (never overwrites an existing one)
       blik shrink -o DIR [OPTIONS] INPUT...    smaller copies into DIR (`blik shrink --help`)
       blik convert -o DIR --to FMT INPUT...    other-format copies into DIR (sources never touched)
       blik strip | orient -o DIR INPUT...      metadata-free / upright copies (`blik strip --help`)
       blik optimize -o DIR INPUT...            the same pixels in fewer bytes (JPEG, PNG)
       blik recompress -o DIR [--restore] INPUT...  JPEG <-> JPEG XL, the JPEG kept byte-exact
       blik rename | datefolders INPUT...       organize by capture date (dry run unless --apply)
       blik fixext | rawsplit INPUT...          right extensions / RAW halves into RAW/ (dry run)
       blik undo [LOG]                          reverse the newest rename / datefolders run
       blik check | stats INPUT...              find damaged files / what is in a folder
       blik dupes INPUT...                      exact + near-duplicate images (report only)
       blik pack --cbz | --pdf -o DIR INPUT...  each folder's images as one comic archive / PDF
       blik sheet -o DIR INPUT...               contact sheets: thumbnails + names, one JPEG per page
       blik theme NAME                          print a shipped theme's file, to start your own from
       blik --help | --version

  one file  opens its folder positioned at it (riffle); several files = a playlist; a dir = its images
  blik -- *    every name in the folder, also one that begins with a dash: after -- nothing is a flag
  no argument  reopens the last folder at the last image; a dir returns to its last image ([session])
  BOOK.cbz     a comic archive (.cbz / .cbr / .cbt / .cb7, the format from its content): its pages, view-only
  --recursive, -r  a directory loads its subfolders too (own images first, then each subfolder)
  --single         open just the one file, no folder scan (fast on a huge or slow folder)
  --grid           start in the thumbnail grid instead of the viewer
  --compare-pairs A1 B1 A2 B2 ...  open the files as compare pairs: A1 the reference, B1 the
                   active pane, next / prev move both to the next pair (an even count of files)
  --tiles[=grid|centre|best]  play the videos among the files side by side in this window, each
                   tile its own mpv with its own list ([video] tiles = 6 at most, more files dealt
                   over them); Tab / alt+arrows move the focus, double click fills, q closes a tile,
                   alt+l the next layout; with
                   --input-ipc-server=SOCK and no file the window waits for tiles (--tile-into)
  --clip-screens FILE  screens of labelled clips side by side, one screen at a time: FILE holds
                   PATH<TAB>LABEL lines, a blank line between screens, 2 to 6 clips a screen, the
                   first the reference (REF); PageDown / PageUp the next / previous screen, y picks
                   the focused tile, = marks no visible difference
  --clips-by-time[=SECONDS]  the clips of --clip-screens are whole videos of any frame rate: play,
                   pause, seek and step keep them on one moment of the reference, not on one frame
                   number, each screen begun SECONDS in; a line may be PATH<TAB>LABEL<TAB>OFFSET,
                   the clip shown OFFSET seconds further than the reference (or less, below 0)
  --clip-picks FILE  append each pick on clip screens to FILE (made new; an existing file is
                   refused), a line SCREEN<TAB>TILE<TAB>LABEL<TAB>PATH or SCREEN<TAB>same
  --tile-sound=all|focused  whose sound the tiles in this window play, over [video] tile_sound
                   (all: every tile; focused: the outlined one); a --tile-into helper passes it on
  --tiles-bar-hidden  the tiles window starts with its bar away until the pointer reaches its
                   edge (needs [video] tiles_bar_hide_secs above 0); a --tile-into helper passes it on
  --tile-into=SOCK [--input-ipc-server=OWN] [FILE ...]  a new tile in the tiles window answering on
                   SOCK (started when nothing answers there), its own socket OWN; waits until the
                   tile closes (a controller starts this in place of a player)
  --tile-view      with --tile-into: the tile is a blik view (viewer, grid, collage, slideshow, its
                   videos in blik's core; OWN speaks as a blik window's socket), not a bare mpv
  --tile-starter=PID  with --tiles (a --tile-into helper sets it on the window it starts): the
                   window quits when PID ends before any tile came
  --keys=mpv       mpv's keys where they show on a picture (> < Enter, f, Esc leaves fullscreen,
                   Space pause, Alt+arrows pan, F8 / Shift+Enter grid); blik's own keys stay
                   on the rest; a right click pauses, a middle click is the previous picture
  --playlist=FILE  the files and URLs a list names, one a line, in its order; a line `#BLIK-VIEW turn=90
                   mirror=1` before a picture shows it so (turn 0, 90, 180, 270 clockwise, mirror
                   0 or 1, done first), its file untouched
  --config PATH    use this config file for the run
  --no-gpu         draw on the CPU (Mesa lavapipe, package vulkan-swrast): no graphics-card memory,
                   zooming costs CPU ([perf] gpu = false does it always)
  --verbose, -v    print the resolved list, a first-paint timestamp, then each shown image, to stdout
  http(s)://URL    a picture over http or https, held in memory, view-only (several URLs and files =
                   one list; [plugins] http = false turns URLs off, [http] max_mb caps them)
  --input-ipc-server=PATH  a control socket speaking mpv's JSON protocol (loadlist, playlist-next,
                   observe_property, keybind, ...); with nothing named, blik starts empty and waits
  --image-display-duration=SECS|inf  mpv's slideshow: next picture every SECS (inf = hold)
  --http-header-fields='Name: value,...'  headers for the server of the first URL (a login)
  --mpv-config=DIR --mpv-profile=NAME  the mpv folder and profile videos use (default
                   ~/.config/blik/mpv): a video plays through libmpv with mpv's keys, mouse and
                   on-screen controls; blik keeps its file keys ([keys.video])
  --log-file=PATH  libmpv's own log of the video core (mpv's log-file, at least -v -v): the tiles
                   this window opens log to PATH-tileN, a --tile-into helper's tile to the
                   helper's PATH; the grid's previews never log; blik's own lines stay on stderr
  --selftest <dir|file>          headless scan + prefetch benchmark (read-only)
  --selftest-thumbs <dir> [max]  headless thumbnail-pool benchmark (read-only)
  --selftest-collage <dir> [count]  two collage pages decoded at cell size: time, memory (read-only)
  --selftest-decode <dir>        decode every image headless: ok / failed counts per format (read-only)
  --selftest-cull <sandbox>      headless cull round-trip (DESTRUCTIVE; needs a .blik-cull-sandbox file)";

/// mpv's flags blik takes (T-063, T-074): what a controller that drives mpv for pictures passes.
#[derive(Default)]
pub(crate) struct MpvFlags {
    /// `--input-ipc-server=PATH`.
    pub(crate) ipc: Option<PathBuf>,
    /// `--image-display-duration=SECS|inf`: `Some(None)` = inf.
    pub(crate) duration: Option<Option<f32>>,
    /// `--http-header-fields="Name: value,..."`, for the server of the first URL.
    pub(crate) headers: Vec<(String, String)>,
    /// `--mpv-config=DIR`: the mpv folder videos read (mpv.conf, input.conf, scripts/; D-180).
    pub(crate) mpv_config: Option<PathBuf>,
    /// `--mpv-profile=NAME`: a profile of that config applied to videos (the controller's uosc +
    /// thumbfast).
    pub(crate) mpv_profile: Option<String>,
    /// `--log-file=PATH` (T-203, D-255): libmpv's own log of the video core.
    pub(crate) log_file: Option<PathBuf>,
}

impl MpvFlags {
    pub(crate) fn set(&mut self, name: &str, value: OsString) {
        let text = |v| crate::words::text(name, v).unwrap_or_else(|e| usage_error(&e));
        match name {
            "--input-ipc-server" => {
                if !cfg!(feature = "ipc") {
                    usage_error("--input-ipc-server: IPC not compiled in (cargo feature `ipc`)");
                }
                if value.is_empty() {
                    usage_error("--input-ipc-server needs a PATH");
                }
                self.ipc = Some(PathBuf::from(value));
            }
            "--image-display-duration" => {
                match blik_core::source::parse_display_duration(&text(value)) {
                    Ok(d) => self.duration = Some(d),
                    Err(e) => usage_error(&e),
                }
            }
            "--http-header-fields" => {
                let fields = text(value);
                blik_core::os::hide_argument(&fields);
                match blik_core::source::parse_header_fields(&fields) {
                    Ok(h) => self.headers.extend(h),
                    Err(e) => usage_error(&e),
                }
            }
            "--mpv-config" | "--mpv-profile" => {
                if !cfg!(feature = "video") {
                    usage_error(&format!(
                        "{name}: videos not compiled in (cargo feature `video`)"
                    ));
                }
                if value.is_empty() {
                    usage_error(&format!("{name} needs a value"));
                }
                if name == "--mpv-config" {
                    self.mpv_config = Some(PathBuf::from(value));
                } else {
                    self.mpv_profile = Some(text(value));
                }
            }
            "--log-file" => {
                if !cfg!(feature = "video") {
                    usage_error("--log-file: videos not compiled in (cargo feature `video`)");
                }
                if value.is_empty() {
                    usage_error("--log-file needs a PATH");
                }
                // absolute: a --tile-into helper hands it to a window started in another folder
                let p = PathBuf::from(value);
                self.log_file = Some(std::path::absolute(&p).unwrap_or(p));
            }
            other => usage_error(&format!("unknown flag '{other}'")),
        }
    }
}

/// The optional features this build has (D-128, T-066), for `--version`: a bug report names its build.
/// T-347 (D-338): JPEG XL's module or its libjxl cannot be opened (`--version`'s `jxl-paused`).
fn jxl_paused() -> bool {
    #[cfg(feature = "jxl")]
    {
        blik_core::jxl::status().is_err()
    }
    #[cfg(not(feature = "jxl"))]
    {
        false
    }
}

/// `tiles-most-99` names the cap's number (T-416): a changed `tiles::MOST` stops the build here
/// until the word follows it.
const TILES_MOST_WORD: bool = {
    assert!(blik_core::tiles::MOST == 99);
    true
};

pub(crate) fn features_line() -> String {
    let all = [
        ("turbo", cfg!(feature = "turbo")),
        ("avif-out", cfg!(feature = "avif-out")),
        ("heif", cfg!(feature = "heif")),
        ("libwebp", cfg!(feature = "libwebp")),
        ("png-squeeze", cfg!(feature = "png-squeeze")),
        ("jxl", cfg!(feature = "jxl")),
        // T-347 (D-338): JPEG XL's module or its libjxl is missing (the module opened here, ~0.9 ms,
        // spike S35); a controller reads that JPEG XL pictures will show the paused line
        ("jxl-paused", jxl_paused()),
        ("ipc", cfg!(feature = "ipc")),
        ("http", cfg!(feature = "http")),
        ("chrome-icons", cfg!(feature = "chrome-icons")),
        ("wasm", cfg!(feature = "wasm")),
        ("video", cfg!(feature = "video")),
        ("comics", cfg!(feature = "comics")),
        // a capability, not a cargo feature: `--log-file` (D-255), so a controller passes it only here
        ("log-file", cfg!(feature = "video")),
        // capabilities a controller gates on (T-207, D-259): Esc never quits the tiles window, and
        // F8 / Shift+Enter open the grid on a video under `--keys=mpv`
        ("tiles-esc", cfg!(feature = "video")),
        ("video-grid-keys", cfg!(feature = "video")),
        // T-208 (D-260): `--tile-into=SOCK --tile-view` opens a tile that is a whole blik view
        // (the tiles window needs `video`, a tile's socket `ipc`)
        ("view-tile", cfg!(all(feature = "video", feature = "ipc"))),
        // T-209 (D-262): the collage's video cells play
        ("video-collage", cfg!(feature = "video")),
        // T-252 (D-302): `set_property http-header-fields` on a plain window's and a view tile's
        // socket, so a controller can keep a credential off the command line
        ("socket-header-fields", cfg!(feature = "ipc")),
        // T-254: a key bound on a view tile's socket wins over `[keys.tiles]` (D-277)
        (
            "view-tile-binds",
            cfg!(all(feature = "video", feature = "ipc")),
        ),
        // T-255 (D-304): a view tile on a video-only list is measured against plain tiles
        // (`PARTS=viewvideo`), so a controller may start one there to get blik's grid on a video
        (
            "view-tile-videos",
            cfg!(all(feature = "video", feature = "ipc")),
        ),
        // T-402 (D-382): `["blik", "button_state", ID, "off" | "on"]` on a tile's socket
        (
            "button-state",
            cfg!(all(feature = "video", feature = "ipc")),
        ),
        // T-403 (D-383): `--tiles-bar-hidden`, the tiles window's bar away at the start
        ("tiles-bar-hidden", cfg!(feature = "video")),
        // T-416 (D-389): a tiles window takes up to `tiles::MOST` (99) tiles, so a controller's 10th
        // and later `--tile-into` helpers join it instead of opening a second window
        ("tiles-most-99", cfg!(feature = "video") && TILES_MOST_WORD),
        // T-608 (D-505): the commands `tiles_bar_bottom` .. `tiles_bar_off`
        ("tiles-bar-place", cfg!(feature = "video")),
        // T-600, T-604 (D-497, D-498): a double click fills with any tile, the zoom, the fourth layout
        ("tiles-double-click", cfg!(feature = "video")),
        ("tiles-zoom", cfg!(feature = "video")),
        ("tiles-mosaic", cfg!(feature = "video")),
        // T-419 (D-390): a refused `button_add` replies `invalid parameter: <reason>`
        (
            "button-add-reason",
            cfg!(all(feature = "video", feature = "ipc")),
        ),
        // T-481 (D-404): `button_add`'s `slow` / `slow=N`, `button_done ID TEXT [fail]`,
        // `button_state ID lit | unlit`; the ring and the answer's plate
        (
            "button-answer",
            cfg!(all(feature = "video", feature = "ipc")),
        ),
        // T-486 (D-405): a helper's tile sends `blik-shown` at each item's first frame, the helper
        // prints `blik: shown ...` under `--verbose`; a window's own tile `blik: tile N shown ...`
        ("tile-shown", cfg!(all(feature = "video", feature = "ipc"))),
        // T-609 (D-506): `blik-tile-held` on a tile's own socket: it is out of sight
        ("tile-held", cfg!(all(feature = "video", feature = "ipc"))),
        // T-530 (D-442): `--clips-by-time[=SECONDS]`, `loadlist FILE clip-screens-by-time [SECONDS]`, the
        // list's third field
        ("clips-by-time", cfg!(feature = "video")),
        // T-552 (D-454): `["blik", "menu_open", ID, TITLE, FILE]` on a tile's socket
        ("tile-menu", cfg!(all(feature = "video", feature = "ipc"))),
        // T-553: `#BLIK-VIEW turn=90 mirror=1` before a picture in `loadlist` and `--playlist`
        ("list-view", true),
    ];
    let on: Vec<&str> = all.iter().filter(|(_, on)| *on).map(|(n, _)| *n).collect();
    if on.is_empty() {
        "no optional features".to_string()
    } else {
        format!("features: {}", on.join(" "))
    }
}

/// `[ipc] server = "auto"` (T-066, D-132): `$XDG_RUNTIME_DIR/blik/blik-<pid>.sock`, in a folder that is this user's alone
/// (auditer 57016cae); no other place, since a controller looks there.
#[cfg(feature = "ipc")]
pub(crate) fn auto_socket_path() -> Result<PathBuf, String> {
    auto_socket_below(std::env::var_os("XDG_RUNTIME_DIR"))
}

#[cfg(feature = "ipc")]
fn auto_socket_below(run: Option<std::ffi::OsString>) -> Result<PathBuf, String> {
    let run = (run.filter(|v| !v.is_empty()))
        .ok_or("[ipc] server = \"auto\": no $XDG_RUNTIME_DIR, no socket")?;
    let dir = blik_core::os::run_dir_below(Some(run))
        .map_err(|e| format!("[ipc] server = \"auto\": {e}"))?;
    Ok(dir.join(format!("blik-{}.sock", std::process::id())))
}

/// Print a usage error + the usage text to stderr and exit 2.
pub(crate) fn usage_error(msg: &str) -> ! {
    blik_core::os::end_start(&format!("{}\n{USAGE}", blik_core::say::line(msg)), 2)
}

/// `--tiles=LAYOUT` (T-161, D-226; centre and best D-229): a tile layout, or a usage error naming them.
pub(crate) fn tiles_layout(name: &str) -> blik_core::collage::Layout {
    use blik_core::collage::Layout;
    Layout::from_name(name)
        .filter(|l| Layout::TILES.contains(l))
        .unwrap_or_else(|| {
            let names: Vec<&str> = Layout::TILES.iter().map(|l| l.name()).collect();
            usage_error(&format!(
                "--tiles: layout '{name}' is not one of {}",
                names.join(" | ")
            ))
        })
}

/// `--tile-sound=all|focused` (T-176, D-230): this window's tile sound, or a usage error naming them.
pub(crate) fn parse_tile_sound(name: &str) -> blik_core::config::TileSound {
    use blik_core::config::TileSound;
    TileSound::from_name(name).unwrap_or_else(|| {
        usage_error(&format!(
            "--tile-sound: '{name}' is not one of {}",
            TileSound::NAMES.join(" | ")
        ))
    })
}

/// `--keys NAME`: a known key profile, or a usage error naming the profiles.
pub(crate) fn key_profile(name: &str) -> KeyProfile {
    name.parse()
        .unwrap_or_else(|e: String| usage_error(&format!("--keys: {e}")))
}

/// T-407, D-385: `PWD` names the real cwd, or it goes. libmpv turns a relative file name into a full one
/// with `$PWD` before the real cwd (mpv misc/path_utils.c `mp_getcwd`), so a start with a cwd and an
/// old `PWD` (a launcher, a test harness) played nothing from a relative name. A shell keeps `PWD`
/// only while it names the cwd (POSIX `cd`); blik does the same: a `PWD` that is the cwd by another
/// name (a symlink) stays, any other becomes the real cwd. Runs first in `main`, before any thread.
pub(crate) fn pwd_follows_cwd() {
    let Ok(cwd) = std::env::current_dir() else {
        return;
    };
    let Some(pwd) = std::env::var_os("PWD") else {
        return;
    };
    match (std::fs::metadata(&pwd), std::fs::metadata(&cwd)) {
        (Ok(p), Ok(c)) if Path::new(&pwd).is_absolute() && blik_core::os::same_file(&p, &c) => {}
        _ => std::env::set_var("PWD", &cwd),
    }
}

/// T-522 (D-431): libXau keeps the X authority file's name in one buffer of the process and frees and writes it
/// with no lock (`XauFileName`), and every PulseAudio client asks for it as it starts. Video cores starting
/// side by side with PulseAudio as their sound wrote that name into freed memory, and blik died. With
/// `XAUTHORITY` set libXau answers from the environment and leaves the buffer alone, so blik sets it to the
/// name libXau would make itself. Runs in `main` before any thread.
pub(crate) fn name_x_authority() {
    let var = |k: &str| std::env::var_os(k);
    if let Some(file) = x_authority(var("XAUTHORITY"), var("HOME")) {
        std::env::set_var("XAUTHORITY", file);
    }
}

/// The authority file to name: none when the user names one (an empty name too) or there is no home.
fn x_authority(
    named: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    match (named, home) {
        (None, Some(home)) if !home.is_empty() => Some(Path::new(&home).join(".Xauthority")),
        _ => None,
    }
}

/// Pin glibc's mmap threshold at 1 MiB so every decoded frame, fit copy and texture staging copy is its
/// own mapping that `free` returns to the kernel at once. Left dynamic, glibc raises the threshold to the
/// size of the last freed mapping (up to 32 MiB), after which the ~11 MB fit copies come from the thread
/// arenas and stay resident after free: measured 2026-09-01 (journal 0024) as 50-60 MB of slack on a
/// 16 MP folder (RSS 302 MB against a 256 MB budget, and +20 MB per next-image even at `cache_mb = 32`);
/// pinned, RSS = toolkit floor + cache budget (251 MB / 188 MB) and stops moving. Costs a page-fault pass
/// on each fresh >= 1 MiB buffer (well under a millisecond per fit copy). glibc only; other libcs ignore.
pub(crate) fn pin_malloc_mmap_threshold() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: mallopt only sets an allocator parameter; called first thing in main, before any thread.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 1 << 20);
    }
}

/// T-417 (D-393): how far the soft limit on open files is raised, the hard limit permitting. A
/// video tile holds about 16 files (`blik_core::tiles::FILES_PER_TILE`), so the 1024 a systemd
/// unit or a desktop launcher hands down allows about 60 tiles; 8192 holds 99 five times over,
/// and keeps cheap a library that closes every descriptor up to the limit before a spawn.
#[cfg(unix)]
const OPEN_FILES_WANT: libc::rlim_t = 8192;

/// T-417 (D-393): the soft RLIMIT_NOFILE raised to `OPEN_FILES_WANT`, at most the hard limit. At
/// 1024 the 59th tile took the whole tiles window down on testpc (`XIO: fatal IO error 24 (Too
/// many open files)`). A refusal stays loud: the line names the limit kept.
#[cfg(unix)]
pub(crate) fn raise_open_files() {
    let mut lim = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit writes only the struct we own; called first thing in main, before any thread
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) } != 0 {
        return;
    }
    let want = OPEN_FILES_WANT.min(lim.rlim_max);
    if lim.rlim_cur >= want {
        return;
    }
    let new = libc::rlimit {
        rlim_cur: want,
        rlim_max: lim.rlim_max,
    };
    // SAFETY: setrlimit reads only the struct we own; a soft limit at most the hard one
    if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &new) } != 0 {
        eprintln!(
            "blik: the open files limit stays at {} ({})",
            lim.rlim_cur,
            std::io::Error::last_os_error()
        );
    }
}

/// Windows has no such limit.
#[cfg(windows)]
pub(crate) fn raise_open_files() {}

/// (this process's open files, its soft limit on them), for `blik-tile-open`'s room (T-417, D-393).
/// `blik-tile-open` is behind `ipc` as well (video_tiles.rs), so `video` alone has no caller.
#[cfg(all(feature = "video", feature = "ipc"))]
pub(crate) fn open_files() -> Option<(u64, u64)> {
    let mut lim = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit writes only the struct we own
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) } != 0 {
        return None;
    }
    let n = std::fs::read_dir("/proc/self/fd").ok()?.count() as u64;
    Some((n, lim.rlim_cur))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{scratch, touch};

    /// auditer 57016cae (T-591): a `blik` that was there already was taken, whosever it was.
    #[cfg(feature = "ipc")]
    #[test]
    fn the_socket_goes_into_a_folder_of_this_user_alone() {
        let (run, other) = (scratch(), scratch());
        let below = |run: &std::path::Path| auto_socket_below(Some(run.into()));
        let made = below(&run).unwrap();
        assert_eq!(made.parent(), Some(run.join("blik").as_path()));
        assert_eq!(below(&run), Ok(made), "and again, now that it is there");
        std::os::unix::fs::symlink(&run, other.join("blik")).unwrap();
        assert!(below(&other).unwrap_err().contains("alone"));
        assert!(auto_socket_below(None).unwrap_err().contains("no socket"));
        for d in [run, other] {
            std::fs::remove_dir_all(d).unwrap();
        }
    }

    /// T-501: a flag `--help` lists and a command it names are in MANUAL.md.
    /// T-522: libXau's own answer, named ahead of it; what the user named stays.
    #[test]
    fn the_x_authority_file_is_named_only_when_nobody_did() {
        let os = |s: &str| Some(std::ffi::OsString::from(s));
        let file = |s: &str| Some(PathBuf::from(s));
        assert_eq!(
            x_authority(None, os("/home/user")),
            file("/home/user/.Xauthority")
        );
        assert_eq!(x_authority(None, os("/")), file("/.Xauthority"));
        for (named, home) in [
            (os("/run/x"), os("/home/user")),
            (os(""), os("/home/user")),
            (None, None),
            (None, os("")),
        ] {
            assert_eq!(x_authority(named, home), None);
        }
    }

    #[test]
    fn the_manual_names_every_flag_and_command_of_the_help() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../MANUAL.md");
        let manual = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut names: Vec<String> = Vec::new();
        for line in super::USAGE.lines().map(str::trim_start) {
            if line.starts_with("--") {
                let flags = line.split_whitespace().filter(|w| w.starts_with("--"));
                let name = |w: &str| {
                    w.split(['=', '[', ',', ':'])
                        .next()
                        .unwrap_or_default()
                        .to_string()
                };
                names.extend(flags.map(name));
            } else if let Some(rest) = line.strip_prefix("blik ") {
                // the command, before the gap its words stand behind
                let rest = rest.split("  ").next().unwrap_or(rest);
                let subs = rest.split_whitespace().take_while(|w| !w.starts_with('-'));
                let lower = |w: &&str| w.chars().all(|c| c.is_ascii_lowercase());
                names.extend(subs.take(3).filter(lower).map(|w| format!("blik {w}")));
            }
        }
        assert!(names.len() > 40, "{names:?}");
        let missing: Vec<&String> = names
            .iter()
            .filter(|n| !manual.contains(&format!("`{n}")))
            .collect();
        assert!(missing.is_empty(), "MANUAL.md names no {missing:?}");
    }

    #[test]
    fn resolve_one_file_opens_its_folder_positioned_at_it() {
        let d = scratch();
        touch(&d.join("a.png"));
        touch(&d.join("b.png"));
        let (files, start) = resolve_sources(&[d.join("b.png")], false, false).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files[start], d.join("b.png"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn resolve_named_file_with_unknown_extension_is_still_the_one_opened() {
        let d = scratch();
        touch(&d.join("a.png"));
        touch(&d.join("shot.jpeg.bak"));
        let (files, start) = resolve_sources(&[d.join("shot.jpeg.bak")], false, false).unwrap();
        assert_eq!(
            files[start],
            d.join("shot.jpeg.bak"),
            "not the folder's first image"
        );
        assert!(
            files.contains(&d.join("a.png")),
            "the siblings still riffle"
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn resolve_lone_file_with_no_image_siblings_opens_alone() {
        let d = scratch();
        touch(&d.join("only.bak"));
        let (files, start) = resolve_sources(&[d.join("only.bak")], false, false).unwrap();
        assert_eq!(files, vec![d.join("only.bak")]);
        assert_eq!(start, 0);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn resolve_single_rejects_a_directory_and_a_missing_path() {
        let d = scratch();
        touch(&d.join("a.png"));
        assert!(resolve_sources(std::slice::from_ref(&d), true, false)
            .unwrap_err()
            .contains("--single needs a file"));
        assert!(resolve_sources(&[d.join("nope.png")], true, false)
            .unwrap_err()
            .contains("not found"));
        assert_eq!(
            resolve_sources(&[d.join("a.png")], true, false).unwrap(),
            (vec![d.join("a.png")], 0)
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn resolve_dir_and_playlist() {
        let d = scratch();
        touch(&d.join("a.png"));
        touch(&d.join("b.png"));
        touch(&d.join("notes.txt"));
        let (files, start) = resolve_sources(std::slice::from_ref(&d), false, false).unwrap();
        assert_eq!(files, vec![d.join("a.png"), d.join("b.png")]);
        assert_eq!(start, 0);
        // several paths = an explicit playlist in the given order
        let (files, _) =
            resolve_sources(&[d.join("b.png"), d.join("a.png")], false, false).unwrap();
        assert_eq!(files, vec![d.join("b.png"), d.join("a.png")]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn resolve_expands_directory_arguments_in_place_and_recurses_on_request() {
        let d = scratch();
        std::fs::create_dir_all(d.join("sub/deep")).unwrap();
        touch(&d.join("top.png"));
        touch(&d.join("sub/s1.png"));
        touch(&d.join("sub/deep/d1.png"));
        // `blik *` in `d`: a file, then a directory - the directory expands in place (flat)
        let (files, start) =
            resolve_sources(&[d.join("top.png"), d.join("sub")], false, false).unwrap();
        assert_eq!(files, vec![d.join("top.png"), d.join("sub/s1.png")]);
        assert_eq!(start, 0);
        // with -r the directory expands recursively; a lone directory too
        let (files, _) = resolve_sources(&[d.join("top.png"), d.join("sub")], false, true).unwrap();
        assert_eq!(
            files,
            vec![
                d.join("top.png"),
                d.join("sub/s1.png"),
                d.join("sub/deep/d1.png")
            ]
        );
        let (files, _) = resolve_sources(std::slice::from_ref(&d), false, true).unwrap();
        assert_eq!(files.len(), 3);
        assert_eq!(files[0], d.join("top.png"), "the folder's own image first");
        // a FILE argument keeps its folder immediate even with -r
        let (files, _) = resolve_sources(&[d.join("top.png")], false, true).unwrap();
        assert_eq!(files, vec![d.join("top.png")]);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
