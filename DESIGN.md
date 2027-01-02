# blik - DESIGN

Single source of truth. When someone asks "why does blik do X" or "why does it NOT have Y",
the answer is here or gets added here. Research findings live in docs/research/
(RESEARCH_*.md, SURVEY.md); DECISIONS live here.

Status: live status is in CLAUDE.md "Status" (since 2026-10-06, journal 0033); work queues
are TASKS.md and TODO_human.md; rulings are rows of the "Decisions ledger" below. App code
lives in crates/ (blik-core + the egui bin); spikes still gate every NEW risky feature.

---

## 1. Principles (north star)

1. Open-to-pixels fast. The single most important number is time from `blik photo.png` to
   the image on screen. Everything else yields to this.
2. Riffle, do not click. The dominant action is "next / previous" through a folder. Optimize
   for it: lazy-load the current image now, prefetch neighbors in the background.
3. View and cull, do not edit. blik moves, converts, and structurally trims files.
   Pixel/color editing is out of scope forever (that is GIMP/Krita).
4. Filesystem is the truth. A folder of images is the model. No import step, no mandatory
   database, no per-file sidecar pollution. Optional state is opt-in and central.
5. Keyboard first. Every core action has a key. The mouse is allowed, never required.
   (v0.4.1 wires the mouse to the SAME commands the keys run: viewer left/right click =
   next/prev (`[mouse] click_navigates`, opt-out), middle click = fit, drag = pan, wheel =
   zoom-at-cursor; grid click = select, double-click = open, right-click = mark. Held
   nav/zoom/pan keys auto-repeat (`Command::repeats`); cull keys never do.)
6. Wayland-first Linux. Windows is a nice-to-have that the tech choices should not
   preclude, but never a design constraint; macOS is a version to try, by a friend of the owner
   (D-515).

Searches: the Phase 1 sweep (2026-08-26) enumerated the Arch Wiki's
List_of_applications/Multimedia (local snapshot dated 2025-07-02) into SURVEY.md, every tool a
row; its queries for the web, the package repository and code hosts were not recorded
(UNVERIFIED). Later searches sit in each RESEARCH_*.md `Changelog:` (standard rule 31, added
2026-10-24; a new area's searches go on this line).
2026-10-24, video file tools (T-118, T-120..T-122, DESIGN 22): the web "lossless video cut
tool ffmpeg keyframe open source" and "mpv script cut A-B loop to file ffmpeg webm gif";
`pacman -Ss 'losslesscut|mpv-webm|mpv-cut|avidemux'` (Avidemux only); read from their own
repositories: mifi/lossless-cut (useFfmpegOperations.ts) and ekisu/mpv-webm (formats/gif,
formats/webp). Rows: SURVEY "Video file tools".
2026-10-25, a keyframe slideshow in a video's grid cell (T-125, spike S23): the web "video
thumbnail hover preview keyframes file manager linux", "trickplay thumbnails ffmpeg skip_frame
nokey jellyfin" and "github mpv thumbfast fast thumbnails hr-seek"; `pacman -Ss
'thumbnailer|thumbfast'` (ffmpegthumbnailer, gst-thumbnailers, kdegraphics-thumbnailers);
`gh search repos lxna`; read from their own repositories: po5/thumbfast (thumbfast.lua, the
closest in method), irrwahn/ffpreview (ffpreview.py), gitter-badger/lxna (the only copy left of
the closest in feature), jellyfin issue #11336. Rows: SURVEY "Video previews in a grid".
2026-10-25, big pictures on limited RAM (T-142, spike S24): the web "image viewer large PNG low
memory decode tiles", "libvips sequential access png shrink on load memory" and "glycin loupe
large image tiles frame request memory"; `pacman -Ss
'glycin|libvips|vipsdisp|qview|swayimg|nomacs|loupe|pngtile|gthumb'`; `gh search repos "png viewer
huge image low memory"` (nothing) and `gh search repos vipsdisp`; read from their own
repositories: libvips/vipsdisp (the closest in method), libvips/libvips, GNOME/glycin,
nomacs/nomacs, jurplel/qView, artemsen/swayimg. Rows: SURVEY "Big pictures on limited RAM".
2026-11-05, video players for the bench (T-147): the web "linux video player benchmark dropped
frames first frame time mpv vlc celluloid haruna" (no shared benchmark; KDE bug 513689,
OpenBenchmarking's mpv profile); `pacman -Ss` for celluloid, haruna, vlc, smplayer, dragon,
showtime, totem, clapper, mplayer, kodi, parole; read from their own repositories:
invent.kde.org multimedia/haruna (v1.9.0) and celluloid-player/celluloid (v0.30), and each run
headless. Rows: SURVEY "Video players for the bench"; findings RESEARCH_video-players.md.
2026-11-06, several videos in one window (T-160, spike S27): the web "play several videos in
one window grid libmpv multiple render contexts" and "video wall player linux multiple videos
grid mpv open source"; `pacman -Ss 'gridplayer|mosaic|videowall|video-wall|multiview|
multivideo'` (only MultiViewer for F1); `gh search repos` "libmpv grid videos" (nothing),
"gridplayer", "mpv video wall"; read from its own repository: vzhd1701/gridplayer (the closest
in feature, libVLC). Rows: SURVEY "Several videos in one window".
2026-11-06, comic archives (T-086, DESIGN 26): the web "comic book reader linux cbz cbr open
source"; `pacman -Ss 'comic|cbz|cbr|manga'` (komikku, zathura-cb, evince); `gh search repos
"comic book reader cbz cbr"`, `gh search repos "comic reader" --sort stars` and `gh search repos
"cbz viewer" --sort stars`; read from its own repository: pwmt/zathura-cb (document.c,
render.c, utils.c; the closest in method: libarchive, pages sorted by file name), with mcomix,
YACReader and pqiv read before (RESEARCH files). Rows: SURVEY "Comic readers".
2026-11-10, encodes of one clip compared in step (T-215, spike S29, DESIGN 27): the web
"synchronized side by side video comparison tool encode quality lockstep playback open source",
"pixop video-compare split screen ffmpeg SDL2 features frame step zoom", "ezcomp RadCod3 libmpv
side by side video comparison" and "mpv compare two encodes side by side synchronized lua
script"; `pacman -Ss 'video-compare|vivict|ezcomp|vmaf|compare'` (GNOME Identity); `gh search
repos` "video comparison tool", "compare encodes", "video-compare", "ab video compare mpv"
(nothing); read from their own repositories: pixop/video-compare (the closest in feature),
RadCod3/ezcomp (the closest in method: libmpv), GNOME Identity, vivictorg/vivictpp. Rows: SURVEY
"Compare encodes of one clip".
2026-11-13, how libmpv embedders draw and step back (T-257, D-306): the web "libmpv render API
embed OpenGL FBO separate render thread example 2026", "frame-accurate video comparison tool step
backward frame cache open source side by side" and "mpv libmpv render API gpu-next vulkan support
pull request" (PR #16818, RFC #18607); `pacman -Ss libmpv` (haruna, mpvqt, baka-mplayer, qimgv,
mpv-git); `gh search repos "libmpv" --sort stars` and `gh search repos "libmpv render opengl"`
(nothing); read from their own repositories: mpv v0.41.0 and master, celluloid, mpvqt, qimgv (the
closest in kind: an image viewer with libmpv video), ImPlay and media-kit (the closest in method:
a render thread, an isolated context), mpv-examples, vivictpp; for DESIGN 32 (T-260): `cargo
search libplacebo`, `cargo search ffmpeg-next`, `cargo search rsmpeg` (crates.io) and the
installed libplacebo 7.360 headers. Rows: SURVEY "libmpv embedders", "Libraries for an own
video path" and "Compare encodes of one clip".
2026-11-10, colour management in the viewer (T-052, DESIGN 30): the web "image viewer color
management embedded ICC profile convert to sRGB linux open source" and "glycin loupe color
management ICC profile moxcms cicp"; `pacman -Ss 'colord|lcms2|loupe|glycin|gthumb|geeqie|qimgv|
nomacs|eog|gwenview'`; `gh search repos "image viewer color management"` (nothing); read from its
own repository: GNOME/glycin (glycin-core/src/icc.rs, the closest: moxcms too). Rows: SURVEY
"Colour management in viewers".
2026-11-10, RAW previews (T-053, D-286): the web "raw.pixls.us json list of all raw samples
license" and "rust crate extract embedded JPEG preview from camera RAW CR3 NEF ARW"; `pacman -Ss
'^(libraw|libopenraw|exiv2|dcraw|rawtherapee|darktable|geeqie|nomacs)$'`; `gh search repos` "raw
preview jpeg extract", "camera raw thumbnail" (nothing in Rust), "rawler"; read from their own
repositories: dnglab/dnglab's rawler (rawler/src/decoders/mod.rs and cr3.rs, `preview_image`) and
libopenraw (src/rawfile.rs, `thumbnail`), the two Rust readers. Rows: SURVEY "RAW previews".
2026-11-10, BRISQUE (T-199, D-287): the web "BRISQUE no-reference image quality implementation
rust OR python libsvm opencv quality" (no Rust port); `pacman -Ss 'opencv|libsvm'` (opencv
5.0.0-13 and python-opencv installed, libsvm 3.37); `gh search repos brisque` (rehanguha/brisque,
bukalapak/pybrisque GPL-3.0 with MATLAB's nearest resize, krshrimali's C++ / Python port,
chaofengc/IQA-PyTorch, EadCat/NIQA, the MATLAB originals utlive/BRISQUE); read from its own
repository: opencv/opencv_contrib modules/quality/src/qualitybrisque.cpp (4.x, the reference
the done-when compares against). Rows: SURVEY "BRISQUE".
2026-11-11, strip pages (T-113, spike S30): `gh search repos` "webtoon stitch split", "comic panel
detection", "smartstitch", "kumiko", "webtoon splitter", "manhwa stitch" (MechTechnology/SmartStitch
MIT, its SmartStitchLite fork, beshralghalil/stitchtoon-gui, charlespfan/webtoon-tailor,
RedJam01/ManhwaStitch, njean42/kumiko, jsneij/paneldet, YOLO panel detectors); `pacman -Ss`
smartstitch / kumiko / webtoon (none); read from their own repositories: SmartStitch
core/detectors/pixel_comparison.py (8a80e75) and kumiko lib/page.py (9d587ae). Rows: SURVEY
"Strip pages".
2026-11-14, black VA-API frames with several decoders in one process (T-285, T-286, spike S34): the
web and mpv's and Mesa's issue trackers (no matching report); the closest is Mozilla bug 1850615
(several VADisplays in one process, one terminated while another is in use; fixed by one shared
VADisplay). It names no tool, so no SURVEY row.
2026-11-14, the UI / UX audit (T-272): the web "image viewer UI design critique keyboard-driven
minimal chrome Linux 2026", "GNOME HIG image viewer Loupe design overlay controls header bar" and
"KDE Human Interface Guidelines Gwenview image viewer thumbnail bar design"; `pacman -Ss 'image
viewer'` (cosmic-viewer 1.11.0 and koko 26.08.3 new to SURVEY); `gh search repos` "image viewer"
(by stars: ImageGlass, qView, nomacs, qimgv), "image viewer egui" and "image viewer gtk4
libadwaita" (nothing), "photo culling app" (ShotSieve, teststrip, fyf-photo-culler, PickShot,
keepers, swift-cull-mac); to read from their own repositories in T-272: PIC (its themes, gallery
layouts and render log), Loupe (GNOME's overlay controls) and gThumb. Rows: SURVEY "UI / UX of
viewers".
2026-11-15, the command palette (T-332, DESIGN 36): the web "image viewer "command palette"
Linux keyboard-driven fuzzy search actions" (no Linux image viewer with one; vimiv's `:` line
is the nearest), "egui command palette crate fuzzy matcher" (Rust) and "command palette design
guidelines ranking recent commands show keyboard shortcut GNOME KDE HIG"; `cargo search` of
"command palette", `nucleo-matcher`, `fuzzy-matcher` and `sublime_fuzzy` (crates.io); `pacman
-Ss '^(fzf|skim|fuzzel|rofi|wofi|tofi|bemenu|walker|anyrun)$'`; `gh search repos "command
palette egui"` (OmaCraft/omacraft-ui) and `"image viewer command palette"` (nothing); read from
their own repositories: Rerun's re_ui (command_palette.rs and fuzzy.rs at b2cc69cb2f, the
closest: an egui palette over a command enum) and vimiv-qt's command line
(RESEARCH_vimiv-qt.md); mpv 0.41.0's installed input.conf (its own menu sits on ctrl+p). Rows:
SURVEY "Command palettes".
2026-11-20, a library that may go missing (T-347, T-349, DESIGN 37): the web "glycin image
loaders sandboxed separate binary per format Loupe", "Implib.so lazy load shared library
dlopen stub missing library feature" and "kimageformats jxl plugin qimageformats plugin
loading missing libjxl"; crates.io's versions of jpegxl-sys and jpegxl-rs (none past libjxl
0.12's bindings); `pacman -Qi libjxl` (its soname Provides); read from their own
repositories: gdk-pixbuf's gdk-pixbuf-io.c (master: `g_module_open` per format at first use,
`fill_vtable`, the closest), kimageformats' src/imageformats/CMakeLists.txt (master:
`kimg_jxl` linked to libjxl) and Qt's qlibrary.cpp (6.8: a plugin that cannot load is a
`QT_DEBUG_PLUGINS` line). Rows: SURVEY "Libraries loaded at first use".

2026-11-24, the tiles by mouse (T-364 .. T-367, DESIGN 40): the web "multi video grid player
per-tile hover controls click to reorder tiles open source" and "mpv multiple videos one window
grid controls toolbar layout buttons linux"; `pacman -Ss 'madamiru|gridplayer|multimpv'`
(none in Arch's repositories); read from their own repositories: Madamiru (mtkennerly/madamiru,
MIT, Rust / iced, 6f1f269: src/gui/player.rs `overlay`, the closest: pictures and videos in one
grid, buttons on hover), GridPlayer (6a21be4: widgets/video_overlay.py, settings.py,
tile_editor.py) and uosc 5.13.0's elements/Volume.lua and TopBar.lua (mpvtender's copy). Rows:
SURVEY "The tiles by mouse".
2026-11-26, the daily-use event log (T-394, T-399, T-400, DESIGN 43): the web "desktop app local
performance event log timings no personal data image viewer video player stall log" (stall
definitions: Adobe media analytics, Emby; AVFoundation's per-stall events and session summary;
Windows media assessments; Mozilla's video telemetry bug 1893470, network reporting) and "mpv
stats.lua frame timings log file; Chromium trace event local profiling" (mpv's stats overlay,
Chromium's about:tracing / Perfetto startup traces); `pacman -Ss 'sysprof|perfetto|tracy|
hotspot|heaptrack'` (sysprof 51.0, heaptrack 1.5.0); `gh search repos "event log performance
desktop app local"` (nothing); read: mpv's `--dump-stats` (man mpv 0.42: raw timestamped samples,
truncated per run, "useful for debugging only", read by TOOLS/stats-conv.py), the closest. Rows:
SURVEY "Event logs of desktop apps".

## 2. Scope - IS / IS NOT

IS: fast single-image viewer (zoom/pan/rotate), folder riffle with lazy neighbor prefetch,
grid/contact-sheet overview, structural quick-edits (crop, rotate, resize/scale, flip,
format-convert), and culling by moving files to target folders with a keypress. Organizing
is mostly FILE OPERATIONS, very little metadata. A scriptable CLI covers batch
convert/resize/compress.

IS NOT: a raster editor (no pixel/color painting, no layers, no filters beyond structural);
a RAW developer (deferred, see decisions); a heavy DAM / catalog-import / cloud-sync photo
manager.

POSITIONING (rewritten 2026-08-29 from RESEARCH_landscape-2026.md + BENCHMARKS.md; the
2026-08-28 text and its audit note are SUPERSEDED): the five legs blik was pitched on -
fast, light, Wayland-native, open, built-in keyboard cull - are NOT an empty intersection.
swayimg fills four of them (139 ms to pixels, 179 MB, native, GPL) and leaves cull to Lua
scripts; imv and nsxiv are as fast and lighter but X11 / script-cull; nomacs, Loupe, qView
are native Wayland and GPU-rendered too. blik's ONE unique leg is the numbered-target cull
loop (bare digits move, undo restores the batch) in the same binary as a virtualized grid
and a folder tree (v0.5) - nobody in the 2026 landscape ships that: XnViewMP moves through a
dialog, Geeqie/gThumb collect then act, the pro cullers (Photo Mechanic, FastRawViewer,
Narrative, AfterShoot) flag into XMP and hand off. MEASURED 2026-09-01 (blik 0.4.1, twelve
viewers, one 16 MP JPEG; the 2026-08-29 seven-viewer round said the same): blik opens 9th of
twelve (241 ms; qView 122, feh 129, nsxiv 131, imv 131, swayimg 145) because wgpu/winit maps
its window late (161 ms, 10th), it is the HEAVIEST (469 MB; feh 81, swayimg 175) because a
hard-coded prefetch radius keeps 7 full-res frames, it sits in the fast group on next-image
(42 ms; pqiv 32, qView 36), and idle 0% is a tie for all twelve. So "fast" is true for
riffling and false for opening; "light" is false. Both are DEBTS scheduled in ROADMAP v0.8,
and the claim is re-measured at every release, never asserted. The widest FEATURE gaps
against every culler are the compare view and color management (v0.9). It stays a PERSONAL
tool (xnview-culling + irfanview- lightness as the goal, swayimg-Wayland as the bar to
meet); success = ~5 kindred users; the vibe-coded prototype is a spike, with a planned clean
human rewrite from source as the credibility path. Why the space is so fragmented + the full
most-similar analysis: SURVEY.md "Positioning / market gap".

## 3. Locked decisions (this session, 2026-08-26)

Each is a row of the "Decisions ledger" below. Ids renamed 2026-10-06 for the
llm_vibecoding_standard D-nnn format: D-1..D-8 -> D-001..D-008, D-5a -> D-009, D-5b ->
D-010. Commit messages and tags before that date use the old names.

- D-001 Language: Rust.
- D-002 Organizer model: filesystem-first. Optional CENTRAL small DB (SQLite via sqlx) for
  opt-in tags/ratings/cull-marks. NO per-file sidecars (rejected as filesystem pollution).
- D-003 Edit scope: structural only - crop, rotate, resize/scale, flip, format-convert.
  Light color adjustments (brightness/contrast/levels) MAYBE later, not critical. Anything
  beyond -> GIMP.
- D-004 Formats: common + modern - JPEG, PNG, GIF (animated), WebP, AVIF, HEIF, SVG. RAW
  deferred but planned-for: a pluggable decoder trait so a RAW backend (libraw) can slot in
  later without redesign.
- D-005 GUI stack: GPU-PRIMARY, native Wayland (wgpu-backed). Wayland users have a GPU; use
  it. Toolkit chosen by spike S1 (egui vs winit+wgpu vs a CPU softbuffer baseline). The
  CPU/software path is ALSO the opt-in low-VRAM fallback (`--no-gpu`). swayimg's speed came
  from a good event loop, not from avoiding the GPU (RESEARCH_swayimg.md).
  - D-009: performance is judged on RELEASE builds ONLY (egui debug is ~5x slower per frame;
    dev deps at opt-level 2). Source: music_player docs/EGUI_CPU.md. Also a CLAUDE.md rule.
  - D-010: repaint REACTIVELY (on input/data), never free-run; a viewer is idle most of the
    time. Upload the decoded image to a GPU texture ONCE and draw a transformed quad for
    zoom/pan/rotate (texture-cache; do not re-tessellate per frame). v0.1 CONFIRMED on the
    blik binary: 0.0% idle + 0.0% occluded, RSS ~160MB (journal 0010) - not just inherited
    from the S1 spike.
  - D-005 VERDICT (DECIDED, S1-measured on the owner's Ryzen 9; owner delegated the call):
    egui/eframe (wgpu, native Wayland via the vendored PR #8398 eframe) is the PRIMARY;
    softbuffer is the `--no-gpu` fallback. egui zoom cost is ~0.1ms/frame flat (a texture
    transform) vs softbuffer 9-19ms scaling with source MP; both 0% idle/ occluded; egui
    costs ~89MB more RSS. Raw winit+wgpu not built (egui is wgpu-backed and also supplies
    blik's UI chrome). See spikes/gui_hotpath/RESULTS.md.
- D-006 TUI: gated on spike S4 (ratatui-image in foot/sixel). PASS -> a shared core enables
  a later TUI (the unda model: CLI + strong GUI now, TUI last). FAIL -> GUI-only.
- D-007 Methodology: the ds / media library organizer / unda scaffold (see CLAUDE.md +
  HANDOFF.md).
- D-008 Name: blik. See section 9.

## 4. Architecture

Front-ends over one shared core. The core holds everything that is not
pixels-on-a-specific-toolkit.

- blik-core (library):
  - format detection (infer, magic bytes), decode dispatch through a pluggable `Decoder`
    trait: split ENUMERATE (cheap) / DECODE (lazy) [pqiv] so one file (archive /
    multi-frame) expands to N nav nodes; tri-state probe + ordered fallback [imv]; animation
    via a per-frame ms hook; fast-preview-first for RAW (embedded JPEG now, full decode on
    demand) [nomacs]
  - decoders: image (JPEG/PNG/GIF/BMP/TIFF), resvg (SVG), libheif-rs (HEIF/AVIF), webp/ravif
    as needed; RAW backend is a future trait impl, not built yet
  - a SOURCE abstraction for the decoder INPUT: file path | HTTP(S) URL (+ headers, e.g.
    Authorization: Bearer) | raw bytes | fd | stdin. blik must NOT assume a filesystem path
    (the media library organizer's packed images are /blob/<blake3> URLs needing a bearer
    header; swayimg/pqiv already had stdin + exec sources) [media library organizer]
  - EXIF orientation handling (kamadak-exif) so images display right-side-up
  - directory scan (+ watch post-1.0), the lazy-load + neighbor-prefetch model, the lazy
    folder `tree` model + per-folder `counts` pool (v0.5, toolkit-free, unit-tested)
  - thumbnail generation (fast_image_resize, SIMD) and an on-disk thumbnail cache
  - structural ops (crop/rotate/resize/flip) and format-convert/encode
  - a LocationSource trait [gThumb FileSource]: folders / collections / flag-buckets /
    saved-searches all implement one interface (list/read/add/remove/order), so ONE grid +
    viewer + keymap serve every location
  - OPTIONAL central metadata/state store (sqlx/SQLite in XDG_STATE_HOME), opt-in, OFF by
    default: per-image view state (zoom/rotation/pan), marks/flags, ratings, collections,
    tags - keyed by realpath + optional content-hash; parameterized queries;
    schema-versioned; orphan GC; deferred batched writes with a timeout [Geeqie]. READS
    embedded EXIF/XMP into memory for display (merge under one namespace, newer-wins) but
    NEVER writes metadata back to files (no sidecars) - export-only [gThumb/Geeqie
    sidecar-tax avoided]
- blik (GUI, primary): single-image view + virtualized thumbnail grid, GPU
  display/zoom/pan/rotate, keybindings, target-folder cull-moves, config. Toolkit chosen by
  S1.
- blik (CLI): thin over core - batch convert/resize/compress, scriptable. Subsumes the roles
  of the Arch "Image processing" and "Image compression" tool categories for the common
  cases.
- blik (TUI, later, gated on S4): ratatui + ratatui-image.

Map of the code (T-109; 2026-12-23). Every file says at its top what it owns; `just code-map` prints them all with
their lengths, `just code-map WORD` those that name a word. Where to start reading:

| place | what it owns |
|---|---|
| `blik/src/main.rs` | `App`, the state of the window, and `main`: the order of a start in about 100 lines |
| `blik/src/app/flags.rs`, `launch.rs`, `start.rs` | the command line; what the window opens on; `App` built from the config |
| `blik/src/app/frame.rs` | one pass of the window (`frame_ui`), about sixty a second while something moves; who has the keyboard |
| `blik/src/app/commands.rs` | what each command does, one line a command (`execute`) |
| `blik/src/app/picture_view.rs`, `picture_paint.rs`, `picture_over.rs` | the picture page: its order (`content`), the picture itself, what stands over it |
| `blik/src/app/video_view.rs` | the video page: eight steps a frame (`video_frame`) |
| `blik/src/app/`, the rest | one topic a file: culling, edits, exports, order, books, help, quit |
| `blik/src/video/` | one player, libmpv: `setup.rs` starts it, `player.rs` uses it, `render.rs` draws it, `mirror.rs` keeps what it last said, `close.rs` ends it; `stills.rs` takes pictures out of videos |
| `blik/src/video_tiles/` | many players in a window: `tiles_frame.rs` what they do, `tiles_draw.rs` what is painted, `tiles_mouse.rs` whose click it is, `socket.rs` a tile's own socket |
| `blik/src/grid.rs`, `collage.rs`, `tree.rs`, `palette_ui.rs`, ... | one view or one box a file |
| `blik/src/cli.rs` | the subcommands that open no window |
| `blik-core/src/input/` | `command.rs` the table of all commands, `keymap.rs` the default keys by place |
| `blik-core/src/config/` | `settings.rs` the fields, `read.rs` one reader a table, `strict.rs` what is refused |
| `blik-core/src/decode.rs` and its neighbours | bytes to pixels, each format under a memory limit (`svg_cost.rs`, `heif_tiles.rs`) |
| `blik-core/src/fileops.rs`, `cull.rs` | moving, copying, trashing, undo; nothing is overwritten |

What must stay so: blik-core knows no toolkit; no file operation overwrites; the window thread never waits for libmpv
(`video/threads.rs`) or for a disk (`prefetch.rs`, `thumbs.rs`, `app/culling.rs`); a private field is seen only by the file
that defines it and the files below it, so `App`, `Video` and `Tiles` stay in the file above their folder. A long function that
stays on purpose: `App::build`, a list of 323 fields the compiler checks. `git blame -C -C` follows a line through the split of
2026-12-23.

Invocation (north-star UX):
- `blik pic.png` -> riffle pic.png's folder (immediate dir, NON-recursive) positioned at it;
  `blik a.png b.png ...` -> exactly those, in order (mpv-style playlist); `--single pic.png`
  -> just that one file (skip the folder scan; fast on huge/slow dirs). Single-image view,
  lazy-load neighbors. BUILT (journal 0016).
- `blik .` or a directory -> grid/contact-sheet overview, toggle to a details view, browse.
  `-r` / `--recursive` (or `[view] recursive`) takes the subfolders too - own images first,
  then each subfolder, dot-folders pruned, one filesystem (v0.5.1); a directory among
  several arguments expands in place.
- Culling: set one or more target folders, browse, a keypress moves the current image into a
  target. More file-operation workflows to follow; they are mostly file ops, not metadata.

Block tags (llm_vibecoding_standard, 2026-10-06; KEEP = built and proven, RETHINK = built,
known to change, UNVALIDATED = claimed or unmeasured, REJECTED = will not be built):

| block | location | tag | notes |
|---|---|---|---|
| decode dispatch + `Decoder` trait + EXIF | blik-core decode.rs, exif.rs | KEEP | D-004; RAW backend is S7 |
| `Source` input seam | blik-core source.rs | UNVALIDATED | only `File` built; HTTP/bytes/stdin variants are the media library organizer's seam |
| scan + playlist + prefetch | blik-core scan.rs, playlist.rs, prefetch.rs | KEEP | D-010 idle bet measured 0.0% |
| cull + fileops | blik-core cull.rs, fileops.rs | KEEP | D-018, D-019; unit + `--selftest-cull` |
| thumbnails (memory pool) | blik-core thumbs.rs, jpeg_thumb.rs, thumb_cache.rs | KEEP | JPEG: camera preview, else scaled decode (D-109, journal 0094); on-disk freedesktop cache `[perf] thumb_cache`, off by default (D-112, journal 0095) |
| tree + counts + recent | blik-core tree.rs, counts.rs, recent.rs | KEEP | S6 |
| config + input (keymap) | blik-core config.rs, input.rs | KEEP | D-011; trie / count / palette not built |
| structural edit write-back | blik-core edit.rs | KEEP | D-035, D-038, D-042; resize + convert not built |
| egui front-end | crates/blik main.rs, grid.rs, tree.rs | KEEP | main.rs is large; split when a slice touches it |
| vendored eframe 0.36.1 + PR #8398 | vendor/eframe | DROPPED | T-017 (D-212): crates.io eframe 0.36.2 carries the fix |
| `--no-gpu` fallback | (none) | VALIDATED by S10 (lavapipe, D-106); softbuffer dropped | T-019 builds it |
| GPU renderer choice | crates/blik main.rs `gpu_renderer` | KEEP | D-110: small VRAM blocks by default, `[perf] renderer` |
| central SQLite state store | (none) | UNVALIDATED | D-002 / D-017; opt-in, post-1.0 |
| CLI batch front-end | (none) | UNVALIDATED | D-014; v0.7 |
| TUI | (none) | UNVALIDATED | D-006 / D-026; post-1.0, S4 |

Known defects (ids `Dn`, no hyphen; each becomes a TASKS row, none fixed silently):
- D1 EXIF pixel-dimension tags (0xA002/0xA003) go stale after a crop and after a rotate.
  Evidence: spikes/crop_transform/RESULTS.md finding 5 (recorded limitation, not patched;
  T-018 closed by D-103).
- D2 Window maps late: 161 ms warm median, 10th of twelve viewers; target under 100 ms.
  Evidence: BENCHMARKS.md 2026-09-01 round, O-13 (tuning is v0.8, after O-7).
- D3 Process RSS floor 155 MB is the toolkit's (RADV libLLVM + libgallium 107 MB), so blik
  cannot get under swayimg's 179 MB by config. Evidence: O-14 smaps diagnostic,
  journal 0024 (accepted by owner ruling D-030; O-7 is the lever).
- D4 FIXED (journal 0089, D-106): `--no-gpu` was promised by D-005 but absent; it now selects
  wgpu's CPU adapter (lavapipe), GUI proof with fdinfo VRAM 0.
- D5 FIXED (journal 0038): every HEIF/AVIF failed to decode in v0.4.2-v0.6.0 ("heif: bad
  plane geometry ... 8 bpp"): the plane guard from 68f3585 compared libheif-rs's per-channel
  bit count with 32. Evidence: the owner's 36-file report, `blik --selftest` 36 of 36
  FAILED on 0.6.0, 0 after the fix; POSTMORTEM 2026-10-06.

## 5. Feature catalog (seed - one line each: feature - binding/notes - status)

Status legend: PLANNED (in scope, not built), SPIKE (being de-risked), DE-RISKED (spike
PASS, app code pending), BUILT (shipped, with the version), PARTIAL (built in part, the
remainder named), DEFERRED (in scope, pushed past the next milestones), SUPERSEDED (an
earlier plan replaced - the text points to the replacement), MAYBE (candidate), OUT
(rejected).

Viewer
- Open-to-pixels fast path - lazy decode current, dedicated read-ahead thread +
  preload/history caches, cost-bounded (byte) eviction + IN-FLIGHT HANDOFF (consume a
  pending decode if the user races ahead) + lazy folder rescan (only if stale)
  [swayimg/qView] - S2 PASS (16MP JPEG 73ms cold); v0.1 BUILT (blik-core/prefetch.rs
  window + handoff)
- Scaled decode-to-fit + embedded-thumbnail-first paint [S2 finding; O-8] - PLANNED (keeps
  4K/8K + fast scrubbing snappy); 2026-09-01: the decode-to-fit half is v0.4.2
  (journal 0024) - spikes/decode_crates measured the fit SCALER: `image::imageops::resize`
  Triangle 92 ms vs `fast_image_resize` Box 17 ms on a 16 MP frame, so fast_image_resize
  (pinned) is the scaler; turbojpeg (libjpeg-turbo, 49 ms full / 42 ms DCT-1/2 vs
  image's 72) is the v0.8 JPEG backend candidate behind the `Decoder` trait; zune-png
  brought nothing over `png`
- Zoom / pan - view state fed to renderer (GPU or CPU, see S1) - BUILT (v0.1, egui: fit +
  zoom + pan on a once-uploaded texture); ZOOM-TO-CURSOR added v0.4 (scroll-zoom holds the
  pixel under the mouse via `ViewState::zoom_at`; journal 0020)
- The view per picture for a session (T-333, D-341 R3, journal 0378): BUILT 2026-11-24,
  off by default; `[view] remember = "session"` keeps each picture's zoom, pan, scale mode
  and view rotation when the viewer leaves it (`view::ViewMemory`, memory only) and gives
  them back on return. A file whose size or mtime changed meanwhile (an edit, alt+r on disk)
  opens fitted and its entry goes; a view left at fit keeps nothing. Comparing keeps its own
  view across pictures (D-136) and a tall strip opens at its top (D-177), so neither is kept.
  The stored per-picture state of O-5 (a DB) stays post-1.0.
- Fixed-scale modes: optimal/fit/fill/width/height/real/keep [swayimg] - keys - BUILT
  (v0.1.x: fit/fill/actual/width/height; journal 0012). v0.2 SUPERSEDES the digit bindings:
  the number row became cull target slots, so `0` / `shift+0` now CYCLE the modes
  (ScaleMode::CYCLE) and the four exact modes stay config-bindable only (see Cull).
- Rotate (view) + honor EXIF orientation - kamadak-exif - both BUILT (EXIF v0.1; interactive
  view rotate v0.1.x via a mesh; journal 0012)
- Animated GIF / WebP playback - multiframe + per-frame duration [swayimg] - BUILT (v0.1.x:
  Frames model + reactive request_repaint_after + play/pause; journal 0014); mpv-style FRAME
  STEP `,`/`.` with a "frame X/N" counter added v0.4 (journal 0020)
- Mode switch viewer<->grid (one key = Enter) + slideshow [swayimg] - viewer<->grid BUILT
  (v0.3, journal 0019); slideshow BUILT (v0.4: `s` auto-advance, `[view] slideshow_secs`,
  reactive so idle stays 0%; journal 0020); collage, collage pages / rolling, shuffle, `[` / `]`,
  fade and the progress bar BUILT 0.6.30 (T-065, D-138, D-141, journal 0129)
- Chessboard background for transparency [swayimg] - BUILT for 0.6.13 (D-083, T-010, journal
  0068): viewer + grid, `[view] transparency`
- Colors `[colors]` (background, grid_background, panel_background, accent, mark as
  `"#rrggbb"`) - BUILT v0.5.1 (2026-09-01, journal 0027; blik-core `config::Palette` as RGB
  bytes, the bin converts). Full theming (fonts, widget style, presets) - MAYBE later, not
  planned
- Fullscreen toggle with its OWN default fit mode [XnViewMP fullscreenFit; every viewer] -
  BUILT for 0.6.13 (D-082, T-009, journal 0069): F11, `[view] fullscreen_fit`
- Natural sort as a NAMED mode `[view] sort = "natural"` and the DEFAULT (numeric-aware,
  case-insensitive: `img2` before `img10`; XnViewMP ships "Name" numeric + "Name (not
  numeric)"; pqiv --sort; swayimg defaults to it) - BUILT (v0.5, pulled from v0.8 by the
  owner 2026-09-01: the folder tree needs the comparator anyway; `scan::natural_cmp`,
  `"name"` keeps plain byte order; journal 0026)
- Clipboard: copy image + copy path [qView/XnViewMP] - BUILT for 0.6.13 (D-081, T-008,
  journal 0070): ctrl+c the file's bytes + MIME, ctrl+shift+c the path, `[clipboard]` argv
- Drag a file INTO the window to open it [every desktop viewer] - BUILT for X11 only (D-084,
  T-011, journal 0069): winit 0.30.13 has no Wayland file drop; blocked upstream
- Magic-byte format sniffing, never trust the extension [Loupe/glycin] - BUILT for 0.6.13
  (T-014, journal 0065: decode.rs `backend_for` - HEIF, the raster signatures, then SVG text;
  the extension only breaks ties; JXL sniff BUILT with its decoder, D-100; RAW lands with its
  decoder in v0.9)
- Fit that never ENLARGES a small image (swayimg `optimal`, feh `--scale-down`, XnViewMP
  fitLarge - all default to no-upscale; blik-core view.rs `base_scale` has no 1.0 clamp) -
  PLANNED (v0.8, a `[view]` default decision)
- Viewer MEMORY BUDGET `[perf] cache_mb` (default 256), prefetch radius derived from it,
  neighbours cached at fit size (with O-8) [BENCHMARKS.md 2026-08-29: 498 MB = 7 x 63 MB
  full-res frames under a hard-coded radius 3 + 512 MiB cap, worst of seven] - BUILT v0.4.2
  part 1 (journal 0024): `[perf] cache_mb` 32..4096 caps the prefetch cache and
  `prefetch_radius(cache, frame_bytes)` sizes the read-ahead from the CURRENT entry's
  decoded bytes (1..8 a side; a screenshot folder reads 8 ahead, a 16 MP folder 1 under 256
  MiB) - headless `--selftest` RSS on the 16 MP folder 506 -> 265 MB, riffle unchanged; part
  2 = DECODE-TO-FIT (O-8, same slice): neighbours cached at the draw region's size
  (`Prefetcher::set_limits`, fast_image_resize Box, 6-8 ms per 16 MP frame on the worker),
  the centre published full first then replaced by its fit copy, `want_full` re-decodes one
  id at full size when the view draws more pixels than the copy holds, the GPU max-dimension
  clamp moved to the worker; windowed `--quick` 2026-09-01: 469 -> 290 MB, next 43 ms, idle
  0.0%; the smaps diagnostic the same day split the 290 (BENCHMARKS.md "Regression preset"):
  155 MB toolkit floor (107 of it Mesa RADV's libLLVM + libgallium, shared-clean), 2 x 60 MB
  full frames from the first window going out before the first frame's fit bound (fixed: a
  fit bound appearing dirties the window and `shrink_to_fit` scales full entries down from
  the cached frame), 50-60 MB glibc arena slack (fixed: `mallopt(M_MMAP_THRESHOLD, 1 MiB)`
  in main). After the fixes RSS = floor + budget exactly: 178 MB at open, 251 MB flat after
  navigation with the 256 default (radius 8), 188 MB flat at `cache_mb = 32`; headless 107
  MB; second `--quick` (48dd5ec) under the harness: RSS 253 flat, next 32 ms (was 43: the
  first neighbour is now a fit copy, so the first next-image uploads a quarter of the
  pixels), open 245, idle 0.0. The "under swayimg's 179" gate is restated as floor + budget
  with zero slack; a default under 179 would need `cache_mb <= 24` - OWNER RULING
  2026-09-01: 256 stays, low-RAM users lower `cache_mb` (documented caveats in
  default-config.toml), the floor is O-7's
- STARTUP COST: window mapped at 191 ms = wgpu adapter / surface / pipeline init, last of
  seven viewers; split it with the `--verbose` stamps, PipelineCache, lazy font atlas
  [BENCHMARKS.md] - PLANNED (v0.8, O-13)
- JPEG XL decode via jxl-oxide (pure Rust) - or jpegxl-rs over libjxl 0.11, which is what
  Loupe/glycin AND XnViewMP actually ship (RESEARCH_Loupe.md: jxl-oxide is in neither lock
  file) - BUILT for 0.6.19 with jxl-oxide (D-100, journal 0084; jpegxl-rs is GPL, D-068)
- Color management: embedded ICC -> sRGB on decode via moxcms, untagged = sRGB; monitor
  profiles later [Loupe/glycin; XnViewMP lcms2 (shipped OFF by default)] - PLANNED (v0.9)
- COMPARE view: 2-up, linked zoom/pan, one ACTIVE + one REFERENCE pane, cull keys live
  inside; N<=4 tiles + per-tile offsets post-1.0 [Photo Mechanic L/G, FastRawViewer padlock,
  darktable culling, digiKam light table Sync, XnViewMP compare] - PLANNED (v0.9; the widest
  gap against every culler, RESEARCH_culling-tools.md; RULED 2026-10-11 as D-136, section 17;
  BUILT 0.6.27, journal 0125)
- Lossless JPEG rotate/flip write-back through turbojpeg's transform [oculante] - BUILT v0.6
  (2026-09-16, spike S8 + journal 0029; see sec 5 Structural edit)
- Refresh-on-focus (re-stat the folder when the window regains focus) [XnViewMP] - MAYBE
- Per-image restore of zoom/rotation/position - idea from shufti - MAYBE
- Text info overlay (name/index/dims/format/scale/zoom) - toggle key `i` - BUILT (v0.1.x;
  templated {token} + EXIF fields later; journal 0016)
- Minimal-but-discoverable UX (the `minimal` chrome mode; menus and a toolbar are D-124, section
  13): no persistent chrome, full keyboard always live, info in
  title/overlay, errors on canvas, one context menu [qView] - the `i` info OVERLAY is
  BUILT + field-configurable (`[info] fields`:
  name/index/path/dims/format/size/mtime/zoom/rotation/frame; v0.4, journal 0020; v0.4.1:
  dims/zoom read the CURRENT decoded image - never the previous image's texture - zoom shows
  the effective on-screen scale "N% of actual size", sizes are 1024-based KiB/MiB, mtime
  UTC; a thumbnail that failed to decode is a red-cross grid cell, not a forever-gray
  placeholder); the one context menu is DE-RISKED (S6 PASS, 2026-08-28: a row context menu +
  modal prompts inside the fork's `ui()` at 0% idle) and lands with the v0.5 tree panel
- Cursor-anchored zoom + rounding-error accumulation; nearest/linear filter toggle by zoom
  (pixel-peep) [qView] - cursor-anchored zoom BUILT (v0.4, see "Zoom / pan" above); the
  nearest/linear filter toggle BUILT for 0.6.13 (D-082, T-013, journal 0068: `n`, auto =
  nearest above 200 %)
Browser / organizer
- Grid / contact-sheet overview (`blik .`) - virtualized visible-scheme + worker-pool thumbs
  [swayimg/nsxiv] - S1 Phase 2 PASS (spikes/grid; 40k @ fullscreen: idle/occluded 0.0%,
  scroll 0.66ms/frame, RSS 267MB visible-window-bounded). App code = thumbs pool WITH
  byte-budget eviction + row-bounded read-ahead; scan runs OFF-THREAD (fast: 153k in ~1-2s;
  the ~85s was `ls -l`, not blik - S5 spike SUPERSEDED, see sec 6). v0.3 BUILT (journal
  0019): virtualized `ScrollArea::show_viewport` grid + a blik-core `Thumbnailer`
  worker-pool (id-keyed cache, 256MB byte-budget eviction, condvar anti-spin gate,
  row-capped read-ahead) + visible-window GPU texture load/unload; Enter toggles
  viewer<->grid, the grid cursor IS the playlist cursor, cull-from-grid reuses the viewer's
  cull code (mark/move/copy/trash/undo); v0.4.1 adds MOUSE cells (click selects,
  double-click opens, right-click marks - `grid.rs` records the click during the paint pass
  and applies it after, one repaint per click) and fixes the first-frame row move
  (`grid::geometry` runs before the key loop). Pool width is a config tunable `[perf]
  thumb_workers` (default 6) - see O-4. Measured on the owner's real 153,227-image folder
  (`--selftest-thumbs`, read-only): scan 4.5s off-thread; thumb cache stays 255MB (bounded);
  peak RSS 1.9GB @ 6 workers / 3.9GB @ 14 (the pool's transient full-size decode buffers,
  NOT the cache)
- Thumbnail cache: freedesktop spec ($XDG_CACHE_HOME/thumbnails/<size>/md5(file-URI).png,
  buckets 128/256/512/1024, Thumb::URI+MTime, mtime-validated) + EXIF-embedded-thumb
  fast-path [feh/nsxiv] - IN-MEMORY byte-budget thumb cache BUILT (v0.3, bounded 256MB); the
  ON-DISK freedesktop cache + a reduced-scale/streaming decode path stay PLANNED (O-4; D-109:
  the scaled decode first, T-050, the cache only if needed) and are the real fix for the
  transient FULL-size-decode peak RSS the v0.3 bench surfaced (currently mitigated by the
  `[perf] thumb_workers` knob, journal 0019). UPDATE 2026-10-08: the scaled decode is BUILT
  (T-050, journal 0094) and fixed the peak; the on-disk cache is BUILT, off by default (T-015,
  D-112, journal 0095)
- Image list: recursive + adjacent load; sort alpha/numeric/mtime/size/random + reverse;
  filelists (save/restore a cull session, stdin) [swayimg/feh] - SORT name/mtime/size +
  reverse BUILT (v0.4, `[view] sort`/`sort_reverse`; name is stat-free + the default,
  mtime/size stat per file; journal 0020). RECURSIVE BUILT v0.5.1 (2026-09-01, journal 0027:
  `-r` / `[view] recursive` for CLI directories, the tree's shift+Enter / "Open recursively"
  per folder; `scan_dir_with` prunes dot-dirs, stays on one filesystem, orders a folder's
  own images before its subfolders - `natural_path_cmp`; synchronous, off-thread is the
  follow-up if a real tree stalls); adjacent + random + filelists still PLANNED
- Navigation: next/prev/first/last/next_dir/prev_dir/random; ranger-style riffle
  (cursor-move auto-loads focused image); per-directory cursor memory [imv/vimiv] -
  next/prev/first/last BUILT (v0.1; held keys auto-repeat since v0.4.1, cull keys never);
  next_dir/prev_dir/random + per-directory cursor memory PLANNED
- Marks: first-class multi-select (toggle, count, anchor, range/invert/paint/jump;
  auto-unmark-on-delete; clear/restore undo); persisted + named bins; a %m-style selection
  token [nsxiv/vimiv] - v0.2 BUILT (in-memory: m toggle / shift+m clear / count +
  auto-unmark-on-remove; marked-if-any-else-current drives every cull op; journal 0018).
  Anchor + range / invert BUILT 2026-11-24 (T-329, D-341 R1, journal 0376): alt+shift+m
  marks from the last marked picture (else the marked one nearest the cursor) to the shown
  one, either way, shift+click in the grid the same; ctrl+shift+m inverts the shown list's
  marks, pictures a filter hides keep theirs; neither is file work, so neither is undone.
  PLANNED still: paint/jump, persisted + NAMED bins (O-5 SQLite), the %m token.
- Cull: a keystroke moves/copies/trashes the target (marked-if-any-ELSE-current) then
  advances - NATIVE (async, undoable, direct list-model update; NO stat-diff, no ghosts, no
  UI block). Targets = config `[targets]` slots 1..9 -> dirs (v0.2); the RUNTIME "set
  target" action is BUILT (v0.5, 2026-09-01, journal 0025; DE-RISKED by S6): digits or the
  context menu in the tree panel set slot N to the cursor folder, runtime targets persist in
  `$XDG_STATE_HOME/blik/targets.toml` (loaded over config `[targets]` slot by slot;
  `config::save_targets_state` writes it atomically) with a Save / Forget / Stay prompt on
  exit (`q` or the window close, which is cancelled for that frame) when they changed - the
  owner's choice, superseding both the v0.2 "deferred" note and the earlier "favorites in
  TOML" plan. Keymap LOCKED 2026-08-28 (superseding the digit scale-modes): bare 1-9 MOVE
  current -> slot N + advance, shift+1-9 COPY (leaves original; config-swappable), 0 /
  shift+0 cycle scale mode, Delete = TRASH (XDG + undo), Shift+Delete = permanent (the ONLY
  non-undoable op; NO modal - the tool's speed ethos, HUD says so), u = undo. Move + trash
  REMOVE the item from the list; copy LEAVES it (multi-bin). [model from nsxiv/feh/vimiv] -
  DE-RISKED (spikes/cull PASS) + v0.2 SINGLE-ITEM BUILT (trash/permanent/move/copy +
  collision/EXDEV + single-level undo + HUD; blik-core Playlist/fileops/cull - cull.rs moved
  from the bin into blik-core in v0.4.1; `--selftest-cull` PASS): stable-id mutable list +
  GENERATION-GATED id-keyed prefetch (idle 0.0%; a naive re-scan spun 99.9% - the worker
  must block until the focus window changes). Marks (m toggle / shift+m clear) + BATCH
  (marked-if-any-else-current, auto-unmark, one undo restores the whole batch to exact
  positions) now BUILT too (v0.2 COMPLETE; journal 0018, O-12). v0.4 adds a cull ARM-LOCK:
  `c` toggles whether the 1-9 move/copy keys are live (LOCKED by default via `[cull]
  arm_on_start`; a "CULL ARMED" HUD shows the state), a safety against accidental moves
  while just viewing - Trash/Delete/Undo are never gated (journal 0020). R-8. (blik's
  differentiator)
- File ops: copy/move/rename/delete(trash) native; exec argv vectors (no shell) -
  copy/move/trash BUILT (v0.2 `fileops`, hardened v0.4.1 - see R-8); rename + the exec-argv
  hooks PLANNED (section 12 Tier 1)
- Filesystem watch - inotify on parent dir [swayimg/nsxiv] - deferred POLISH, post-1.0 (the
  S5 spike is SUPERSEDED, sec 6: the scan is readdir-fast, the watch was never a gate)
- Info overlay: user {token} templates over a state vocabulary (name/index/count/dims/EXIF),
  SAFE interpolation (no shell) [imv/feh] - MAYBE
- Sidecar captions: dir/img.txt read + in-app edit/save [feh] - MAYBE (cull annotation)
- COMPANION files travel with the image on move / copy / trash / undo (.xmp, .txt, same-stem
  RAW+JPEG pairs; every culler and XnViewMP do this; blik never WRITES sidecars) - BUILT
  v0.5 (2026-09-01, journal 0026): `fileops::companions` = same stem + an extension in
  `COMPANION_EXTS` (xmp, txt, cr2, cr3, nef, arw, dng, raf, orf, rw2, pef, srw - none in
  `IMG_EXTS`, so a companion is never itself a list item) plus `<name>.xmp`; one readdir per
  source folder per cull op (never per file); a companion failure is reported, never fails
  the image; `[cull] companions = false` moves the image alone. Permanent delete takes them
  along too.
  CONFIGURABLE for v0.6.2 (D-056, journal 0044): `[cull] companion_exts` (default the list
  above + `json`); the full-name form covers `<name>.xmp` and `<name>.json` when listed; an
  image extension in the list is dropped with a warning.
- Profiles/presets: [profile.cull] / [profile.view] in TOML, --profile [feh themes
  reframed] - MAYBE
- Marks/flags: a small numbered/lettered bitmask per image + FILTER-BY-FLAG (isolate
  keep/reject) + set algebra (selection<->flag union/intersect/subtract) - central DB, no
  sidecar [Geeqie: 10 marks, bare digit N toggles mark N by DEFAULT, Ctrl+N selects by mark,
  `m` shows them, the central `marks` file is saved by default (RESEARCH_Geeqie.md,
  corrected 2026-08-29 - the earlier "no default keys / opt-in file" was wrong); every
  culler is flag-first with XMP] - PLANNED post-1.0 (2026-08-29: blik's target FOLDERS are
  the persistent state; flags matter only when files must not move; note blik's bare digits
  already MOVE, so Geeqie's digit-marks would collide)
- Flag-buckets: Alt+1/2/3 toss the current image into bucket N while riffling, then flush a
  bucket to a target folder [gThumb selections] - PLANNED (lightest collect-then-act cull)
- Ratings 0-5 (+ reject), SEPARATE from binary marks, on number keys -> central DB (NOT XMP
  write-back) [Geeqie/nomacs] - MAYBE
- Collections: a named, ordered, CROSS-FOLDER path list that BECOMES the nav set; stored in
  the central DB (optional .gqv import/export); per-item note, tolerate-missing,
  go-to-original [Geeqie/gThumb catalogs] - PLANNED
- Cull engine detail: keypress -> move/copy/trash/append-to-collection to a target,
  AUTO-ADVANCE, reversible single-level UNDO; targets bound to DIRECT keys [Geeqie
  sort-bar] - BUILT (v0.2, the "Cull" entry above is the record); append-to-collection
  PLANNED with collections
- Tags - central DB or flat-text [vimiv] - MAYBE (off by default)
- Follow mode: vimium-style typed labels on thumbnails to jump/select [pqiv] - PLANNED
  (keyboard cull)
- Live filter box: narrow the folder by name as you type [nomacs] - PLANNED
- Pattern-rename primitive: <old> / <d:3> tokens, inline single + multi-file [nomacs] -
  PLANNED
- Archive viewing: cbz/cbt as virtual nodes in the one nav list (zip/tar random-access;
  cbr/cb7 deferred); extraction in VIEWING order, "portrait pair / landscape or cover alone"
  page rule [pqiv; mcomix + YACReader converge on it] - MAYBE (post-1.0)
- Resume last session: reopen last folder + cursor [qView gap + shufti; O-5] - HAVE v0.8
  (T-012, D-088: bare `blik`, per-folder cursor, `[session]`); per-image zoom / rotation /
  pan - not planned
- Unix glue: stdin image, filelist-from-stdin, output-selection to stdout [pqiv/feh] -
  PLANNED
- Recent dirs [nomacs/qView] - BUILT v0.5 (2026-09-01, pulled from v0.8 by the owner;
  journal 0026: `$XDG_STATE_HOME/blik/recent.toml`, most recent first, `[tree] recent` = how
  many (0 = off, the file is never written); `r` in the tree / ctrl+r elsewhere opens a
  picker modal, a missing folder shows dim and is skipped). Pinning: not built (a POST-1.0
  nicety)
- Folder TREE side panel [XnViewMP/nomacs/Geeqie] - a LAZY whole-filesystem tree from `/`
  (one readdir per expand, never recursive; mount points flagged from /proc/self/mountinfo
  and never auto-descended; symlinked dirs marked, followed only on explicit expand; dotdirs
  behind a toggle), revealed to the opened folder at start, a toggle in BOTH viewer and grid
  (default hidden), its own `[keys.tree]` table (`t` toggle+focus, Tab hop, j/k, l/h
  expand-or-child / collapse-or-parent, Enter loads the folder, 1-9 set target N, n new
  folder, `.` hidden; digits in the tree never cull), click = load, right-click = the one
  context menu, lazy image COUNTS on visible rows (`[tree] counts`, default on) - SPIKE S6
  PASS (2026-08-28, spikes/tree_panel: idle/occluded 0.0% with panel + menu + modal open,
  flatten 2 ms at 10k rows, paint 0.1 ms/frame) -> BUILT v0.5 (2026-09-01, journal 0025:
  blik-core `tree` + `counts`, bin `tree.rs` as `egui::Panel::left` + `CentralPanel` inside
  the fork's `ui()`, `Mode::Tree` keymap table, `[tree]` config; `Playlist::replace` mints
  fresh ids on a folder load; an image-less folder is a legal state and shows the panel;
  smoke: reveal 8 readdirs in 2 ms, idle 0 CPU ticks with the panel open). Reveal is
  SYNCHRONOUS on panel open (39 ms cold over sshfs in the spike; off-thread is a follow-up
  only if a real folder stalls). Reverses RESEARCH_nomacs's "DEFER the tree dock" verdict
  (decision log 2026-08-28)
- Drag-and-drop cull [XnViewMP] - drag the current / marked images from the grid onto a tree
  folder = move (shift = copy), a collapsed row spring-expands after ~0.7 s of hovering;
  reuses the digit keys' code (`cull::send_to_dir`, the shared body of `send_targets`) so
  `u` undoes a drop the same way - S6 PASS -> BUILT v0.5 (2026-09-01, journal 0025). A drop
  is NOT gated by the cull arm-lock: a drag onto a folder is a deliberate gesture; the lock
  guards accidental digit presses (decision 2026-09-01).
- New folder from the tree - context menu / `n`, a modal one-line prompt (mkdir a cull bin
  on the fly; the cursor lands on it, so a digit then sets it as a target) - S6 PASS ->
  BUILT v0.5 (`fileops::make_dir`: one path component, never over an existing path)
Structural edit
- Crop - BUILT v0.6 (2026-10-01, journal 0032; spike S9): alt+c in the viewer opens a
  rubber-band with 8 handles over the image (drag draws, handles resize, drag inside moves;
  Alt = centered, Shift = aspect-snap to `[edit] crop_aspect_ratios` + inverses (default
  1:1/4:3/3:2/16:9; D-078, journal 0062), Ctrl = square - the
  satty grammar); Enter writes, Esc cancels, the mode owns the keyboard. JPEG = ONE lossless
  turbojpeg transform (net EXIF x view op + dest-space crop; the origin visibly snaps to the
  MCU grid, w/h free - S9); PNG pixel-exact re-encode; lossy formats refused. The mtime
  ALWAYS updates (a crop changes what the photo is - owner ruling 2026-09-16, no key). An
  unaligned JPEG crops fine unrotated; under a rotated view it is refused (S9 finding 4:
  crop cannot rescue an imperfect op).
- UNDO HISTORY + REDO - BUILT for v0.6.4 (journal 0047; D-061, T-029; supersedes the
  "single-level" of D-018 / D-048): one session history of cull ops and on-disk edits,
  `[undo] depth` deep (default 100); `u` walks back newest first, `U` (shift+u) redoes what
  undo brought back until a new action; after a folder switch older entries are detached
  (files go back on disk, never into the new list; redo starts over); memory-mode records
  share one `[edit] undo_memory_mb` budget, the oldest dropped first. Undo of a partly
  failed batch stays on top for a retry.
- Undo for destructive edits - BUILT for v0.6.2 (journal 0043; D-048, D-053, T-020): crop
  and the lossy re-encode record an undo on `u` (in the history above since v0.6.4); `[edit]
  undo = "trash"` (default: the original moves to the XDG trash, a rename on the same
  filesystem) | "memory" (the original encoded bytes stay in RAM until the next edit, capped
  by `[edit] undo_memory_mb`, default 512 - a bigger file REFUSES the edit, message names
  the key) | "off". A trash refusal refuses the write, file untouched. A lossless rotate/flip
  keeps its original the same way (D-108, journal 0092; the inverse transform of D-048 gave the
  same picture but not the same bytes, so `cmp` against a backup failed) - undo is byte-exact
  for every edit; in memory mode a bulk run's originals share the cap. Write order (trash
  mode): encode to a temp file in the same folder -> trash the original -> rename the temp onto the path. Undo (trash mode): the
  edited file goes to the trash too (undo never deletes), then the RECORDED trash item comes
  back - not "the newest item for that path", which after the first step is the edited file.
  The record persists in `<state dir>/edit-undo.toml`, so `u` works after a restart; it is
  refused when the file no longer matches it (size + mtime), and cleared once used.
  Memory-mode records are not persisted. Occupied path: D-019.
- Key help overlay - PLANNED v0.7 (T-028, owner 2026-10-07: could not find the trash key): `?`
  shows every binding of the LIVE keymap (the user's config, not a static list) for the
  current mode; Esc or `?` closes.
- Open with / external editors - HAVE v0.8 (D-046, D-089, T-021): `[open_with]` argv entries,
  `o` = the "Open with..." chooser incl. the xdg image/* apps + xdg-open, `e` = entry 1,
  reload on change; per entry in place (default) or on a `(edit)` copy.
- Bulk rotate/flip over the MARKED set - HAVE v0.8 (T-005 research journal 0073, T-046
  journal 0078, D-091): the write keys act marked-or-current; a marked set is classified by
  header, asks once with counts when some JPEG would re-encode, runs on a worker and is one
  undo step.
- Rotate / flip (write-back) - BUILT v0.6 (2026-09-16, journal 0029; spike S8): alt+r /
  alt+shift+r / alt+h / alt+v in viewer AND grid write what is on screen - EXIF orientation
  and the view rotation compose with the op into ONE transform (`edit::Orient`, the dihedral
  group, 64-case tested). JPEG = turbojpeg lossless with `perfect`; non-MCU-aligned edges
  WARN then RE-ENCODE on a second press of the same key at `[edit] jpeg_fallback_quality`
  (default 95, metadata carried over; owner superseded the original REFUSE-only policy
  2026-09-22, journal 0030; `[edit] jpeg_lossy_fallback = false` restores it - trim stays
  rejected, it cuts pixels silently); the EXIF Orientation tag is byte-patched to 1 in
  place; PNG re-encoded (pixel-lossless); lossy formats refused. Atomic tmp+rename; `[edit]
  rotate_keeps_mtime` (default true) restores the mtime, on the lossy path too
- Resize / scale - fast_image_resize - PLANNED v0.7 (D-054, T-002: one core op, GUI key
  + CLI)
- Format convert (single + batch) - core encode - PLANNED v0.7 (D-054, T-003)
CLI / batch (ruled 2026-10-07, D-064..D-068; findings in RESEARCH_batch-uses.md; the
earlier "Batch compress / optimize ... open question O-2" line is superseded)
- PRODUCE commands write into `-o DIR`, sources untouched, collisions ` (n)`; ORGANIZE
  commands move in place: dry run by default, `--apply`, undo log (D-066)
- v0.7.0: shrink (`--max-size`, `--fill WxH`), convert (jpeg / png / webp lossless / avif),
  rename by date + date folders, strip metadata + auto-orient, `blik check` + stats -
  PLANNED (D-064, T-002 / T-003 / T-031..T-033)
- `blik strip` + `blik orient` (produce, D-075, T-032) - BUILT for 0.6.9 (journal 0056):
  `-o DIR`, own names, CLI only. Strip keeps only ICC (JPEG segment / PNG + WebP chunk
  filter, pixels untouched; a rotated photo keeps an Orientation-only EXIF); `--gps-only`
  unlinks and zeroes the EXIF GPS directory and drops XMP + MPF previews; AVIF / HEIF / GIF
  / TIFF skipped + counted. Orient turns JPEGs losslessly (Orientation reset, metadata
  kept), an unaligned JPEG is skipped + counted unless `--allow-lossy` ([edit]
  jpeg_fallback_quality); PNG re-encoded; other formats skipped; upright files copied
- `blik check` + `blik stats` (read-only, D-076, D-077, T-033) - BUILT for 0.6.11 (journals
  0058, 0059). check: ok / warning / damaged / unsupported per file, damaged + warnings with
  paths on stderr, one summary line, exit 1 when damaged; JPEG = marker walk + libjpeg-turbo
  decode, PNG = chunk CRCs, WebP / GIF / HEIF = size walks + decode; WebP / AVIF / HEIC /
  TIFF / BMP are named as "cut-off and header damage only". stats: headers + EXIF only,
  aggregates only (no names). After a JPEG, padding (0x00 / 0xFF) and whole preview JPEGs
  are normal; with an MPF index, the listed previews must be whole and unlisted runs under
  512 bytes are camera slack; other trailing data is a warning that shows its first bytes.
  The viewer prints the same JPEG walk's finding in amber over a cut-off JPEG it still shows
  (T-045, journal 0061)
- `blik shrink` + `blik convert` (produce, first v0.7 slice, D-069, T-007; GUI keys are the
  next slice) - BUILT for 0.6.5 (journal 0050). `blik shrink -o DIR [-r] [--size N|WxH]
  [--fill WxH] [--max-size SIZE] [--quality Q] [--to FMT] [--metadata all|none]
  [--first-frame] [-j N] INPUT...`; `blik convert` takes the same with `--to` required and
  no size flags. INPUT = files and folders (`-r` = subfolders); a folder's subfolders are
  mirrored under DIR, files land flat; DIR is created. Output format: `--to` (jpeg / png /
  webp = lossless / avif via the linked ravif), else shrink keeps JPEG and PNG and writes
  anything else as JPEG (PNG with alpha). Orientation baked in, EXIF Orientation reset to 1.
  Never enlarges; an image that already fits, in the same format, under the budget, is
  copied byte for byte. Resize = Lanczos3 (the viewer keeps its Box filter). Metadata `all`
  (D-067): JPEG gets the source's APPn / COM segments, PNG / WebP get EXIF + ICC + XMP
  (T-044, journal 0066; the MPF preview index is not counted as lost), AVIF gets EXIF and
  loses ICC + XMP - losses are counted per kind in the summary line, listed per file with
  `-v` (owner 2026-10-07: ten identical stderr lines buried the summary); GPS-only stripping
  comes with the strip module (T-032). `--max-size` (JPEG / AVIF) searches quality from Q
  down to 30; still too big = that file is NOT written and reported. `--fill WxH`
  centre-crops to the aspect, then scales to WxH (never up). Animated inputs are skipped and
  counted unless `--first-frame`; SVG inputs are skipped (no pixel size). Writing: encode in
  memory, pick the ` (n)` name (`fileops::unique_dest`), create it with create-new semantics
  (an existing file is never replaced, even in a race), remove a partial file on error;
  sources are only read. Workers: `-j`, default `[batch] jobs = 0` = min(cores, 4) (a 16 MP
  frame is 64 MB of RGBA per worker). Summary on stdout, per-file errors on stderr, exit 1
  if anything failed, 2 on a usage error. `[batch]` keys: shrink_size (2048), jpeg_quality
  (85), avif_quality, avif_speed, jobs, metadata
- GUI shrink / convert (slice 2, D-070, T-002 / T-003) - BUILT for 0.6.6 (journal 0052).
  alt+s / alt+x act on the marked images, else the shown one (viewer + grid). alt+x first
  shows a chooser (j jpeg, p png, w webp, a avif, Esc cancels) that owns the keyboard.
  Outputs: `[batch] export_dir` ("" = an `export/` subfolder of each image's folder;
  relative = under it; absolute or `~/` = as given), ` (n)` on clashes; the pipeline is
  `batch::process`, run on a worker thread with progress in the status line. One history
  entry per run: `u` deletes the files it made while their size + mtime are unchanged (an
  edited one is kept and named), `U` re-runs it. The view rotation (`r`) is not applied -
  exports use the file's orientation. shift+alt+s asks for the size first (a prompt
  prefilled with `[batch] shrink_size`, N or WxH; D-079, journal 0063).
- Lossy WebP (D-072, T-039) - BUILT for 0.6.7 (journal 0054). `--to webp` / chooser `w` =
  lossy at `[batch] webp_quality` (80) through the system libwebp (own FFI, feature
  `libwebp`); `--lossless` / chooser `W` = lossless (screenshots, graphics). EXIF + ICC go
  into the RIFF container (VP8X, ICCP, EXIF chunks). A build without the feature writes
  lossless and the summary says "lossy WebP not compiled in". `--max-size` works for lossy
  WebP like JPEG / AVIF.
- `blik rename` + `blik datefolders` (organize, D-066, D-074, T-031) - BUILT for 0.6.8
  (journal 0055). Names from EXIF DateTimeOriginal (else DateTimeDigitized; undated
  skipped + counted, `--mtime-fallback` opts in); `[organize] rename_pattern` /
  `folder_pattern`; companions travel with their image; a file already named / already in
  place is skipped. Without `--apply`: the plan + counts, nothing moves. With it: no-clobber
  moves (hard link + unlink; across filesystems a create-new copy), an undo log written as
  it goes; `blik undo` reverses newest-first, refusing a file whose size / mtime changed or
  whose old name is taken, and removes the date folders the run created once empty.
- `blik fixext` + `blik rawsplit` (organize, D-085, T-034) - BUILT for 0.6.13 (journal
  0067): fixext gives a file the extension its bytes say (case kept, full-name sidecars
  follow, unknown formats counted); rawsplit moves the RAW half of each RAW+JPEG pair with
  its full-name sidecar into `RAW/` next to it; same dry run / `--apply` / undo log
- v0.7.x: wrong extensions, RAW split, duplicates, CBZ, PDF, contact sheet, JPEG optimize,
  PNG squeeze (oxipng), animated WebP (T-043; lossy stills moved into v0.7.0, D-072 /
  D-073), JPEG XL view + `cjxl` hook (BUILT, D-100); to-sRGB BUILT (`--srgb`, D-105) ahead of the v0.9
  colour-managed viewing - PLANNED (D-065,
  D-068, T-034..T-041)
RAW
- RAW = EMBEDDED PREVIEW FIRST: open a RAW by its embedded JPEG (size gate: skip a preview
  smaller than the fit rect; honor orientation) behind the pluggable decoder trait - what
  Photo Mechanic, Narrative and XnViewMP's default do, FastRawViewer decodes on purpose
  (exposure argument) [RESEARCH_culling-tools.md] - PLANNED (v0.9, gated by spike S7: crate
  choice, preview-size survey over the owner's cameras); FULL decode (LibRaw / rawler)
  post-1.0
TUI / terminal
- S4 re-scoped 2026-08-29: not a full TUI viewer - a cull STRIP over the kitty graphics
  protocol (sixel only where the terminal is foot; viuer / ratatui-image abstract both) +
  ONE CLI verb `--print` / thumb-to-file for previewers (yazi, ranger)
  [RESEARCH_terminal-viewers.md] - post-1.0 (S4 gates it)
Annotation (arrows / text / blur over an image)
- Studied 2026-09-22 [RESEARCH_satty.md]: satty measures the floor at ~12k LoC of vector
  tools (its text tool alone is 1.9k) - raster-adjacent scope D-003 excludes. PROPOSED, not
  ruled: DELEGATE - an O-3 hook / opener that pipes the current image to satty and reloads
  on save (post-1.0, with hooks); never in-app tools. Single ideas pulled forward instead:
  clipboard copy = pipe to a configurable `copy-command` (wl-copy) [v1.0 table stake]; crop
  modifier grammar (Alt centered, Shift aspect-snap, Ctrl square) - TAKEN by the v0.6 crop
  (2026-10-01, journal 0032); unbound-key name in the status line - BUILT v0.6 (2026-09-22,
  journal 0030: an unbound chord shows its own `[keys.*]` spelling, "unbound: alt+k"). Key
  help `?` / F1 - BUILT for 0.6.12 (D-080, journal 0064): every live binding of the mode,
  in sections.

## 6. Spikes (gate before app code - revisited 2026-08-27)

STATUS: S1 + S2 (toolkit + fast decode/prefetch) were the real blockers and PASSED; v0.1 app
code started on them (journals 0000, 0009). S3 (formats) is a quick v0.1.x confirm; S4 (TUI)
is post-v1; S5's watch is v0.3. The original "blocking S1-S5" gate was over-broad.

Each spike is spikes/<name>/ with RUN.md (exact commands, the risk it answers, the pass/fail
budget) and RESULTS.md (bold Verdict, real numbers, decision, follow-ups folded here). Spike
code is throwaway.

- S1 GUI hot-path: THREE display paths on the same image hot-path - egui (eframe, native
  Wayland via the vendored egui PR #8398 patch), winit+wgpu (no framework), and a CPU
  softbuffer baseline (fast_image_resize, swayimg's model) that doubles as the `--no-gpu`
  fallback. Decode -> display -> zoom/pan/rotate + a virtualized thumbnail grid over a big
  folder (5k-50k). Measure (RELEASE ONLY, per D-009): frame time, idle CPU (reactive ->
  ~0%), occluded CPU (~0%, proves the eframe patch), memory, grid-scroll cost, LoC /
  ergonomics. Rig adapted from music_player/spikes/gui_cost/measure.sh. DECIDES D-005 - GPU
  is primary; the CPU path is the low-VRAM fallback + baseline, not the default.
  - MEASUREMENT MODEL: a viewer is REACTIVE (draws only on input), so measure idle CPU (~0),
    occluded CPU (~0), open-to-pixels, and per-zoom-step cost (`--bench`: re-scale +
    present) - NOT sustained fps.
  - softbuffer measured (dev sway, 800x600 window): present ~0.7ms, zoom re-scale 8.9ms
    (8MP) / 18.6ms (16MP) with caching + fast_image_resize -> a USABLE `--no-gpu` fallback
    (smooth ~8MP, borderline 16MP; re-scales from full-res each step, so O-8 decode-to-fit
    helps). GPU should make zoom ~free (transform on a once-uploaded texture); the
    winit_wgpu/egui rows will confirm.
  - S1 PHASE 2 (thumbnail grid) - PASS (2026-08-28, spikes/grid/): virtualized
    `ScrollArea::show_viewport`
    + a std::thread thumb worker-pool + visible-window texture load/unload. RELEASE, 40k @
    fullscreen 3440x1440: idle 0.0%, occluded 0.0% (reactive), grid-scroll 0.66ms/frame
    build, open-to-first-thumbs 36ms, RSS 267MB (bounded by visible textures, NOT folder
    size). App-code takeaways: row-bounded read-ahead (never raw geometry); byte-budget
    eviction of the CPU thumb cache (spike left it unbounded). CORRECTION (2026-08-28,
    measured on the owner's real 153k folder): blik's scan is FAST - 153,227 images
    enumerated in ~1-2s (walkdir uses readdir d_type, NO per-file stat; raw readdir of 306k
    entries = 1.4s). The earlier "~85s NAS" was `ls -l` stat-storming every file cold over
    the network, NOT blik. So the S5 async-scan SPIKE is SUPERSEDED (unnecessary); v0.3 just
    runs `scan_dir` off-thread so the first frame is instant during that ~1-2s.
- S2 Decode + lazy-load throughput: image + fast_image_resize. Open-first-image latency,
  neighbor prefetch, EXIF-orientation correctness, big-folder scan time. Decides the perf
  model behind principle 1.
- S3 Format coverage: webp / avif / heif (libheif-rs) / svg (resvg) / animated GIF. Which
  decode cleanly, at what cost, what gotchas. Confirms D-004. v0.1.x DONE (static): SVG
  (resvg, default) + HEIF/AVIF (libheif, `heif` feature, default off) all decode; HEIC/AVIF
  ~22ms (2MP-source); SVG colors correct. Animated GIF/WebP = Phase C. (journal 0013)
- S4 TUI feasibility: ratatui-image in foot (sixel). Display quality, and whether ANY
  interaction (zoom region, crop selection) is usable in a terminal. DECIDES D-006.
- S5 Directory scan + watch: SUPERSEDED as a spike (2026-08-28). The scan half is a
  non-issue - blik's enumerate is readdir-fast (153k in ~1-2s; the "~85s" was `ls -l`, not
  blik), so v0.3 just scans off-thread, no spike. The watch half (notify/inotify -> live
  grid updates) is deferred POLISH, not a gate. (See sec 5 Grid + R-3.)
- S6 tree panel (2026-08-28, spikes/tree_panel/) - PASS; BUILT as v0.5 on 2026-09-01
  (journal 0025, fresh code from these patterns). A lazy folder tree as
  `egui::Panel::left` + `CentralPanel` inside the fork's root `ui()`, a row context menu,
  drag-and-drop from the grid onto rows (spring-load), modal prompts, a window-close
  intercept. RELEASE, fullscreen 3440x1440: idle 0.0%, occluded 0.0%, 0.0% with the menu / a
  modal / the prompt open or the pointer parked on the resize edge; 10.5k expanded rows:
  flatten 2.1 ms (on change only), paint 0.11 ms/frame; expand of 10k subdirs 5-6 ms; reveal
  to depth 20 under 1 ms (39 ms cold over sshfs); 115k folder-counts/s in the background;
  RSS 120 MB. App-code takeaways: `egui::Panel` (there is no `SidePanel` in 0.36); the four
  zero-idle style knobs (animation_time 0, text-cursor blink off, scroll animation none, no
  tooltips); read app keys from RAW events and keep rows / cells non-focusable (egui's own
  Tab traversal contests Tab); `close_requested()` is a one-frame flag (CancelClose in that
  frame, latch the quit); no stat per entry (d_type + one mountinfo read); the pure `Nav`
  contract + lazy model unit-tested. See spikes/tree_panel/RESULTS.md and journal 0022.

- S7 RAW embedded preview (planned, gates v0.9): pick the extraction crate, survey preview
  sizes over the owner's cameras (the G80's is the size gate's first data point),
  orientation, time-to-pixels vs the JPEG path. PASS = a RAW opens as fast as its JPEG
  sibling with no full decode.
- S8 edit write-back (2026-09-16, spikes/edit_writeback/) - PASS; gates the v0.6 rotate/flip
  slice. turbojpeg lossless transform (system libjpeg-turbo via pkg-config, crate default
  cmake build OFF): 24MP ops 81-259 ms, rot90+rot270 roundtrip byte-identical; EXIF APP1
  survives the transform and a ~60-line in-place TIFF byte patch resets Orientation to 1 (no
  img-parts dependency); orientation x view-rotate composes into one physical op (90-degree
  outputs decode within +-3 counts of decode-then-rotate - integer IDCT rounding, DCT data
  identical; 180/flips exact); 4K PNG re-encode 163 ms, pixel-lossless; tmp+rename+filetime
  mtime restore works. FINDING: non-MCU-aligned JPEGs (16x16 at 4:2:0) cannot transform
  losslessly - `perfect` rejects, `trim` cuts up to 15 px; proposed policy REFUSE with a
  message (owner to confirm; SUPERSEDED 2026-09-22 - the owner ruled
  warn-then-re-encode-on-confirm instead, `[edit] jpeg_lossy_fallback`, journal 0030). See
  spikes/edit_writeback/RESULTS.md and journal 0028.
- S9 crop transform (2026-10-01, spikes/crop_transform/) - PASS; gates the v0.6.x crop
  slice. KEY FINDING: turbojpeg's crop region is in DESTINATION space (op first, then
  crop) - the crate doc claims the opposite; the rect the user frames on screen goes into
  TransformCrop as-is, no mapping. Only the ORIGIN must sit on the dest image's MCU grid
  (16x16 / 16x8 / 8x8 by subsampling, axes swapped by a 90-degree net transform); w/h are
  free. Crop cannot rescue a rotate on an unaligned source (op runs on the whole image
  first), but op-None crop works on EVERY JPEG. APP1 verbatim (orientation patched by the
  app; EXIF pixel-dimension tags stay stale
  - recorded limitation, not patched). 24MP crop 21-49 ms. See
  spikes/crop_transform/RESULTS.md and journal 0031.

Non-blocking / later: on-disk thumbnail cache design; opt-in SQLite metadata schema.

## 7. Research pipeline

Order (owner-specified): Viewers -> Organizers -> Processing -> Compression -> (maybe) Color
pickers. Surface = Arch Wiki List_of_applications/Multimedia (local snapshot dated
2025-07-02): 43 viewers, 16 organizers, 12 processing, 12 compression, 20 color pickers. See
SURVEY.md for the full enumerated list and the steal/avoid sweep.

Process (from the ds methodology): read a tool (source where feasible, cloned read-only into
reference/), write a RESEARCH_<tool>.md (described behavior + ideas only, no code copied -
license guard), then rule each feature into this file's feature catalog as HAVE / ADD /
REJECT+why / DEFER. RESEARCH_* files are LIVING inventories since 2026-08-29 (before: frozen
after their commit - superseded, the freeze let UNVERIFIED claims and stale `blik:` status
lines live forever): each carries `Last verified:` + `Changelog:` in its header, every claim
cites file:line or URL + access date, nothing stays labelled UNVERIFIED (verify or delete),
and DOC-SYNC applies to their `blik:` lines. Proprietary tools are sourced from manuals,
installed files, and forum evidence (precedent: RESEARCH_XnViewMP.md). The verdict lives
here.

Priority tools to study first:
- Viewers DONE: swayimg, imv, nsxiv, feh, vimiv-qt, qView, pqiv, nomacs, shufti, and
  (2026-08-29) oculante, Loupe (+glycin), Emulsion, swiv, XnViewMP, IrfanView, mcomix,
  YACReader, the terminal viewers (chafa / timg / viu / kitty icat / ueberzugpp), plus the
  whole-market RESEARCH_landscape-2026.md and the culling-native tools
  RESEARCH_culling-tools.md (Photo Mechanic, FastRawViewer, Narrative, AfterShoot, darktable
  culling, digiKam light table). SKIPPED (minor / duplicative / archived): PhotoQt,
  Ristretto, Viewnior, qimgv (its mpv-video-in-viewer idea noted, deferred). Viewer sweep
  COMPLETE; the corpus is re-verified every release (living inventories, see above).
- Annotation (owner-added 2026-09-22): Satty [RESEARCH_satty.md] - the screenshot-annotation
  complement; verdict lives in sec 5 "Annotation" (delegate via hook, steal
  clipboard/crop/keys ideas).
- Organizers DONE: nomacs, gThumb, Geeqie [RESEARCH_*.md] - the light-organizer research is
  complete (collections, flag-buckets/marks/ratings, cull engine, LocationSource, central-DB
  metadata). The heavy DAMs (digiKam, Shotwell, KPhotoAlbum, Phototonic) are the "what blik
  is NOT" reference - not swept (import pipelines / tag databases / face recognition /
  editing = out of scope).
- Processing: ImageMagick, GraphicsMagick, G'MIC, Converseen, Switcheroo, CropGUI, XL
  Converter. DEFERRED (lean sweep): O-2 resolved native-first WITHOUT it; sweep these later
  only to refine long-tail ops + which processing features to expose, once feature-selection
  is done.
- Compression: oxipng, pngquant, jpegoptim, mozjpeg, zopflipng, guetzli, Curtail, Trimage.

Bonus deliverable: after the sweep, name the MOST-SIMILAR existing program(s) to blik's
exact scope (fast viewer + light file-op organizer + structural edit + batch, no DAM, no
editor) and assess whether there is a real market gap. Lands as a positioning section in
SURVEY.md and summarized here.

Research gaps (audit 2026-08-28) - SUPERSEDED 2026-08-29: every gap below is closed by the
11 new RESEARCH files named in the priority list above and by BENCHMARKS.md (the "zero
competitor timings" item); the list is kept as the record of what was missing and why it
mattered:
- No tool whose PURPOSE is culling was studied: Photo Mechanic (the professional standard -
  instant embedded-preview open + tag / reject at speed, i.e. principles 1 + 2 practised for
  20 years), FastRawViewer, Narrative Select / AfterShoot, darktable's lighttable, digiKam's
  light table. blik's cull model was derived from viewers that cull as a side feature.
- The two anchor tools of the positioning have no RESEARCH file: XnViewMP ("closest feature
  shape", "heavy, slow" - asserted, never measured, no version noted) and IrfanView ("the
  reference feel").
- The Rust / GPU peer group is absent: oculante (Rust + wgpu, already ships crop / rotate /
  resize / convert), Emulsion, Loupe (GNOME's default: GTK4 + Rust + sandboxed glycin
  decoders, JXL / HEIF, color-managed), swiv (cloned into reference/, never written up).
- Categories with catalog entries but no prior art: archive viewing (mcomix, YACReader); the
  S4 TUI (chafa, viu, kitty icat, timg).
- ZERO competitor timings: principle 1's number was never measured on any other viewer on
  the same file.
- Conflations in SURVEY: "almost none are Wayland-native" holds only for no-toolkit
  clients - GTK4 / Qt6 apps are native Wayland clients and GPU-rendered, so those two legs
  of the "empty intersection" carry less than the text implies. What survives: the native
  keyboard cull loop + undo safety, open-to-pixels speed (measured on blik only), open
  source, egui-light.
- Catalog gaps the audit surfaced: a COMPARE / side-by-side view (the one culling staple
  every pro tool has; post-1.0 in ROADMAP), natural sort, JXL, color management, fullscreen
  toggle, clipboard, drag-in to open, chessboard (the ROADMAP v0.8 table-stakes list).
  Verdict (2026-08-28): a lean re-check is a v1.0 GATE. DONE 2026-08-29, beyond the lean
  version: the culling workflows (RESEARCH_culling-tools.md), a screen-probe open-to-pixels
  benchmark of seven viewers (BENCHMARKS.md - hyperfine cannot see pixels, it only confirmed
  process start is not the cost), RESEARCH_XnViewMP.md + RESEARCH_IrfanView.md from manuals
  / installed files / forums, source walks of oculante, Loupe + glycin, Emulsion, swiv,
  mcomix, YACReader, and the terminal viewers. The positioning in sec 2 is now written FROM
  the numbers.

## Walkthroughs
Groups of features the owner asked to walk by hand, on test copies (standard rule 38, 2.35.0:
the owner's to ask for, never offered). Status: `waits on T-nnn, ...` / `ready` / `walking H-n` /
`passed YYYY-MM-DD` / `failed YYYY-MM-DD, waits on T-nnn, ...` / `dropped YYYY-MM-DD (D-nnn)`. Each
group's jobs (rule 4's steps: the action first, the text to type alone in a fenced block, "you
should see:") and its pass line go below the table.
None was asked for yet: blik's owner checks are the per-release hNN scripts (D-096, D-353).
| id | status | what it walks | test copies and config |
|---|---|---|---|

## Risk register (section 8)

Spike per risk: R-1 S1 (PASS); R-2 S3 (not started); R-3 S5 (superseded); R-5 S8, S9 (PASS);
R-6 none (vendored patch, O-7); R-7 the slow-box check (done, journal 0153); R-8 cull spike
(PASS, no S id).

Blocks is a milestone id or `-`, never prose; a spike that blocks a milestone has a PASS
before that tag is cut (standard 2.3.0).

| Risk | Spike | Who runs | Blocks |
|---|---|---|---|
| R-1 GUI toolkit choice | S1 (PASS) | LLM | v0.1 |
| R-2 format coverage | S3 | LLM | v0.9 |
| R-3 slow open on big / network folders | S5 (superseded) | - | - |
| R-4 scope creep | none | - | - |
| R-5 lossless rotate / crop | S8, S9 (PASS) | LLM | v0.6 |
| R-6 eframe occluded spin | none (fixed in eframe 0.36.2, T-017, D-212) | - | done |
| R-7 slow-CPU numbers | the Toshiba Z20 check (H-4, done, journal 0153) | LLM over exarch | - |
| R-8 cull data loss | cull spike (PASS, no S id) | LLM | v0.2 |
| R-9 VRAM contention | S10 | LLM + owner | v0.8 |
| R-10 burst grouping misgroups (false merges hide shots) | S11 | LLM + owner | - |

- R-1 GUI toolkit churn / wrong choice. Mitigation: S1 measures three paths (RELEASE) before
  committing; core stays toolkit-agnostic behind a Ui-style seam (lock_surface -> pixmap) so
  a re-host is bounded. GPU is primary; the CPU softbuffer path is kept as a fallback so a
  toolkit problem cannot strand the viewer.
- R-2 Format coverage gaps (HEIF/AVIF/animated) surprise us late. Mitigation: S3 up front.
- R-3 "Fast open" not actually fast on real folders (network mounts, huge dirs). DOWNGRADED
  (2026-08-28, measured): blik's enumerate IS cheap - readdir/walkdir with d_type, 153k in
  ~1-2s; the "~85s" scare was `ls -l` stat-storming cold over NFS, not blik. Residual: a
  ~1-2s scan on the main thread would hitch the first frame, so v0.3 scans OFF-THREAD
  (window paints immediately). Decode throughput stays S2's domain. The S5 async-scan spike
  is superseded (see sec 6).
- R-4 Scope creep toward an editor or a DAM. Mitigation: principle 3 + scope section; every
  feature request checked against IS-NOT before it enters the catalog.
- R-5 Lossless JPEG rotate/crop expectations vs re-encode. Mitigation: decide per-op during
  S3/edit design.
- R-6 eframe-on-Wayland occluded spin: eframe 0.36.1 pins a core (~100%) when the window is
  occluded on native Wayland (a ControlFlow::Poll bug), fixed upstream in egui PR #8398
  (unreleased as of 2026-08-26). Mitigation: the egui path vendors eframe 0.36.1 + the
  two-hunk patch (see music_player/vendor/eframe/ UNDA-PATCH.md); delete the vendored copy
  once a release carries #8398 (tracked in section 11). CLOSED 2026-11-03: eframe 0.36.2 carries
  it; T-017 dropped the vendored copy (D-212).
- R-7 Benchmarks are from a Ryzen 9950X3D (very fast CPU); numbers may not hold on slow
  CPUs. Mitigation: GPU-primary (D-005) offloads DISPLAY to the GPU, so egui zoom stays
  smooth regardless of CPU; the remaining slow-CPU bottleneck is DECODE + thumbnail
  generation, addressed by O-8 (scaled decode-to-fit) + embedded-thumbnail + the thumbnail
  cache. VALIDATE S1/S2 open-to-pixels + the softbuffer fallback on a slow CPU (owner runs
  on a slow box) before trusting the "fast open" budget. The softbuffer `--no-gpu` fallback
  will be noticeably slower on weak CPUs - it is a compatibility path, not a performance
  one. CHECKED 2026-10-13 (journal 0153, Core m5-6Y57 + HD 515, 1920x1080): a 15.8 MP open
  paints in 228 ms (Ryzen 149), the next picture within a frame at a person's pace, idle
  0 %; `--no-gpu` zooms in about 0.15 s (0.5 s of CPU per step). Not yet measured there: a
  batch command (D-069), the grid scrolling, a JPEG above 16 MP.
- R-8 Destructive file-ops data loss (cull is blik's differentiator and inherently
  destructive). Mitigation: Delete = XDG TRASH default (recoverable) + single-level undo;
  Shift+Delete = permanent is the ONLY non-recoverable path; a move INTO a bin handles name
  COLLISION (rename ` (n)`) + CROSS-FILESYSTEM (EXDEV copy+delete); native ops only (no
  shell interpolation). Undo restores from the trash by original path (it re-lists the
  trash; keeping the trash handle is a possible optimization, not what ships). (Superseded:
  undo restores the trash item the Delete recorded, and the by-path fallback reads only the
  file's two XDG trash places, never every mount: T-162, D-218.) Proven in
  spikes/cull (12/12 selftest); app code carries unit tests + a sandbox sentinel guard for
  any destructive test. (Was absent from the register until the cull spike; earned
  2026-08-28.) v0.4.1 HARDENING (a review found undo could overwrite files and desync the
  list): NOTHING in `fileops` ever overwrites an existing file - undo of a move REFUSES an
  occupied original (as the trash crate's restore does) and the entry stays in the undo
  record so `u` retries it; an entry whose restore failed is never re-inserted into the list
  (no phantom entries); an op that changed nothing leaves the previous undo record intact; a
  dangling symlink counts as occupied; a failed EXDEV copy leaves no partial file in the
  bin; a move never dereferences a symlink (same-device rename moves the link,
  cross-filesystem is refused); a batch cull of marked images keeps the SAME image current
  (cursor bookkeeping in `Playlist::remove`/`insert`); and a restored file's cached decode -
  or cached FAILURE - is forgotten (`Prefetcher::forget` / `Thumbnailer:: forget`) so it
  re-decodes. The orchestration (`cull.rs`) moved from the bin into blik-core so all of this
  is unit-tested (journal 0021).
- R-9 VRAM contention (added 2026-10-06): the owner keeps VRAM for local LLMs (foot over
  GPU terminals, Firefox GPU acceleration off); blik's own VRAM use is unmeasured.
  Mitigation: spike S10 measures it per process and picks the zero-VRAM `--no-gpu` path
  (D-047).

## 9. Naming

blik chosen. Czech "blik" = a flash of light; short, one syllable, easy to type as a shell
command, free on crates.io and in the Arch repos (checked 2026-08-26), names the SEEING half
of the tool.

Rejected: glim (crates.io ray-tracer, SourceForge "GLIM" is itself an OpenGL image viewer
with RAW, Arch extra/glim GitLab TUI, and one letter from grim the Wayland screenshot tool).
Generator picks all collided: winnow (the 828M-download parser-combinator crate), cull and
flit (taken crates; flit is also the python-flit command), riffle (P2P app), blad (taken AND
is itself a colour-correct image pipeline). glisk (free coinage) was the runner-up. Name
search used the kenning generator on both the pronounceable and transparent axes; it
over-weighted the culling half, and blik better serves the viewer half.

## 10. Decision log

History, kept as written. From 2026-10-06 every ruling is a row in the "Decisions ledger"
below (D-nnn); entries here are not extended.
- 2026-08-26: D-001..D-008 set in the kickoff design session (see docs/journal/0000 once
  written).
- 2026-08-26: Session 1 research - swayimg (RESEARCH_swayimg.md, docs/journal/0001). Folded
  verdicts into section 5: ADD sort/nav/recursive+adjacent, fixed-scale set incl "keep",
  virtualized grid + worker-pool thumbs + inode+size disk cache, dedicated read-ahead
  thread, mark/skip, chessboard. Key differentiator confirmed: blik makes cull
  move/copy/trash-to-target a BUILT-IN (swayimg leaves file ops to Lua). Finding: swayimg is
  pure-CPU and fast -> S1 must measure a CPU baseline. REJECT: DRM backend, compositor
  overlay, full Lua config engine, exotic-format breadth, blurred backgrounds. nomacs
  flagged as an organizer study.
- 2026-08-26: Session 2 decisions - GPU-PRIMARY native Wayland (D-005 rewrite); CPU
  softbuffer = opt-in low-VRAM fallback + S1 baseline; RELEASE-only performance-measurement
  rule (D-009, from music_player EGUI_CPU.md); reactive repaint + texture-cache the image
  (D-010); config = TOML, Lua reserved for optional scripting only (O-1); added R-6 (eframe
  occluded-spin) mitigated by the vendored PR #8398 patch. S2 ran on small PNGs (partial
  pass; needs large-image data). Building S1 (three paths) next.
- 2026-08-26: S2 large-image result - 16MP G80 JPEG open-to-pixels 73ms cold (PASS, < 100ms
  budget); 4K PNG 98ms, 8K PNG 388ms (worst-case plasma). S2 = PASS with follow-ups: O-8
  scaled decode-to-fit, embedded-thumbnail-first paint, decode-pool-for-scrubbing. See
  spikes/decode_lazyload/RESULTS.md.
- 2026-08-26: S1 softbuffer (CPU) path reworked to the reactive model after a first pass
  mis-measured (busy-loop + re-scale-every-frame read 99% CPU). Corrected: reactive
  (idle/occluded ~0%), cache the scaled bitmap, fast_image_resize. Measured present ~0.7ms +
  zoom re-scale 9-19ms (by source MP) = usable --no-gpu fallback. Established the reactive
  measurement model (per-zoom-step cost, not sustained fps). winit_wgpu + egui paths next.
  See spikes/gui_hotpath/RESULTS.md + journal 0002.
- 2026-08-26: S1 egui path built + measured (vendored eframe 0.36.1 + PR #8398, copied from
  music_player). egui zoom 0.088ms(8MP)/0.145ms(16MP) flat, idle 0% + occluded 0% (patch
  confirmed), RSS ~189MB. vs softbuffer zoom 9-19ms scaling with source. PROVISIONAL D-005
  VERDICT: egui primary + softbuffer --no-gpu fallback; raw winit+wgpu skipped (egui is
  wgpu-backed + supplies UI chrome). Owner to re-confirm. Then S1 Phase 2 (thumbnail grid)
  on egui. See journal 0003.
- 2026-08-27: D-005 LOCKED = egui primary + softbuffer --no-gpu fallback (softbuffer bench
  fixed to about_to_wait + a watchdog; @1080p ~25ms/zoom vs egui ~0.1ms). Owner delegated
  the call.
- 2026-08-27: Viewer research batch - imv, nsxiv, feh, vimiv-qt (RESEARCH_*.md, journal
  0004). RESOLVED O-1 (config = TOML + key->named-command indirection + per-mode registry +
  trie/count/which-key + modes-lite + Lua-at-the-command-layer) and O-4 (freedesktop
  thumbnail cache). Specced the NATIVE cull (keystroke -> move/copy/trash the target =
  marked-if-any-else-current, single key per bin, XDG trash + undo, no stat-diff). Added
  marks/multiselect, ranger-riffle, per-dir cursor memory, info-overlay templates, sidecar
  captions, profiles. REJECT: system()/shell actions, hard-unlink-no-trash, X11 keysyms,
  compile-time/INI config, editor/manipulate modes, IPTC keysets.
- 2026-08-27: Owner clarifications - scripting is LANGUAGE-AGNOSTIC (structured
  external-process protocol, any language + optional embedded Lua), and "no shell" means no
  shell-STRING interpolation (argv/native is fine). Cull TARGET folder set at RUNTIME +
  favorites in TOML; delete=TRASH default, Shift+Delete=permanent. DEFAULT keymap
  discoverable (Delete/copy/move mnemonics), mc keys (F5/F6/F8) as an OPT-IN --profile mc,
  NOT default. Thumbnail on-disk cache toggleable (on by default). Added R-7 (benchmarks are
  9950X3D; validate on a slow CPU; softbuffer is a compatibility fallback, not a perf path).
- 2026-08-27: Viewer sweep FINISHED - qView, pqiv, nomacs, shufti (RESEARCH_*.md, journal
  0005). Folded: prefetch in-flight-handoff + cost-bounded cache + lazy rescan [qView];
  Decoder enumerate/decode split + archive (cbz) virtual nodes + fast-preview-first RAW
  [pqiv/nomacs]; follow-mode (vimium thumb labels), live filter box, pattern-rename
  primitive, ratings 0-5 -> opt-in DB, recent-dirs pinning [pqiv/nomacs]; minimal-UX
  recipe + resume-last-session + cursor-anchored zoom [qView]. RESOLVED O-5 (central opt-in
  SQLite for per-image state + ratings; realpath + optional content-hash key;
  XDG_STATE_HOME; versioned; orphan GC) and DIRECTED O-3 (unix-socket forwarder, not
  shared-mem/TCP-mesh). REJECT: XMP/EXIF write-back, DAM batch engine, color/tone
  manipulators, TCP sync mesh, dlopen/C++ plugin marketplace.
- 2026-08-27: Organizer sweep FINISHED (nomacs earlier + gThumb, Geeqie) + MARKET-GAP
  synthesis (journal 0006). Folded: collections (cross-folder path-lists that become the nav
  set -> central DB), flag-buckets [gThumb selections], numbered marks + filter-by-flag +
  set algebra, ratings-separate-from-marks, the sort-bar CULL ENGINE (target
  move/copy/trash + auto-advance + reversible undo) [Geeqie], the LocationSource
  one-trait-per-location abstraction [gThumb], deferred batched DB writes. gThumb/Geeqie use
  sidecars + embedded write-back whose per-op sync tax VALIDATES blik's central-DB-only
  choice (D-002). O-5 refined. POSITIONING (SURVEY): the fast + light + Wayland-GPU +
  built-in-cull + open intersection is EMPTY - closest XnViewMP (shape) / Geeqie (cull) /
  swayimg (speed); blik composes that gap; personal tool, ~5 users, vibe-coded -> clean
  rewrite. REJECT: sidecars/XMP write-back, import pipelines, DAM/editor batch, boolean
  query-builder UI.
- 2026-08-27: Extensibility + keymap + roadmap decisions (journal 0007). PALETTE = BOTH ':'
  (typed command)
  + Ctrl+P (fuzzy), one registry. KEYMAP: arrows+hjkl default nav; fully custom presets
  (vim/mc/emacs chords via the trie), vim+mc shipped as examples. EXTENSIBILITY (new section
  12): Tier-1 command-registry + state-surface seam (day-0) + external hooks (FILE+CONTROL
  only, no pixel, any language, IPC socket); Tier-2 in-process ops = cargo features /
  built-in Rust modules (graduate into core); post-v1 WASM as the ONLY runtime plugin path
  (wasmtime, sandboxed) + a blik-core->wasm WEB viewer; REJECT Rust-dylib + marketplace.
  Added O-9 (plugin ABI) + O-10 (web build). POSITIONING broadened: a fork / reuse / clean
  reimplementation = win; blik as a 2026 reference-design spike. ROADMAP curated into
  product milestones (v0.1 mpv-viewer -> v0.2 cull -> v0.3 grid+collections -> v0.4
  edit+batch -> v0.5+ -> post-v1). No app code yet (owner: no rush). [SUPERSEDED: the v0.1
  walking skeleton landed the same day; the milestones were re-cut 2026-08-28 after v0.4.1 -
  see ROADMAP.md.]
- 2026-08-27: the media library organizer's use-case study
  (a private note, journal 0008) + O-2/O-3 resolved. The organizer
  drives mpv via spawn + a per-instance Unix JSON socket; packed images = /blob/<hash> HTTP
  URLs (bearer), eager load, no prefetch (the 10MB-"next" stall = blik's motivation).
  Folded: a SOURCE abstraction (file | HTTP+headers | bytes | fd | stdin) into blik-core
  section 4; O-2 RESOLVED (native-first hybrid - image/fast_image_resize/
  oxipng/mozjpeg/webp/ravif native + optional shell-out long tail); O-3 RESOLVED (optional
  single-instance + required MULTI-instance + a BIDIRECTIONAL IPC remote-control protocol,
  commands-in / events-out, section 12); prefetch validated as cross-use-case; G'MIC =
  section 12's headline WASM example; O-11 (overlay). Filed docs/blik-request.md in the
  organizer's repo (server-side fit renditions + manifest+thumbhash + Range/progressive +
  prewarm + local fast-path + the shared protocol; the "blik as [the media library
  organizer]'s Wayland cull client" idea). DEFERRED: the ImageMagick/G'MIC lean sweep until
  feature-selection.
- 2026-08-28 (evening, a Fable 5 review session after v0.4.1; journal 0022): (1) the two
  0021 ledger guards fixed (68f3585). (2) TREE PANEL decided by the owner + spike S6 PASS
  (bd02dda): features = navigate / set target / new folder / drag-and-drop; whole-filesystem
  lazy roots revealed to the opened folder; a toggle in both modes; load on Enter / click
  only; runtime targets in a state file with a save-or-forget exit prompt; digits set
  targets while the tree is focused; lazy counts default on. This REVERSES
  RESEARCH_nomacs.md's "DEFER the FS tree dock (leans DAM; a jump-to-folder input suffices)"
  verdict: the owner's XnViewMP workflow browses by folder and a cull wants its bins one
  click away; the reversal had lived only in ROADMAP - now recorded here. (3) v1.0 DEFINED
  by the owner (ROADMAP): v0.5-v0.7 + the table stakes + O-4 / O-8 / O-7 / R-7; everything
  else post-1.0. (4) RESEARCH-GAP audit (sec 7): the positioning's "faster" / "Wayland-GPU"
  legs are unmeasured or conflated; a lean re-check is a v1.0 gate. (5) Consistency: status
  legend extended to the statuses in use; the watch line corrected (S5 superseded); the
  duplicate O-8 renamed O-8b.
- 2026-08-29 (Fable 5; journal 0023): the RESEARCH RE-CHECK + BENCHMARKS. (1) 11 new
  RESEARCH files (a1cc89c rust peers, ff13089 landscape + culling, 6426ab6 XnViewMP +
  IrfanView, 648bcd4 archives + terminal); the corpus UNFROZEN into living, dated
  inventories (f3fa203) and re-verified file by file (UNVERIFIED resolved or deleted,
  `blik:` lines refreshed to v0.4.1, measured sections added). (2) bench/ harness (4315d80,
  0b37f3c) + results (0b8bb9f) + BENCHMARKS.md (b2636a8): blik 0.4.1 opens slowest of seven
  (269 ms; window mapped last at 191 ms = wgpu/winit init), is heaviest (498 MB = 7 full-res
  frames under a hard-coded prefetch radius 3), ties fastest next-image (40 ms), idle 0% is
  a tie; the 2026-09-01 twelve-viewer round (3d73728 harness, BENCHMARKS.md) confirms the
  shape: 9th of twelve to open (241 ms), map 161 ms, heaviest RSS (469 MB), fast group on
  next (42 ms). Sec 2 positioning REWRITTEN from that: swayimg fills four of five legs;
  blik's unique leg is the numbered-target cull loop + grid + tree in one binary;
  "fast"/"light" are debts, re-measured every release. (3) OWNER RULINGS: v1.0 re-sliced -
  v0.8 = table stakes + PERF DEBTS (memory budget O-14, startup cost O-13, O-8, O-4), v0.9 =
  COMPARE (2-up linked, active + reference; the widest gap against every culler) + COLOR
  MANAGEMENT (moxcms ICC -> sRGB, the glycin recipe) + JXL (jxl-oxide or libjxl via
  jpegxl-rs as glycin does - S3 decides) + RAW as EMBEDDED PREVIEW (3 of 4 pro cullers;
  spike S7 gates it; full decode post-1.0), v1.0 = O-7 + R-7 + BENCHMARKS re-run; persistent
  marks / collections / flag filter stay post-1.0 (target folders ARE the persistent state);
  companion files travel with move/trash; natural sort becomes a named default mode; S4 TUI
  re-scoped to a cull strip + one `--print` verb (kitty protocol; sixel only on foot);
  archive viewing keeps the mcomix/YACReader page rule for later. (4) Answers recorded for
  the owner: swayimg's gallery (since 2.5, `swayimg.gallery.*`), Geeqie marks (10-bit flags,
  filter, set algebra, a central `marks` file saved by default, digits bound by default -
  the "no default keys" the first answer gave was wrong, fixed in RESEARCH_Geeqie.md) and
  collections (.gqv lists that follow moved files and become the nav set) - not for 1.0. (6)
  UNPLACED proposals the verification pass raised, for the owner to place or reject: a
  `keep` scale mode (hold zoom/pan across images; swayimg, oculante - a poor man's compare,
  v0.9 sibling); refresh-on-focus (XnViewMP, oculante, qView - v0.8 candidate ahead of
  inotify); a `[info] title` template sharing the `fields` vocabulary (XnViewMP, qView); a
  list-skip verb (swayimg); vimiv-style `unbind` / `nop` (blik: bind to "none" already does
  it - REJECT); re-rasterise SVG at output size (with O-8); pqiv follow-mode labels +
  nsxiv's full mark vocabulary (post-1.0 marks slice); the media library organizer's two
  open questions (fit ladder, thumbhash vs blurhash) still unanswered. (5) The 498 MB has NO
  config knob today (`thumb_workers` is grid-only); the fix is v0.8's budget [built early:
  v0.4.2 `[perf] cache_mb` + decode-to-fit, journal 0024].

## 11. Open questions (ledger)
- O-1 RESOLVED + v0.1.x PARTLY BUILT (blik-core input+config: Command / KeyChord / Keymap +
  TOML [keys.viewer]; the egui bin routes key events through it; journal 0011. Deferred:
  trie/count/which-key, palette, presets, grid mode). (config + input architecture, from the
  viewer research batch): config FORMAT is TOML. Input uses key -> NAMED-COMMAND indirection
  with a PER-MODE command registry and a single dispatch sink, so TOML rebinding, a later
  command palette, and optional Lua all point at ONE command vocabulary - never hardcode
  key->behavior [vimiv/imv]. Multi-key sequences via a per-mode TRIE + count prefix (`5j`) +
  timeout + double-esc abort + which-key hint + startup shadow/conflict validation
  [imv/vimiv/nsxiv]. Modes are LITE: viewer, grid, command (palette, later) + a global
  layer; NO manipulate/editor mode. TOML keymap uses a `<Mod+Key>` descriptor grammar in
  string values with platform-neutral (winit/xkb) key names; `unbind`/ `nop` kills a
  default. Typed settings with defaults + validation + live-reload. SCRIPTING is
  LANGUAGE-AGNOSTIC: a structured external-process protocol (blik execs hooks with an argv
  vector + a defined stdin/stdout/env contract, so Python / Lua / bash / any language works)
  PLUS an optional embedded Lua for in-process hooks; both point at the SAME command
  registry + a safe state surface. NO shell-STRING interpolation for file ops - exec argv
  vectors or native ops (running external programs is fine and welcome; pasting filenames
  into a shell string is not). DEFAULT keymap is DISCOVERABLE for newcomers (Delete = trash,
  Shift+Delete = permanent, digit-slot move/copy: bare 1-9 move / shift+1-9 copy - see
  Cull); an mc-like layer (F5 copy / F6 move / F8 delete) ships as an OPT-IN preset, not the
  default. Profiles/presets via `[profile.*]` + `--profile` (e.g. `--profile mc`). Default
  nav binds BOTH arrows AND hjkl. The PALETTE is TWOFOLD: ':' types a known command
  (vim/vimiv), Ctrl+P is a fuzzy finder over commands + files (VS Code) - both over the ONE
  command registry. Fully CUSTOM presets (vim / mc / emacs-chords / own combos) fall out of
  the trie (`C-x C-s` etc.); ship vim + mc example presets; discoverable defaults still rule
  (presets opt-in).
- O-2 RESOLVED - NATIVE-FIRST HYBRID: common batch ops native via Rust crates (convert =
  `image` + format crates; resize = `fast_image_resize`; crop/rotate/flip = `imageops`; PNG
  lossless = `oxipng` (pure-Rust, best-in-class, cloned); PNG lossy = `imagequant`; JPEG =
  `mozjpeg`; WebP/AVIF = `webp`/`ravif`). blik is SELF-CONTAINED (one binary, no ImageMagick
  needed). The long tail (gifsicle, guetzli, zopfli, exotic ops/formats) = OPTIONAL
  user-configured SHELL-OUT via the Tier-1 external-hook mechanism (argv, no shell-string).
  The CLI batch = a thin front-end over blik-core's native structural-ops + encoders (same
  code as the GUI edits). The deferred ImageMagick/G'MIC lean sweep would only refine the
  long-tail op list, not this decision.
- O-3 RESOLVED (single-instance + IPC control): single-instance (open-in-existing-window via
  a minimal unix-socket / lockfile forwarder [nomacs, whose shared-mem guard they
  abandoned - REJECT that + TCP peer meshes]) is an OPTIONAL DEFAULT for interactive use.
  blik MUST ALSO support N INDEPENDENT instances, each with its OWN IPC control socket (the
  media library organizer spawns + reaps many concurrently). The IPC is a BIDIRECTIONAL
  remote-control protocol (section 12): commands IN (open / load-playlist, next, prev,
  goto-index, quit, slideshow hold|every-N-s, optional overlay-text) + events OUT
  (current-item-changed(index/id), action-key, exit) [media library organizer]. Exact
  mechanism at app-build time. (config format = TOML, see O-1.) Candidate from the owner
  (v0.4.1): a grid MIDDLE-CLICK opening the cell in a SECOND blik instance that inherits the
  first one's decoded memory - that needs the shared-memory / IPC design here, so
  middle-click stays unbound until then (a plain `blik <file>` spawn would be ~10 lines but
  decodes from scratch).
- O-4 RESOLVED (AMENDED 2026-10-08 by D-109: a scaled JPEG decode comes first, T-050; the cache
  below is built only if its numbers ask for it, and its default is ruled then. BUILT 2026-10-08,
  D-112, journal 0095: the "large" bucket only, off by default): use the
  freedesktop Thumbnail Managing Standard shared cache
  ($XDG_CACHE_HOME/thumbnails/<size>/md5(file://URI).png, size buckets 128/256/512/1024,
  Thumb::URI+MTime, mtime-validated) [feh] - interop with every Linux image app + near-free
  correctness; plus an EXIF-embedded-thumbnail fast-path [nsxiv] and visible-window
  load/unload of GPU textures. LAZY: thumbnails are generated as tiles scroll into view (+
  background pre-gen just ahead), not a bulk pre-scan of the folder. A SETTING disables the
  on-disk cache (generate in-memory only, no ~/.cache writes) - ON by default but
  toggleable, since some users dislike ~/.cache pollution. EXIF is read on demand
  (orientation at decode, full tags for the overlay on view) - NOT stored in the thumbnail
  cache. S1 Phase 2 (spikes/grid) CONFIRMED the visible-window GPU-texture load/unload keeps
  RSS bounded by visible cells (not folder size); the in-memory thumb cache still needs
  byte-budget eviction (the spike left it unbounded), which the on-disk cache backs.
- O-5 RESOLVED (opt-in metadata/state DB): a central SQLite DB (OFF by default) in
  XDG_STATE_HOME (~/.local/state/blik), holding per-image view state (zoom/rotation/pan -
  NOT window geometry, which Wayland cannot restore) + ratings/marks/tags. KEY by canonical
  realpath + an OPTIONAL content-hash (size + xxhash/blake3) secondary key so state follows
  moved/renamed files (path default, hash-follow opt-in). Parameterized queries; schema
  versioning (user_version / migrations); orphan GC for vanished files; save on nav + clean
  exit + debounce (tolerate crashes). Also holds COLLECTIONS (cross-folder path-lists) +
  flag-buckets; ratings kept SEPARATE from binary marks; DEFERRED batched writes with a
  timeout [Geeqie]. The DB is the ONLY metadata default (no sidecars, no XMP write-back -
  export only). [shufti + Geeqie + gThumb, re-engineered]
- O-6 Lossless vs re-encode policy for JPEG structural edits. RESOLVED 2026-09-16 by spike
  S8 + owner rulings: rotate/flip = turbojpeg lossless transform with `perfect=true`, EXIF
  Orientation byte-patched to 1, in-place atomic tmp+rename, no backup; PNG re-encodes
  losslessly; lossy formats refused in v0.6. Imperfect-transform policy AMENDED 2026-09-22
  (journal 0030): default = warn-then-re-encode on a confirming second press (`[edit]
  jpeg_lossy_fallback = true`, `jpeg_fallback_quality = 95`); `false` = the original pure
  refusal. Remaining lossy-edit policy (crop/resize on WebP etc.) decided with those later
  slices.
- O-7 Delete the vendored eframe (+ PR #8398 patch) once an eframe release carries the fix;
  then switch the app + spike to the crates.io eframe (rewriting the app's `ui()` to
  upstream `update()`) and re-run the S1 occluded-CPU measurement. As of 2026-08-27 the fix
  is UNRELEASED (latest eframe 0.36.1 lacks it), so the fork is COMMITTED in-tree
  (vendor/eframe) and the blik GUI depends on it. (Mirrors music_player O-19.)
  CLOSED 2026-11-03 (D-212, T-017, journal 0201): eframe 0.36.2 (2026-09-08) carries the fix and
  keeps `ui()`; blik is on it, the vendor is deleted, idle and hidden CPU 0.00 % (`just idle-test`).
- O-8 Scaled decode-to-fit, RESOLVED 2026-10-13 (the end of this item). v0.1.x STOPGAP added:
  `downscale_to_fit` shrinks a decoded image
  under the GPU max texture dimension before upload (journal 0017) - avoids the crash but
  still DECODES full res. Open: the real scaled-DECODE (turbojpeg / mozjpeg / jpeg-decoder
  at 1/2..1/8) + full-res-on-zoom. RESOLVED 2026-10-13 (D-162, T-081, journal 0151): a JPEG at
  least twice the window's size paints first from libjpeg-turbo's scaled decode, a zoom past it
  asks for the full one; the neighbours are cached at fit size since O-14 (2026-09-01).
- O-8b (was a second "O-8"; renamed 2026-08-28) Scaled decode-to-fit backend: which one
  gives 1/2..1/8 JPEG decode (turbojpeg / mozjpeg / jpeg-decoder)? Decide when building the
  real decode path; the `image` crate default (zune-jpeg) has no scaled decode. Pairs with
  embedded-thumbnail-first paint. (From S2: 16MP JPEG 73ms, 8K PNG 388ms.) RESOLVED 2026-10-13
  with O-8: libjpeg-turbo (D-162).
- O-9 Plugin ABI / host-function contract (POST-v1): exactly what a WASM plugin may call
  (read pixels of the current frame, return a new buffer, read metadata, request a file op
  via the command registry...) and how memory is marshalled. Design the SEAM (command
  registry + state surface) day-0; the ABI itself is post-v1.
- O-10 Web build (POST-v1): compile blik-core + the egui/wgpu viewer to wasm32 for a
  client-side browser viewer - target, canvas/WebGPU vs WebGL, File System Access vs
  drag-drop. Viewer-only (no fs/Wayland/cull).
- O-11 In-player OSD overlay (app-time, minor): does blik render an controller-pushed
  text/ASS panel (an overlay-text IPC command), or does the media library organizer drop the
  in-player info panel for images (the browser lightbox already overlays)? [media library
  organizer]
- O-12 RESOLVED + v0.2 BUILT (cull mechanism, blik's differentiator): the keystroke cull,
  now shipped. Target set = MARKED-IF-ANY-ELSE-CURRENT (`Playlist::action_targets`, marked
  ids in list order). Keymap LOCKED with the owner 2026-08-28: bare 1-9 MOVE the set into
  config `[targets]` slot N + auto-advance, shift+1-9 COPY (leaves originals;
  config-swappable since keys bind to `move_to_N`/`copy_to_N`), 0/shift+0 cycle scale mode
  (superseding the old digit scale bindings), Delete = TRASH (XDG, recoverable),
  Shift+Delete = permanent (the ONLY non-undoable op; NO confirm modal - speed ethos, the
  HUD says so), u = single-level UNDO, m = mark toggle, shift+m = clear marks. SEMANTICS:
  move + trash REMOVE items, advance + auto-unmark; copy LEAVES items + marks (multi-bin).
  Collision INTO a bin -> ` (n)` rename; cross-filesystem -> copy+delete (EXDEV); undo onto
  an occupied original is REFUSED and retryable (v0.4.1, R-8). The `CullOp` undo record
  holds the whole batch and restores exact positions (ascending re-insert; after a partial
  failure it holds just the entries still to restore). Targets from config `[targets]`
  (slots 1..9 -> dirs, `~` expands); the RUNTIME "set target" action is BUILT in v0.5 (tree
  digits / context menu, the `targets.toml` state file + the exit prompt - see the Cull line
  in section 5). Marks are IN-MEMORY (persisted / named bins = O-5 SQLite, deferred). Rests
  on the generation-gated id-keyed prefetch (slice 2) so the mutable list holds the D-010
  ~0%-idle bet. Impl: blik-core `Playlist` (stable `ItemId` + marks) + `fileops` + the
  toolkit-free `cull.rs` (in blik-core since v0.4.1; it began life in the bin); headless
  `--selftest-cull` (sentinel-guarded) round-trips single + batch move/copy/trash + undo. A
  v0.2 GUI session re-confirmed idle 0.00% in-app (RSS live) with the mark HUD rendering.
  R-8 covers the data-loss risk. (journal 0018)

- O-13 STARTUP COST (opened 2026-08-29 from BENCHMARKS.md): blik's window maps at 191 ms
  warm median, last of seven viewers (swayimg 107, nomacs 71, oculante 63 under Xwayland);
  2026-09-01 twelve-viewer round: 161 ms, 10th of twelve (qView 57, imv 64, oculante 69,
  nomacs 75, nsxiv 88; only Loupe, pqiv and Geeqie map later); process start is 0.5 ms
  (hyperfine), decode + upload after the map is 78-80 ms. Where do the ~190 ms go - wgpu
  adapter request, surface configure, shader/pipeline compile, egui font atlas, winit?
  Instrument with more `--verbose` stamps, then: PipelineCache, lazy font atlas, request the
  adapter before the event loop, paint a first frame before the decode returns. Target: map
  under 100 ms, pixels under 150 ms on this rig. v0.8. 2026-09-01 RULING (journal 0024):
  split in two - the INSTRUMENTATION is v0.4.2 (BUILT: `--verbose` prints `t_app_new` =
  eframe + wgpu init done, `t_first_frame`, and `decode_ms` / `scale_ms` / `upload_ms` per
  image; `--selftest` prints decode + RSS; bench.py records `blik_*` rows), the TUNING stays
  v0.8 (O-7 replaces the vendored eframe first). First stamp facts: JPEG 4592x3448 decodes
  in 49-82 ms on the worker; the tall 1342x11035 PNG decodes in 23 ms - its slow open was
  the UI-thread max_tex downscale before upload, not the decoder (BENCHMARKS.md "Reading"
  corrected). 2026-10-09 (journal 0104, T-057): `t_app_new` is bimodal on DP-1 (~105 /
  ~160 ms, journal 0102), so it is split further: `t_run_native` (blik's own start), then
  the vendored eframe's `t_event_loop`, `t_window`, `t_wgpu_instance`, `t_wgpu_device`,
  `t_integration` and `t_egui_winit` (vendor change 2, BLIK-NOTE.md); bench.py records each
  as a `blik_t_*` row (the vendor's stamps left with it: T-017, D-212). First headless smokes
  (UNVERIFIED, 9 warm runs): the slow mode occurs
  headless too, pinned or not, and its ~50 ms sits in `set_window` (surface + adapter +
  device + configure); run 0 adds ~57 ms in `egui_winit::State::new`. DP-1 placement run
  (journal 0105, 45 warm runs): the same. `set_window` is 51-69 ms fast or 79-138 ms slow,
  in stretches of minutes, at every `--cpus`; every other step is flat (the rest of the
  start 32-44 ms); runtime power management is ruled out for both GPUs. GPU level run
  (journal 0106, 90 runs): the RX 9070 XT held at `high` or `profile_peak` (core awake at
  ~2530 MHz) changes nothing (slow 20 / 16 / 18 of 30 with auto); the GPU's power state is
  ruled out. Spike S14 (journal 0107, PASS): the swing is the bench's own grim probe; its
  screen copies keep sway busy while `set_window` waits on two round trips (surface support,
  swapchain configure). Without the probe `set_window` is 10-12 ms (headless, 30 of 30). The
  probe change is H-41. A separate start cost: egui-winit's X11 clipboard (T-059). D-117
  (the probe waits for the map) checked on DP-1 (journal 0109, 30 runs): `set_window` 10-13
  ms, App::new 37-39 ms, blik's image 152.1 ms with a 3.8 ms spread. The swing is closed.
  T-059 (journal 0111, D-118): run 0's ~40 ms in `egui_winit::State::new` was the X11
  clipboard starting Xwayland; with arboard Wayland-first it is gone (headless, no X client:
  App::new 73 -> 37 ms).
- O-14 VIEWER MEMORY BUDGET, RESOLVED 2026-09-01 (the owner's ruling below; built the same day)
  (opened 2026-08-29 from BENCHMARKS.md): 498 MB RSS on a 16 MP
  folder vs swayimg 179 / feh 81 = a hard-coded `PREFETCH_RADIUS = 3` keeping 7
  full-resolution RGBA frames (63 MB each) under `CACHE_BYTES_CAP = 512 MiB`, plus the
  current frame's CPU copy after the GPU upload. Ruling: `[perf] cache_mb` (default 256)
  with the radius derived from it; with O-8 the neighbours are cached at fit size (19 MB at
  3440x1416 instead of 63); drop the CPU copy of the current frame once uploaded unless it
  is needed for a re-fit. Keep the next-image tie (40 ms) while getting under swayimg's 179
  MB on the same folder - both measured by the harness. v0.8. 2026-09-01 RULING (journal
  0024): pulled forward into v0.4.2 together with O-8 decode-to-fit - the cache shape must
  settle before v0.5 (cache resets), v0.9 compare (two frames) and RAW preview build on it.
  Model: neighbours cached at fit size, full-res decoded on demand when the drawn size
  exceeds the cached frame (`want_full`), the max_tex clamp moves to the worker. BUILT the
  same day (sec 5 MEMORY BUDGET line has the numbers). Quick run 2026-09-01: RSS 469 -> 290
  MB windowed; the smaps diagnostic found the 290 = 155 MB toolkit floor (RADV's libLLVM +
  libgallium are 107 of it - O-7's side, not the cache's) + two full frames the first window
  decoded before any fit bound existed + glibc arena slack; the last two are fixed (entries
  shrink once a bound appears; mmap threshold pinned), RSS is now floor + budget exactly
  (251 MB flat with the 256 default, 188 at 32). The 179 gate becomes "floor + budget, zero
  slack". OWNER RULING 2026-09-01: the 256 default STANDS; low-RAM machines lower `[perf]
  cache_mb` themselves (32 -> 188 MB measured; the knob is documented with its caveats in
  default-config.toml + README: narrower read-ahead, zoom-past-fit re-decodes more often). A
  whole process under swayimg's 179 MB is NOT reachable by config (range floor 32 so one 4K
  frame fits, toolkit floor 155) and is accepted: the floor is O-7's (unvendor eframe / wgpu
  init), not the cache's.
- O-15 RESOLVED 2026-10-07 -> D-059 / D-060 (tiers core / standard / full, PKGBUILD
  `_features`, test matrix). Was: EXTRAS ON / OFF (opened 2026-10-06, owner): keep the core = v0.6.x + the v0.7
  must-haves, every other batch extra switchable. Owner leans cargo features (like `heif`)
  + a per-extra config key; research first how swayimg / imv / nomacs / digiKam / geeqie do
  plugins (T-025). Not the runtime ABI of O-9 (post-v1). D-057.

## Decisions ledger (LIVING, append only)

One row per ruling; ids never reused; a superseded row stays and names its successor.
Backfilled 2026-10-06 with the rulings still load-bearing; the full history is in section 10
and the journal. `just docs-check` fails when a journal, TASKS or POSTMORTEM cites a D-nnn
missing here.

| id | date | decision (one line) | section | from |
|----|------|---------------------|---------|------|
| D-001 | 2026-08-26 | Language: Rust | 3 | kickoff |
| D-002 | 2026-08-26 | Filesystem-first; optional CENTRAL SQLite for opt-in state; no per-file sidecars | 3 | kickoff |
| D-003 | 2026-08-26 | Edit scope structural only (crop, rotate, resize, flip, convert); pixel/color editing -> GIMP | 3 | kickoff |
| D-004 | 2026-08-26 | Formats JPEG/PNG/GIF/WebP/AVIF/HEIF/SVG; RAW later behind a pluggable `Decoder` trait | 3 | kickoff |
| D-005 | 2026-08-27 | GPU-primary native Wayland: egui/eframe on wgpu (vendored PR #8398 fork) primary, softbuffer `--no-gpu` fallback | 3 | S1 |
| D-006 | 2026-08-26 | TUI gated on spike S4; refined by D-026 | 3 | kickoff |
| D-007 | 2026-08-26 | Methodology: the ds / media library organizer / unda scaffold; superseded by D-044 | 3 | kickoff |
| D-008 | 2026-08-26 | Name: blik | 9 | kickoff |
| D-009 | 2026-08-26 | Performance judged on RELEASE builds only; dev deps at opt-level 2 (was D-5a) | 3 | music_player EGUI_CPU.md |
| D-010 | 2026-08-26 | Repaint reactively, never free-run; decoded image uploaded to a GPU texture once (was D-5b) | 3 | S1, journal 0010 |
| D-011 | 2026-08-27 | Config = TOML; key -> named-command indirection with a per-mode registry; Lua only for optional scripting | 11 O-1 | RESEARCH vimiv/imv, journal 0004 |
| D-012 | 2026-08-27 | Default keymap is discoverable (arrows + hjkl, Delete = trash); mc / vim layers are opt-in presets | 11 O-1 | journal 0007 |
| D-013 | 2026-08-27 | Thumbnail disk cache = the freedesktop shared cache, not a private one | 11 O-4 | journal 0004 |
| D-014 | 2026-08-27 | Batch ops native-first (image, fast_image_resize, oxipng, mozjpeg, ravif); long tail = argv shell-out hooks | 11 O-2 | a private note, journal 0008 |
| D-015 | 2026-08-27 | Optional single-instance + required multi-instance, each with a bidirectional IPC control socket | 11 O-3, 12 | a private note, journal 0008 |
| D-016 | 2026-08-27 | Extensibility: command registry + external hooks day 0; post-v1 WASM is the ONLY runtime plugin path; no Rust dylibs, no marketplace | 12 | journal 0007 |
| D-017 | 2026-08-27 | State DB: central SQLite in XDG_STATE_HOME, OFF by default, keyed by realpath (+ opt-in content hash); never writes metadata into files | 11 O-5 | RESEARCH Geeqie/gThumb/shufti |
| D-018 | 2026-08-28 | Cull: bare 1-9 move to `[targets]` slot, shift+1-9 copy, Delete trash, Shift+Delete permanent (no modal), u single-level undo, m mark; acts on marked-if-any-else-current | 11 O-12 | owner, journal 0018 |
| D-019 | 2026-08-28 | File ops never overwrite: collision -> ` (n)`; undo onto an occupied original refuses and stays retryable | 8 R-8 | journal 0021 |
| D-020 | 2026-08-28 | Mouse: grid click select / double-click open / right-click mark, middle unbound until IPC; viewer click next/prev (`click_navigates` opt-out), middle fit | 1, 5 | owner, journal 0021 |
| D-021 | 2026-08-28 | Key auto-repeat for movement only; cull keys never repeat | 5 | owner, journal 0021 |
| D-022 | 2026-08-28 | Folder tree: navigate / set target / new folder / drag-drop; whole-filesystem lazy roots; toggle in both modes; load on Enter/click; runtime targets file with save-or-forget exit prompt; own `[keys.tree]`; counts on | 5 | owner, S6, journals 0022 / 0025 |
| D-023 | 2026-08-28 | v1.0 definition (first cut); superseded by D-024 | ROADMAP | owner |
| D-024 | 2026-08-29 | v1.0 = v0.5-v0.9: v0.8 table stakes + perf debts (O-13, O-14, O-8, O-4), v0.9 compare + color management + JXL + RAW embedded preview (S7), then O-7 + R-7 + bench re-run; marks persistence / collections / flags post-1.0 (AMENDED 2026-10-08 by D-111: compare, color management and RAW preview leave the gates) (gates SUPERSEDED 2026-10-11 by D-127: v1.0 is no longer a set of gates) | ROADMAP | owner, journal 0023 |
| D-025 | 2026-08-29 | Positioning: blik's one unique leg is the numbered-target cull loop + grid + tree in one binary; fast / light are measured debts, re-measured every release | 2 | RESEARCH_landscape-2026, BENCHMARKS.md |
| D-026 | 2026-08-29 | S4 re-scoped: no full TUI viewer; a cull strip over the kitty protocol + one `--print` verb, post-1.0 | 5 | RESEARCH_terminal-viewers |
| D-027 | 2026-08-29 | Companion files travel with move / trash; natural sort is the named default sort | 5 | owner, journal 0026 |
| D-028 | 2026-08-29 | RESEARCH_*.md are living inventories (unfrozen), with `Last verified:` + `Changelog:` headers | 7 | owner, journal 0023 |
| D-029 | 2026-09-01 | Optimize the architecture now, micro-tuning later: O-13 instrumentation in v0.4.2, wgpu tuning in v0.8 after O-7 | 11 O-13 | owner, journal 0024 |
| D-030 | 2026-09-01 | Memory budget `[perf] cache_mb` default 256 stands; radius derived; neighbours cached at fit size, full-res on demand; low-RAM users lower the knob | 11 O-14 | owner, journal 0024 |
| D-031 | 2026-09-01 | Fit scaler = fast_image_resize; turbojpeg is the JPEG decode path for scaled decode; zune-png rejected | 5, O-8b | decode_crates spike |
| D-032 | 2026-09-01 | (AMENDED by D-228: the agent builds with makepkg, the owner installs with `pacman -U`.) Release = agent bumps Cargo.toml / Cargo.lock / PKGBUILD -> owner runs makepkg (agent never) -> owner tests the package -> tag on confirm | CLAUDE.md | v0.4.2 tagged before its package existed |
| D-033 | 2026-09-01 | Never chmod / chown; bench sandboxes are disposable copies with an integrity check | CLAUDE.md | 0444 copies broke `--calibrate` |
| D-034 | 2026-09-01 | Recursive open: own images first, then each subfolder, dot-folders pruned, one filesystem; `[colors]` small palette, no further theming for now | 5 | owner, journal 0027 |
| D-035 | 2026-09-16 | v0.6 write-back: rotate / flip first; in-place atomic overwrite, no backup; JPEG lossless (turbojpeg `perfect`), PNG re-encode, lossy formats refused | 5, O-6 | owner, S8, journals 0028 / 0029 |
| D-036 | 2026-09-16 | `[edit] rotate_keeps_mtime = true` (also on the lossy path); crop / resize always update mtime, no key | 5 | owner, journals 0029 / 0030 |
| D-037 | 2026-09-16 | Imperfect JPEG transform (unaligned edges) is refused; superseded by D-038 | O-6 | owner, S8 |
| D-038 | 2026-09-22 | Imperfect JPEG transform: warn, then re-encode on a confirming second press; `jpeg_lossy_fallback = true`, `jpeg_fallback_quality = 95`; `false` = pure refusal; trim rejected | O-6 | owner, journal 0030 |
| D-039 | 2026-09-22 | An unbound chord shows its own config spelling in the status line | 5 | RESEARCH_satty, journal 0030 |
| D-040 | 2026-09-22 | Annotation tools are never built into blik (~12k LoC of vector tools, D-003 scope); the delegation mechanism is D-046 | 5 | owner, RESEARCH_satty |
| D-041 | 2026-09-22 | Clipboard copy = pipe to a configurable `copy-command` (default wl-copy), a v1.0 table stake | 5 | RESEARCH_satty |
| D-042 | 2026-10-01 | Crop: alt+c rubber-band with handles, satty modifiers; JPEG origin snaps to the MCU grid so every crop is lossless; no lossy crop path | 5 | owner, S9, journal 0032 |
| D-043 | 2026-10-01 | Bulk rotate / flip over the marked set: not now; future feature, research first | 5 | owner |
| D-044 | 2026-10-06 | Adopt llm_vibecoding_standard v1.3.0 (TASKS, TODO_human, D-nnn ledger, `make check`); ROADMAP + HANDOFF kept, trimmed; supersedes D-007; tooling upgraded by D-045 | CLAUDE.md | owner, journal 0033 |
| D-045 | 2026-10-06 | Upgrade to llm_vibecoding_standard v2.1.0: docs check is `make docs-check` (docs only), `make check` is cargo check again; width = the standard's 128 (docs stay at 92, no rewrap); blik keeps ASCII in docs too (own rule, `make ascii-check`); `make hook` is the owner's (it chmods) | CLAUDE.md | standard_handoff.md, journal 0034 |
| D-046 | 2026-10-06 | Open with (v0.8): `[open_with]` named argv entries with `{path}` (no shell strings, D-014), keys open_with_1..9 + an "Open with..." menu that also lists desktop apps for image/* + xdg-open default; reload when the file changes; per-entry in-place or on a copy; commented presets satty, swappy, GIMP, Krita, Inkscape (SVG), Patchy (flatpak). No Patchy research clone: a Photoshop-class editor, out of D-003 scope | 5 | owner, journal 0035 |
| D-047 | 2026-10-06 | `--no-gpu` stays, a v1.0 requirement, as the low-VRAM fallback: spike S10 (VRAM per process; softbuffer CPU renderer vs the wgpu UI on Mesa lavapipe) then build in v0.8. Amends D-005 / D-024 | 3, 8 R-9 | owner, journal 0035 |
| D-048 | 2026-10-06 | Destructive-edit undo: crop + lossy re-encode record a single-level undo on `u` (shared with cull undo); `[edit] undo = "trash"` default, "memory", "off"; a trash refusal refuses the write; lossless rotate/flip undo = inverse transform; supersedes D-035's "no backup" for destructive edits | 5 | owner, journal 0035 |
| D-049 | 2026-10-06 | Bench: 0.6.0 gets `--quick` + one idle sample with the tree panel open; the full twelve-viewer run stays the v1.0 gate (D-024) | BENCHMARKS | owner, journal 0035 |
| D-050 | 2026-10-06 | Upgrade to llm_vibecoding_standard v2.2.0: `STANDARD_SKIP := vendor/eframe/` (upstream code, O-7) - `make docs-check` green; blik's own `make ascii-check` still reads vendored *.rs | Makefile | standard_handoff.md, journal 0036 |
| D-051 | 2026-10-06 | A decoder behind a cargo feature ships with fixture tests, and `make test` + PKGBUILD check() run the package's feature set (`--features blik/heif`); compile-checked is not tested | CLAUDE.md Tests | POSTMORTEM 2026-10-06, journal 0038 |
| D-052 | 2026-10-06 | Packaging follows the owner's /pkgbuild skill + make-dist.md: `make dist` refuses a dirty tree and drifted pkgver, rebuilds the tarball every run; namcap on dist/PKGBUILD (and on the owner's built package); the agent runs `make dist` only, the owner runs `cd dist && makepkg -sircf`; the version bump is the agent's, in the fix's release, never a question. Amends D-032 (build step); justfile migration deferred (T-023) | CLAUDE.md Git | owner, journal 0040 |
| D-053 | 2026-10-06 | Edit undo details (refines D-048): undo trashes the edited version too, then restores the RECORDED trash item; the last record persists in the state dir (survives a restart, refused when the file changed); `[edit] undo_memory_mb` (default 512) caps memory mode, a bigger file refuses the edit; tier 2, no spike; ships as 0.6.2 | 5 | owner, journal 0042 |
| D-054 | 2026-10-06 | v0.7 scope: T-002 resize + T-003 convert fold into v0.7 as one core op each (GUI key + CLI); T-004 + T-005 move to v0.7; CLI = subcommands of `blik` (like `blik init`); batch output needs `-o DIR`, sources never touched, collisions ` (n)` (D-019); T-006 researches the owner's batch-use list and ends in a ranked cut list the owner rules (amended by D-066: `-o DIR` binds PRODUCE commands only; cut list ruled in D-064 / D-065) | 5, 11 O-2 | owner, journal 0042 |
| D-055 | 2026-10-06 | D-003 clarified: it bars heavy editing (GIMP / Krita class), not organizing - rename by capture date and sorting into date folders (helpers that prepare cull targets) are in scope | 2 | owner, journal 0042 |
| D-056 | 2026-10-06 | Companions configurable: `[cull] companion_exts` (default = the built-in list + `json`), same-stem AND full-name (`<image>.<ext>`) forms for xmp + json; ships in 0.6.2 (T-024) | 5 | owner, journal 0042 |
| D-057 | 2026-10-06 | Extras on / off: research first (O-15, T-025); owner leans cargo features + per-extra config; runtime plugin ABI stays O-9, post-v1 | 11 O-15 | owner, journal 0042 |
| D-058 | 2026-10-06 | Burst / similar grouping: spike S11 in v0.7 (capture-time gap + perceptual hash, no ML), built only on PASS; the owner runs it on real bursts | 8 R-10 | owner, journal 0042 |
| D-059 | 2026-10-07 | Build tiers (resolves O-15; the core / standard / full split SUPERSEDED by D-087 after T-025 measured it): core = viewer + grid + cull + undo (never optional); standard = core + tree panel / recent dirs + edit write-back + SVG / animation + `turbo` (lossless JPEG) + `heif`; full = standard + the heavier v0.7+ extras. A pure-Rust switch strips the C libraries from any tier (JPEG edit then refuses, HEIF/AVIF "not compiled in"). One package; dist/PKGBUILD `_features=` line with documented presets, default full. Runtime config keys only for extras with side effects, not for pure capabilities | 5, 11 O-15 | owner, journal 0046 |
| D-060 | 2026-10-07 | Feature test matrix: `make test` = full, `make test-minimal` = core (`--no-default-features`), `make test-features` = each feature alone (was `cargo hack --each-feature`; SUPERSEDED 2026-10-07 by scripts/test-features.sh, plain cargo: Arch's cargo-hack depends on rustup, which replaces rust - D-087); a release runs all three | Tests | owner, journal 0046 |
| D-061 | 2026-10-07 | Undo history + redo (supersedes "single-level" in D-018 / D-048): session stack of cull ops + edits, `[undo] depth` default 100 (1-1000); `U` redo until a new action; folder switch detaches entries (disk restore only, redo cleared); `[edit] undo_memory_mb` is the total for memory records; the newest edit record still persists (D-053) | 5 | owner, journal 0047 |
| D-062 | 2026-10-07 | (AMENDED by D-228: namcap on the built package every release, the agent's build.) namcap: the agent runs `namcap dist/PKGBUILD` on every bump and namcap on the BUILT package itself (read-only, after the owner's build) only when the PKGBUILD, the Cargo features or a linked library changed, or at a minor milestone; never a step in the owner's package-test item. Amends D-052 | CLAUDE.md Git | owner, journal 0048 |
| D-063 | 2026-10-07 | A deep audit (T-030) gates v1.0 and runs BEFORE the full benchmark: audit fixes may change performance, and the v1.0 numbers must be of the shipped code | 8, ROADMAP v1.0 | owner, journal 0048 |
| D-064 | 2026-10-07 | v0.7.0 batch set (T-006 ruling): shrink (resize + `--max-size` size budget + `--fill WxH` centre crop) and convert (jpeg / png / webp lossless / avif - the ravif encoder `image` already links); rename by capture date + sort into date folders; lossless metadata strip (keeps ICC) + lossless auto-orient; `blik check DIR` (decoder-strictness spike S12 first) + folder stats. Built in several sessions | 5 | owner, journal 0049 |
| D-065 | 2026-10-07 | Nothing from the batch list is cut; after v0.7.0, as v0.7.x slices: fix wrong extensions, RAW+JPEG split, duplicate finder (with S11), CBZ, PDF, contact sheet, lossless JPEG optimize, PNG squeeze, lossy + animated WebP, JPEG XL viewing + recompress; to-sRGB waits for the v0.9 colour work | 5, ROADMAP | owner, journal 0049 |
| D-066 | 2026-10-07 | ORGANIZE commands (rename, date folders, wrong extensions, RAW split) move sources in place: a dry run by default (plan + counts), `--apply` to act, never overwriting (D-019), companions travel (D-056), an undo log that `blik undo LOG` reverses. Amends D-054: `-o DIR` + untouched sources applies to PRODUCE commands only | 5 | owner, journal 0049 |
| D-067 | 2026-10-07 | Batch defaults: output keeps ALL metadata, config / flags strip GPS or other groups; rename pattern `%Y%m%d_%H%M%S` (configurable), files without a capture date skipped and counted (mtime fallback opt-in); an animated input converted to a still format is refused and counted (`--first-frame` opts in) | 5 | owner, journal 0049 |
| D-068 | 2026-10-07 | Encoders native in the full tier (D-059): lossy + animated WebP via libwebp, PNG squeeze via the oxipng crate (bundled C libdeflate) - as D-014 ruled; the pure-Rust build refuses them "not compiled in". No copyleft crate is linked (jpegli-rs AGPL, jpegxl-rs GPL; blik stays MIT OR Apache-2.0): JPEG XL = jxl-oxide decoding (pure Rust) + recompress / restore through `cjxl` / `djxl`, the first D-014 argv hook (no shell, temp file then blik's own rename, a clear refusal when the tool is missing, PKGBUILD optdepends). Crates approved in principle, each pinned when its slice is built: a libwebp binding, oxipng, img-parts (or an own marker walker), zip, lopdf, image_hasher, moxcms or lcms2, ab_glyph + a bundled font, jxl-oxide | 5, 12 | owner, journal 0049 |
| D-069 | 2026-10-07 | First v0.7 slice = `blik shrink` + `blik convert` as headless produce commands (GUI keys next slice); defaults 2048 px long edge + JPEG q85 in `[batch]`; folder inputs mirror their subfolders under `-o DIR`, file inputs land flat; each finished v0.7 slice ships as a 0.6.x package for the owner's test, v0.7.0 tagged when the D-064 set is complete | 5 | owner, journal 0050 |
| D-070 | 2026-10-07 | GUI shrink / convert (slice 2): alt+s shrinks and alt+x converts (chooser overlay: j jpeg, p png, w webp, a avif; Esc cancels) the marked images, else the shown one, in viewer + grid; outputs go to `[batch] export_dir` (default: an `export/` subfolder of each image's folder), originals untouched; size = `[batch] shrink_size`, no prompt (a size prompt + settings dialog is later, T-042); the run is one history entry - `u` deletes the files it made while unchanged, `U` re-runs it | 5 | owner, journal 0052 |
| D-071 | 2026-10-07 | Package build: `check()` builds its test dependencies at opt-level 0 (`--config 'profile.dev.package."*".opt-level=0'`; clean test build 55 s -> 20 s, tests still ~2 s); debug assertions + overflow checks stay; thin LTO, the default linker and codegen-units stay (measured: no gain from changing them); the repo's dev profile keeps -O2 dependencies for `cargo run` | Tests, dist | owner, journal 0053 |
| D-072 | 2026-10-07 | Lossy WebP (T-039 stills, pulled forward after the owner's H-13 finding): the SYSTEM libwebp through blik's own minimal FFI (WebPEncode* + WebPFree), linked via pkg-config like libjpeg-turbo / libheif - no C compiled in the build; cargo feature `libwebp` (build + check enable it, like `heif`); without it webp is written lossless and the summary says "lossy WebP not compiled in"; `[batch] webp_quality = 80`; lossless on request: `--lossless`, chooser `W`; EXIF + ICC in the RIFF container (VP8X); animated WebP is a later slice (T-043). Amends D-068 (libwebp binding = own FFI) | 5 | owner, journal 0054 |
| D-073 | 2026-10-07 | v0.7.0 = the D-064 set (shrink / convert, date organize, strip + auto-orient, check + stats) + lossy WebP + T-027 build tiers + T-028 `?` help; then v0.8; the v0.7.x list (T-034..T-040, T-043) interleaves with v0.8 on the owner's request | ROADMAP | owner, journal 0054 |
| D-074 | 2026-10-07 | T-031 organize commands: `blik rename` (capture-date names `{date}_{name}`, default pattern `%Y%m%d_%H%M%S_{name}` - same-second bursts never clash, the camera name stays) and `blik datefolders` (`%Y/%Y-%m-%d` inside the given folder, `--to ROOT` elsewhere); dry run by default, `--apply` acts; every apply writes an undo log under `<state>/organize/` and `blik undo [LOG]` reverses the newest (or the given) one; no GUI yet | 5 | owner, journal 0055 |
| D-075 | 2026-10-07 | T-032 strip + auto-orient: PRODUCE commands `blik strip` and `blik orient` (`-o DIR`, sources untouched, D-066), CLI only - no GUI keys yet; strip default removes everything but the ICC profile (EXIF, XMP, IPTC, comments, MPF previews) without decoding - a photo whose Orientation is not 1 keeps a minimal Orientation-only EXIF so it still shows upright; `--gps-only` removes only GPS (EXIF GPS IFD zeroed, XMP and MPF previews dropped since they can hold it); orient turns JPEGs losslessly (turbojpeg, Orientation reset), a non-MCU-aligned JPEG is skipped + counted, `--allow-lossy` re-encodes it at `[edit] jpeg_fallback_quality` | 5 | owner, journal 0056 |
| D-076 | 2026-10-07 | T-033: two read-only commands - `blik check` (full integrity pass, the decoder-strictness spike S12 picks the method) and `blik stats` (header + EXIF pass); check REPORTS only: ok / damaged / unsupported counts, damaged paths on stderr, exit 1 when any is damaged, never moves or deletes; stats prints aggregates only: formats, sizes, pixel and date ranges, photos per day, cameras, lenses, ISO / focal length / aperture ranges, undated count | 5 | owner, journal 0057 |
| D-077 | 2026-10-07 | After spike S12 FAILED (a lost sector inside WebP / AVIF / HEIC picture data is invisible to every decoder - no checksum): ship `blik check` with that limit stated in its usage text and summary. JPEG is checked by a marker walk + a full libjpeg-turbo decode (blik's view decoder zune-jpeg pads damage silently and is never the check), PNG by its chunk CRCs, WebP / GIF / HEIF by size walks + decode; whole JPEGs after a JPEG's end (camera previews, also behind 0x00 / 0xFF padding; amended 2026-10-07, journal 0059) and zero padding are normal; with the camera's MPF index, each listed preview must be whole where the index says and unlisted runs under 512 bytes are alignment slack (Panasonic, journal 0060); other trailing data is a warning naming where it starts and its first bytes in hex. The viewer's silent display of a cut-off JPEG becomes T-045 (status-line warning) | 5 | owner, journal 0058 |
| D-078 | 2026-10-07 | T-004: the crop's Shift-snap ratios become `[edit] crop_aspect_ratios` ("W:H" strings, default 1:1 / 4:3 / 3:2 / 16:9, each also as its inverse; a bad entry warns and is skipped; `[]` = no snap) | 5 | owner, journal 0062 |
| D-079 | 2026-10-07 | T-042: shift+alt+s (`shrink_prompt`) opens a one-line size prompt prefilled with `[batch] shrink_size` (N = long edge, WxH = fit inside, the `--size` grammar); Enter exports like alt+s, Esc cancels; alt+s stays instant; no settings dialog - `[batch]` stays in the config file. Amends D-070 | 5 | owner, journal 0063 |
| D-080 | 2026-10-07 | T-028: `?` (also shift+/ and F1) opens the key help in viewer, grid and tree: every live binding of that mode (defaults + config), one row per command (config name + keys), in sections navigate / view / cull / edit the file / export copies / folders / app; it owns the keyboard, Esc or `?` closes. Owner: "the number of hotkeys is getting out of hand" | 5 | owner, journal 0064 |
| D-081 | 2026-10-07 | T-008 clipboard: ctrl+c copies the current file's own bytes with its MIME type, ctrl+shift+c its path as text; both pipe into a configurable argv without a shell, `[clipboard] image_command = ["wl-copy", "--type", "{mime}"]`, `text_command = ["wl-copy"]` (refines D-041); a missing tool is a status-line message | 5 | owner, journal 0070 |
| D-082 | 2026-10-07 | T-009 + T-013: F11 toggles fullscreen and applies `[view] fullscreen_fit` (default fit), leaving restores the previous mode; `n` cycles the texture filter auto -> nearest -> linear, auto = linear up to 200 % on screen, nearest above | 5 | owner, journals 0068, 0069 |
| D-083 | 2026-10-07 | T-010: a checkerboard behind transparent images by default, viewer and grid; `[view] transparency = "checker"` or `"background"` | 5 | owner, journal 0068 |
| D-084 | 2026-10-07 | T-011: files or folders dropped onto the window open as on the command line (one file = its folder positioned at it, several = that set, a folder = the folder); recent folders updated | 5 | owner, journal 0069 |
| D-085 | 2026-10-07 | T-034: two organize commands (dry run, `--apply`, undo log, D-066): `blik fixext` renames a file whose bytes are another format to the right extension (full-name sidecars follow), `blik rawsplit` moves the RAW half of each RAW+JPEG pair (with its full-name sidecar) into a `RAW/` subfolder next to it; lone RAWs stay | 5 | owner, journal 0067 |
| D-086 | 2026-10-07 | Measure before tiering: T-025 (what each piece weighs in binary size and RSS) runs BEFORE T-027, and T-027 gates only what the numbers show is worth it (amends the order in D-059 / T-025). Spike S11 tests burst grouping on frames extracted from the owner's 60 fps drone videos (every other frame), not camera bursts (the owner rarely shoots them); the owner extracts and runs it, aggregate counts only | 5 | owner, journal 0071 |
| D-087 | 2026-10-07 | Build features after T-025's measurement: every build compiles only the image formats blik uses and resvg without its text stack (-2.7 MB, nothing lost); AVIF output is the one optional feature `avif-out` (rav1e, 3.4 MB), on in the package; `turbo`, `heif`, `libwebp` as before; `--no-default-features` = the minimal pure-Rust build. No core / standard / full code gating (under 1 MB, double the test paths) - SUPERSEDES the tier split of D-059. dist/PKGBUILD `_features=(turbo avif-out heif libwebp)` with a comment per feature. Tests (updates D-060): `make test` = package features, `make test-minimal` = `--no-default-features`, `make test-features` = scripts/test-features.sh (no features, then each blik feature alone, plain cargo - no cargo-hack: on Arch it pulls rustup, which removed rust, H-22) | 5, Tests | owner, journals 0071, 0072 |
| D-088 | 2026-10-07 | Resume (T-012): bare `blik` reopens the last folder at the last file (today a usage error); `blik DIR` and a folder opened from the tree return to that folder's last file; a file argument always wins; `$XDG_STATE_HOME/blik/session.toml` keeps the last spot + per-folder files (relative to the folder) for `[session] remember` folders (default 50, 1-1000), written on a folder switch and on quit, never per step; `[session] resume = false` reads and writes nothing. No zoom / rotation memory | 5 | owner, journal 0074 |
| D-089 | 2026-10-07 | Open with (T-021, refines D-046): `o` = the chooser (the `[open_with]` entries in file order, then every runnable desktop app with an `image/*` MimeType from `$XDG_DATA_HOME` / `$XDG_DATA_DIRS` / the flatpak exports, sorted by name, then xdg-open; keys 1-9, a-z), `e` = entry 1, `open_with_2..9` bindable but unbound; an entry runs IN PLACE by default, `copy = true` gives the program `<stem> (edit).<ext>` beside the original (D-019 naming), which joins the list and is shown; the program runs detached (no shell, stdio null); blik polls the handed file's mtime every 500 ms while it is the shown image (a 2 Hz repaint only then) and reloads it on change; presets satty / swappy / GIMP / Krita / Inkscape / Patchy commented in the template | 5 | owner, journal 0075 |
| D-090 | 2026-10-07 | Spike S11 PASS (narrow, journal 0076): burst / similar grouping = capture-time gap + 64-bit dHash, no ML; on the owner's drone frames nothing merged at any threshold up to 24; chain mode (compare with the previous frame) fits continuous motion, anchor mode (the group's first frame) fits camera bursts - the app exposes mode + threshold + gap, starting from chain / 12 / 0.5 s; the spike stays in spikes/burst_grouping as a tool (owner). The duplicate finder (T-035) reuses dHash with its own measured threshold | 8 R-10 | owner, journal 0076 |
| D-091 | 2026-10-07 | Bulk write rotate / flip (T-046, RESEARCH_bulk-rotate.md PROPOSED taken): alt+r / alt+shift+r / alt+h / alt+v act on marked-if-any-else-current; more than one target is classified by header first and ONE prompt with counts appears only when something is not lossless (Enter all / s lossless only / Esc; no Enter when `jpeg_lossy_fallback = false`); PNG lossless re-encode, other formats skipped + counted; no trim (D-038), no tag-only mode; the set is one undo-history step | 5 | owner, journal 0073 |
| D-092 | 2026-10-07 | `blik dupes` (T-035, D-065): read-only CLI in the inspect family; exact = equal size, then equal std SipHash, confirmed by a byte compare (no new dependency); near = an own 64-bit dHash of the upright picture (D-090) with union-find at Hamming distance <= `--threshold` (default 4, measured: re-encodes / resizes / converts / a 3 % crop 0-2, a 40 px burst shift 6, other scenes 21-30); one file per exact set takes part in near, so an exact copy is never listed twice; `--json` = JSON Lines (absolute paths, `dhash` hex on near files, summary on stderr) for the media library organizer (handoff 2026-10-07); exit 0 found or not, 2 usage | 5 | owner, journal 0077 |
| D-093 | 2026-10-07 | The near-duplicate fingerprint is a written contract, `blik-dhash-v1` (docs/dhash-v1.md; media_library_organizer_request.md 2026-10-07: the media library organizer hashes 2.6 M packed pictures itself and must agree): upright first frame, straight-alpha RGBA8, integer Rec.601 grey x1000 with alpha over 128, 9x8 cells with exact integer bounds, cross-multiplied mean compare, row-major MSB-first, 16 lower-case hex; 5 PNG test vectors committed; any change = a new name. `blik check / stats / dupes` take `--files-from FILE|-` (`-0` = NUL-separated) | 5 | owner (cooperate with the organizer), journal 0077 |
| D-094 | 2026-10-07 | `blik optimize -o DIR` (T-038, produce family D-066): JPEG = libjpeg-turbo transform with no op, `optimize` (Huffman) or `--progressive`, every marker copied (copy_none false); PNG = oxipng 10.2 (`--level 0-6`, default 2, chunks kept), default-features off, `system-libdeflate` (pkg-config, no C compiled - makepkg lto stays safe), feature `png-squeeze` in the default and package feature sets (+287,288 B measured; owner: under ~1 MB = on); a result that is not smaller = the source copied; other formats skipped; PKGBUILD depends libdeflate | 5 | owner, journal 0079 |
| D-095 | 2026-10-07 | `blik pack --cbz\|--pdf -o DIR INPUT...` (T-036, CLI only per owner): one archive per folder (files given directly = one per parent folder; `-r` = each subfolder with images its own archive, mirrored), pages in `scan::natural_path_cmp` order; CBZ = an own STORED ZIP writer (pages `0001.ext`, no ZIP64: 4 GiB / 65535 pages refused) - no zip crate; PDF = an own writer, one page per image: 8-bit Huffman JPEG as DCTDecode untouched (Gray / RGB / CMYK, Adobe CMYK inverted), EXIF 3 / 6 / 8 as `/Rotate`, mirrored orientations and other formats decoded upright to RGB over white + zlib (miniz_oxide, already in the tree); page = pixels at the JFIF density, else the EXIF XResolution (added after H-25: Panasonic JPEGs carry only EXIF 180 dpi), else 96 dpi - no lopdf (D-068 approved it, but its encryption / parsing deps are unneeded for writing images). Never replaces (create_new + ` (n)`) | 5 | owner, journal 0080 |
| D-096 | 2026-10-07 | AMENDED 2026-10-17 by D-188 (the headless suites leave the owner script: `just installed-test`, the agent's). Owner package tests are throwaway scripts `hNN.sh` in the repo root (gitignored with `hNN.log`): echo each step, wait for Enter at GUI steps, work only in `~/tmp/blik_test/hNN`, tee to `hNN.log` which the agent reads; the owner says "done" plus what looked wrong; real-photo steps print counts only; several features per script, at most ~10 more for the 13 open tasks | Process | owner, journal 0077 |
| D-097 | 2026-10-07 | `blik sheet -o DIR` (T-037): contact sheets, one JPEG per page at `[batch] jpeg_quality`; folders / files / `-r` grouped like `blik pack` (`pack::plan`); defaults 6 cols x 8 rows of 256 px cells (`--cols 1-20`, `--rows 1-50`, `--size 64-1024`, `--no-labels`), light grey background (superseded by D-099: themes), file names centred under each cell and cut with "..."; a photo that does not decode leaves an empty cell with its name; pages named `<folder>-sheet.jpg` or `-sheet-01.jpg`...; never replaces. Labels: Ubuntu Light from epaint_default_fonts, outlines by skrifa, filled by tiny-skia - all three already compiled in (no ab_glyph, D-068 superseded for this) | 5 | owner, journal 0081 |
| D-098 | 2026-10-07 | Animated WebP output (T-043, `libwebp` feature): `convert --to webp` of an animated GIF / WebP keeps every frame and its delay, loops forever (the source's loop count is not read), lossy at the WebP quality or `--lossless` (pixel-exact, `exact` on); own FFI to libwebpmux's WebPAnimEncoder (struct layouts mirrored from the installed headers, sizes asserted in a test; build.rs probes libwebpmux); metadata does not travel and is counted as lost; without the feature the file is skipped "animated WebP needs the libwebp feature"; shrink and other targets still skip animations unless `--first-frame` | 5 | owner, journal 0082 |
| D-099 | 2026-10-07 | Contact sheet themes (T-047; owner on the 242 grey of D-097: "looks like a screenshot of windows explorer"): presets `light` (background 230,230,230, ink 32 - the default until D-102), `dark` (30 / 200, a film proof sheet), `print` (white, black ink, a 1 px grey 180 frame round each photo); `--theme NAME`, `--background C`, `--ink C` where C is `R,G,B` or `#rrggbb`; `[sheet] theme / background / ink` set the defaults, each flag overrides its key, a colour overrides the preset's; bad config values warn and keep the default, bad flags are refused | 5 | owner, journal 0083 |
| D-100 | 2026-10-07 | JPEG XL (T-040; the media library organizer will store its big PNGs as lossless JPEG XL, the organizer's D-094): VIEW = jxl-oxide =0.12.6 behind the `jxl` feature, in the default and package feature sets (+3,215,472 B stripped, 29.37 -> 32.59 MB, measured; on despite the ~1 MB rule of D-094 because it opens a format, not an output); sniffed by its bytes (codestream `FF 0A`, container `JXL ` box) before the extension; first frame only, the header orientation applied, 8 bits per channel (16-bit rounds v / 257 like the PNG path), no colour management (as every format until v0.9), CMYK refused; `check` decodes it (no checksum: a partial check), fixext / clipboard know `jxl` / `image/jxl`. RECOMPRESS = `blik recompress -o DIR` (fix family): JPEG -> NAME.jxl through `cjxl --lossless_jpeg=1` run from argv into a temp file (the first D-014 hook; refused before any file when cjxl is missing), checked by restoring it with jxl-oxide and comparing bytes, written by blik (never replacing); `--restore` = jxl-oxide's JPEG reconstruction, no djxl (supersedes D-068's djxl restore: one tool fewer, and the same code verifies the forward step); a JXL of pixels only is skipped; PKGBUILD optdepends libjxl | 5, 12 | owner (batch T-040 + T-047), journal 0084 |
| D-101 | 2026-10-07 | The media library organizer's JPEG XL originals (the organizer's handoff 2026-10-07, the organizer's D-094): blik's future client in the organizer asks `GET /blob/<blake3>` with `Accept: image/jxl` - only in a build with the `jxl` feature - and takes the stored JPEG XL (no server-side decode; lossless JXL decodes pixel-exact, D-100); a build without the decoder sends no such header and gets the organizer's PNG. `?fit=N` renditions stay WebP. The HTTP `Source` seam is still UNVALIDATED (sec 4), so this is the contract the client will follow, not code yet. Answered in image_viewer_organizator_handoff.md in the organizer's repo | 4, 12 | owner (T-040 batch), journal 0084 |
| D-102 | 2026-10-07 | `dark` is the default contact sheet theme (H-27: the owner saw all four, "I like dark of course"); `light` and `print` stay one `--theme` away, `[sheet] theme` sets a personal default | 5 | owner, journal 0083 |
| D-103 | 2026-10-07 | T-018 closed: the EXIF pixel-dimension tags (0xA002 / 0xA003) stay stale after a crop or rotate (D1, S9 finding 5) - no tool has been seen trusting them over the real picture size since S9 (2026-10-01); reopened only by such a sighting | 3 D1 | owner 2026-10-07 ("do everything else", the plan) |
| D-104 | 2026-10-07 | The repo is driven by a `justfile` (T-023, make-dist.md 7b: Rust projects use just): every Makefile target is a recipe of the same name, the default recipe `help` lists them (`just --list`, never builds), `check-pkgver` is the private `_check-pkgver`, `ALLOW_DIRTY=1 just dist`; the standard's `standard.just` (v2.6.0 template) replaces `standard.mk`, `STANDARD_SKIP` set in the justfile (`allow-duplicate-variables`); Makefile and standard.mk deleted. `make X` in older journals and ledger rows reads `just X` | Process | owner (plan 2026-10-07), journal 0085 |
| D-105 | 2026-10-07 | S13 PASS (journal 0086): to-sRGB (T-041) = moxcms 0.8.1 (already in the tree via image; no lcms2) with `prefer_fixed_point: false` and relative colorimetric - within 1 of lcms2 on all 16.7 M 8-bit colours of Adobe RGB, Display P3, LargeRGB, ClayRGB v4 and grey, 16.7 MP in 43 ms on one thread; converts only when the profile's colour space matches the decoded pixels (RGB or grey), refuses others (CMYK, PQ / HDR) with the reason; never embeds a moxcms-written profile (its `encode()` can break the 4-byte ICC alignment); output carries no profile (sRGB is the untagged default) | 5 | spike S13, journal 0086 |
| D-106 | 2026-10-08 | S10 PASS (journal 0088): `--no-gpu` (T-019) = blik's own egui / wgpu UI restricted to the CPU Vulkan adapter (Mesa lavapipe) - VRAM 0 (fdinfo), idle / occluded 0 %, next image 42 ms vs 37 on the GPU, zoom step 21.5 ms at 3440x1440, at ~0.8 s CPU per zoom step and +170 MB RSS; the adapter is chosen in-process by device type Cpu (egui-wgpu otherwise falls back to GL on the GPU), a missing lavapipe refuses with the package name (vulkan-swrast); the softbuffer second front-end (D-005's fallback) is dropped. Amends D-005 / D-047 | 3, 8 R-9 | spike S10, owner go 2026-10-08 |
| D-107 | 2026-10-08 | File work off the window thread (T-049, audit F2, journal 0091): every cull op (digit move / copy, Delete, shift+Delete, a tree drop, their undo and redo) is planned on the UI thread, runs its file work on a worker (`cull::CullJob::run`) and lands by item id (`cull::apply`); a single rotate / flip / crop write and ctrl+c's read run on workers too. While one runs, everything else that writes files or replaces the list is refused (`disk_busy`: cull keys, undo / redo, edits, bulk, exports, open with, folder switch, dropped files); viewing, riffling, zoom, marks and the grid stay live; q and the close button wait for the landing; a cull key during a bulk rotate or an export is refused. Edit and export undo stay on the UI thread (trash restores are same-drive renames) | 5 | T-030 F2, journal 0091 |
| D-108 | 2026-10-08 | Edit undo is byte-exact for every edit (owner, H-30): a lossless rotate / flip keeps its original in the `[edit] undo` store like a crop (trash = a same-drive rename, memory = the bytes in RAM) instead of D-048's inverse transform, which gave the same picture with rewritten bytes and EXIF orientation 1; old persisted `inverse` records still undo by turning back; a bulk run in memory mode caps its originals in total at `[edit] undo_memory_mb` (the files past it are refused, untouched). Amends D-048 | 5 | owner 2026-10-08, journal 0092 |
| D-109 | 2026-10-08 | Thumbnails: a scaled JPEG decode first (T-050), the on-disk cache (T-015) only if its numbers ask for it. Today every thumbnail is a full decode (53 thumbs/s, 1.9 GB peak RSS on the owner's 153k folder); a scaled decode fixes the RSS peak and most of the speed with no disk writes. A cache still wins where the file read dominates (USB HDD, SD card, NAS) and for formats without a scaled decode; its default is ruled on T-050's numbers. Amends D-013 / O-4 (the cache is no longer the planned RSS fix, nor on by default) | 6, 11 O-4 | owner 2026-10-08 |
| D-110 | 2026-10-08 | Renderer (T-048, journal 0093): `[perf] renderer` = "vulkan" (default: egui-wgpu's adapter choice with `MemoryHints::MemoryUsage`, 121 MB of VRAM on the RX 9070) / "vulkan-performance" (wgpu's default 128-256 MB blocks, the 0.6.23 behaviour, 285 MB) / "gl" (OpenGL only: 179 MB, opens about 85 ms sooner); next image and zoom equal in all three; the config comment says the difference is small and that big blocks may help a case that needs more VRAM at once; `--no-gpu` / `[perf] gpu = false` still wins (lavapipe, D-106) | 3, 8 R-9 | owner 2026-10-08 |
| D-111 | 2026-10-08 | v1.0 scope: v1.0 = O-7 (crates.io eframe; egui PR #8398 merged 2026-08-11, not in 0.36.2, so egui 0.37; premise WRONG, CORRECTED 2026-11-03 by D-212: 0.36.2 carries it) + R-7 (H-4) + a delta audit of the code since T-030 (0.6.21) + T-022 + the full bench. blik goes public only after O-7. Compare view (T-051), viewer color management (T-052) and RAW embedded preview (T-053) are wanted but leave the v1.0 gates. Amends D-024 (AMENDED 2026-10-09 by D-119: compare view is a gate again) (gates and "public only after O-7" SUPERSEDED 2026-10-11 by D-127: public only at 1.0) | ROADMAP v1.0 | owner 2026-10-08 |
| D-113 | 2026-10-08 | Gates, second cut: T-011 (Wayland file drop, blocked on winit) is not a v1.0 must-have and moves post-1.0. The long bench runs right after T-022 as a 0.6.x baseline; after egui 0.37 (O-7) and the delta audit, v1.0 reruns the rows those change (idle / occluded CPU, startup), so the published v1.0 numbers are still of the shipped code (D-063's reason). The baseline is its own session, after a ~10 minute check of the T-022 sets. Amends D-063, D-111 (gates SUPERSEDED 2026-10-11 by D-127) | ROADMAP v1.0, TASKS | owner 2026-10-08 |
| D-114 | 2026-10-08 | T-022 bench images are downloaded public images plus local re-encodes: a tracked `bench/images/SOURCES.toml` pins each URL with its sha256, license and author; `bench/fetch.py` downloads only those (hosts upload.wikimedia.org and raw.githubusercontent.com), checks the hash, never overwrites; the files stay under the gitignored `bench/images/<set>/` (not redistributed). Generated sets come from `bench/make-sets.py` with the local encoders (avifenc, heif-enc, cjxl, vips, magick) | bench, T-022 | owner 2026-10-08 ("feel free to download") |
| D-115 | 2026-10-08 | The bench rides on `../bench_kit` (bench_kit:D-001..D-008): `--rig headless` = the kit's private sway on the display GPU, the owner's mode minus their bar (3440x1416 windows), vkbd keys, nothing on DP-1; `--no-net` = every contender without network (XnViewMP's update dialog); headless numbers are not published until a DP-1 vs headless compare passes per metric (bench_kit O-1). The owner-display path keeps blik's own code until T-055 moves it onto the kit | bench, T-054 | owner 2026-10-08 (kit; "verify that headless benchmark is usable compared to DP-1 ones"), unda handoff |
| D-112 | 2026-10-08 | T-015 disk thumbnail cache is built, off by default (`[perf] thumb_cache = false`): H-32 found the grid read-bound on the owner's sshfs folder (84 % of a thumbnail is the file read). The freedesktop shared cache per D-013 / O-4, the 256 px "large" bucket, Thumb::URI + MTime + Size validated, written by temp file + rename, file 0600 / dir 0700 set at create. Trash, move, rename and an edit write-back drop the entry whether the cache is on or not. New dependency `md-5` (RustCrypto, pure Rust; the cache key is the md5 of the file URI), `png` direct (already in the lock through `image`, for the tEXt chunks); files written and deleted under `$XDG_CACHE_HOME/thumbnails/` | 6, 11 O-4 | owner 2026-10-08 |
| D-116 | 2026-10-09 | CPU placement in the bench, on both rigs: every compare and the baseline pin each contender to the CCD with the larger L3 (CPUs 0-7, 16-23 on this 9950X3D; `bench.py --cpus big`, the default), and every batch adds one unpinned blik chunk (`--cpus all`) that records the spread a user sees. The manifest records the setting; the driver and its probes stay unpinned. Ruled on a wrong premise, then confirmed after the correction: journal 0102 said the headless rig pinned and DP-1 did not, but `Bench.launch` starts every contender with a plain Popen on both rigs (bench_kit's `spawn_contender` is never called), so the 2026-10-09 night ran unpinned everywhere, and placement does not explain why blik's toolkit start is bimodal on DP-1 only | bench, T-057 | owner 2026-10-09 ("c"; after the correction: "(c) stands") |
| D-117 | 2026-10-09 | The bench's screen probe pauses from each launch until the window maps (`window_of` sees it in the sway tree), then samples as before; the same for every viewer. Spike S14 (journal 0107): its back-to-back `grim` copies kept sway busy while wgpu's surface-support check and swapchain configure waited on it, blik's `set_window` 28-73 ms against 10-12 ms without. A window shows no pixels before it maps, so nothing is lost but up to one window-search poll. Open times measured before this change do not compare with later ones; next-image, zoom and idle measurement are unchanged | bench, T-057, T-054 | owner 2026-10-09 (H-41: "a") |
| D-119 | 2026-10-09 | Compare view (T-051, 2-up, linked zoom / pan, the cull keys inside it) is a v1.0 gate again, after O-7 and R-7 and before the delta audit and the full bench; viewer color management (T-052) and RAW embedded preview (T-053) stay post-1.0. Amends D-111 (gate SUPERSEDED 2026-10-11 by D-127: compare is unordered pre-1.0 work, D-131) | ROADMAP v1.0, TASKS | owner 2026-10-09 ("T-051 compare view, move it before v1.0, T-052 color management and T-053 RAW preview can wait post 1-0") |
| D-118 | 2026-10-09 | blik turns on arboard's `wayland-data-control` feature (a direct `arboard` dependency that blik never calls; Cargo unifies the feature into egui-winit's arboard): on Wayland the clipboard uses the wlr data-control protocol and X11 stays the fallback. Without it egui-winit's arboard opened an X11 connection at every start and sway started Xwayland for it on a desktop with no X client: +36 ms per start (T-059, journal 0111). New crates in the lock (all from the local cargo cache, no network): wl-clipboard-rs 0.9.2, tree_magic_mini, petgraph, nom, os_pipe, tempfile, fixedbitset, fnv, fastrand, minimal-lexical | 6, T-059, O-13 | owner 2026-10-09 ("arboard Wayland-first as you recommend") |
| D-120 | 2026-10-09 | The bench's probe squares must hold content in image 2 too, however a viewer draws it: fitted or scaled down only (small images 1:1), as stored or EXIF-turned. `pick_regions` keeps today's two squares when both images have content there (stddev above 10, image 1 vs 2 differing by more than 12) at the window centre; otherwise it searches a finer grid over the shared rect and ranks by the lowest stddev over both images, every rendering and the picture moved down by 0 / 16 / 32 px (a viewer's own bars: an X11 title bar is 31 px, oculante's toolbar 36); the confirm square is the far one, else at least two squares away. A pair of one picture in two formats never moves (its next cannot be seen). Of every matrix pair only pics2 moves, so earlier batches stay comparable. `--selftest-squares` checks it on synthetic images | bench, T-058 | journal 0113 (pics2: next never seen for imv, qView, feh; oculante's toolbar put the confirm square on flat page) |
| D-121 | 2026-10-09 | A viewer behaviour the bench cannot measure fairly is a recorded exclusion in bench/viewers.toml, never a silent invalid row: `skip_next = { "<first image>" = "why" }` writes the next row as `valid=no` with that reason and sends no key (first use: XnViewMP after the 7207x7002 SVG, which it is still rendering when the key comes 1.5 s after the picture shows). A viewer setting that only undoes a start-up artefact is a seed, like qView's `windowresizemode=0`: oculante gets `fit_image_on_window_resize=true` (`seed_into = "data"`: its config.json lives under XDG_DATA_HOME) | bench, T-058 | journal 0113 |
| D-122 | 2026-10-11 | On the owner's display the bench runs with sway's `default_border none`, like the headless rig (the kit's sway-bench.conf): bench.py sets it after the preflight and puts back what the owner's config sets (the last `default_border` line of `swaymsg -t get_config`, else sway's default `normal`) in main()'s finally; SIGTERM also ends there. The CSV header and the manifest carry a `titlebar` line. Owner's ruling (H-46): the change to the live sway for the length of a batch (a window the owner opens meanwhile has no titlebar; after a SIGKILL, `swaymsg default_border normal`) is accepted. DP-1 window times before it carry the titlebar in some runs | bench, T-060 | journal 0115 (journal 0114: the 2026-10-11 repeat check FAIL, 3440x1385 windows map 5-14 ms later) |
| D-123 | 2026-10-11 | D-120's probe squares must also hold content in a picture drawn inside a viewer's own chrome: bench.py's `renderings` adds a frame `CHROME = (122, 28)` px off the top and bottom of the window (XnViewMP on DP-1: menu, toolbar, tabs, status bar; picture about 3440x1266 at y 122). That frame only filters: it is not moved by D-120's bar shifts (it is the bars), image 1 and 2 are compared within one frame, and squares that must move are still ranked on the whole window, so a set moved before keeps its squares while they hold in the chrome frame. Offline over every matrix pair, only d-50mp -> e-60mp moves; its new squares keep stddev 14.6 or more for a chrome top of 97-147 px. Owner's ruling H-46 (b), on the condition that no other pair moves, else a `skip_next` (D-121) | bench, T-058 | journal 0116 (journal 0114: XnViewMP showed image 2, the old square read stddev 6.4-10.6 there against STDDEV_TH 8) |
| D-124 | 2026-10-11 | Chrome modes: `[ui] chrome` is `minimal`, `menus`, `toolbar` or `full` (the fourth name; confirmed 2026-10-11, H-49): `toolbar` shows the toolbar and brings the menu bar up on a key, `full` shows both always. The menu bar and the toolbar are generated from the one command registry (per command: label, menu path, icon, toolbar flag), every entry showing its live key; icons chosen once per existing command. `minimal` is today's UI and every bench run. Supersedes section 5's "no persistent chrome" for the other modes | ui, T-062 | owner 2026-10-11 (DESIGN section 13) |
| D-125 | 2026-10-11 | A first-run choice of the chrome mode: one screen on the first GUI start when the config sets no `[ui] chrome` and no choice is stored; never again; changeable through the config key, a menu entry and a palette command. Not shown by CLI subcommands, selftests or the bench (it seeds `minimal`). Where the choice is stored is open (H-49): the state dir proposed, since blik writes a config only by explicit `init` (AMENDED 2026-10-11 by D-126: the answer is written into config.toml; the picture opens first and the choice is an overlay over it) | ui, T-062 | owner 2026-10-11 (DESIGN section 13) |
| D-126 | 2026-10-11 | First-run config follows ds (its wizard, `src/app/wizard.rs`): the GUI's first start with no `config.toml` opens the picture at full speed and shows the chrome choice (D-125) as an overlay over it; the answer writes `config.toml` once: the full commented template with `[ui] chrome` uncommented to the answer, create_new (never overwrites), the template marker advanced as `init` does. Esc or closing the overlay answers `minimal`. A failed write never stops the start: the status line says the file could not be written, the answer holds for the session and the overlay comes back next start. A user with a config file never sees it (no `[ui] chrome` = `minimal`). CLI subcommands and `--selftest*` never write a config; `blik init` stays. Supersedes blik's init-only rule (config.rs module doc, from the packaging standard's xdg-config-defaults sec 2; that standard is asked to adopt ds's rule by handoff) and option (a) of H-49 (a `ui.toml` in the state dir: one setting in two files) | 13, config, T-062 | owner 2026-10-11 (H-49: "I don't think it's wise, ../ds has a wizzard let's try to follow that rule instead"; GUI first start only; picture first, the choice as an overlay) |
| D-127 | 2026-10-11 | (AMENDED 2026-12-23 by D-449: the first public release is 0.7.0, an alpha.) v1.0 is an end, not a set of gates: 1.0.0 is tagged only when the owner runs out of ideas, and ships with plugins that turn on / off (D-128) and a PKGBUILD that builds minimal, all or in between. blik goes public only at 1.0, with a prepared presentation and convincing benchmark numbers on a public picture set (T-068, T-069). Supersedes the gates of D-024, D-111, D-113 and D-119: O-7, R-7, compare view, the delta audit and the full bench stay wanted pre-1.0 work; 0.x releases go on as today | ROADMAP, TASKS | owner 2026-10-11 ("We should have blik 1.0.0 only when we run out of ideas and we release with set of plugins that can be turned on/off along with the PKGBUILD"; public "Only at 1.0 no need to rush, we need to prepare proper presentation and convincing benchmark numbers") |
| D-128 | 2026-10-11 | Plugins: an optional part of blik is a cargo feature (compiled in or not: D-016's tier 2, no runtime ABI) and, when it acts on its own (opens a socket, makes network calls, lists new file kinds), also a runtime off-switch in a `[plugins]` config section, on when compiled in. dist/PKGBUILD gets a `_preset` switch at the top (`minimal` = no optional features, `default` = cargo's default set, `all` = every feature) and `_features=()` as the in-between override; one AUR package. Today's six features are the first; IPC, the HTTP source, video and the chrome icons come as features too (section 14). D-016's WASM path stays post-v1 | 12, 14, T-066 | owner 2026-10-11 (build-time + runtime; one PKGBUILD with a preset switch) |
| D-129 | 2026-10-11 | AMENDED 2026-12-23 by D-444: the text's file is `LICENSE`. Licence: GPL-3.0-or-later (was MIT OR Apache-2.0), so a closed-source program may not include blik's code. `COPYING` (the FSF text) replaces LICENSE-MIT + LICENSE-APACHE; Cargo.toml and dist/PKGBUILD say `GPL-3.0-or-later` (a common SPDX id: the package ships no licence file, make-dist.md 6c); vendor/eframe keeps its own MIT OR Apache-2.0 notices. Every dependency fits GPL-3 (egui, wgpu, image: MIT / Apache; libheif: LGPL; libjpeg-turbo: BSD-style; rav1e, oxipng, jxl-oxide: permissive). Copyright covers code, not ideas: a published DESIGN can still be re-implemented. public_release_standard's default (public_release_standard:D-006) | 9, packaging | owner 2026-10-11 ("I don't want closed-source projects taking things from blik and putting it in their closed source mess") |
| D-130 | 2026-10-11 | Public-release privacy: before the first public push (at 1.0, D-127) the history is rewritten to remove private data: the owner's photos inside images (the 24 tracked `bench/charts/proof-*.jpg`), home paths, host names, LAN addresses, and the names of projects not yet public (the media library organizer, exarch). Names that may appear: unda, music_player, ds, gui_lessons_learned, the standards, bench_kit. The rewrite (T-069) maps old commit hashes to new ones for the journals' citations | T-069 | owner 2026-10-11 ("Plan a history rewrite ... any private images have to be cleaned"; "If we are doing history rewrite we may clean these private data as well"; "bench_kit as well, not yet exarch or [the media library organizer]") |
| D-131 | 2026-10-11 | Order: T-061's offline analysis; IPC for the media library organizer, the control socket (T-063) then the HTTP(S) source (T-064); the collage and slideshow (T-065); spike S17, a video's first frame as a plugin and an animated preview if cheap (T-070). Then unordered, the owner picks: chrome modes (T-062), compare (T-051), plugins + presets (T-066), new measurements (T-067: riffle with the key held, CLI batch against other tools, the cull loop, open from a NAS folder), the public picture set (T-068), a Windows try-build (T-071, spike S18; a port is decided after it). T-069, the public 1.0 prep, comes last. R-7's slow machines are Linux, prepared by exarch | TASKS, ROADMAP | owner 2026-10-11 |
| D-132 | 2026-10-11 | IPC (T-063): blik speaks a subset of mpv's JSON socket protocol, so a controller that drives mpv (the media library organizer) keeps its socket code and changes only its launch line: `--input-ipc-server=PATH`, one JSON line per message, `request_id` replies, commands loadlist / loadfile / playlist-next / playlist-prev / set_property / get_property / observe_property / keybind (`script-message` back as `client-message`) / show-text / osd-overlay / image-display-duration / pause / force-media-title / quit / `blik COMMAND`, events property-change / client-message / shutdown. The socket exists only when asked (the flag, or `[ipc] server = "auto"` = `$XDG_RUNTIME_DIR/blik/blik-<pid>.sock`), 0600, one per window, removed on exit; no network listener. Done when: a Python script drives every command against blik in the kit's headless sway, checks every reply and sees the events in order; two windows never cross; the socket is gone after quit and a stale one is replaced; blik-core unit tests, `just test` (AMENDED 2026-10-11 by D-135: `[ipc] server = "auto"` and the `[plugins] ipc` switch move to T-066; the cargo feature `ipc` comes with T-063) | 15, T-063 | owner 2026-10-11 (H-51 A: mpv subset, B: only when asked, C: done-when agreed) |
| D-133 | 2026-10-11 | Collage (T-065): layouts justified, grid, masonry, featured to start (more later), cycled by a key; `[collage] count = 6`, changed by keys, provisional until the owner has used it; slideshow `single` / `pages` / `rolling`; `transition = "none"` by default, `"fade"` with `fade_ms = 500` (configurable, e.g. 1000); order in order / shuffle, loop, seconds per picture or page, pause, faster / slower keys; sources folder or marks, an image-set file, `loadlist` over IPC. Cull keys inside a collage are decided after the owner uses it (T-072). Done when: each layout has a test (inside the screen, no overlap, aspect kept); the settings above work; six cells decode at cell size inside `[perf] cache_mb` (a selftest checks memory); a headless screenshot proof of each layout and the fade | 16, T-065 | owner 2026-10-11 (H-51: "MAYBE add it as a task, I need to run collage first"; 6 "have to test, not settled"; "these 4 are good start"; "default should be off, with configurable short fade, like 500ms or 1000ms"; done-when agreed) |
| D-134 | 2026-10-11 | HTTP(S) source (T-064), after IPC: `blik URL` (and URLs in a list, mixed with files) opens pictures over HTTPS / HTTP. New dependency and network call: `ureq` 3 with `rustls` and the system's certificates (all in the local cargo cache; reqwest rejected: it pulls the tokio runtime). Up to 5 redirects, 10 s connect / 60 s total, `[http] max_mb = 200`; bytes in memory only, never on disk, no cache; format from the content; view-only (cull, move, trash, rename, edit write-back refuse with a status line); errors on the canvas; `--http-header-fields` (mpv's flag) for login headers; feature `http` + `[plugins] http`; blik fetches only URLs the user or a controller gives, nothing else (no update checks, no telemetry). Saving a copy of a URL picture needs its own design (T-073). (AMENDED 2026-10-11 by D-135: plain `http://` first as T-074, ureq without TLS, a fixed 200 MB cap; https, `[http] max_mb` and `[plugins] http` stay in T-064) Done when: a local test server with a throwaway TLS certificate serves pictures, a redirect, a 404, a slow reply, an oversized file and a non-picture, each opened from the command line in the headless sway; riffle across URLs and a file; cull / edit refuse; the plugin switch and a build without the feature refuse; unit tests, `just test`, `just test-minimal`; a local-file start is no slower (TLS only set up for a URL); one real public URL run by the owner | 4 (the `Source` seam), 15, T-064 | owner 2026-10-11 ("I want to be able to run commands like `blik "https://..."` HTTPS support like MPV"; after IPC as ruled; save a copy "Later, it's own task ... Needs proper design"; done-when agreed; 200 MB) |
| D-135 | 2026-10-11 | The media library organizer drives blik today (owner: "I want to use [the media library organizer] with blik in 6 hours"). The organizer hands mpv its pictures as `http://127.0.0.1:<port>/blob/<blake3>` URLs with an `Authorization: Bearer` header (the organizer's `internal/web/mpv.go` resolveImagePaths; the blobs sit in pack files, no local path exists), so T-063 ships with T-074: plain `http://` pictures. New dependencies: `serde_json` (the IPC's JSON, feature `ipc`) and `ureq` 3 with default features off (no TLS, no C compiled; feature `http`); both features in the default and package sets. T-074: `http://` URLs from the command line, `loadlist` and `loadfile`, `--http-header-fields` (mpv's syntax, comma separated), 5 redirects, 10 s connect / 60 s total, a fixed 200 MB cap, in memory only, view-only; `https://` is refused until T-064, which keeps rustls + the system's certificates (ring compiles C: checked against makepkg's lto first), `[http] max_mb`, `[plugins] http` and the rest of D-134's done-when. `[ipc] server = "auto"` and `[plugins] ipc` move to T-066 (the organizer needs neither; each changes the config template). Done when (T-074): the IPC test's http part passes (a loopback server that demands the header serves a JPEG and a PNG, shown, each request with the header; a 404, a non-picture and a 201 MB reply are errors on the canvas and blik keeps running; an `https://` line is refused; nothing written under the scratch HOME); unit tests for URL detection, header parsing and the cap; `just test`, `just test-minimal` | 4, 15, T-063, T-064, T-066, T-074 | owner 2026-10-11 (plan approved) |
| D-136 | 2026-10-11 | Compare view (T-051), 2-up. `d` (as `vim -d`) pins the shown picture as the REFERENCE; the ACTIVE pane shows the next picture and next / prev move only it; exactly 2 marked = those two open instead; `d` or Esc closes (Esc does not quit while comparing). Link: same region by default (zoom relative to each pane's fit, the same picture-fraction centre), `z` same pixel scale, `shift+d` unlinks / relinks; zoom, pan, `f`, `0`, wheel and drag act on the active pane, mirrored while linked. Cull keys act on the active pane only (marks ignored), the reference stays; `x` swaps the panes, `shift+x` makes the active the new reference. Split automatic (the one that gives both pictures the bigger area), `v` flips it. A strip under each pane: name, WxH, size, date taken, ACTIVE / REF, the bigger WxH and bytes in the accent colour. Hold `b`: the reference drawn in the active pane's place at the same view. A keymap mode `compare` (`[keys.compare]`). Not now: N > 2 panes (post-1.0, 2026-08-29), compare from the grid view, crop and slideshow inside compare; the media library organizer driving compare over the socket waits for the organizer's dupe mode (the organizer's T-007). No new dependency, no network call | 17, T-051 | owner 2026-10-11 (chat answers, plan approved) |
| D-137 | 2026-10-11 | (AMENDED 2026-10-12: the session divides its raw guess by 2.5 before it writes the estimate; the owner: "17m45s not 44 minutes, these estimates are way off") Every plan step and every task the owner calls small gets a minutes estimate before it starts, in its plan line (`(~N min)`); a step past twice its estimate or 15 minutes over is said at once in the progress line (what grew, the new estimate) and the work goes on; the progress line reads `done N of M, now: <step> (~X min, Y in)`; the session-close block adds `Estimates:` (estimate against actual per step). A complaint about time asks for estimates and reports, never a stop. Adopted from unda's handoff to the standard before the standard's own wording arrives | CLAUDE.md | owner 2026-10-11 ("you said it's going to take hours, you took 33m 24s, read how ../music_tagger/ should estimate the tasks"; "Adopt now") |
| D-138 | 2026-10-11 | A slideshow progress bar (the media library organizer's handoff): a thin line at the bottom edge fills over the picture's or page's time, stands still on pause and resumes where it stopped, restarts on a manual next / previous, hidden without a slideshow, at `inf` and under `loop-file inf`; `[view] slideshow_progress` (windowed default / fullscreen / always / never), `slideshow_progress_px = 2`, `slideshow_progress_color`; at most 30 repaints a second while it shows. Built inside T-065, which gains it in its done-when | 16, T-065 | owner 2026-10-11 ("Inside T-065"), the organizer's handoff 2026-10-11 |
| D-139 | 2026-10-11 | The order after D-131: old rows first, then new ones (the owner: "I want old tasks first, then make new one"): T-064 -> T-065 -> T-070 -> spike S19 (T-077): a Rust pixel filter built to wasm32, run under wasmtime and wasmi on a 24 MP frame against the same filter native; copy in / out, binary weight, start cost with no plugin (must be 0), a first host-function list (O-9). D-016 / D-128 stand: the WASM runtime stays after 1.0 unless the owner rules otherwise on S19's result. T-067 gains blik's IPC timings (loadlist -> first picture, playlist-next -> next, blik against mpv); the media library organizer's own ms plan joins through its handoff | 12, T-077, T-067 | owner 2026-10-11 ("D-131 queue, then new", "Pixel filter + cost", ms hunt "Both") |
| D-140 | 2026-10-11 | dist/PKGBUILD builds with `options=('!debug' '!lto')`: the `http` feature's TLS uses ring, which compiles C; makepkg's `-flto=auto` turns those objects into GCC LTO bytecode that rustc's linker (lld) cannot read ("undefined symbol: ring_core_0_17_14__...", checked with makepkg's exact flags). blik's other C is system libraries via pkg-config, so nothing loses link-time optimisation; Rust's own optimisation is unchanged. Supersedes the PKGBUILD's "lto stays" note (D-052 packaging) | 14 | T-064 check, journal 0128 |
| D-141 | 2026-10-11 | Collage and slideshow keys (T-065): `w` opens / closes the collage (Esc closes); `[keys.collage]` over the viewer's: left/h right/l cursor (the page turns at its edge), up/k down/j a row, space / backspace page, `+` / `-` count, `v` layout, `r` pages / rolling, Enter full size and back; in both views `[` / `]` slower / faster by `[view] slideshow_step = 0.5` s, shift+s shuffle, `p` pauses the slideshow and the animation (the IPC `pause`); fade off by default, in both views; every key rebindable | 16, T-065 | owner 2026-10-11 ("w", "As proposed", "mpv-like and configurable", "Off, both views") |
| D-142 | 2026-10-11 | SUPERSEDED 2026-10-16 by D-164 + D-179 (S22 PASS: blik plays videos through libmpv; the bridge is the owner's ruling). CLOSED 2026-10-12 (the owner, H-56: "It's up to [the media library organizer] to decide if blik encounters video ... Blik's job is done"): blik does not show videos; the organizer keeps lists with videos on mpv (the organizer's D-105); T-078 closed unbuilt, reopened only by a organizer's handoff. The record, for that case: Video (T-070, spike S17 PASS for path B; the owner's H.264 clips confirmed it, H-55): a video's first frame and an 8-frame preview come from libav* through ffmpeg-next in a `blik-video` helper process blik starts on the first video and feeds over a pipe, behind the cargo feature `video` and `[plugins] video` (D-128); FFmpeg is a dependency of that feature only. Rejected: the ffmpeg programs per frame (4K 8-frame preview 1.1-2.7 s, the grid 10x slower, 3-6x the memory) and libav linked into blik (+23 ms on every start: 162 shared libraries). The owner's clips (H-55): 11 H.264 clips up to 1280 px, B 4-14 ms first frame, 20-172 ms preview; 4K and HEVC rest on generated clips. Frame sheets 2026-10-12: the helper takes the colour matrix and range from the stream (swscale's default BT.601 shifts HD colours 5-7 levels); a preview shows the keyframe frames at once and fills in exact frames on frame threads (a one-keyframe 4K HEVC clip: 2.1 s for 8 exact frames) | 14, T-078 | S17 RESULTS 2026-10-11 |
| D-143 | 2026-10-11 | WASM plugins (T-077, spike S19 PASS for wasmtime): a pixel plugin under wasmtime runs a 24 MP blur in 1.84x the native time with its compile and copies, costs nothing at start, and adds 11.3 MB to the stripped binary; wasmi adds 2.4 MB but runs 19.7x slower. When WASM plugins come, they come on wasmtime behind an optional cargo feature (D-128), with the O-9 contract drafted in spikes/wasm_filter/RESULTS.md (frames copied in and out as RGBA8, no files / network / clock, writes through fileops). D-016 stands: post-1.0 unless the owner rules otherwise | 12, O-9 | S19 RESULTS 2026-10-11 |
| D-144 | 2026-10-12 | AMENDED 2026-11-14 by D-322: the font is carried in blik, egui-phosphor dropped; back on egui-phosphor 0.15.0 since 2026-12-19 (T-314, journal 0449). Ruled 2026-10-12 (H-58, "Phosphor"; built 0.6.32, journal 0135): T-062's icons are Phosphor, regular weight, through egui-phosphor 0.14 (egui ^0.36; MIT OR Apache-2.0, the icons MIT; 1531 icons, every one the toolbar needs; +489 KB, 1.4 % of the binary) behind the default cargo feature `chrome-icons`; the font joins egui's fonts only when a bar first shows (`minimal` and the bench pay nothing); without the feature the toolbar shows short labels. Rejected: Material Symbols (1.0 MB), Lucide (917 KB; its egui crate is new), Remix Icon (egui 0.34 only), egui's emoji font (no crop, flip, tree or collage glyph); bundled SVGs through resvg (+20 KB, no new crate) were the no-new-crate fallback | 13, T-062 | RESEARCH_icons.md 2026-10-12; the owner, H-58 |
| D-145 | 2026-10-12 | File dialogs (T-079, section 18): the in-app picker egui-file-dialog =0.15.0 (MIT; egui ^0.36, the one eframe re-exports; default features off; deps directories, dunce, sysinfo with `disk` only), over the desktop's portal dialog (rfd: D-Bus, the owner's portal config names an uninstalled xapp FileChooser, not testable headless) and a bare path prompt (no browsing). Open / Open folder / Save a copy as; never overwriting (D-019), off the window thread (D-107) | 18, T-079, T-073 | the owner, 2026-10-12 ("In-app egui picker", "Open + Save a copy as") |
| D-146 | 2026-10-12 | File > Open folder... (ctrl+shift+o) loads the picked folder with its subfolders, the walk of `--recursive` (dot-folders skipped, another filesystem never entered); `[view] open_folder_recursive = false` loads only that folder. `[view] recursive` keeps ruling the command line and drops (default false) | 18, T-079 | the owner, H-60 2026-10-12 ("ctrl+shift+o needs to open files with --recursive", "make it a config, default on") |
| D-147 | 2026-10-12 | F10's menu bar in `toolbar` mode is the top panel and the toolbar moves below it while it shows; departs from the GUI KB's "Chrome does not move under the pointer" for a bar shown by a key (the owner's ruling after two floating placements, H-59 and H-60). `minimal` and full screen keep the floating bar at the top | 13, T-062 | the owner, H-60 2026-10-12 ("The menu has to appear on very top, the toolbar has to shift bellow it.") |
| D-148 | 2026-10-12 | File > Open folder... counts the pictures it would load (the same walk, stopping one past the limit) and refuses a folder holding more than `[advanced] open_folder_limit` (default 20000; 0 = no limit), with a polite line saying why and how to get past it; the list stays. The command line, drops and the tree are never limited (the folder is named there). A new `[advanced]` table for limits like it | 18, H-63 | the owner, H-63 2026-10-12 ("Guard, before opening too many pictures write polite warning and why blik refused. Add option to disable it guard, some kind of [advanced] setting?") |
| D-149 | 2026-10-12 | Keyboard first in the file picker: File > Open... and Open folder... open with the path line ready (prefilled, cursor at the end; a picture's path opens it, a folder's path opens the folder); `[ui] picker_path_line = false` gives the picker's own look (the path as buttons, a small edit icon or `/`). Save a copy as keeps its name field. egui-file-dialog 0.15 keeps `open_path_edit` private, so blik sends the picker its own `/` once on its first frame | 18, H-64 | the owner, 2026-10-12 ("Oh you have to click on tiny icon! Make it configurable, blik is keyboard heavy first, so path line always visible and config brings back the clicking the tiny icon") |
| D-150 | 2026-10-12 | Status lines on a dark plate (the panel colour at 92 % over the picture), so they read over any photo; a failure or refusal in amber (`[colors] alert`, default #ffb000), information lines light grey; plain words ("cannot open: ...", never "sorry") | 13, 18, H-64 | the owner, 2026-10-12 ("No, too polite, don't say sorry, simply say 'cannot open' and not in white letters. Not enough contrast."; "Amber on a dark plate") |
| D-151 | 2026-10-12 | No task waits for after 1.0: every open task comes before it or is dropped. Color management (T-052), RAW preview (T-053) and the WASM plugin runtime (D-016, D-143) come before 1.0; every older "post-1.0" / "post-v1" in DESIGN, ROADMAP and TASKS reads "later, still before 1.0" | 3, 12, ROADMAP | the owner, 2026-10-12 ("T-052 and T-053 before V1.0 I already said that when 1.0 happens, no tasks waits"; "Let's also plan more wasm plugins") |
| D-152 | 2026-10-12 | (ended 2027-01-01 by D-541: the comparison with every viewer is made with 0.8.13.) Until the public release, benchmarks measure blik, with swayimg and qView in each run as unpublished controls (they show a rig change, as all viewers moving together did in T-061); the comparison with every viewer runs once, overnight, before the public release (T-069). Overnight runs are bench_kit's, which batches several projects (T-054, T-067 handed over) | bench, T-054, T-067, T-069 | the owner, 2026-10-12 ("all benchmarks until then should just focus on blik itself"; answered "blik + 2 controls"; "bench_kit will run multiple benchmarks so hand it off there") |
| D-153 | 2026-10-12 | The public picture sets (T-068) are CC0 or public domain only: nothing to credit; a role with no CC0 candidate stays empty and is said so. The CC BY-SA images of D-114 stay for private runs | bench, T-068, D-114 | the owner, 2026-10-12 ("T-068 first so we start benchmarks on the CC0 pictures"; answered "CC0 / public domain only") |
| D-154 | 2026-10-13 | (AMENDED by D-247: the profile edits `[keys.video]` too.) Key profile `mpv` for lists a controller opens (T-080, the media library organizer's T-368): `--keys=mpv` applies it after the config's `[keys.*]` tables, before a controller's `keybind`. The rule: a key whose mpv action shows on a picture does that in blik (`<` `>` Enter, Shift+Home / End, f fullscreen, Esc leaves fullscreen and never quits, Space pause, Shift+Q / Ctrl+W quit, Shift+I info, Alt+arrows pan in mpv's direction, Alt+Plus / Minus zoom, Alt+Backspace fit, F8 grid, Delete unbound, compare's link on Ctrl+D); a key mpv spends on video, audio or subtitles keeps blik's action. `<` / `>` come from the typed text, any layout. NEW command `fullscreen_off` | DESIGN 15 | the owner, 2026-10-13, in the organizer: "blik needs specific keyset for [the media library organizer], similar to mpv profiles"; H-67 answered "Where it shows" |
| D-155 | 2026-10-13 | The `mpv` key profile opens the grid on Shift+Enter too, beside F8 (blik's own Enter is the grid; mpv's defaults, the media library organizer and the profile leave Shift+Enter free). mpv_tweaking looks for an mpv grid plugin like blik's grid and syncs the keys of its organizer profile. Amends D-154 | DESIGN 15 | the owner, 2026-10-13 ("can we have alternative key to f8?"; answered "Shift+Enter") |
| D-156 | 2026-10-13 | Tall strips (T-084, T-085): a picture much taller than wide opens fitted to the width; the wheel and Space scroll down, the next picture comes at the end; detected on its own, `[view] strip_detect` turns the detection off. The rule is a contract shared with the media library organizer, blik-strip-v1: a strip when height >= R x width and height >= H px; blik owns it, the organizer implements the same comparison, both keep a shared table of test sizes; R and H come from the organizer's own count of its pictures' shapes (counts only, its catalog): R = 3, H = 3000, D-174. A strip over the GPU texture limit is drawn in tiles, spike S21 first | T-084, T-085 | the owner, 2026-10-13 ("Auto: fit width, scroll, configurable auto detection possible to turn off in config"; "Shared rule, [the media library organizer] counts") |
| D-157 | 2026-10-13 | Comic archives (T-086): .cbz / .cbr read through the system libarchive (BSD) behind a cargo feature `comics` the PKGBUILD can turn off, after bag (archive_tool) answers on libarchive's rar / rar5 reading; never unrar (its licence), never a WASM plugin. An archive opens like a folder everywhere (command line, Open, the folder tree, the grid; "the folder tree" superseded by D-237); pages one at a time, a two-page spread on a key (the collage's 2-up); a spread by default (T-087) and manga right-to-left (T-088) are explored as tasks | T-086, T-087, T-088 | the owner, 2026-10-13 ("I guess libarchive, consult with bag"; "Like a folder everywhere"; "One page, spread on a key, TASKs to explore both two-page spread and manga RTL"; "I don't think it should be done via WASM plugin") |
| D-158 | 2026-10-13 | Work order after the public baseline (journal 0149): T-081 big-JPEG first paint; then T-082 (spike S20, libjxl against jxl-oxide) and T-083 (WebP through libwebp); then the comics line, T-084 to T-088. T-089 redoes every viewer's research | TASKS | the owner, 2026-10-13 ("Big-JPEG first paint first"; "Spike libjxl vs jxl-oxide"; "we must redo research of every image viewer") |
| D-159 | 2026-10-13 | Code reuse by licence (blik is GPL-3.0-or-later, D-129). Code may be copied, with its notices, from MIT, BSD, Apache-2.0, ISC, Zlib and MPL-2.0 sources, from LGPL, and from GPL-2.0-or-later and GPL-3.0-or-later sources. GPL-3.0-only sources (nomacs; pqiv per its Arch package, though RESEARCH_pqiv says or-later; qView unverified: T-089 checks each from its source) (UPDATED 2026-10-13 by T-089 from the source headers: nomacs and pqiv are GPL-3.0-or-later, so copyable; qView's LICENSE is GPL-3.0 with no or-later grant, so per case; table in SURVEY.md) only per case with the owner: blik would become GPL-3.0-only. AGPL-3.0 (jpegli-rs) per case: its network clause comes along; an encode-only feature, off by default, keeps it out of the package. Never copied, behaviour only: proprietary software (XnView MP, IrfanView, FastStone, Photo Mechanic, FastRawViewer), unrar (its own licence), GPL-2.0-only code. Supersedes the "ideas only, no code copied" lines in the RESEARCH files written before D-129 | RESEARCH_*.md, T-089 | the owner, 2026-10-13 ("since we're GPL now also the parts that were skipped. Also mention which software we can't copy from"; "Ask me per case") |
| D-160 | 2026-10-13 | (AMENDED 2026-11-10 by D-272: C, the rename rule, is pattern tokens plus a `genre` plugin.) H-66 ruled: all eight plugin candidates are built, grouped by contract. Measure (a frame in, numbers out): one assess plugin for A sharpness (variance of the Laplacian), E exposure (brightness, blown and crushed fractions) and F noise / quality (MAD noise, BRISQUE), for sorting, marking and filtering. Pixel (O-9, a frame in, a frame out, drawn while viewing, never saved): B focus peaking + clipping, D LUT preview. Metadata (EXIF in, a name or a badge out): C a user's rename rule, H a phone-processing badge. G, reading Luminary's XMP sidecars (rating, label), is built into blik, not a plugin. The plugin line comes after T-083, before the comics line (amends D-158). Runtime: wasmtime per S19 (D-143), behind a `wasm` feature | DESIGN 14, T-090..T-096, RESEARCH_plugins.md | the owner, 2026-10-13 ("read ../luminer/ it does some of the plugins you mentioned already"; picked A, E, F, G, B, C, D, H; "After T-083, before comics") |
| D-161 | 2026-10-13 | Luminary (../luminer, AGPL-3.0-only, the owner's own code: every commit is the owner's) gives blik its assessment functions under GPL-3.0-or-later, by the copyright holder's grant: `assess.rs` (`laplacian_variance`, `exposure_stats`, `channel_noise`, `mad`, the BRISQUE feature code), `comp_photo.rs` (`detect`), `genre.rs` (`classify`), `xmp.rs` (`read_sidecar`). A copied file carries a header naming the source file, its commit and this grant; Luminary records the same grant in its ledger (handoff). The BRISQUE SVR weights (`brisque_weights.rs`, "OpenCV/LIVE-R2") are not the owner's: their terms are checked before F ships | T-091, T-095, T-096, D-159 | the owner, 2026-10-13 ("Relicense for blik") |
| D-162 | 2026-10-13 | The viewer's full JPEG decode goes through libjpeg-turbo when the `turbo` feature is built in; zune-jpeg is the fallback (what libjpeg-turbo refuses, CMYK) and the minimal build's decoder. A JPEG at least twice the window's size paints first from libjpeg-turbo's scaled decode that covers the window; a zoom past it asks for the full decode. The first prefetch want waits for the first frame, so the first picture's decode already knows the window. Amends D-031 (libjpeg-turbo was the scaled path only) | DESIGN 19, T-081 | DESIGN 19 agreed by the owner, 2026-10-13 ("T-081 sounds good"); measured in journal 0151 |
| D-163 | 2026-10-13 | Six more plugins accepted, after D-160's: I an RGB histogram in the info panel (measure); J a horizon tilt hint from the picture's dominant lines, a hint only, blik never straightens (measure); K shake risk from EXIF, a shutter slower than 1 / focal length (metadata); L keep the sharpest of each near-duplicate group, marking the rest for the cull: blik's dupes plus A, a feature, not a plugin; M screenshot or photo, from text-like edges and missing camera EXIF, no ML (measure); N five dominant colours, to sort or filter by colour (measure) | T-098..T-103, DESIGN 14 | the owner, 2026-10-13 ("I-N plugins accepted"; "M stays") |
| D-164 | 2026-10-13 | The MPV item: blik plays the videos of a list itself, through libmpv inside blik's window, native code, never a plugin (WASM has no hardware decode or sound). Spike S22 first, after T-083: CC0 clips, H.264 / HEVC / AV1 at 1080p and 4K, HDR included. libmpv 0.41 renders through OpenGL or software only, blik through wgpu: S22 settles the bridge (an EGL context with a dmabuf into Vulkan, eframe's glow backend, or the software renderer). If S22 PASSes, D-142 (blik shows no video) is superseded. Rejected: a hand-off to a second mpv window per item (on tiling sway every new window reshapes the others; blik would sit blank beside it), a fork or clone of mpv now (decades of player work), a WASM plugin | T-104, D-142, RESEARCH_libmpv.md | the owner, 2026-10-13 (pains: "Mixed lists jump windows, mpv on pictures, Two keysets / OSDs, mpv start / seek speed"; "On sway every opened window shifts the other ... therefore libmpv inside blik please"; "CC0 clips"; "Include HDR"; "Research now, spike after T-083") |
| D-165 | 2026-10-13 | `[advanced] jpeg_scaled_first_paint = true` (default) keeps D-162's scaled first paint in the viewer; `false` decodes every JPEG in full at once (sharp at any zoom from the start, slower to open and riffle big ones). The collage always decodes scaled | config, D-162 | the owner, 2026-10-13 ("this new behaviour, should we added it to config toml under advanced"; answered "Scaled first paint switch") |
| D-166 | 2026-10-13 | Work order amended: T-089 (viewer research round 2), T-097 (the bench's settings for four viewers) and T-090 (the WASM runtime) with one S plugin, T-098 the histogram, run alongside T-082 and T-083; spike S22 still follows T-083, the rest of the plugin line follows S22 (amends D-158, D-160) | TASKS | the owner, 2026-10-13 ("T-089 research, T-097 bench settings, T-90 together with one S WASM plugin of your choice") |
| D-167 | 2026-10-13 | WASM plugins ship embedded: blik's own plugins are built to wasm32-unknown-unknown by blik-core's build.rs (makedepends `rust-wasm`) and included in the binary; the plugin tests write their modules in WAT through the `wat` dev-dependency (=1.261.0); a user plugin folder is later, its own task. The `wasm` feature (wasmtime 49 pinned, +11.3 MB, S19) is in the package only: dist/PKGBUILD's `all` preset, not cargo's default set. Contracts, imports and isolation in DESIGN 14.1 | DESIGN 14.1, T-090, T-098 | the owner, 2026-10-13 ("Embedded now"; "Package only") |
| D-168 | 2026-10-14 | JPEG XL through libjxl: blik's `jxl` feature reads through jpegxl-rs 0.16 on the system libjxl (resizable runner, 8-bit RGBA) instead of jxl-oxide; dist/PKGBUILD depends on `libjxl`; the minimal build has no JPEG XL viewing. Reason: spike S20 PASS (journal 0155), 12 MP 245 -> 28 ms, 17.7 MP 363 -> 35 ms, pixels within 1 level, +0.07 MB against +2.85 MB. Gives up a pure-Rust decoder (the libjpeg-turbo / libwebp / libheif trade again). Built as T-105 | T-105, T-082 | the owner, 2026-10-14 ("adopt libjxl (recommended)") |
| D-169 | 2026-10-14 | AMENDED 2026-10-16 by D-181 (pictures and videos). The public pitch (T-069): "a fast culling viewer": keyboard culling (numbered moves, trash, undo) at viewer speed on Linux; the benchmarks are the proof, not the headline | T-069, T-108 | the owner, 2026-10-14 ("Fast culling viewer (Recommended)") |
| D-170 | 2026-10-14 | blik goes public as a community project: CONTRIBUTING, issue templates and PR review are ready before the first public push (T-108). The reasons are the open-source licence's point: other vibecoders and users find issues, send PRs and feedback, and the bus factor | T-108, T-069 | the owner, 2026-10-14 ("Community project, main reason for open source and the license, bus may hit me, but more importantly more vibecoders and interested useres will find more issue, can provide PRs and provide important user feedback. It works for me already as daily image viewer but blik's ambitions are higher.") |
| D-171 | 2026-10-14 | A thorough security pass is critical before 1.0, so that security can be claimed (T-107): threat model, fuzzing, the unsafe / FFI inventory, dependency audits, SECURITY.md; ../auditer is asked whether it fits. Readable code is part of it (T-109: research how Rust is read and audited, then split main.rs and the largest files) | T-107, T-109, T-069 | the owner, 2026-10-14 ("Add a task to thoroughly scan for issues so security can be claimed. Critical for vibecoded apps. Critical before 1.0."; "Yes a research for how rust is read and audited and refactor in a way so it's easy to read.") |
| D-172 | 2026-10-16 | Class: public, published under Pulecz (not a fork). The owner's ruling, carried by the standard's upgrade handoff from the owner's label map (public_release_standard D-036), where blik keeps its name; standard 2.13.0 step 7. Takes public_release_standard's templates and release-check (D-173); `STANDARD_COMMIT_EMAIL` and UTC commit dates come with the history rewrite (D-130, T-069); `release` in reeve.toml once the dashboard takes the key | T-069, T-108 | the owner's label map (standard_handoff.md 2026-10-15: "the owner ruled this project published under Pulecz") |
| D-173 | 2026-10-16 | blik adopts public_release_standard's files (its D-019, D-021, D-022): CONTRIBUTING.md (one PR baseline for humans and agents), AGENTS.md (the pointer file of a public repo), SECURITY.md, .github/pull_request_template.md, .github/ISSUE_TEMPLATE/bug.md, release.just (`just release-check`, not written yet there, T-002). SECURITY.md is the private-report variant: blik opens image files from anywhere (a crafted image is the attack), fetches http(s) pictures, listens on a local control socket and runs WASM plugins. The zabagit and mirror addresses and a security mail come with the first public push (T-069) and that standard's Q-16 | T-108, T-107, T-069 | public_release_standard_handoff.md 2026-10-15 (the owner: "blik doesn't have CONTRIBUTING.md yet and it needs it") |
| D-174 | 2026-10-16 | blik-strip-v1's constants: a picture is a strip when, in integer arithmetic on its displayed (EXIF-oriented) size, height >= 3 x width AND height >= 3000 px (R = 3, H = 3000). The media library organizer's count of the owner's catalog (2,599,783 pictures with dimensions, 2026-10-15) has phone screenshots at ratio 2.0-2.3 (15,672 in 2-3), then about 6,800 pictures at ratio 3 and over. A picture without dimensions is never a strip. The shared test-size table is in TASKS T-085; the organizer implements the same comparison (its T-371, done 2026-10-16 as the organizer's D-134 `shape.IsStrip`, all 12 sizes pass). The organizer's stored sizes are displayed sizes (stash's rows and its own since the organizer's 92d7d3a); older rows the organizer ingested itself may be raw, its T-380. A disagreement between the two names the size blik read | T-085, T-084, D-156 | the owner, 2026-10-16 ("R 3, H 3000 (Recommended)") |
| D-175 | 2026-10-16 | The bench's fit bar (bench_kit trust row C-6): a screen time counts only when its frame's `open_ncc_fit` is at least 0.95, the picture at the fit zoom. bench_kit's S15 part A found three clusters: blik and swayimg 1.0, `geeqie -f` 0.9 (its first frame at another zoom), feh without `-g` 0.3. bench.py writes ratio metrics with 3 decimals so a 0.95 bar can be read from the rows | bench/bench.py, BENCHMARKS, T-097 | the owner, 2026-10-16 ("0.95 (Recommended)") |
| D-176 | 2026-10-16 | A bench-only cargo feature `bench-knobs`, never in the package or `just bench-build`. With it, `BLIK_BENCH_PRESENT_DELAY_MS=X` (whole ms, 1-5000) holds the first image frame X ms after its first-paint stamp, before that frame is presented, so bench_kit can prove the stamp tracks the screen (its C-11 part B). `just bench-build-knobs` builds it into target/bench-knobs/. Checked headless 2026-10-16: X = 200 moved probe_delta_internal 17.4 -> 219.6 ms | crates/blik (main.rs `bench_present_delay`), justfile | the owner, 2026-10-16 ("Bench-only cargo feature (Recommended)") |
| D-177 | 2026-10-16 | The strip view comes first (the media library organizer's ask for the owner) and its keys: a strip (D-174) opens fitted to the width at its top; the plain wheel scrolls; Ctrl+wheel zooms, a tenth per notch, 0.25x-4x of the width fit; PgDn / PgUp move a screen less a tenth; inside a strip Home / End go to its top / bottom and Space goes down a screen, then to the next picture at the bottom. Every other picture keeps today's keys. Order: T-084 (test strips) -> T-085 (the view; a strip over the 8192 px texture limit is shrunk as today) -> S21 (tiles) -> T-113 (page-detection spike), then the rest of D-166's order. The organizer's web viewer follows these keys | T-084, T-085, T-113, D-156 | the owner, 2026-10-16 (through the organizer: "load the images in 'fit width' mode and scrollwheel would move picture down or up and zoom would be needed to do witrl ctrl+scrollwheel"; here: "Within the strip", "View first, tiles next", "After T-085") |
| D-178 | 2026-10-16 | A strip over the GPU texture limit is drawn in tiles of 4096 rows with one overlap row each side, drawn through the UV; only the tiles in view plus one each side are uploaded (the rest freed), the decoded copy stays in the prefetch cache. S21 PASS: 1600 x 32000 and x 65000 keep every source pixel at the width fit (today 410 / 202 columns), 0-3 of 3459 frames dropped while scrolling at 175 Hz, first paint 17-20 ms against 55-113 for every tile up front and 141-272 for today's shrink, at most 100 MiB of texture; without the overlap the seam differs by 5 levels | T-114, T-115, D-156 | S21 (spikes/strip_tiles, journal 0164); the variant is the spike's; T-115's done-when is the owner's |
| D-179 | 2026-10-16 | AMENDED 2026-10-17 by D-187 (the CPU bar: 1.5x or +2 points of a core). MEASURED 2026-10-16 (T-117, journal 0170): the 5 % bar missed (idle VRAM +16.5 % on 12 MP photos, the same every run; next picture +11 % by the median, within the run spread; open 20-24 % sooner), so the fallback applies: glow is the default of a build with the `video` feature, vulkan of one without; glow keeps wgpu's 8192 texture limit. RULED 2026-10-16 (the owner, H-74 passed, journal 0169): glow, the default for every user once T-117's headless check shows pictures no slower on it than on wgpu (start, open, next, zoom, VRAM within 5 %); wgpu stays as `renderer = "vulkan"` and for `--no-gpu`; if pictures are slower, glow only in builds with the `video` feature. S22's verdict (T-104): libmpv 0.41 plays inside blik's window on VA-API with mpv's own smoothness. glow bridge (eframe on OpenGL) PASS on every measured bar; dmabuf (wgpu kept, EGL on the window's wl_display, dmabuf into wgpu's Vulkan device, glFinish sync) FAIL by small margins (CPU 1.56-1.82x mpv's on 4 of 8 clips, +0.9-1.4 points of a core; one keyframe seek 1.42x); sw FAIL. A/V sync was not measured (the probe read 0.0 for every player). libmpv renders like vo=gpu, not the owner's gpu-next (HDR much darker). Per D-164 the PASS supersedes D-142 for the direction (blik plays videos); which bridge, and whether gpu-next's look is needed first, is the owner's ruling: proposed dmabuf with an EGL-fence sync in the app task (keeps wgpu, D-110), the glow bridge as the measured fallback | T-104, D-164, D-142, D-110 | S22 (spikes/libmpv_embed, journal 0167); the ruling open (TODO_human Decide) |
| D-180 | 2026-10-16 | AMENDED 2026-10-16 by D-184 (the end moves on by itself) and D-185 (`<` `>` on pictures, Left held at the start); 2026-11-07 by D-245 (the hint and `?`). Videos in blik (T-116) take libmpv's own input system and OSD: `input-default-bindings=yes`, `osc=yes`, keys and the mouse handed to mpv by name (`keypress` / `keydown` / `keyup` / `mouse`), so mpv's defaults and input.conf apply at once on a video (arrows seek, Space / p / right click pause, m mute, 9 / 0 volume, , / . frame step, [ ] speed, l A-B loop, wheel volume). blik keeps its file actions on a video: `<` `>` next / previous file, Delete / Shift+Delete, u / U, Enter grid, t tree, Tab, the digits only while the cull is armed, F10 / F11, ?, q quit; `[keys.video]` in config.toml edits that set. m mutes and Ctrl+M marks on a video (config can swap them). A video plays with sound when riffling lands on it; volume and mute carry over in the session. keep-open: Right at the end goes to the next file. The first video of a session shows a one-line hint. mpv config: blik's own `~/.config/blik/mpv/` (config=yes, config-dir; empty by default, mpv's defaults); NEW `--mpv-config=DIR --mpv-profile=NAME` for the media library organizer (its uosc + thumbfast [player] profile). Not blik-drawn: blik's own bar stays the slideshow's | DESIGN 21, D-154, D-164 | the owner, 2026-10-16 (journal 0169: "Yes, mpv keys at once"; "m mutes by default Ctrl+m in videos marks, editable in config for opposite"; "Plays with sound"; "[the media library organizer] passes mpv dir + profile"; "blik's own mpv dir") |
| D-181 | 2026-10-16 | The pitch is "a fast culling viewer for pictures and videos": a folder of mixed media just works. Amends D-169. The critique "minimal but huge" is answered by the build features (D-087, D-128): a build or PKGBUILD without `video` / `heif` / `wasm` stays small | D-169, D-087, D-128 | the owner, 2026-10-16 ("it's also video so it's media!"; "With PKGBUILDs user who wants absolute minimum can still do it") |
| D-182 | 2026-10-16 | AMENDED 2026-11-03 by D-214 (loaded at the first video, not linked). libmpv comes from the system `mpv` package (libmpv.so.2, the PKGBUILD's depends), linked by blik's own minimal FFI as libwebp's, behind a cargo feature `video` (default on, off in `--no-default-features`). Clip cutting (T-118) and the other video file tools (T-121, T-122) run the `ffmpeg` program (installed with mpv) as an argv vector, never a shell, writing beside the file and never over one (D-019) | T-116, T-118, D-019 | the owner, 2026-10-16 ("Fast copy + exact on Shift") |
| D-183 | 2026-10-16 | The next bench_kit run comes after the glow release (D-179 changes every picture number) and adds: true cold start (binary, libraries and shader cache not in memory), peak memory (VmHWM) and CPU seconds per open and next, a held-key riffle (200 pictures: pictures a second, late frames, memory growth), and videos against mpv, celluloid, haruna and vlc (first frame, seek, CPU, dropped frames, A/V sync). README shows the key numbers, the reports the rest | T-123, T-069 | the owner, 2026-10-16 ("The more types of benchmarks and more numbers we have to show at public release the better") |
| D-184 | 2026-10-16 | AMENDED 2026-11-07 by D-244 (the last item's end quits, as mpv's). The end of a video goes to the next file by itself: `[video] at_end = "next"` (default); `"stay"` keeps 0.6.43's way (the last frame holds, Right moves on). Pictures and animated GIF / WebP never move on by themselves (the slideshow stays the way to riffle them). Amends D-180's "Right at the end" | T-124, D-180 | the owner, H-75 2026-10-16 ("when video ends you want automatically go to next picture not having to confirm it") |
| D-185 | 2026-10-16 | `<` and `>` are previous / next on pictures too (`[keys.viewer]`), so holding `>` riffles a mixed folder as holding Right does; on a video Left held for a whole second while the video is at its start (time-pos under 0.5 s) goes to the previous file, the mirror of Right reaching the end; a short Left there stays mpv's seek | T-124, D-180 | the owner, H-75 2026-10-16 ("> in videos works not in images, it's confusing"; "if holding right key works the left key should also") |
| D-186 | 2026-10-16 | A video's grid cell shows the keyframe nearest 10 % of its duration, rendered by a libmpv core in software (one per grid worker: no GPU, no sound, no config), stored in the disk thumbnail cache like a picture's, with a play mark on the cell; the grid never reads a video's bytes itself. A quick keyframe slideshow in thumbnails is spike S23 later (T-125) | T-124, T-119, T-125, D-182 | the owner, 2026-10-16 (H-75: "in grid the previews for the video are X"; chose the 10 % keyframe and libmpv over S17's libav helper) |
| D-187 | 2026-10-17 | A video's CPU bar against mpv `--vo=gpu` on the same clip: within 1.5x of mpv's OR at most 2 points of one core above it (medians of three alternating 12 s pairs in `just video-test`). blik's own frame costs about 1.6 points over mpv's, so a low baseline (AV1 4K: mpv 2.8 %, blik 4.4-4.6 % = 1.56-1.62x, 0.6.43 the same at 1.39-1.54x) failed on the ratio alone while a real regression (10 % against 4 %) still fails. Cutting that cost is T-126, judged on bench_kit's numbers (T-123) | T-124, T-126, T-123, D-179 | the owner, 2026-10-17 ("1.5x or +2 points ... + fixes on blik on further improvements per bench_kit") |
| D-188 | 2026-10-17 | (video part without `load` since D-199) Owner tests hold only what needs the owner: an hNN.sh is the version check and the GUI steps. The headless suites (chrome, dialog, video) are `just installed-test` (scripts/installed-test.sh, once per binary version), run by the agent on the release build before `just dist` and on the installed package after the owner's install. Amends D-096 (its headless part, scripts/owner-headless.sh, folded in) | D-096, T-124 | the owner, H-76 2026-10-17 ("I don't want to wait 300s when I have to verify the funcionalit we are implementing") |
| D-189 | 2026-10-17 | AMENDED 2026-10-24 (T-131, the owner: batch 2 takes tayang's four asks): batch 2 also carries media-server variants, re-muxes of CC0 clips that stay CC0: chapters, a second audio track (an AAC stereo re-encode), a text subtitle track whose text the session writes (CC0) and a bitmap one as dvdsub (VobSub in MKV; ffmpeg writes no PGS). PQ / HDR10 and Dolby Vision come only from a CC0 source; when none exists, the search (query, date) is recorded as the finding. The bench's videos (T-127) are CC0 1.0 only, from Wikimedia Commons: the license read per file from the Commons API (`LicenseShortName`), each pinned in a tracked `bench/images/SOURCES-videos.toml` (URL, page, author, sha1; sha256 once fetched) and fetched by `bench/fetch.py --manifest` (D-114's hosts, its pause). They are cut to 20 s and re-encoded locally (ffmpeg: libx264, libx265 10-bit, libsvtav1; the source stream copied) into `public-videos-N` sets whose SET.toml carries every file's sha256, so a copy on a fleet box can be checked. Pexels and Pixabay are out (their own licenses, not CC0). Batch 1: 3 x 4K + 3 x Full HD sources; batch 2 adds more after batch 1's run. Extends D-114 and D-153 to videos | T-127, T-123, T-126, D-114, D-153 | the owner, 2026-10-17 ("fetch some CC0 videos few fullhd, 4ks, batch 1, then bench, then batch 2 more videos, then bench more") |
| D-190 | 2026-10-17 | AMENDED 2026-10-17 (journal 0176): yoga3050 refuses the 4K clips - an i915 GPU hang crashes mpv itself (rc 134 at 18 s on 4K HLG); the owner: a recorded refusal, "it's ancient cpu, good test"; it runs `--clips 'vhd-*'` and `--judge` prints its 4K as REFUSED (the script's `REFUSED` table). The fleet's video bench (T-130) is blik's script, `bench/video-bench.py`; bench_kit runs it as queue steps on z20, testpc and yoga3050, never desktop (bench_kit:D-001, D-069). Contender mpv only (`--vo=gpu --gpu-api=opengl`, the same libmpv on blik's own graphics API: left alone, mpv took Vulkan and decoded through `vulkan` while blik's libmpv used vaapi, journal 0174). Two conditions, both set by sway on the mapped window's pid: fullscreen and a 1280x720 floating window. Audio muted but decoded (`mute=yes`) and hwdec=auto-safe, both from one scratch mpv.conf read by both players. 5 alternating blik / mpv pairs per clip x condition; all 24 clips of public-videos-1 on every box. First frame over the socket (launch to time-pos > 0), no screen probe. Judged against mpv on the same box: dropped + delayed frames at most mpv's + 1 % of the frames, CPU within D-187's bar (1.5x or 2 points of a core); a clip both drop on reads "both drop", not a blik failure. Grid frames once per box, blik alone | T-130, T-127, T-126, D-187, D-189 | bench_kit's handoff 2026-10-17 01:55 (the owner: blik writes the measurement, the kit runs it); the owner's answers 2026-10-17 (mpv only; both window sizes; muted, decoded; auto only; 5 pairs; all clips on yoga3050; first frame over the socket; against mpv on the same box; 1280x720) |
| D-191 | 2026-10-17 | A slideshow walks a strip (the media library organizer's handoff 2026-10-17, the owner: "90% is too much lower it to 75%"): each interval scrolls a strip 75 % of the window down from where it stands (`view::strip_slide_step`); PgDn keeps D-177's step. At the bottom the next interval moves on, so the bottom gets a whole interval like each screen above it. A picture still decoding holds the slideshow (a strip's height is known only then), and a strip's interval starts again when it opens. The hover pause (`slideshow_hover_pause`) holds the walk as it holds the timer; the collage has no strip view (`strip_limit` is None there), so it moves on as before. No flash of the old strip: blik draws a texture only for the current picture's decoded entry, uploaded in the same frame as the move, so the old strip is never drawn under the reset view (the organizer's flash came from resetting before the next picture was ready, the organizer's D-145). | T-085, D-177, D-138, journal 0175 | The organizer's handoff 2026-10-17 (the owner in the organizer's H-56) |
| D-192 | 2026-10-17 | libmpv's playlist inside blik holds blik's previous and next items around the video (T-129): uosc's prev / next / items act on a playlist, and with one file they fell back to loading the file's directory neighbour into the core behind blik's list (video-test's uosc part on 0.6.45: blik on the clip, the core on the photo). The neighbours join once the file plays (added before, the core sometimes played index 0); when the core's position moves, blik runs Next / Prev and its next load replaces the playlist. `keep-open=always` keeps the end on the last frame with items after it, so D-184's end rule still decides. | T-129, D-180, D-184, journal 0175 | the owner's T-129 (the media library organizer's uosc bar in blik) |
| D-193 | 2026-10-24 | The pre-commit hook runs auditer's fast pass after docs-check (standard 2.16.0, rule 17): secrets, shell scripts and the Cargo.lock packages, checked online against their registries and the malicious lists, from the auditer checkout `git config standard.auditer` names (../auditer). A network call on every commit, made by the owner's tooling, never by blik's code. Exit 1 blocks the commit: fix it, or accept the hit after a look with `own fast accept ... --reason`; exit 2 (could not run, e.g. offline) is reported, never bypassed with `--no-verify`. The owner installs it (H-81: `just hook` chmods) | H-81, D-171 | the owner, 2026-10-24 ("New hook with fast pass", the standard 2.16.5 upgrade, journal 0177) |
| D-194 | 2026-10-24 | Backfill (standard rule 20): `raw-window-handle` =0.6.2, optional behind the `video` feature since T-116 (d65ce1a, 2026-10-16). It reads the Wayland display handle eframe's window already exposes, so libmpv's render context gets `wl_display` (main.rs `video_setup`). Already in Cargo.lock through eframe / winit / wgpu: no new code downloaded; pinned to the version they use | T-116, D-164 | the standard 2.16.5 upgrade's dependency check (journal 0177): the one manifest change since adoption without a row |
| D-195 | 2026-10-24 | SUPERSEDED 2026-11-20 by T-132: mpv 0.42 carries 8e88661, the pick is gone and libmpv's `auto` stays; the quiet part keeps checking that no libcuda line reaches stderr. Was: The video core sets libmpv's `gpu-hwdec-interop` itself: `vaapi` where `libcuda.so.1` cannot be opened (blik tries it with dlopen, as ffnvcodec does), `auto` (all interops) where it can. Why: for libmpv, `auto` loads every interop at start, and mpv 0.41's CUDA one prints ffnvcodec's "Cannot load libcuda.so.1" straight to stderr on a box without NVIDIA's driver, past `terminal=no` (mpv 0.41.0's `hwdec_cuda.h` defines no `FFNV_LOG_FUNC`, so ffnvcodec-headers 13.1 falls back to `fprintf(stderr)`); mpv 8e88661 (2026-07-05, after 0.41) routes it through mpv's log. Such a box decodes through vaapi anyway (hwdec-current vaapi before and after); blik draws through OpenGL, so the Vulkan interop is of no use to it, and drmprime (ARM boards) is lost there. mpv calls the option a debugging one whose semantics may change; `just video-test` (part `quiet`) checks the line stays away, and an mpv.conf in blik's mpv folder overrides the pick. Dropped by T-132 once Arch's mpv carries 8e88661 | T-132, D-164, D-179, D-180 | the owner, 2026-10-24 (bug.md: "we don't care about cuda, this is amdgpu, not nvidia"; "Root cause, then fix"); journal 0178 |
| D-196 | 2026-10-24 | TASKS gets a Plugins section: the plugin line of D-160 / D-163 (T-090 .. T-096, T-098 .. T-103) leaves "Next, in order", which keeps the open non-plugin rows in their recorded order (the video tools T-118 .. T-122 and T-125, T-123, T-127 batch 2 with T-131, T-126, the comics line, T-089 alongside; T-113's slot unruled). The "Before 1.0" rows wait: the Next rows go first. Amends D-158, D-166 (order only, no row dropped) | TASKS | the owner, 2026-10-24 ("can you make a section for just the plugins tasks? All before v1.0 are related to public_release_standard that can wait, I am interested about the 'Next in order' that aren't plugins") |
| D-197 | 2026-10-24 | The video file tools sit behind alt+x on a video: a chooser of c / C (cut A-B fast / exact), w / g (A-B as animated WebP / GIF, 15 fps, long side at most 640 px), r (rotation flag 90 right), R (90 left), m (MKV <-> MP4, video and audio only), a (a copy without audio), s (a contact sheet of 16 frames); outputs beside the video under fixed names, a taken name refuses (D-019), u trashes the made file (D-145). GUI only, except `blik sheet VIDEO`: T-121's CLI half is cut. The sheet's frames come from libmpv's software render (the grid's colours), the rest from ffmpeg (D-182); the fast cut starts on the keyframe ffprobe (ffmpeg's package) finds at or before A, since ffmpeg's own seek lands a keyframe interval early on B-frame video (journal 0179). Amended 2026-10-24 (H-82, T-134): a turned copy is named by the turn pressed, `-rot-right` / `-rot-left`, not the new flag's absolute angle; the chooser puts each key beside its own word | 22 | the owner, 2026-10-24 (picked the video file tools; approved the plan with these keys and done-when) |
| D-198 | 2026-10-24 | The grid's and the sheet's libmpv core (software render) runs with `video-rotate=no` and turns each frame by the file's own flag (`current-tracks/video/demux-rotation`, 90 / 180 / 270 clockwise as EXIF orientations 6 / 3 / 8); alt+x `r` reads the same flag. libmpv 0.41's software renderer asserts in `mp_image_crop` on a 90 / 270 flag and aborts the process | 21, 22 | the session, 2026-10-24 (the installed 0.6.47's grid aborted on a 90-degree clip; video-test part `rotated`) |
| D-199 | 2026-10-24 | A shorter video test, the package's features kept: every build and `just test` keep `video` (it adds no crate; glow is the default renderer only with it, so a build without it would test wgpu while the package ships glow). `just video-test` runs for changes to video code; its `load` part (D-179's and D-187's bars: 4K60 / 1080p60 dropped frames and CPU against mpv, 18 runs of 12 s) runs only by name (`PARTS=load`), when how a video plays changes, and is left out of `just installed-test` (amends D-188); bench_kit's fleet runs (T-123, T-127) still measure playback. video-test prints each part's seconds | D-188, D-179, 21 | the owner, 2026-10-24 ("8 minutes for video test, that's rough"; picked cutting the suite over a build without `video`, T-135) |
| D-200 | 2026-10-24 | A running video tool shows how far it is: the share done (ffmpeg's `-progress` output time over the whole it writes; for WebP and GIF frames into the encoder and frames read, `-stats_enc_pre`, since both encoders hold frames to the end; the sheet's frames) as a padded percent on the status line and a 3 px accent bar along the bottom of the status plate, only while the plate shows that tool's line; no other window or overlay. WebP's `compression_level` is 4 (ffmpeg's default), not 6: 6 took 55.5 s against 2.4 s for 18 s of a 1080p60 clip, for a file 3 % smaller | 22 | the owner, 2026-10-24 (H-82: "gif and webp take a long time, they could use a progress bar of some kind"; the plan's approval, T-133) |
| D-201 | 2026-10-25 | Spike S23 PASS: a libmpv core in software (blik's grid path, D-186) gathers a video's keyframes fast enough for a slideshow in its grid cell: 6 of the worst S22 clip (4K HDR10 HEVC) in 779 ms with the grid core's options, 427 ms with thumbfast's (`vd-lavc-skiploopfilter=all`, `vd-lavc-fast`, `demuxer-readahead-secs=0`, `demuxer-max-bytes=128KiB`, `sws-scaler=fast-bilinear`) on `vd-lavc-threads=2`, load included; 8 of 8 distinct on every clip. A core that gathers keyframes takes those options and 2 threads (peak 314 MB against 864 with libmpv's default threads). The slideshow itself (when it runs, how many frames, how often) waits on the owner's ruling | 21 | spike S23 (spikes/keyframe_slideshow/RESULTS.md, journal 0182), T-125; the owner's pick, 2026-10-25 |
| D-202 | 2026-10-25 | blik sets its own ceiling on one picture's decoded pixels, `[perf] decode_max_mb` (default 2048 MiB, 256 .. 65536): checked from the header before any decoder allocates, and the image crate's `max_alloc` set to it, in place of the image crate's 512 MiB default, which refused a valid 216 MP PNG. Over it the error names the size, the need, the limit and the key. JPEG XL is not covered yet. A default sized to the machine's RAM is T-141; less memory for huge pictures is T-142 | 19.1 | the owner's PNG (2026-10-25: "decodeError: Memory limit exceeded. Should it happen?") and ruling ("Own camp, 2 GB, configurable"); T-140, journal 0183 |
| D-203 | 2026-10-25 | The first config write (the first-run question's answer and `blik init`) sizes `[perf] decode_max_mb` to the machine: a quarter of the RAM, the RAM counted in whole GiB rounded up (the kernel reports a little less than the installed size: 8 GB -> 2048, 32 GB -> 8192), within 256 .. 65536, written as an active line with a comment naming the RAM; the rest of `[perf]` stays commented. The RAM comes from `/proc/meminfo`'s MemTotal, read-only, once, at that write; an unreadable value leaves the template's 2048. A config already written is never touched | 19.1 | the owner, 2026-10-25 ("detect RAM size on first run and set the decode_max_mb automatically per PC"; "T-141 now"); T-141, journal 0184 |
| D-204 | 2026-10-25 | The grid's libmpv cores (D-186, one per grid worker) decode with 2 threads (`vd-lavc-threads=2`) instead of libmpv's one per core: on the 8 S22 clips headless the grid's peak RSS fell 2520 -> 1040 MB and a video's frame came sooner (median 110 -> 79 ms, max 246 -> 152). thumbfast's other options (no loop filter, fast decode, no readahead, fast-bilinear scaling) gave another 3 % memory and 5 % time, and stay out: skipping the loop filter can make real low-bitrate H.264 blocky, and the synthetic clips cannot show it | 21 | T-138 (S23, journal 0182), journal 0185 |
| D-205 | 2026-10-25 | T-142's build: A' first (T-143): the image crate's decoder reads an RGB picture into an RGBA-sized buffer and one back-to-front pass widens it, so a picture's peak is its RGBA size (the number D-202's ceiling counts) for every format the image crate decodes; proved by a memory-cap matrix (`systemd-run --user --scope -p MemoryMax=`, today's build against A'). B (rows streamed to the shown size, S24) is parked as T-144 until a folder of huge PNGs or a machine that refuses one shows the need; C (a raw temporary file for 1:1 past the ceiling, vipsdisp's way) is not taken | 19.1 | the owner, 2026-10-25 ("A' + memory-cap test", after asking why A+B had been recommended first: it rested on the grid's worst case and missed the in-place form); S24, journal 0186 |
| D-206 | 2026-10-29 | JPEG XL decodes through jpegxl-rs's session API (T-149): blik's ceiling is checked at the header's basic info, before any pixel buffer, and libjxl writes straight into the buffer blik keeps (`decode_with` copied it once more, `data.to_vec()`). The session takes the sample type as jpegxl-sys's `JxlDataType`, which jpegxl-rs does not re-export, so blik-core names `jpegxl-sys` directly under the `jxl` feature, pinned to the version jpegxl-rs pins (=0.13.0): no new crate in the tree, as moxcms (D-105). Not taken: the session's "type of the picture" default, which hands 16-bit pictures over as 16-bit samples and needs a converted copy | 19.1 | T-149's done-when (the plan of 2026-10-26, approved); journal 0193 |
| D-207 | 2026-10-29 | SUPERSEDED 2026-11-03 by D-213 (T-148 in Next). T-148 (HEIF / AVIF grid pictures tile by tile) is not built before the public release: S25 FAILed its 1.10x peak bar (1.37x on 4 workers, today 2.24x), the gain counts only for huge grid HEIFs, and the build adds blik's own unsafe FFI to libheif's tile API and a libheif >= 1.19 floor. The row waits until after the public release, for a user who hits the limit: the one row that departs from D-151 (no task waits for after 1.0) | 19.1 | owner 2026-10-29: "T-148 do a, but plan b as TASK that will be done probably after public release when some user hits this limitation"; S25, journal 0191 |
| D-208 | 2026-10-29 | The video list takes the older containers mpv's desktop file claims and FFmpeg reads: RealMedia (`rm`, `rmvb`), `asf`, `divx`, `dv`, `mxf`, `ogm`, plus DVD's `vob`; each one checked by a generated clip (grid frame, playback, tools; `PARTS=containers just video-test`). The copying tools (fast cut, rotate, remux, drop audio) refuse RealMedia with a line: ffmpeg's copy of RealVideo 4 / Cook into RealMedia exits 0 with a file nothing plays, and MKV / MP4 refuse those streams; the exact cut, WebP, GIF and sheet decode it. A turned copy keeps its container only where ffmpeg writes the turn flag (mp4, m4v, mov, mkv, webm, 3gp); any other turned copy is an MKV (an avi, wmv, flv, mpg, ts or ogv one came out unturned with no word since 0.6.48), with `-fflags +genpts` for MPEG program streams. A copy into `.divx` / `.ogm` names its muxer (`-f avi` / `-f ogg`): ffmpeg cannot pick it from those extensions | 22 | owner 2026-10-29 (two .rmvb files blik did not open); journal 0195 |
| D-209 | 2026-10-29 | A JPEG of 100 MP and up (stored pixels) at EXIF orientation 5-8 decodes in 4 strips of whole 32-row bands, each a cropped libjpeg-turbo decode turned straight into the final buffer (T-154): one picture plus a quarter at the peak instead of two, at about 1.6x the time; under 100 MP, a progressive or lossless JPEG, or any strip error keeps the whole decode and turn. The cropped decode (`tj3SetCroppingRegion`) is not wrapped by the turbojpeg crate, so blik-core names `turbojpeg-sys` directly under the `turbo` feature, pinned to the version turbojpeg uses (=1.2.0, pkg-config, no cmake build): no new crate in the tree, as jpegxl-sys (D-206) | 19.1 | owner 2026-10-29 ("T-154 do c"); S26, journal 0192; journal 0196 |
| D-210 | 2026-11-02 | The media library organizer's asks of 2026-11-02 (its journal 0304), in this order: (1) an mpv EDL plays as one video (T-157), released alone (0.6.53); (2) the collage's on-screen playlist indexes as an observable property (T-158) and a list opened as compare pairs (T-159), released together (0.6.54); (3) spike S27, several libmpv players in one window (T-160), and the tiles (T-161) only on its PASS. Tile sound: `[video] tile_sound = "focused"` (the default: only the tile with the keyboard plays its sound) or `"all"` (every tile, mixed; the organizer's setting). The keys that move the focus between tiles or close one, and what a click and a double click on a tile do, are ruled in the tiles' DESIGN section (Tab is the tree hop today). Amends D-136's "Not now": the organizer driving compare is T-159. Each task's done-when is agreed before its code | 17, T-157 .. T-161 | owner 2026-11-02 (chat answers: "Small asks, then tiles spike"; "For [the media library organizer] All tiles, mixed, config to have only one the focused tile playing and that is a default"; "EDL first, release; then the other two, release") |
| D-211 | 2026-11-02 | T-157 and T-158 ship together as 0.6.53 (amends D-210's "EDL alone"; T-159 follows as 0.6.54). T-157 takes mpv EDL files (`.edl`) only, not `edl://`; blik reads the file first and refuses one without the `# mpv EDL v0` line or with `://` anywhere in it (libmpv would open a URL or nested protocol itself, a network path D-134 never covered), on the plate, in the grid and as a libmpv neighbour; the file tools and `blik sheet` refuse an EDL. T-158's property is `blik-collage` (the media library organizer's suggested name): the playlist indexes the collage draws, in placement order, `[]` without a collage page | 15, 16, 21, T-157, T-158 | owner 2026-11-02 ("'.edl' files only, 'edl://' perhaps later if needed"; "Both in 0.6.53"; plan approved) |
| D-212 | 2026-11-03 | crates.io eframe 0.36.2 (2026-09-08) carries egui PR #8398, the Wayland busy-loop fix blik vendored: its `src/native/run.rs` equals vendor/eframe's but for the start stamps and std -> core paths. D-111's "not in 0.36.2, so egui 0.37" was wrong (the Rust GUI study found it 2026-10-12, its compare `c665f9be9d`, in a handoff to music_player); O-7 has been unblocked since 2026-09-08. T-017 moves blik to `eframe = "=0.36.2"` and deletes vendor/eframe; the vendor's inner start stamps go with it (wgpu only; the package's glow renderer, D-179, had only `t_event_loop`), blik keeps its own. Order: T-017, then T-016, then T-055 (the owner's ask). Both KBs get the fact through journal 0200's feedback sections, never a handoff file in a KB | 11 (O-7), T-017, T-016 | owner 2026-11-02 (plan approved), 2026-11-03 ("other projects are waiting for the fix as well") |
| D-213 | 2026-11-03 | T-148 (HEIF / AVIF grid pictures tile by tile) moves into Next: no task waits past the public release, so D-151 holds for every row again and D-207's "after the public release" is SUPERSEDED. Its slot: after T-156, UNVERIFIED (the owner ruled Next, not the place). TASKS's "Next, in order" is split into categories (Startup and toolkit, Pictures, Videos, Bench, Viewer and files, Comics and strips, Research) under one queue line; Plugins and "Before 1.0" stay; the "After the public release" section is gone | 19.1, TASKS | owner 2026-11-02 ("Comics related tasks can be it's own categories / More categories for next in order please, there is too many"), 2026-11-03 ("T-148 has to be moved to next, no task is planned after public release") |
| D-214 | 2026-11-03 | libmpv.so.2 is loaded at the first video (`dlopen` + `dlsym` of blik's 20 libmpv functions, once a process), no longer linked: a linked libmpv put its ~190 libraries (ffmpeg, gnutls, pipewire, SDL3 ...) and their constructors in front of every start, 25-30 ms before main() even for a picture (`blik --version` 31.1 -> 6.4 ms, `ldd` 209 -> 25 libraries; T-016, journal 0202). The first video pays the load instead. The `mpv` package stays a runtime dependency of the package; a box without a loadable libmpv refuses a video with "cannot load libmpv.so.2 (the mpv package): <the loader's reason>" on the plate and in the grid. Amends D-182 (how libmpv is reached) | 21, T-016 | owner 2026-11-02 (the plan: every blik-side start cost of 10 ms or more gets a cut or a reason) |
| D-215 | 2026-11-03 | A blik on `[perf] renderer = "vulkan"` (wgpu) whose Wayland window nobody shows answers no socket line until it is shown: egui-wgpu calls winit's `pre_present_notify` before each present, so winit delivers `RedrawRequested` only on the compositor's frame callback, which a hidden surface never gets; blik answers IPC in `App::logic`, inside the frame, and eframe's own invisible-window path never fires on Wayland (winit reports visible and minimized as unknown). glow (the package default, D-179) does not call it and answers. Kept as a written limit: a fix needs a patched eframe / egui-wgpu (D-212 removed the fork) or a second answering path off the window thread (a per-frame snapshot for `get_property`; commands would still wait). Revisit when a vulkan user drives blik over IPC | 15 | T-163, journal 0204: a gdb backtrace of the hidden window thread idle in winit's poller (`calloop` `Poll::poll`), not in a present (journal 0201's lead disproved); egui-wgpu 0.36.2 src/winit.rs:761 |
| D-216 | 2026-11-03 | A HEIF / AVIF grid picture (more than one tile, no `irot` / `imir` / `clap`, no tile offsets or extra dimensions, tiles covering the picture) is decoded tile by tile into blik's one RGBA buffer through blik's own FFI to libheif's tile API (`crates/blik-core/src/heif_tiles.rs`: `heif_image_handle_get_image_tiling`, `heif_image_handle_decode_image_tile`), on up to 4 workers that take one tile at a time (whole tile rows left a worker idle: 1.11x the time on a 12 MP phone grid of 6 rows), each with its own libheif context over the same bytes (one shared context decodes one tile at a time, S25); every other picture keeps libheif's whole-picture decode. libheif-rs 1.1 cannot reach the tile API, so the FFI is blik's, as `webp.rs` is for libwebp, and the package needs libheif >= 1.19 (the API's first release; Arch has 1.23.7). A tile error fails the picture loudly, never a second try on the other path. A transformed grid keeps today's path: its tiles sit in the stored, not the shown, coordinates | 19.1 | T-148, D-213, S25 (journal 0191: 1.37x, 0.81x the time), journal 0206, image_viewer_organizator:B-41: the 216 MP grid HEIF 1857 -> 1052-1054 MiB (1.28x its RGBA), shown under a 1.5 GiB cap where 0.6.53 is killed; a 12 MP phone grid HEIC 138 -> 114.5 ms (0.83x); two committed grid fixtures (one with alpha) byte-equal to the whole-picture path |
| D-217 | 2026-11-03 | A list opens as compare pairs (T-159): `blik --compare-pairs A1 B1 A2 B2 ...` on the command line, `["loadlist", PATH, "compare-pairs"]` on the socket (mpv's flags slot; real mpv refuses the word, so the media library organizer sends it to blik only). Pictures 1-2 are the first pair, the first the reference, the second the active pane; every navigation moves both panes to a whole pair, the active side (as opened, or after `x`) kept; an odd count is refused before the list changes; the pairs end, compare staying, when the panes stop being one pair of an even list; `d` / Esc leaves a plain list. `loadfile` refuses the word | 17, 15 | owner 2026-11-03 ("loadlist flag (Recommended)", asked with each option's case against); the organizer's T-526, the organizer's D-221; journal 0207 |
| D-218 | 2026-11-03 | Delete and undo look only at the two places the XDG trash spec gives a file: the home trash (`$XDG_DATA_HOME/Trash`, else `~/.local/share/Trash`) and, on the file's own mount, `.Trash/$uid` and `.Trash-$uid`. blik finds the file's mount in /proc/self/mounts as text (the longest mount point its canonical path starts with) and stats no other mount; the `trash` crate's `trash_folders()` and `list()` (which visit every mount) are no longer called. A file on a dead mount of its own still waits on that mount: a written limit | 5 (R-8) | owner 2026-11-03 ("Two places only (Recommended)"); T-162, journal 0208: `just dead-mount-test` with a FUSE mount that never answers: the crate's two calls hang, `delete()` and `restore_all` do not; blik's trash and undo and the two real-trash tests hung before, pass after |
| D-219 | 2026-11-04 | (AMENDED by D-226: a tile is an mpv with its own list; the layouts stay the collage's.) Several videos in one window (T-161) are the collage itself on a list that holds videos (`w`), not a second feature beside it: the tiles' layouts are collage layouts (D-133's functions from screen size, aspects and N to rectangles), so one list looks the same in one blik window and in the media library organizer's several. Three for videos, the organizer's names: `grid` (the default for a list of videos: equal cells, as square as the count allows; the collage's `grid`), `centre` (NEW: the list's #2 in the middle at twice a side tile's width, #1 at the left top, #3 at the right top, #4 under #1, #5 under #3, and so on; 7 videos at most), `best` (NEW: the layout whose smallest tile is biggest, T-161's earlier text, the organizer's D-224). The flag or config key that opens a list as the video collage with a layout, and a list mixing pictures and videos, are ruled in T-161's DESIGN section. S27's questions and bar unchanged; on S27's verdict the organizer hears it by handoff, with that flag or key | 16, T-160, T-161 | The organizer's handoff 2026-11-04 (the organizer's 334eb5f; its journal 0318, T-530, T-586): the owner in the organizer, 2026-11-04: "blik can do collage for videos as well", and of the layouts, "is only one of the templates for selection, there is default, e.g suqare and then the suggested one" |
| D-220 | 2026-11-05 | The filters of three plugin rows split off: T-096 (XMP rating / label), T-102 (screenshot or photo) and T-103 (dominant colours) close on their `i` overlay line and unit tests; one shared row, T-164 (M), filters or sorts the list by a plugin's result (rating, label, screenshot, colour), its keys ruled with its done-when. blik has no list filter today (its only sort is `scan::SortKey`: name, size, date) | 14.1, T-096, T-102, T-103, T-164 | owner 2026-11-05 (chat answer: "Split, one filter row (Recommended)") |
| D-221 | 2026-11-05 | Plugins gain one import, `data_get(name, len, ptr, cap) -> n`: the plugin copies a named byte block that blik hands the call (for T-093 the parsed LUT as f32s) into its own memory; n is the block's full size (more than cap: nothing copied, the plugin may ask again with room), -1 when blik gave no block of that name. The other rules stand: no files, network, clock or WASI, a fresh instance per call. Reason: `params_get` passes single numbers by name, and a 33-point .cube LUT holds 35,937 colour entries | 14.1, T-093 | owner 2026-11-05 (chat answer: "Add a data import (Recommended)") |
| D-222 | 2026-11-05 | No PQ / HDR10 or Dolby Vision clip in the bench's videos while no CC0 source exists: D-189 stays CC0 only (the owner, 2026-11-05, "Keep CC0 only" over allowing CC BY 4.0 for HDR or a PQ re-encode of an SDR clip). The search of 2026-11-05 (Commons API: `filetype:video incategory:"CC-zero" hdr` 27 hits, none tagged PQ in its header; `filetype:video "HDR10"` 5, all CC BY 4.0 / CC BY-SA; `"Dolby Vision"` 0) is in bench/images/SOURCES-videos.toml and is repeated before each video batch. | CC BY 4.0 would put an attribution duty on every published proof shot and split the sets' licence; a PQ re-encode of SDR content tests the pipeline, not HDR. Cost: tayang's PQ tone mapping has no real clip. | journal 0219 |
| D-223 | 2026-11-06 | video-bench gives VLC no seek rows (the owner, 2026-11-06, option a): VLC's rc refuses a seek while paused, and on a playing video the screen probe cannot tell a seek from the next frame. Turned down: a NEW CC0 clip with one flat colour per second, read by the probe for all five players; rc's `get_time`. | A seek clip is a new set and a second seek method beside mpv's own `seeking` event, so its numbers would not be the same measurement; `get_time` counts whole seconds, useless for a figure near 100 ms. Cost: VLC's seek time stays unknown. | journal 0224 |
| D-224 | 2026-11-06 | T-139's keyframe slideshow plays in the selected grid cell: `[grid] video_slideshow = "selected"` by default, `"hover"`, `"both"` and `"off"` the other values (the owner, 2026-11-06, over hover or both by default); its done-when as T-139's row; queued after T-126. | The keyboard cursor is how a culling view moves, and one moving cell costs one extra core. Cost: a mouse user sees nothing until a click selects a cell. | TASKS T-139 |
| D-225 | 2026-11-06 | Spike S27's bar (T-160): six 1080p clips with sound (CC0 public-videos-1: granvia-snow and supertree-night, each H.264, HEVC 10-bit and AV1, 59.94 fps), six tiles (3 x 2) in one 3440x1440 glow window, each its own libmpv core and render context, `hwdec=auto-safe`, all six with sound, against the same clips in six blik windows placed as the media library organizer places them today (floating, no border, by pid through swaymsg; the organizer's D-224), six mpv windows reported beside, not judged; headless on the rig, 30 s of play after all six started, 3 runs alternating. PASS needs all: 0 dropped frames in every tile; the spike's CPU at most 1.5x (or 2 points over) the six blik processes' sum; its VRAM (fdinfo) at most 1.5x theirs; hardware decode on every core; six live audio outputs. The draft's 2, 3 and 4 tiles and focused-only sound replaced; the baseline was six mpv windows until the owner's note the same day: six bliks already play fine in the organizer's windows, what one window adds is organising the tiles inside blik, so the spike measures one window against that. The spike is written now; its build and runs wait for the owner's word (the PC and bench_kit's fleet busy) | T-160, T-161, 16 | the owner, 2026-11-06 ("T-160 S27, 6 full hd videos, all with sound"; "Run the spikes only when I tell you, pc will be busy, bench_fleet is busy too, worthy point to benchmark later"; "[the media library organizer] handles multiple blik windows in sway quite fine already, disables the border and it plays fine, the issue is the organizing of each window in that player"; picked "Against six bliks") |
| D-226 | 2026-11-06 | The video tiles (T-161, DESIGN 25): a tile is an mpv, its own libmpv core and render context with its own list (the media library organizer's ask, its journal 0304), not a cell of blik's list; the layouts stay the collage's functions, so D-219's "the collage itself" becomes "the collage's layouts". Opened by `blik --tiles[=LAYOUT] FILES` or shift+w (the marked videos, else the folder's videos from the cursor), N = least of the videos, `[video] tiles` (6) and 9, more files dealt as the organizer deals (tile k plays k, k+N, ...). Keys in `[keys.tiles]`: Tab / shift+Tab and alt+arrows move the focus, a click focuses and goes to the tile's mpv, a double click or alt+enter fills the window, q closes the focused tile (the last quits blik, or returns to the viewer after shift+w); every other key to the focused tile's mpv. `[video] tile_sound` per D-210. Until T-169 the window socket answers for the focused tile. Split by rule 30, in this order: T-161 the tiles with `grid` (M, 0.6.58), T-169 a socket per tile, `focused` per tile, a closed tile's end, `--tile-into SOCKET` (M), T-170 the layouts `centre` and `best` with a cycle key (S); T-171 tries the collage's cells as playing tiles over one list, later (tried: S28 PASS, not built, D-248) | 25, 16, T-161, T-169 .. T-171 | the owner, 2026-11-06 (chat answers: "Each tile an mpv as you recommend and task to try out \"Cells of one list\" later."; "Tab, alt+arrows, q"; "--tiles=LAYOUT"; "Tiles, sockets, layouts") |
| D-227 | 2026-11-06 | A socket per video tile (T-169, DESIGN 25): blik serves each tile's socket itself, since mpv's own socket in a libmpv core cannot answer `focused` (mpv 0.41 `vo_libmpv.c` has no focus request) and the media library organizer gates its watch time on `focused`. The window socket takes `blik-tile-open SOCK FILE ...`; `blik --tile-into=WINDOW_SOCK [--input-ipc-server=SOCK] [FILE ...]` asks for a tile, starts the window when nothing answers there, and waits until its tile closes, so the organizer changes only its launch line. A tile's socket is one mpv: everything to its core, except `focused` (window focus and the outline), `quit` (that tile), `keybind` / `script-message` / `observe_property` (the tile's own), `loadlist` / `loadfile` (through D-211's check); a closed tile sends `shutdown`, removes its socket and ends its helper; a window started empty waits and quits at its last tile's close. Case against, accepted: one idle blik process per tile (memory measured in T-169's test), a start race of several helpers (settled by the bind refusal, tested), two ways in. New files outside the repo: the tile sockets at the paths a controller names (owner-only, `ipc::bind`) | 25, T-169 | the owner, 2026-11-06 (chat answer: "Helper + command (Recommended)") |
| D-228 | 2026-11-06 | The agent builds the package, the owner installs it: after `just dist` the agent runs `just build` (`makepkg -f -C -c` in dist/: build and check(), no -s / -i / -r, so no root while every depends / makedepends is installed; a missing one stops it and the agent hands over the `pacman -S` line), namcap on the built package, and `just installed-test` on the packaged binary (extracted from the .pkg.tar.zst into bench/scratch) before handing over; the owner runs only `sudo pacman -U` on the named package, then the hNN.sh test; after the install the agent checks /usr/bin/blik is that binary (sha256). Only the agent runs makepkg in dist/, so the 2026-09-01 clobber (two runs in one dist/) cannot recur. Amends D-032 ("owner runs makepkg (agent never)"; the owner 2026-09-01: "you only run `make dist` I run `makepkg -sircf` myself"), D-062 (namcap on the built package every release now: the agent built it) and D-188 (the suites run on the package before the install) | CLAUDE.md Git, Commands; justfile `dist`, `build` | the owner, 2026-11-06: "if you're building blik why do I have to build each time myself `cd dist && makepkg -sircf` ?", then the answer "I build, you install (Recommended)" |
| D-229 | 2026-11-06 | The tiles' layouts `centre` and `best` (T-170, DESIGN 25), the media library organizer's T-586 templates: `--tiles=centre|best` and `[video] tiles_layout` take them beside `grid`; alt+l (`[keys.tiles]`, command `tiles_layout`; mpv 0.41 binds no Alt+l) cycles grid -> centre -> best over the open tiles, the focused tile's mpv showing the name for a moment (AMENDED 2026-11-06 by T-177: the name goes on blik's status plate, D-150, only when the layout changes; the tile's 1.5 s OSD text went unseen in H-97). centre: tile 2 in the middle at twice a side tile's width, tile 1 left top, tile 3 right top, then down the sides (4 under 1, 5 under 3, ...), 8 or 9 tiles keep going down the sides (the organizer's limit of 7 is its own). best: of the grids and "one big, the rest stacked beside it", the layout whose smallest tile is biggest, ties to the most screen covered, the oldest tile in the big place. Cells sized for 16:9 as the organizer's are, each video fit inside its cell, so one list looks the same in one blik window and in the organizer's several (D-219). Pure functions in blik-core `collage`; the picture collage keeps its four layouts. A property `blik-tiles-layout` (get / set / observe; grid | centre | best) on the window's socket and on every tile's socket sets the whole window's layout, so the organizer picks a selection's template from its player code; its case against (one more blik word, a set on one tile's socket changes every tile) accepted | 25, T-170 | the owner, 2026-11-06 (chat answers: "Plus socket property (Recommended)"; "alt+l (Recommended)") |
| D-230 | 2026-11-06 | The tiles' sound as a flag (T-176, DESIGN 25), the media library organizer's ask of 2026-11-06: `--tile-sound=all|focused` (and `--tile-sound X`) on `blik --tiles` and on `blik --tile-into` sets that window's sound over `[video] tile_sound`; the helper passes it to the window it starts, and a window already running keeps its own (as with the helper's other flags); a bad value is a usage error (exit 2). blik's default stays `focused` (D-210); the organizer passes `all` for its selections (the organizer's T-687), so the owner's own config and shift+w tiles keep theirs. With `all` blik never sets a core's `mute`, so a controller's `set_property mute` holds. The socket property `blik-tiles-sound` (the organizer's second form) not taken: more code on both sockets for a setting the organizer fixes once per selection | D-210, D-226, D-227 | The organizer's handoff 2026-11-06 (the owner for the organizer's tiles, 2026-11-01: "For [the media library organizer] All tiles, mixed, config to have only one the focused tile playing and that is a default"); the owner 2026-11-06: "Flag --tile-sound (Recommended)" |
| D-231 | 2026-11-06 | (AMENDED by D-249: only a release that changes video code runs it.) The release's video suite stays on this PC: `just installed-test`'s video part runs here on every release while it takes under 5 minutes (0.6.61: 247 s); past 5 minutes the session trims the suite or asks the owner first, never hands it to bench_kit unasked. The per-feature `PARTS=` runs stay as D-199 sets them (only for video code, `load` only by name). The rig's own load check runs first (`scripts/rig-preflight.py`), so a busy box stops the release's suites in a second. 2026-11-07: 0.6.70's 301 s on a loaded box accepted; the limit stays 300 s (the owner). 2026-12-19 (H-187, T-484): 0.6.141's full suite took 318 s on testpc (budget 309); the owner picked the trim: rowclick from 30 clicks to 12 (two turns of its rotation); the line stays | D-188, D-199, D-228 | the owner 2026-11-06, after the 0.6.61 video part was refused on load after ten minutes: "keep running video tests for next releases here, as long as it takes less than 5 minutes it's fine" |
| D-232 | 2026-11-06 | Each tile its own HTTP header fields and picture duration (T-178, DESIGN 25), the media library organizer's ask of 2026-11-06 (the organizer's T-690): the helper `blik --tile-into` sends its own `--http-header-fields` and `--image-display-duration` with `blik-tile-open`, as option words before the files (`--http-header-fields=Name: value,...`, `--image-display-duration=SECS|inf`); any other option word is refused with a line. A tile's core gets its own header fields (one entry per field) and duration before its list loads; a tile whose helper passed none sends none, as before, and never falls back to the window's (the organizer mints one credential per player and revokes it at that player's end, the organizer's D-166). The window's own first tiles (`blik --tiles ... FILES`) take the window's flags. Not taken: the helper setting the properties on the tile's socket after the open (the list starts loading at the core's start, before that line arrives, so the first URL would go without the header); every tile taking the window's flags (tile 2's pictures would ride tile 1's revoked credential) | D-226, D-227, D-134 | The organizer's handoff 2026-11-06 (the owner in the organizer: "This has to work for one grid and when I select videos and images playlist as well"); the owner 2026-11-06: "Agree (Recommended)" |
| D-233 | 2026-11-06 | Comic spreads (T-180, after T-086): one page at a time by default, in books and folders alike; a two-page spread on a key, by the rule mcomix and YACReader share: a page pairs with the next only when both are portrait, a landscape page shows alone, the first page (the cover) shows alone, the last page never pairs; the pairs already seen stay when going back (YACReader); a key shifts the pairing by one page when it is wrong. Not taken: spreads by default inside archives (a phone or a portrait monitor gets two tiny pages; photos inside an archive pair too); spreads by default for folders of portrait pages as well (a culling viewer must never pair a folder of photos) | D-157, D-003 | H-91 (research T-087, RESEARCH_mcomix / RESEARCH_YACReader sec 3); the owner 2026-11-06: "One page, spread on a key (Recommended)" |
| D-234 | 2026-11-06 | Manga right-to-left (T-181, after T-086): a book reads right to left when its own ComicInfo.xml says `Manga` = `Yes` or `YesAndRightToLeft` (YACReader's rule), plus a key that flips the reading order for the session; blik stores nothing per book. Right-to-left swaps the two pages of a spread and what Left / Right mean; next and previous keep their direction. Not taken: the key's choice remembered per book in blik's state (one more state entry to keep and clean); one global switch remembered for every book (mcomix; a mixed collection flips the wrong way for half of it) | D-157, D-233 | H-91 (research T-088); the owner 2026-11-06: "ComicInfo + session key (Recommended)" |
| D-235 | 2026-11-06 | libarchive's own rar test files in the repo (T-086, DESIGN 26): the rar4 and rar5 fixtures `just test` reads (plain, solid, stored, compressed, data encrypted, header / names encrypted) are and the two encrypted 7z (data, header) copied from libarchive v3.8.10 (`libarchive/test/*.uu`, decoded) into `crates/blik-core/tests/fixtures/libarchive/` with libarchive's COPYING (BSD-2-Clause, its test files under the same terms); no rar writer is free to install (rar is closed, D-157 never unrar). Not taken: fetching them at test time (a network call in `just test`, and a moved upstream file breaks the build's check); testing rar only on the owner's own books (private data, H-9) | D-157, D-159 | the owner 2026-11-06, T-086's done-when (5): "libarchive's own rar4 / rar5 test files copied into the repo with their BSD licence (a new ledger row)"; bag's S5 used the same files (archive_tool:D-047) |
| D-236 | 2026-11-06 | How blik reads a page of a book (T-086, DESIGN 26): every read opens the archive again and reads forward to the page's entry (as zathura-cb does), so the read-ahead's workers read pages side by side with no shared state; the page list is made once at the start in one pass over the headers. Cost (bag's S5): 1 to 5 ms a page in zip, tar, rar and non-solid 7z; a solid 7z decodes every page before the one asked, about 0.4 ms a skipped page with LZMA2 and 44 ms with LZMA1 (page 100: 4.4 s), a written limit. Not taken: one reader kept reading forward, reopened only on a jump back (bag's advice; it serializes the workers and keeps an open archive per book across threads; worth it only for solid LZMA1, which no book of the owner's is, H-9); unpacking the book to disk (T-086's done-when: no page is written to disk) | D-157, D-235 | the session 2026-11-06 (T-086 design), from archive_tool S5 RESULTS.md and pwmt/zathura-cb render.c |
| D-237 | 2026-11-07 | Comic books in a folder (T-182, DESIGN 26): with `comics`, a folder list the GUI makes (the start, the tree's Enter, Open folder, recursive lists) holds each .cbz / .cbr / .cbt / .cb7 beside the pictures in natural order, shown by its first page (the grid's thumbnail, the viewer's picture, a status line naming the book and its page count); the batch CLI tools never list books. Enter on a book opens it (on a picture Enter still toggles the grid, so Enter has two meanings: the owner's choice); alt+Up (`leave_book`) returns to the book's folder with the cursor on the book. In the folder's list a book is a file: the cull keys, Delete and undo act on it (the cull lock still guards 1-9); rotate, flip, crop, shrink, convert, the video tools and copy image refuse it. Open (ctrl+o) on a book opens it as Enter does. Supersedes D-157's "the folder tree": no book shows in the tree. Not taken: books only in the tree (no cover, no culling a whole book from the grid); both list and tree (two places to keep in step, a long tree in a comics folder); a new key b to open (one more key to learn); Backspace to leave (it stops being previous); the cull keys refusing a book like a page (sorting a comics folder would need a file manager) | D-157, D-236 | the owner 2026-11-07: "Item with cover (Recommended)", "Enter opens, alt+Up back (Recommended)", "Act on the book file (Recommended)", "Split in two (Recommended)" |
| D-238 | 2026-11-07 | A comic book is marked on screen (T-183, DESIGN 26.1): a dark plate (D-150's) in the bottom-right corner of the book's cover with Phosphor's book glyph and the page count, on every book cell of the grid and on the cover in the viewer while the book is current (not in compare, collage or tiles); the 5 s line stays as it is. The icon font joins egui's fonts at the first book mark, as at the toolbar's first show (D-144); a build without `chrome-icons` writes "book" in place of the glyph; no count until the cover has been read. Not taken: the plate in the grid only with the viewer's line kept while the cursor is on the book (a line that never fades breaks D-150's rule and covers the cover's bottom-left until you move); names under the grid's cells (`[grid] names`: the owner's note suggests no names, a row per cell, and a name does not say "book"). The pick's case against, accepted: about 50x22 px of the cover's corner hidden, one more shape per cell | 26.1, T-183 | the owner, 2026-11-07 (H-102's note "It's not clear from thumbnail that it's a book, the thumbnail overview doesn't have names"; "Icon + count, both (Recommended)") |
| D-239 | 2026-11-07 | The way back from a comic book is shown (T-189, DESIGN 26.1): when a book opens, its line says "NAME: N pages - alt+Up goes back" (the key the viewer's table binds to `leave_book`, a rebind or `--keys=mpv` included; no clause when nothing is bound); the Go menu (F10) gets "Leave the comic book" with its key beside it, as every menu row shows one, greyed outside a book. Not taken: a toolbar button with the tooltip "Leave the comic book (alt+Up)" (the toolbar shows only in the toolbar and full chrome modes, and the button sits in every folder though it works only in a book); a tooltip on the book's plate (it needs the mouse over a small plate, and inside an open book the pages carry no plate, which is where alt+Up is needed); the line, the menu row and the toolbar button together (three places to keep in step for one key, plus the toolbar's case against). The pick's case against, accepted: the line fades after 5 s like every information line (D-150); the menu row stands outside a book too, greyed there (the plan of 2026-11-07, in place of a row that answers "not inside a comic book") | 26.1, T-189 | the owner, 2026-11-07 (H-103's note "missing tooltip for alt+up"; "Line + Go menu (Recommended)") |
| D-240 | 2026-11-07 | A held key waits for the picture (T-185, DESIGN 23): in the viewer, a key REPEAT of a list move is dropped while the picture under the cursor is not on screen yet; a first press always moves. Every picture a riffle shows is the cursor's, so a cull key right after the key comes up acts on the picture seen; a box whose decode is slower than the key repeat riffles at the decode's pace (z20: 54-73 ms a decode in B-57). The headless test serves its pictures from a loopback http route that answers after 150 ms, so the read-ahead's reads are slower than the key repeat in any build, the package included (no bench hook). Not taken: the newest decode that landed shown while the cursor runs on (qView's way; the picture on screen is then not the one under the cursor, so a cull key just after the key comes up can act on another picture than the one seen); a quick 1/4 or 1/8 size decode while the key is held (blurry while riffling, JPEG only, a second decode path in the read-ahead, M-sized). The pick's case against, accepted: on a slow box a held key moves slower than its repeat, so going far takes End, PageDown or the grid | 23, T-185 | the owner, 2026-11-07 (B-57's z20 riffle; "Wait for the picture (Recommended)") |
| D-241 | 2026-11-07 | Spreads' keys and limits (T-180, DESIGN 26.2): `b` (`spread_toggle`, the viewer's table) turns two-page spreads on and off for the session, in a book or a folder, off at every start, nothing stored; `shift+b` (`spread_shift`) on a pair makes its first page show alone from then on (the pairing after it moves by one page), and on a page alone by that shift pairs it again; on a page alone by D-233's rule it says why. Next and previous move by a spread; the position names both pages ("5-6/24", the info overlay's index and the window title); zoom, pan and the view's turn act on the pair as one picture. On a pair the cull keys, Delete, write-back, crop and the file tools refuse with "a spread shows two pages - b shows one"; a page alone in spread mode culls as ever. A video, a comic book in a folder's list, an animated picture and a picture past the texture limit (a tiled strip, D-178) never pair. While the partner's size is unknown the spread waits ("decoding 5-6/24 ..."), so a pair never shows as one page first. Not taken: the cull keys acting on both pages of a pair (a cull must act on the picture seen; two pictures are two decisions); `b` remembered in the config (D-233: one page by default, a culling viewer must never pair a folder of photos unasked) | D-233, D-178 | the owner 2026-11-07: T-180's done-when, "Agree both, in this plan (Recommended)" |
| D-242 | 2026-11-07 | Right to left's key (T-181, DESIGN 26.2): `alt+b` (`reading_order`, the viewer's table) flips the reading order for the session; a book opens right to left when its ComicInfo.xml's `Manga` is `Yes` or `YesAndRightToLeft` (any case), left to right for `No`, `Unknown`, a missing file or one that does not parse (a damaged ComicInfo.xml is read as missing, with a `--verbose` line). Right to left: Left moves to the next page or spread and Right to the previous, a pair's pages trade sides; next / previous everywhere else (Page Down, the socket's playlist-next, a click) keep their direction; the book's opening line adds "right to left". The order is the book's: a new list (a folder, another book) starts from its own ComicInfo.xml. Not taken: an `alt+b` that survives into the next book (D-234: a mixed collection flips the wrong way) | D-234, D-241 | the owner 2026-11-07: T-181's done-when, "Agree both, in this plan (Recommended)" |
| D-243 | 2026-11-07 | The window thread never waits on libmpv's core (T-192, DESIGN 21): blik's window thread is libmpv's render thread, and libmpv's render.h forbids any wait from it on the core ("deadlocks can happen, which are made non-fatal with timeouts": libmpv's vo waits 200 ms for a render, B-63). On that thread blik calls only `mpv_render_*` and calls that do not wait for the core: the values it reads every frame (`playlist-pos`, `eof-reached`, `pause`, `time-pos`, and each property a socket observes) come from the event thread's observed values (`mpv_observe_property`, read by `blik-mpv-events`), and keys and the pointer go through `mpv_command_async`. A socket's own requests (get_property, set_property, a command passed to libmpv) stay synchronous for their replies, a written limit: one that lands inside a seek can still wait (superseded by D-310, 2026-11-13: they run on the calls thread). Not taken: a render thread of its own with a GL context shared with eframe's (every frame crosses threads; tier 3, a spike first); `MPV_RENDER_PARAM_ADVANCED_CONTROL` (render.h: it makes the same mistake a real deadlock, not a gone one). Built 2026-11-07 (journal 0250): commands go to a `blik-mpv-calls` thread through one queue, not `mpv_command_async` (one ordered path for commands and the socket's observe registrations, no reply events to match; libmpv's header does not say `mpv_observe_property` never waits), and `loadfile`, stop and close stay synchronous with the socket's requests | D-179, D-180 | the owner 2026-11-07: T-192's done when, "Agree, build now (Recommended)" |
| D-244 | 2026-11-07 | A video's end on the last item quits blik, as mpv does (T-193, DESIGN 21): with `[video] at_end = "next"` (D-184) a Next that does not move (the list's last item) runs the quit (`request_quit`: a running cull lands first, changed targets ask to save), exit 0, as `mpv --no-config` (keep-open=no, idle=no); a seek past the end is the same end. Started with `--input-ipc-server` (a controller: the media library organizer runs mpv itself with `--idle=yes --keep-open=yes`) the last frame holds; the socket of `[ipc] server = "auto"` is not a controller; `at_end = "stay"` holds everywhere; video tiles and blik's slideshow keep their own end (D-226, `[view] slideshow_loop`). Case against, taken knowingly: a cull of a folder whose last file is a video closes blik once it ends; `blik DIR` reopens at that file (D-088). Not taken: quit only for a list of one video (mpv quits after any playlist's last file; two rules); keep holding with a line on the plate (not mpv's way). Built 2026-11-07 (journal 0251): without a controller the viewer's core plays with `keep-open-pause=no`, because a keyframe seek past the end under keep-open pauses on the last keyframe with eof-reached false and never ends; the end then comes after the last stretch plays (up to one keyframe interval), where mpv ends at once | D-184, D-226, D-088 | the owner 2026-11-07: H-106's note, "Quit, like mpv (Recommended)" |
| D-245 | 2026-11-07 | The video hint and `?` (T-128, DESIGN 21): the first video's one-line hint shows once per list (again when blik opens another list) and ends "? lists them"; `?` gains a section of mpv's keys as blik hands them over (D-180's list, after blik's own `[keys.video]` keys) anywhere in a list that holds a video, pictures included; `[video] hint = "once"` (the default) or `"help"` (no hint on screen, `?` only). Not taken: the first video of each folder (repeats while riffling folders, lists nothing for later); `?` only by default (a first-time user would not learn that mpv's keys work on a video). Built 2026-11-07 (journal 0252): the section lists mpv 0.41's defaults (shift+arrows and Home added to D-180's list) minus the keys blik takes | D-180, D-185 | the owner 2026-11-07 (H-77): "Once + ? video section in whole playlist, by default. Configurable to be only under ? key." |
| D-246 | 2026-11-07 | blik's video keys against `mpv --no-config` (T-194, journal 0253): `PARTS=parity just video-test` presses the agreed keys in both on one CC0 clip; all the same but these, each written: (1) Up past the end with a socket holds the last frame (D-244's controller), mpv quits; (2) a keyframe seek past the end without a socket plays the last stretch from the last keyframe before the end acts (D-244; not taken by the owner in H-107, 2026-11-07: "mpv ended right away"; gone since T-197, journal 0255: a seek key past the end ends at once); (3) the keys blik keeps on a video (D-180: Enter grid, Esc quit, Delete trash, u undo, t tree, c, Tab, ctrl+m, alt+x, F10, F11, ?, ctrl+o; the digits while the cull is armed), each rebindable in `[keys.video]`; (4) Left held at the start goes to the previous file (D-185). Fixed: f and mpv's double click set only libmpv's own `fullscreen` (T-196: the window follows it now). A row: `--keys=mpv` never reaches the video table (T-195; ruled D-247: it will) | D-180, D-185, D-244, D-154 | T-194's done when, agreed by the owner 2026-11-07 ("we should try to copy mpv's behaviour") |
| D-247 | 2026-11-07 | `--keys=mpv` reaches a video too (T-195): the profile also edits `[keys.video]` by D-154's rule, so on a video Esc is `fullscreen_off` (never quits), Enter is next, and Delete is unbound (mpv's DEL reaches its on-screen controls); under the profile blik's Enter-to-grid and Delete-to-trash are gone on a video, the cost the owner took. Amends D-154 (the profile edited the viewer, grid and compare tables only) and closes D-246's row (4th: "`--keys=mpv` never reaches the video table"). Done when: the edit in `Keymap::apply_profile`, a unit test in input.rs, a `PARTS=keys` check under `--keys=mpv`. Built 2026-11-07 (journal 0256; the check is its own part, `PARTS=mpvkeys`) | D-154, D-246, T-195, 15 | the owner, 2026-11-07 (chat answer to T-195: "Yes, next session") |
| D-248 | 2026-11-07 | The collage's cells over blik's one list are not built (T-171 closed): spike S28 PASSed on bar 2 (journal 0254: 0 drops, CPU 1.02x, RSS 1.01x, VRAM 1.02x the tiles', the same 59 ms switch), so the cells would cost nothing measurable, but the tiles (D-226) already cover the media library organizer's use, no other use is named, and the release's video suite sits at D-231's 300 s. Several videos in one window stay the tiles alone, each an mpv with its own list; blik's marks and cull keys do not reach a playing tile. S28 stays on file; a named use reopens it with its own row. REOPENED 2026-11-08 by the organizer's round 0342 (the owner's item 4, "blik's video can do collage like for images, all tiles play"): T-209; SUPERSEDED 2026-11-08 by D-262 (the owner's rulings, the cells built) | D-226, D-231, T-171, 25 | the owner, 2026-11-07 (chat answer to T-171: "Keep tiles alone") |
| D-249 | 2026-11-07 | The release's video suite runs only when the release changes video code: `just installed-test` takes `VIDEO=auto` (the default: the video part runs when `git diff --name-only <last tag>..HEAD` touches crates/blik/src/video.rs, video_tiles.rs, tile_into.rs, crates/blik-core/src/videotools.rs or scripts/video-test.py), `VIDEO=1` (the session forces it for main.rs's video parts or an eframe / glow / libmpv bump, D-199's list) or `VIDEO=0` (never). A skip prints `NOTE: video part skipped: ...` and the version's mark records it; chrome and dialog run on every release. The last video rows (T-197, T-195) ship first in 0.6.71 with the suite; the image side comes next. Amends D-231 (every release) | D-231, D-199, D-188, T-197, T-195 | the owner, 2026-11-07: "Let's finish them, then we focus on image side again, skipping the lenghty video tests for each release, ok?" (the plan approved) |
| D-250 | 2026-11-07 | A held arrow on a 57.7-60 Hz screen steps once per three refreshes, about 20 a second against sway's 25 (B-60: repeats every 52.0 / 50.0 ms, never two in a frame): winit 0.30.13's Wayland repeat timer is rescheduled with calloop's `ToDuration(gap)`, counted from its late service while the loop runs once a frame (the same code on winit master). Ruled "Upstream + reason" (the owner, 2026-11-07): the issue text with a one-line fix (`ToInstant(deadline + gap)`) is docs/upstream/winit-key-repeat.md, posted by the owner (H-109); blik keeps winit's repeats meanwhile: no own repeat clock (it would need a second rate setting, winit keeps sway's private) and no patched winit (D-212 just ended the vendored fork). Revisit when an eframe release carries a winit with the fix: the kit's riffle again (B-60's command). | 23, T-187, B-60, journal 0258 | the owner, 2026-11-07: "Upstream + reason (Recommended)" |
| D-251 | 2026-11-07 | T-091's done-when held four independent results; it is split. T-091 is the assess plugin's `i` overlay line (sharpness, exposure, noise) with its tests. The sort by sharpness and mark-below need every picture measured first, the folder pass T-164 builds for the other plugins' filters (D-220), so they join T-164 (M -> L, UNVERIFIED); T-101 waits on T-164. BRISQUE leaves T-091: Luminary's 36 features are not those OpenCV's LIVE SVR was trained on (its FEATURE_RANGE is GGD / AGGD fit parameters; Luminary computes mean, sigma, skew, kurtosis), so its score is not BRISQUE's; T-199 ports the real features and checks the weights' terms first | 14.1, T-091, T-164, T-199, T-101 | the owner, 2026-11-07: "Split (Recommended)"; "Later row, real port (Recommended)" |
| D-252 | 2026-11-07 | The assess plugin measures the measure contract's copy, at most 512 px on the long side, area-averaged (`plugin::shrink_area`) with the aspect kept, not Luminary's `assess_image` input (sharpness and noise on `300.min(w) x 300.min(h)`, which squeezes a 3:2 photo 1.5x across; exposure on every full pixel). The copied functions stay Luminary's, tested on identical pixels; the same file reads differently in the two tools until Luminary takes the same input. blik's handoff to Luminary reports the squeeze and the BRISQUE mismatch and proposes one shared input under one name, as blik-dhash-v1 (D-093), so Luminary's O-4 thresholds carry over. Taken 2026-11-08: Luminary's `assess_image` now measures `blik-assess-v1` (luminer:D-019; EXIF orientation applied, at most 512 px, the plain mean rounded down, `to_luma8`); its O-4 numbers come from luminer T-012 on the owner's labelled G80 / G85 sets, not yet cross-checked against blik on one file | 14.1, T-091 | the owner, 2026-11-07: "blik's 512 px, tell Luminary (Recommended)" |
| D-253 | 2026-11-07 | T-164 is split: T-164 keeps the culling group (a folder pass off the window thread with the assess plugin, its results in memory only for the session, a sort by sharpness, mark-below), T-200 (M) takes the filters by XMP rating / label, hiding screenshots and the colour sort / filter. Mark-below marks every picture less sharp than the shown one: the owner sorts by sharpness, steps to the last picture worth keeping and presses the key, so no threshold is needed before Luminary's O-4. Keys: shift+o `sort_next` (name -> sharpest first -> name), alt+m `mark_below` (beside m and shift+m), both free in the viewer and the grid and untouched by `--keys=mpv`. No disk cache (a reopen measures again; a cache like D-112's thumbnails was offered and not taken) | 14.1, T-164, T-200 | the owner, 2026-11-07: "Split, sharpness first (Recommended)"; "Below the shown picture (Recommended)"; "shift+o and alt+m (Recommended)"; "Memory only (Recommended)" |
| D-254 | 2026-11-08 | Each libmpv core of a blik process gets thumbfast names of its own: `thumbfast-socket=/tmp/thumbfast-blik<N>-` and `thumbfast-thumbnail=/tmp/thumbfast.out-blik<N>-` (N counts the process's cores; thumbfast appends the pid), set as `script-opts-append` before `mpv_initialize` and again after `apply-profile` when the profile replaced `script-opts`, never when the config or profile names either key. Reason: mpv runs one core per process and thumbfast names its helper's socket and its thumbnail file by the pid; in blik's tiles window every tile is a core of one process, so the tiles share one file, the shape of the media library organizer's SIGBUS in `overlay-add` (UNVERIFIED as the cause until T-202's proof). Not taken: the profile's scripts in one tile only (the other tiles lose every script), and leaving it to thumbfast (the crash stays in the organizer's one-window mode). Limits: blik names one third-party script; another script that keys its files by pid stays exposed; a value from `script-opts/thumbfast.conf` is overridden; a `script-opts=` in mpv.conf itself replaces blik's names before the `scripts/` scripts start; after a SIGTERM the helpers stay (T-204) | 25, T-202 | the owner, 2026-11-08: "Per-core names (Recommended)" |
| D-255 | 2026-11-08 | `--log-file=PATH` (a file the caller names, as `--input-ipc-server`): the viewer's libmpv core writes PATH with mpv's own `log-file` option, set before `mpv_initialize` (mpv truncates it, at least `-v -v`); a tile opened by `--tile-into ... --log-file=P` writes P, the path carried in `blik-tile-open`; the tiles the window opens itself (`--tiles`, shift+w) write PATH-tileN (N the tile's number); the grid's preview cores never log; blik's own lines stay on stderr; `--version`'s features line names `log-file` in a `video` build, so the media library organizer passes the flag only to a blik that has it. Not taken: one file blik writes from every core's log messages (more code on each event thread, the lines just before a crash can be lost in blik's buffer, not mpv's format); later (the organizer's next crash again without libmpv's lines). Limit: a grid crash (D-198's kind) shows no libmpv lines | 25, T-203 | the owner, 2026-11-08: "As proposed (Recommended)" |
| D-256 | 2026-11-08 | blik writes no XMP sidecar until Luminary's T-007 merges ratings into a foreign sidecar in place; when blik writes one, the rule Luminary follows since luminer:D-017 applies to it: a sidecar without `luminary:Writer="luminary"` is never overwritten (an `<image>.xmp` is darktable's own, with its edit history). Luminary writes no xmp:Label (only xmp:Rating, from `/api/cull/rate`), and reads no Lightroom `<stem>.xmp`; blik keeps reading `<image>.xmp` only (T-096). Reason: a whole-file rewrite would drop darktable's history, the owner's raw workflow | 14.1, T-096 | the owner, 2026-11-08, in a luminer session: "Guard now, merge in T-007" (luminer:D-017; Luminary's handoff of 2026-11-08) |
| D-257 | 2026-11-08 | T-164 as built (journal 0263), within D-253: the folder pass starts at the first shift+o on a list (nothing is measured when a folder opens); it runs `[perf] thumb_workers` wide (default 6), each worker with its own plugin runtime (one worker took 70 ms a photo, six 16 ms of wall time, B-66); a JPEG decodes at libjpeg-turbo's smallest scale whose long side still covers 512 px, anything else in full, then the assess plugin's area copy (D-252); landings re-sort the list at most every 500 ms and once at the end, the cursor kept on its picture by id; pictures without a number (videos, books, URL pictures, book pages, decode failures) sort last in the list's own order and are never marked; alt+m adds to the marks already set; shift+o back restores the list's order as it was at the first shift+o (pictures that arrived since at the end); a new list cancels the pass, the numbers stay for the session (D-253); without the `wasm` build or with `[plugins] assess` off shift+o says why | 14.1, T-164 | the session, inside the owner's D-253 (the keys, the rule, memory only); the width after B-66 |
| D-260 | 2026-11-08 | View tiles (T-208, DESIGN 25): a tile of the tiles window can be a whole blik view beside the mpv tiles (D-226 stays), opened by `blik --tile-into=SOCK --tile-view` (`blik-tile-open OWN --view`), the controller picking per list. One blik view (`App`) per tile, the window's config, keys and OpenGL, drawn in a child Ui at its rectangle; inside, the viewer, grid, marks, cull keys, collage, slideshow and the list's videos in blik's core; no tree, bars, title, dropped files or targets prompt; keys: a view's prompt or help first, then `[keys.tiles]` (`?` the view's), then the view's table; OWN is the view's own blik socket, `focused` per tile; `tile_sound` mutes a view's video like a core; `view-tile` in `--version`. Tier 2: S27 / S28 measured several cores and a host-walked list in one window; the refactor's risk is caught by every suite at the release. Blik views on video-only lists are a later try | 25, T-208, B-67 | the owner, 2026-11-08 ("Do: Blik views besides mpv titles. LATER we will test out blik playing video titles as well."; "do everything except video collage for [the media library organizer] now"); the organizer's round 0342 |
| D-261 | 2026-11-08 | (AMENDED 2026-11-10 by D-270: the open rows go in batches by size; the polish and the rewrite last stay. AMENDED 2026-11-11 by D-293: the rewrite is a fresh codebase, considered after the polish.) The order before a rewrite (owner 2026-11-08: "Before any rewrite would were to happen we would need to finish blik's image side, all tasks and then finish video side, then polish both"): 1. the image side's tasks, 2. all tasks, 3. the video side, 4. polish of both, 5. then a readability rewrite (T-109, ../research_readable_rust's GUIDE as its guide), if one happens, before the public release (D-127). POSTMORTEM forces no earlier rewrite: none of its 33 entries was caused by the code's shape; 15 are product bugs fixed locally and pinned by tests that drive the binary from outside, which a rewrite keeps if it keeps the `--verbose` lines the suites read (journal 0268). No code change now; a new feature goes into its own module (a recommendation). Against: main.rs grows meanwhile (7,815 -> 9,903 lines in three days, `content` +44 %), the cost the rewrite pays | Owner, journal 0268 |
| D-262 | 2026-11-08 | The video collage (T-209, DESIGN 16 "Video cells"): a collage cell holding a video plays it through a libmpv core of its own, at most 6 at once (the cursor's cell first, then the page order; the rest show the grid's still frame); sound by the window's `[video] tile_sound` (`focused` default: the cursor's cell only; `all`: blik sets no mute), the wheel over a cell to its core (mpv's `add volume`); a video loops in its cell; the collage's keys unchanged, marks on the cursor's cell, the cull keys still refused (T-072); Enter plays it full size; the slideshow waits for a video cell's one full play. Against: a third way to show several videos in one window beside the mpv tiles (D-226) and the view tiles (D-260); its own suite part on top of a video suite past D-231's limit (D-263 skips it when its files did not change) | D-248 (superseded: the cells are built), D-226, D-230, S27, S28 | the owner, 2026-11-08 ("let's do that video collage thing now?"; answers: "6", "Both, follow tile_sound is default, option to have all cells play the sound, user hovers over to each tile and scrolls wheel down to lover their volume or mute them themselves", "Loop in its cell") |
| D-263 | 2026-11-08 | The release's video suite by part (T-212): `scripts/video-test.py`'s `PART_AREAS` names each part's own files; with `SINCE=<the last tag>` (installed-test passes it) a part runs only when one of them changed, a part missing from the map always runs, `PARTS=` names parts outright, `VIDEO=all` runs every part, `DRY=1` prints the pick; installed-test prints each part's seconds, the slowest first. The suite as a whole still runs only on video changes (D-249). A change to the script alone picks no part (a part's new checks run while it is built, D-258). Against, accepted: a skipped part can miss a break that crosses parts (main.rs is in most parts' files for that reason) | D-231, D-249, D-258 | the owner, 2026-11-08 (0.6.75's suite 312 s over D-231's 300; chat answer: "Time parts, skip by area") |
| D-264 | 2026-11-08 | (AMENDED 2027-01-01 by D-543: Shift+W too is blik's on a video.) `w` on a video toggles the collage, as on a picture (T-213): `[keys.video]` binds it, so a folder of only clips opens the collage by key; `--keys=mpv` keeps it. Against: mpv's own `w` (panscan -0.1) is lost on a video, `W` (+0.1) stays mpv's; `[keys.video] w = "none"` gives it back | D-180 (mpv's keys on a video, one more key blik keeps), D-262 | the owner, 2026-11-08 (H-114): "w opens the collage on a video too, mpv's 'w' can be sacrified" |
| D-265 | 2026-11-10 | ffmpegger's CRF compare mode (filmclub_ffmpeger handoff 2026-11-09, DESIGN 27) is done now, research first, and it is tier 3: spike S29 (T-215) measures two ways of keeping clips in step before any app code, (a) one libmpv core per clip kept in step by blik's tiles, (b) one mpv core composing the clips with `xstack`; the build rows T-216 .. T-219 get their done-whens after S29. Against: it jumps D-261's order a second time in two days (the video side was to come after the image side and all tasks; the video collage, D-262, did too), so T-210 and the image side wait; the spike is about 40 minutes before anything ffmpegger can use; way (b) may lose hardware decoding and make a flash or a per-tile zoom harder. Not taken: queued per D-261 (ffmpegger's T-013 would wait weeks, the CRF picks unmeasured meanwhile); research only, decide after (one more round trip); tier 3 with the tiles only (no measured fallback if separate cores drift); tier 2 on the tiles (an unproven sync built on) | D-261, D-226, D-136 | the owner, 2026-11-10: "Now, research first (Recommended)", "Tier 3, spike both ways (Recommended)" |
| D-266 | 2026-11-10 | After S29's FAIL (journal 0272) the clip compare stays on the tiles (way (a), one libmpv core per clip): spike S29b (T-220) next session gives blik the control S29 lacked, its own loop for every core (pause at B, seek all to A, resume together once each shows A), a pause that lines the cores up with native frame steps, steps queued until shown, and the 4K HDR tile colour (software decode measured, or the cause found); pixop/video-compare is cloned into reference/ and read from its source first (its sync, its back-step, its tone-map). Against: another spike before ffmpegger gets anything; libmpv may not present a paused frame on request at all, and then S29b FAILs too; software 4K HDR decoding may cost the CPU the tiles saved. Not taken: the `xstack` stack for 1080p only (4K HDR is half the ask); ffmpegger running video-compare (two on screen, no sound, the owner's "blik could do that as well"); park (ffmpegger's CRF trial waits weeks). S29b also measures a GPU arm of the stack (`xstack_vaapi`, each clip scaled first; the owner's yes); T-220 is delayed until the owner names its turn | D-265, D-243, D-226 | the owner, 2026-11-10: "S29b on tiles, but next session, also video-compare is installed, might be worth to clone it's source and research it as well. What about xstack, worth researching?", then "Yes add the xstack test for T-220, but delay that task" |
| D-267 | 2026-11-10 | The `i` overlay's plugins run off the window thread on two lanes (blik-core `plugin_jobs`): tilt alone, the rest (shake, phone, histogram, screenshot, colours, assess) in order of speed; each lane its own wasmtime runtime (the deadline bumps the engine's epoch); each line appears when its plugin is ready; a new picture drops the old one's queued jobs and late results. Against: lines pop in one by one (tilt's about 80 ms after the picture); a fast riffle never shows tilt for the pictures it passes; two runtimes compile each plugin twice. Not taken: all lines together (the fast ones wait for tilt); the plugins also on the pictures read ahead (about 0.1 s of a core per picture read ahead while `i` is on, wasted on pictures jumped past; size M) | D-160, D-163, D-243, B-68, B-69 | the owner, 2026-11-10: "T-210 let's do that soon, yes", "Each line when ready" |
| D-268 | 2026-11-10 | A tile keeps its last shape between files (T-222, DESIGN 25): mpv reports `video-params/aspect` unavailable between two files of a list and while a video starts again; the tile's stored shape stays the last one reported until a new one comes, instead of going to 0 (the layout's 16:9 guess) and back. A tile's first file still starts at 16:9. The video collage reads the same value. An audio-only file in a list shows the last video's shape. | H-116's tile logs: four tiles swung in step between two sizes dozens of times, the tile between 4:3 and 16:9 drew dark; each file change reshaped every tile twice | T-161's 16:9 between files (implicit) |
| D-269 | 2026-11-10 | A tile's own mute holds across focus moves (T-223, DESIGN 25), the owner's ruling of 2026-11-10 after H-119 ("per-tile mute must work"): under `tile_sound = "focused"` blik follows each core's `mute` as libmpv reports it while the tile has the sound (m, uosc's button), mutes it when the focus leaves, and sets that own mute back when the focus returns, instead of "no". A mute blik set itself is not taken for the user's until libmpv has reported it (its events lag a set). The same for view tiles. `tile_sound = "all"` still sets no mute. Supersedes D-230's and DESIGN 25's "a tile's own `m` holds until the next move". | H-119's note "I muted and after clicking seekbar it unmuted"; `PARTS=mute` on 0.6.79: back on the muted tile, mute no | the owner, 2026-11-10: "it's a bug! per-tile mute must work" |
| D-270 | 2026-11-10 | AMENDED by D-273 (the video rows in one release first, the image side next). The open rows go in batches by size: this batch is the image side's ready rows (T-205, T-101, T-094); after it, the S rows first, then S and M, the L rows last, whatever their side; each batch's rulings (keys, a task's shape, its done-when) are asked at the start of its plan, not row by row mid-flight. Amends D-261's order for the open rows (image side -> all tasks -> video side); D-261's polish and the rewrite last stay. The 1.0-release rows (T-069, T-107, T-108, T-109, T-112) are not in the batches. Against: a video S row can come before an image M row, which D-261 had the other way round; a batch of small rows may leave a big one waiting longer | D-261; TASKS 2026-11-10 (32 open rows, 7 blocked or waiting) | the owner, 2026-11-10: "Image side, ready" and "Other tasks next batches, S, then S/M, L tasks last. We figure out rulings on start of the plan." |
| D-271 | 2026-11-10 | Keep the sharpest of each near-duplicate group (T-101): alt+d (viewer and grid, command `mark_dupes_keep_sharpest`) marks every picture of a near-duplicate group of the shown list except its sharpest; marks only, undoable, nothing moves until a cull. Groups: blik-dhash-v1's arithmetic on the shift+o pass's 512 px copy (one decode per picture, the same pass; a file's value may differ from `blik dupes`' full-decode hash by a few bits), joined when 4 bits or fewer apart (`dupes::DEFAULT_THRESHOLD`), transitively as `blik dupes` joins them; the sharpest by the pass's number, a tie to the first in the list. The key starts the pass when the list is not measured, as shift+o does. Against: one more alt chord; a group chained through middle pictures can join two that differ more than 4 bits; a group of equally soft pictures still keeps one | T-101, D-253, D-257, D-092 | the owner, 2026-11-10: "alt+d (Recommended)" |
| D-272 | 2026-11-10 | The rename rule (T-094): `[organize] rename_pattern` gets the tokens `{make}`, `{model}`, `{lens}` (EXIF Make, Model, LensModel; a name-safe form, empty when absent) and `{n}` (a counter over the run's files in their order), built in; `{genre}` comes from a built-in WASM metadata plugin `genre`, Luminary's `genre::classify` under D-161's grant, turned off by `[plugins] genre = false` (then the token is refused with a line). Dry run first, the apply through fileops (never overwrite, D-019), as `blik rename` today. The CLI only: a GUI rename is its own row (T-227). A rule of the user's own (a .wasm in a user plugin folder) waits for that folder. Amends D-160's C (a rename-rule plugin) to the genre plugin plus tokens. Against: no rule beyond the pattern; renaming from the GUI waits on T-227 | T-094, D-160, D-161, D-074 | the owner, 2026-11-10: "Tokens + genre plugin (Recommended)", "CLI now, GUI later (Recommended)" |
| D-273 | 2026-11-10 | The video rows now, all of them in ONE release and one test run: T-204, T-206, T-201, T-211, T-225, T-226 = 0.6.82; the image side's batch after it (T-113, T-200, T-106, T-052, T-053, T-199, T-227), then the L rows. Timed and measuring steps (bench runs, the release's video suite) run only while the owner has ffmpegger (the owner's encoder, which loads the CPU) paused: the session asks when such a step starts and says when it ends. Amends D-270's by-size order for this batch; D-270's rulings at a plan's start stay. Against: one release carries six rows, so a defect in one holds back the others, and the owner's check covers more at once | D-270, D-231, D-258 | the owner, 2026-11-10: "focus on video tasks only now, tell me when you want ffmpegger paused, the more you do in one release the better, rather than 5 releases and 5 long tests. Image side next." |
| D-274 | 2026-11-10 | A video's info (T-211): `i` shows blik's info overlay on a video as on a picture, in both key sets; `shift+i` shows mpv's stats page (stats.lua) on a video, in both key sets; `--keys=mpv`'s picture info moves from shift+i to i. The fields: name, index, dimensions, format (container + video codec), size, mtime, time / duration, fps, video bitrate, audio codec + channels, hwdec in use, colour (SDR / HDR: transfer + primaries), listed in order by `[info] video_fields` (beside `[info] fields`; default all twelve; an unknown name warns). Read from observed properties on the event thread, at most once a second (D-243). Against: mpv's `i` (a few seconds of stats) and `I` (the stats toggle) are both replaced on a video; the media library organizer's users of `--keys=mpv` lose shift+i as their picture info key | D-180, D-243, D-154 | the owner, 2026-11-10: "Proposed + colour, configurable", "why not i for blik style info and shift+I for mpv style?" |
| D-275 | 2026-11-10 | Reorder the tiles (T-225): alt+b gives the focused tile the layout's big place (best: the first cell, which is the big one when best picks it; centre: the middle; grid: the first cell); alt+shift+arrows swap the focused tile with its neighbour that way; the focus moves with the tile, and its core, socket, sound and own mute go with it. A tile's own socket takes `["blik", "tile_big"]` and the `tile_move_*` words (blik's existing `blik CMD` line; on a tile's own socket it acts on that tile). mpv 0.41 binds none of these keys. Against: alt+b in grid only moves the tile to the top left, since grid has no big cell | D-229, D-226, D-169 | the owner, 2026-11-10 ("reorder the tiles, so e.g. in best layout I choose what should be the largest one"; "Ready + tile features") |
| D-276 | 2026-11-10 | Resize the tiles and the paused fill (T-226): alt+] makes the focused tile the big one with the others stacked beside it, its share of the width stepping 1/2, 3/5, 2/3, 3/4, 4/5; alt+[ steps back, and from 1/2 returns to the layout before; alt+l returns to the layouts too. A tile's own socket takes `["blik", "tile_grow"]` / `["blik", "tile_shrink"]`. A fill (alt+enter, a double click) pauses and mutes every other tile; leaving it gives each tile its own pause and mute back (D-269); `[video] tile_fill = "play"` keeps the others playing as before. Against: the fill's change reaches the media library organizer's users too; a stacked strip of five beside a 4/5 tile is small | D-269, D-229, D-207 | the owner, 2026-11-10 ("resize the tiles, have one go larger, other goes smaller and also option to go fully fullscreen for a while (other tiles get paused and muted)"; "Pause + mute others") |
| D-277 | 2026-11-10 | ctrl+Tab / ctrl+shift+Tab cycle the tiles (next / previous) in every key set, beside Tab / shift+Tab (T-230). The media library organizer binds Tab on each tile's socket for its info panel (`keybind Tab "script-message ctl info"`), and a controller's bind wins over blik's tables, so under the organizer Tab no longer cycled the tiles; mpv 0.41 binds no ctrl+Tab and the organizer binds none. Against: two keys for one action; ctrl+Tab is a browser habit, not an mpv one | D-226, D-275 | the owner, 2026-11-10 ("tab is used in [the media library organizer] for displaying [the media library organizer]'s IPC information, so the tab switching between tile needs alternative key"; "Add ctrl+Tab") |
| D-278 | 2026-11-10 | i on a tile shows blik's info panel in the focused tile's cell, the fields of `[info] video_fields` (D-274) from that tile's core and list, and shift+i mpv's stats page on that tile, in both key sets (T-231): one key per meaning on a single video and a tile. A view tile keeps its own i. Against: an http tile has no size or date lines; one more key blik takes from a tile's mpv | D-274, D-226 | the owner, 2026-11-10 (H-122: "these are all libmpv windows, no blik with i, why?"; "blik's panel per tile") |
| D-279 | 2026-11-10 | Filter the list (T-200): ctrl+f (command `filter_next`, `[keys.viewer]` and `[keys.grid]`, both key sets) steps all -> rated (an XMP sidecar rating of 1 or more) -> labelled (any XMP label) -> no screenshots -> all. The hidden pictures leave the list and wait aside, their marks kept; every key (riffle, marks, moves, trash, the grid, the sort) acts on the shown list; when the filter steps on or ends they come back in the list's order (the sort's, when shift+o's order is on). The status plate says the state and the count, `filter: rated, 37 of 120`. Rating and label come from the sidecars, read once per list on a worker (the plate says `filter: reading sidecars ...` meanwhile); no screenshots needs shift+o's folder pass (D-253), which now runs the screenshot plugin on its decode too (T-102's rule: flat fills crossed by edges and no camera EXIF), and starts it when it has not run. A new folder starts unfiltered. Against: a picture that leaves the list leaves every key's reach, a cull op's undo puts it back at its place in the filtered list; a folder without sidecars shows an empty rated / labelled list | T-200, T-096, T-102, D-253, D-220 | the owner, 2026-11-10: "ctrl+f cycles (Recommended)" |
| D-280 | 2026-11-10 | Order by colour (T-232): shift+o steps the list's own order -> sharpest first -> by colour -> the list's own order. By colour sorts by the hue of the picture's largest dominant swatch (the colours plugin, T-103, on the same decode as the sharpness pass), red through the spectrum to violet; greys (a swatch of little chroma) follow, dark to light; pictures without a swatch come last in the list's order. The plate says `order: by colour`. Against: one swatch per picture, so a picture of two strong colours sorts by the larger only; the pass costs the colours plugin on each picture (measured in its journal entry) | T-232, T-200, T-103, D-253 | the owner, 2026-11-10: "In shift+o's cycle (Recommended)" |
| D-281 | 2026-11-10 | Rename from the GUI (T-227): F2 (command `rename_marked`, `[keys.viewer]` and `[keys.grid]`, both key sets) plans a rename of the marked pictures (else the shown one) by `[organize] rename_pattern` (D-272's tokens, `{genre}` with the genre plugin on), on a worker; the plan shows on the status plate (`rename 12 (+3 companions): P1260112.jpg -> 20261007_143205_P1260112.jpg ... Enter renames, Esc cancels`, with the skipped counts); Enter carries it out through `organize::apply` with its undo log in blik's state folder (the same log `blik undo` reads), companions along, never over an existing file (D-019); Esc or any other key drops it. The list follows the new names; u undoes it (`organize::undo` on that log, refusing a file that changed since), U renames again. The pattern stays config-only. Against: no per-picture name editing; a capture date is needed (`--mtime-fallback` has no GUI form: undated pictures are skipped and counted) | T-227, D-272, D-019, D-074 | the owner, 2026-11-10: "F2: plan, then Enter (Recommended)" |
| D-282 | 2026-11-10 | The info views (T-106): `i` on a picture steps short -> full -> off, in the viewer and in the grid (the grid's panel at its top left, for the selected picture). Short is `[info] fields` as before. Full is `[info] full_fields`: by default the short fields, then camera, lens, exposure, aperture, iso, focal, taken (EXIF), rating, label (the XMP sidecar), then the plugin lines, the histogram and the swatches; the plugin lines, the histogram and the swatches show at full only (before, at every `i`), so a short `i` asks no plugin. Unknown names in either list warn (strict config). The EXIF fields are read once per picture off the window thread. A video and the tiles keep `i` on / off with `[info] video_fields` (D-274, D-278); compare keeps its one panel, the active picture's (the option's "a panel per pane" assumed one per pane exists; compare draws one). `--verbose` prints `blik: info short|full|off`. Against: the plugins' lines need a second press; in the grid the plugins' lines wait for the viewer, which holds the decode | T-106, D-274, D-278, D-210 | the owner, 2026-11-10: "i cycles short / full (Recommended)" |
| D-283 | 2026-11-10 | The image batch in two releases: 0.6.83 = the list and view rows T-200, T-232, T-227, T-106 with the S rows T-228, T-229 and the built T-230, T-231 (one owner test); 0.6.84 = the decode and colour rows T-052 (colour management), T-053 (RAW preview, spike S7 first), T-199 (BRISQUE beside OpenCV, which the owner installs) and the T-113 spike, its rulings at its plan's start (D-270). Amends D-273's "the image side's batch after it" into two. Against: two owner tests instead of one | D-273, D-270 | the owner, 2026-11-10: "Two releases (Recommended)" |
| D-284 | 2026-11-10 | Rule B for the release's video suite (T-233): each changed main.rs line since the tag maps to the `fn` around it; a function whose text names none of the video identifiers (`video`, `tile`, `mpv`, `Video`, `collage_video`, `vframe`) selects no video part for main.rs, any other selects every part listing main.rs as before; a change outside any function by the same test on its own line. Against: a video-naming function still runs every main.rs part (no finer map); a video effect through a video-free helper goes untested | D-231, D-249, D-263 | the owner, 2026-11-10: "B (recommended)", then "Video-free functions skip (Recommended)" |
| D-285 | 2026-11-10 | Colour management in the viewer (T-052): on by default in the viewer and the grid's thumbs; an embedded profile that is not sRGB is converted to sRGB at decode through `srgb::to_srgb` (D-105): ICC in JPEG, PNG, WebP, TIFF, HEIF, AVIF and JPEG XL, and HEIF / AVIF colour tags (CICP); `[view] colour_management = true` the switch; `i` names the profile; PQ / HLG and CMYK are shown unconverted with a plate note. Against: a wide-gamut open costs about 43 ms more per 16.7 MP on its worker (S13); sRGB-tagged files skip | D-105, D-151 | the owner, 2026-11-10: "On, viewer + grid (Recommended)" |
| D-286 | 2026-11-10 | RAW files (T-053) open by their largest embedded JPEG (CR2, CR3, NEF, ARW, RW2, ORF, RAF, PEF, DNG), turned by the RAW's own orientation, the cull keys on them; a RAW with a same-named JPEG stays that JPEG's companion (the pair shows once, D-056's `companion_exts`); spike S7 picks the reader (system libraw over FFI, the rawler crate, or a walk over the TIFF structure with kamadak-exif; its D-nnn names it); the test files are one CC0 file per format from raw.pixls.us (its licence read per file, sha256 pinned in bench/images/SOURCES.toml, fetched into bench/images/public-raw, gitignored): a new download host. Against: an old camera's small preview looks soft; about 300 MB fetched once | D-024, D-151 | the owner, 2026-11-10: "Embedded JPEG, CC0 RAWs (Recommended)" |
| D-287 | 2026-11-10 | BRISQUE (T-199) is its own WASM plugin `brisque`: OpenCV contrib's quality module's features (MSCN at two scales, GGD / AGGD fits) and its LIVE SVR, the weights converted from the installed OpenCV 5.0.0-13's /usr/share/opencv5/quality/brisque_model_live.yml and brisque_range_live.yml (Apache-2.0, the LIVE database acknowledged) into a committed asset; its line in `i` among the plugin lines, on the 512 px copy assess reads; done when within 1 point of `cv2.quality.QualityBRISQUE` on 5 or more CC0 files given the same pixels; Luminary told (luminer T-014). Against: one more line in `i`; the LIVE model may misjudge modern camera noise (UNVERIFIED) | D-251, D-160 | the owner, 2026-11-10: "Own plugin, a line in i (Recommended)"; OpenCV was already installed |
| D-288 | 2026-11-10 | RAW previews (T-053) are read by blik's own walk, no new dependency (spike S7 PASS, journal 0293): TIFF IFDs (the IFD0 chain, SubIFDs, the EXIF IFD, Panasonic's JpgFromRaw tag 0x2E; ORF's and RW2's own magics), RAF's header, CR3's CMT1 box for IFD0, and a JPEG marker scan when the tables name no JPEG of 1024 px or more; lossless JPEGs (sensor data) refused by their SOF; the largest JPEG wins; the orientation from IFD0 (RAF: its JPEG's EXIF). It found the largest JPEG and the right orientation in 9 of 9 formats and 9 of 9 turned copies, 0.1-4.9 ms a file. Not taken: the system LibRaw (8 of 9: the 2025 Sony unsupported; CR3 only its 1620 px preview; a C shim for two fields), rawler 0.8.0 (5 of 9: unknown cameras, no ORF preview, a 640 px PEF; 131 crates). The fixtures' manifest is bench/images/SOURCES-raw.toml (D-286 said SOURCES.toml), 145 MB. Against: a format whose largest JPEG is no preview would show that JPEG; the scan reads the whole file when the tables name nothing big (18 MB ORF: 4.9 ms) | D-286, D-051 | S7 (spikes/raw_preview/RESULTS.md) |
| D-289 | 2026-11-11 | Rule B goes to the item level in every file the video parts list by area (main.rs, config.rs, prefetch.rs, thumbs.rs, scan.rs): each changed hunk maps to its smallest enclosing item (a match arm, a closure, a struct-literal field, a statement inside a large function), and only an item whose text names a video identifier selects the parts listing that file; DRY prints each item and its verdict. Amends D-284 (whole functions) and the whole-file rule of D-263 for those files. Why: 0.6.84's image-only changes ran 22 parts for 329 s (past D-231's 5 minutes) because `build`, `content`, `main` and config.rs's parse name video somewhere. Against: brace-matching heuristics in scripts/video-test.py; a non-video-looking line that changes state a video path reads skips its parts | D-284, D-263, D-231, T-234 | the owner, 2026-11-11: "Item level, all files (Recommended)" |
| D-290 | 2026-11-11 | No shortcuts in the headless suites: a check waits on the event it checks (blik's log line, a socket reply, a file, a pixel), polling with the old sleep as its timeout, never a fixed sleep standing in for it; a sleep stays only where the duration is what the check measures ("still playing after 5 s"), with that reason on its line; independent parts run on several rigs at once; each suite has a time budget that `just installed-test` enforces (a FAIL, not a note; the video suite 150 s, desktop 160 s until T-241 (D-300), D-231's 5 minutes the hard cap); a new part prints its own seconds and the suite's total against the budget; a promised result is checked where the owner sees it (the packaged binary, a screenshot). Skipping runs by area (D-249, D-263, D-289) stays, as a saving on top, never in place of fast parts. Why: 0.6.85's video suite took 541 s for 40 parts and 340 checks; scripts/video-test.py holds 146 `time.sleep` calls (157 s of literal sleep), the other suites 88. Against: a suite on several rigs shares the GPU and CPU, so every timing bar is measured again under that load | D-231, D-249, D-263, D-289, T-235 .. T-239 | the owner, 2026-11-11: "do job properly, NEVER SHORTCUTS", "NO SHORTCUTS ANYWHERE!" |
| D-291 | 2026-11-11 | After S29b (journal 0299, FAIL on drops alone) the clip compare goes on in two halves: T-216 (screens of labelled clips, next / previous screen) is built now on DESIGN 25's tiles, which do not depend on the drops; spike S29c (T-240) chases the 1-2 drops a core at a resume (a staggered resume, or each core decoding ahead while paused) until 0 at 4 and 6 x 4K, before T-217 (the one transport) is built on S29b's barrier. Against: T-216 alone shows clips that cannot yet be stepped through in lockstep; S29c may not reach 0 drops, and then the owner rules again | D-265, D-266, T-216, T-217, T-240 | the owner, 2026-11-11 (H-126 answer 1: "C") |
| D-292 | 2026-11-11 | HDR clips in the clip compare decode in software (`hwdec=no`), SDR clips keep the hardware decoder: S29b found two vaapi cores showing one 4K HDR source up to 47 levels apart in a byte (0.28 on average), byte-identical on `hwdec=no`; 1080p SDR differs by at most 1 level on vaapi. Goes into T-217's done-when (every tile renders HDR the same way). Against: 6 tiles of 4K HDR load about 8 CPU cores and 5 GB | D-265, T-217 | the owner, 2026-11-11 (H-126 answer 2: "A") |
| D-293 | 2026-11-11 | ENDED 2026-12-23 by D-445 (split instead). blik is rewritten fresh: the whole codebase (app, core library, test suites) written again from DESIGN's rulings, the current repo the reference only. Considered only once every task and the polish of both sides are done (D-261's order stands: the image side, all tasks, the video side, polish); the plan in hand goes on as approved meanwhile. Supersedes D-261's "a possible readability rewrite" and widens T-109 from splitting the big files to the fresh codebase. Against: every feature and every hard-won fix (EXIF, HEIF tiles, libmpv, tiles) is built and proved again; nothing ships from the rewrite until it matches the old blik's suites | D-261, D-270, T-109 | the owner, 2026-11-11: "blik needs a rewrite, this project is a mess"; answers "Whole blik, fresh" and "Plan continues as is, rewrite is ONLY CONSIDERED after all tasks are done and additional polish is done." |
| D-294 | 2026-11-11 | The headless suites run on testpc (exarch's fleet, `../bench_kit/tools/fleet.py run testpc`) whenever desktop (this PC) is busy: the payload is blik's committed `scripts/` and `bench/mpv_ipc.py` (`--paths`), the package binary and the generated clips by `--ship`, the CC0 image sets only; the owner's files never; only the logs come back (`--fetch`). testpc's PASS list stands for this PC's; its seconds and timing bars are testpc's own (a box's numbers never pool with another's, bench_kit's fleet rule), so the budgets (T-238) are per box and desktop's are measured here once it is free | the owner, 2026-11-11: "why don't you use any other pc from exarch the bench_kit", "all other busy test must run on the fleet testpc and the like", "T-239 benchmarks will run again on desktop after 12 hours to get the numbers correct" (ffmpegger holds desktop for 12 h) | T-239, T-238, T-242 |
| D-295 | 2026-11-11 | A suite's speed bar has a row per box, as the budgets do (D-294, T-238): `scripts/speed-bars.txt` (box, check, ms); a box with no row FAILs the check, naming the row; `BARS=name=ms` sets one for a run (the watched failure). The video grid's frame (D-186's 150 ms, median): desktop 150, testpc 228 (its 182 ms alone + 25 %). A box whose row is looser than the design bar prints a NOTE when its median misses the design bar, and `just installed-test` shows NOTE lines beside PASS / FAIL. | the owner, 2026-11-11 (H-127): "A + a D-186 note"; testpc misses 150 ms on its own CPU (journal 0302), so a FAIL there on every run would be read past (C), and no bar off desktop would ship a release unchecked (B); the NOTE keeps D-186's miss in sight | H-127, T-239, journal 0302 |
| D-297 | 2026-11-11 | The package goes to the owner as soon as `just build` and namcap pass: the `sudo pacman -U` line, the hNN.sh and the handoffs in one message. `just installed-test` (on the fleet while this PC is busy, D-294) and the hNN routes' headless replay run alongside the owner's test and gate only the tag; a FAIL from them is said at once. Supersedes D-228's order (installed-test before the install); D-228's split of hands (the agent builds, the owner installs) stands | the owner, 0.6.87: "give me pacman -U now, along with h129 now, and write handoffs, why would we wait for testpc results?"; h129's run took place while the suites ran, and both found different things (the owner 2c, the suites two test bugs) | journal 0306 |
| D-296 | 2026-11-11 | T-217 is built although spike S29c (T-240, journal 0304) FAILed: no config dropped 0 frames a core. Its barrier waits until every tile has drawn the target frame (the core's update flag, then its render), never on the reported position alone; clip screens' cores run `framedrop=no` (a late frame shows late instead of being skipped); every core resumes in one window frame, no stagger, no decoder queue. The drops are reported per op by blik and read by the part `clipsync` with and without `framedrop=no`, not a bar; the owner's package test shows whether a hitch is visible. Measured with that barrier (S29c's `bars` runs, 6 tiles): 4K HDR on `hwdec=no` and 1080p drop 1 a core at the start only, then 0 through every op, three wraps and 0.25x; 4K SDR on vaapi 1-2 a core more at loop-wrap resumes. Against: built on a FAILed spike; S29c's runs without read-backs dropped 727 frames while playing at 6 x 4K SDR (21 with `framedrop=no`), cause UNVERIFIED (the suspect is the headless rig's unthrottled window loop); if blik's own path shows them, T-217 is reworked after it is built. Not taken: build with mpv's default `framedrop=vo`, accepting the drops as measured (a skipped frame at a resume can read as an encoding hitch); spike S29d first with the window held to 60 Hz and a pre-roll (T-217 and ffmpegger's transport another round late; the start and wrap drops may stay) | D-291, D-292, D-265 | the owner, 2026-11-11: "Build, measure in blik (Recommended)" |
| D-298 | 2026-11-11 | The bench's sets live on the NAS: `bench/images` is a symlink to `~/nas/blik_test/bench/images` (fetched, generated and the owner's sets, gitignored); each set's toml and the SOURCES lists are tracked in `bench/sets/` (moves D-114's, D-189's and D-286's `bench/images/SOURCES*.toml` and every `bench/images/<set>/SET.toml`); the rest of `bench/` and its scratch stay in the repo on the local disk (the rigs' sockets, the sandboxes). A timed run reads its sandbox copy, never the NAS; the suites read a local copy too (`scripts/bench_sets.py`: a hard link from the NAS cannot exist) | the owner, 2026-11-11, moved `bench/` to the NAS behind a symlink and ruled "Only images on NAS" over the whole folder there: git read the 636 tracked bench files as deleted, `just dist` and the fleet wrapper refused the tree, and sshfs holds no sockets | journal 0308 |
| D-299 | 2026-11-12 | A fleet run of the suites ships uosc 5.13.0 (LGPL-2.1, github.com/tomasklaen/uosc) and thumbfast (MPL-2.0, github.com/po5/thumbfast) from mpvtender's plugin folder (`~/.local/share/mpvtender/plugins`) with the payload, to `bench/plugins/` on the box, named to the suite by `BLIK_UOSC` / `BLIK_THUMBFAST`; never the owner's mpv config. A part skipped for a missing tool or file prints a `NOTE  ` line, which `just installed-test` shows | T-244: testpc has no uosc, so the uosc and mute-uosc parts' eight checks skipped there with a `skip` line no count showed (346 checks there, 354 here); shipping 41 public files (600 KB) needs no other session, an install on the box needs exarch's | journal 0309 |
| D-300 | 2026-11-12 | (ended 2026-11-14 by D-314: desktop's video budget 150 s again, T-241) desktop's video suite budget is 160 s, up from D-290's 150 s, until T-241's merged launches; then it goes back to 150 s (T-241's done-when). testpc keeps its own 282 s. Why: six 4-rig runs with `collageload` alone (T-243) took 147-151 s, two over 150; the parallel phase is balanced (82-96 s on the four rigs) and the four solo parts add about 45 s, so nothing cheap is left to trim before T-241. Against: for a while the budget hides about 10 s of growth; T-241 is an L row | D-290, T-241, T-243, T-249 | the owner, 2026-11-12: "T-249 A" |
| D-301 | 2026-11-13 | A tiles window a `--tile-into` helper starts gets that helper's pid (`--tile-starter=PID`, set by the helper only, with `--tiles`) and quits when the helper ends before any tile came; the end is an event (a pidfd, read on its own thread; the helper is the window's parent, so another parent means it ended already). A window started by hand (`blik --tiles --input-ipc-server=W`, no file) still waits for its first tile. Why: the media library organizer kills a helper whose tile socket is not there in 5 s and retries into a new window; the window the killed helper started (its own session, D-227) waited for good, empty, beside the retry (journal 0310: 3 of 3; journal 0311: the tiles window got half the screen). Against: one more flag on the command line and one thread per helper-started window until its helper ends; a pid passed by hand that is not the window's parent reads as ended | D-227, T-251, T-221 | The organizer's handoff of 2026-11-12; the owner, 2026-11-12, approving the video batches plan |
| D-302 | 2026-11-13 | `set_property http-header-fields` on a plain blik window's socket and a view tile's sets the header fields the next http:// entry of `loadlist` / `loadfile` carries, in place of `--http-header-fields` (mpv's forms: one `Name: value,...` string, `""` clears, or a list with each field whole). Write-only: a read gives no value, its Debug names the fields only, blik prints it nowhere. A bare tile's socket passes the line to its mpv core as before. Why: the media library organizer's bearer id on the helpers' argv is readable by any process of the user for the play's length (the organizer's T-753). Against: a credential now also lives in the window's memory after the list it was set for; a tiles window's own socket still sends the line to the focused tile's core | D-232, T-252 | The organizer's handoff of 2026-11-12 (its T-753); the owner, 2026-11-12: R2 of the video batches plan |
| D-303 | 2026-11-13 | The video suite's `grid` part runs alone on rig 1 after the parallel phase (`SOLO_PARTS`, like `tiles`, `clipsync`, `clipzoom`, `collageload`); its bar (150 ms on desktop) and desktop's 160 s budget (D-300) stay. Why: its median grid frame FAILed only beside another rig's videos, 2 of 10 beside `collagevideo` at 121-154 ms, 0 of 10 on one rig with the owner's browsers busy at 106-122 ms (journal 0313); the bar measures blik, not the rigs' contention. Against: about +1 s a run, near 152 of 160 s, and one more part outside the parallel phase until T-241 | D-290, D-294, D-300, T-250, T-241 | the owner, 2026-11-13: "T-250 A" |
| D-304 | 2026-11-13 | F8 and Shift+Enter on a video tile (T-255): the media library organizer starts video-only lists as view tiles (`--tile-view`, D-260), whose blik view already opens its grid on a video (D-259); blik builds no grid for a plain tile. Measured first on the rig against plain tiles of the same list (portrait HEVC and 1080p60 clips, the organizer's flags, 3 tiles): the view tile at least 90 % lit on four shots, 0 dropped frames in 10 s where the plain tile drops 0, its first frame at most 50 ms after the plain tile's, its CPU at most 1.25x. On a FAIL the way is (1), a plain tile's own grid of its list, ruled again with the numbers. The key that opens the grid closes it; Esc there keeps D-247's rule under `--keys=mpv` (it only leaves fullscreen; the owner, 2026-11-13: "Keep Esc as is"). blik's part ships with a `--version` feature word; the owner's test waits for the organizer's launch. Against: the bars are proposed, not measured before; a view tile carries blik's whole view per tile; D-260 had left blik views on video-only lists for later | D-260, D-259, D-226, T-255 | the owner, 2026-11-13: "T-255 2" (the plan's bars approved) |
| D-305 | 2026-11-13 | SUPERSEDED IN PART 2026-12-23 by D-441: no new texture per size any more (the black was egui's blending); the undrawn first take stays. A video core's texture is never resized in place before libmpv's first video frame (T-256): a size change before it gets a new texture and framebuffer, the old texture shrunk to one pixel (eframe 0.36.2 cannot free a registered one); after it the storage is reallocated as before. A plain tile whose shape mpv has not reported yet takes a frame libmpv has waiting with `MPV_RENDER_PARAM_SKIP_RENDERING` instead of waiting for the shape. Measured on the rig (journal 0316): a plain tile's in-place resize before `VO:` dark 49 of 49 logs, one size or none lit 86 of 86, a new texture per size lit 15 of 15 (view tiles that resized in place stayed lit: the trigger needs more, T-258); waiting for the shape cost vo_libmpv's 200 ms timeout every start (mpv's core thread waits for the first frame to be shown, `vo_wait_frame`, and delivers the shape only after), the undrawn take 0.077 s against 0.278 s on 0.6.91. What else the trigger needs, and why libmpv then draws black, is not pinned (T-258). Against: a few leaked texture names per core (only sizes before the first frame); a frame taken undrawn is shown one render later, at the shape's size. | D-243, D-226, T-256, T-221 | the owner, 2026-11-13: "Keep the whole mpv investigation as a task"; T-256's plan (R1, R2) approved |
| D-306 | 2026-11-13 | The video direction around the public release (T-257 widened, T-259, T-260, T-261): before the release no rewrite of the libmpv layer, neither the hybrid nor a blik-side rewrite (a render thread and GL context per core: its main gain, no 200 ms waits, is already D-243's and D-305's, it fixes none of libmpv's limits, and the post-release rewrite would redo it). Instead a targeted reading of mpv's source (T-257, with T-258 in it) and spike S31 for the step back on libmpv (T-259: within 1.25x of the step forward on every tile, all tiles on one frame; if no arm reaches it, the best arm's numbers ship as a written caveat). After the release the hybrid: libmpv keeps the single view, the tiles and the media library organizer; blik's own libav + libplacebo path does the clip compare, the grid's flips and the sheets (its design T-260 now, its build then), then the whole-mpv reading (T-261). Stock Arch mpv unless a strong reason for a patch is found (mpv master's render.h, 2026-11-13: API types opengl, sw, d3d11 only, no gpu-next or Vulkan; PR #16818 a draft, its milestone removed). HDR on vaapi and 0 drops at a resume wait for the release; the rest of the compare ships as 0.6.92 has it. Against: libmpv's three limits go public (N clips in exact step, S29 / S29b / S29c FAIL; no gpu-next or Vulkan in the render API, glow forced, D-179; frames reach blik only drawn, a whole core per cell); the hybrid brings two video stacks and two colour paths | D-164, D-179, D-243, D-293, D-296, D-305, T-257 .. T-261 | the owner, 2026-11-13: "Before the public relase all that we can do today and it's not weeks of work must be done. After the public release we can focus rewrite"; batch answers "Analysis now, hybrid after", "Targeted now, whole MPV as a task later", "Fast step back spike first, if it's doable", "Ideally stock mpv only, but if there is a strong reason we want patched mpv then we do it" |
| D-307 | 2026-11-13 | mpv's protocol is blik's on every video path, the post-release own path included: input.conf commands and key names, mpv's properties and commands over the JSON socket, and the mpv.conf options that apply to the path. blik-only features (the grid, the tiles, the clip compare) extend it with `blik-*` commands and properties, as `blik-collage` and `blik-tiles-layout` do today. Against: an own path must implement each mpv command and property name it serves (sized in T-257's list), and an mpv option it cannot honour is a written limit, never a silent ignore | D-180, D-135, D-306, T-260 | the owner, 2026-11-13: "I think mpv 'protocol' is good as it is, so we should try to adopt it and perhaps expand it for the blik only features of the grid and tiles and comparing videos" |
| D-308 | 2026-11-13 | The clip compare keeps the frames it drew, before the public release (T-266): per clip tile a ring of textures copied from the core's target at each new frame drawn; a step every tile has kept shows from the ring with nothing sent to mpv, any other step takes the exact seek as before (D-296). The budget is `[video] clip_back_frames_mib` (NEW), default 512, any larger value allowed, shared by the screen's tiles; the config.toml blik writes says how to size it: frames = MiB / (window pixels x 4 bytes), so 512 MiB holds 16 frames at a 4K window and 64 at 1080p, and 2048 or more suits a GPU with 8 GB or more of its own memory. Against: the first step back after a seek or past the ring stays an exact seek (S31: 50 ms to 1.1 s on laptop); the video memory is taken whether or not the user steps back; blik's own path after the release (DESIGN 32) replaces this code | S31 (journal 0317), D-296, D-306, T-266 | the owner, 2026-11-13: "Before release, 512MB, with option for much larger per user's memory, recommendation in config." |
| D-309 | 2026-11-13 | The order after the mpv analysis (journal 0318): T-264 (the single view's first video frame, 503 against mpv's 137 ms) and T-266 (D-308) before the public release; T-265 (T-258's black tile outside blik and a Mesa report) after it; DESIGN 32 (blik's own video path) ruled at the release, its dependencies with it. Against: T-264 may end at mpv's own shader compile, which blik can only move; T-258's driver state stays unexplained into the release (D-305 avoids its trigger) | D-306, D-305, T-264, T-265, T-266 | the owner's questionnaire, 2026-11-13: T-264 "Before release", T-265 "After release", DESIGN 32 "Rule at the release" |
| D-310 | 2026-11-13 | A socket's requests that a video's core answers (`get_property`, `get_property_string`, `set_property`, `cycle pause`, a command passed to libmpv) run on the core's `blik-mpv-calls` thread, never on the window thread (T-264, DESIGN 21): the reply is written to the client from there, and that client's later lines and its close wait until it is (`Turns`), so each client's replies keep mpv's order while other clients go on; a call dropped unrun answers "unavailable" or mpv's "uninitialized". Supersedes D-243's written limit for the socket; `loadfile`, stop and close stay synchronous. Why (journal 0319): a synchronous get takes the core's dispatch lock, which waits for the core thread to be idle (mpv v0.41.0 client.c:1059-1062, misc/dispatch.c:364-376); at a start the core waits for its first frame to be shown, which only the window thread renders, so a client polling `time-pos` blocked that thread one to three times a start until vo_libmpv's 200 ms timeout (B-75). Measured: B-76 (B-74's command, 24 clips) first frame 118 ms against mpv's 142 (0.6.92: 503 / 137), 0 waits before the first frame shown in 24 of 24 starts; `PARTS=firstframe` 0 waits in 10 (0.6.92: 13). Against: a reply crosses a thread (a channel send); a request the core is slow to answer holds its client's later lines, as mpv's own IPC does; a test of a slow answer now needs the client's own order. Not taken: answering from the event thread's observed values (a value up to one event old, and only for properties blik observes); `mpv_get_property_async` (reply events matched by id on the event thread: a second path beside the calls queue, D-243's reason for one queue) | D-243, D-307 | T-264's done when (the owner 2026-11-13: "Before release (Recommended)"); the way is the session's, reported in its close |
| D-311 | 2026-11-13 | The frame ring's keys and its showing (T-266, inside D-308; DESIGN 27; its keys by the barrier superseded by D-312: a barrier's met frame can be a redraw of the frame before): a kept frame is named by the barrier that met it, or, while playing, by counting each new frame libmpv renders (its next-frame info: present, not a redraw, not a repeat) on from the last barrier's frame; the count stops at a drop since that barrier, or when `time-pos` is neither the counted frame nor the next, until the next barrier. A kept frame is shown by copying it into the core's own texture, the core held from drawing until the transport moves; the copies are textures of blik's own, freed when the ring empties. Why: mpv sets `time-pos` from the frame it queues (v0.41.0 player/video.c:1264, before `vo_queue_frame`), which can be the frame after the one drawn, so `time-pos` alone would file a frame played under the next number; S31 named frames by a band painted into its own clips, which real clips do not carry; eframe 0.36.2 cannot free a registered texture, and a ring remade at each resize would leak its names. Against: frames played with frame drops on (`clip_framedrop` other than "no") or a drop are not kept until the next barrier; a held core shows the kept frame even if mpv redraws (an OSD change on that core is not seen until the transport moves). Not taken: keying by `time-pos` (off by one at times); `MPV_RENDER_PARAM_NEXT_FRAME_INFO`'s target time mapped to a frame (a clock estimate, off by one at 60 fps); a registered texture per slot (the leak) | D-308, D-296 | the session's, within D-308 (the owner 2026-11-13: "Before release, 512MB, with option for much larger per user's memory, recommendation in config"); reported in its close |
| D-312 | 2026-11-13 | The clip barrier's frame is a frame known by construction (T-266, amends D-296 and D-311): each clip tile carries the frame number in its core's texture, set only when libmpv renders a new video frame (present, not a redraw, not a repeat): an exact seek's target (the seek's new frame), then one on per new frame while `time-pos` and the drops agree with the count; a redraw shows the frame already known. The barrier meets on that number, and on `time-pos` only where none is known; the ring keeps a frame at the render that made its number known, never at the barrier. A screen shown with a tile's frame unknown gives that tile one exact seek to the frame it is on (at a start frame 0, a keyframe). Why (journal 0321): mpv sets `time-pos` before it queues the frame (v0.41.0 player/video.c write_video: `vo_is_ready_for_frame`, `video_pts`, `vo_queue_frame`), so under load a redraw of frame N-1 rendered while `time-pos` already named N; the barrier took any render as frame `time-pos` (T-217's rule since 0.6.87), met, and 0.6.93's ring filed N-1's pixels as N (the release's video suite: bands 3 and 4 under one kept frame 4; clipzoom's reference grab taken while three tiles showed the frame before). Against: a tile whose count stopped (a drop, a decoder switch for HDR, D-292) keeps nothing and meets on `time-pos` as before until its next seek; a screen's start costs one exact seek per tile. Not taken: reading `time-pos` before the render (the same race); the next-frame target time (a display clock, D-311); trusting a settled `time-pos` (the race window is the vo thread's hand-over, longer under load) | D-296, D-311, T-217 | the session's, inside T-266's done when (a kept frame shows its own number); reported in its close |
| D-313 | 2026-11-13 | A tile's focus follows the pointer by default (T-271): `[video] tile_focus = "pointer"` (the default) focuses the tile the pointer moves into, `"click"` keeps the focus to a click, Tab and alt+arrows as before 0.6.96. Only a pointer move inside the window counts (the first event after the pointer enters the window is no move, so a window mapped under a still pointer, or a layout moving under it, focuses nothing); not while a mouse button is held (a drag, a press whose release goes to its tile); a filled window shows one tile, the focused one. A click still focuses in both modes and still goes into the tile (an image tile's click forwards it, T-208); the sound follows the focus as before (`tile_sound = "focused"`, a tile's own mute held, D-269). Why: the owner, 2026-11-13: "add option the tile focus by cursor not just by ctrl+tab keys", then "Pointer by default, clicking image tiles forwards them, hover to focus is more natural". Against: a pointer crossing the window on its way elsewhere moves the focus, and with it the sound, through the tiles it passes; the media library organizer's own focus (a tile's socket answers `focused`) changes without a key. Not taken: a hover delay (a focus that lags the pointer, and a timer to test); focus only on the window's enter (a second tile is then unreachable by pointer) | D-226, D-269, D-277 | the owner, 2026-11-13 ("Follows the pointer"; "Pointer by default") |
| D-314 | 2026-11-13 | The release's suites faster (T-241's split): the six non-video suites (chrome, dialog, plugin, ipc, compare, collage) run side by side after the video suite, on `nproc / 8` lanes (4 on desktop, 2 on testpc), the longest budget first, each suite's output printed whole when it ends with its seconds and the running total (T-276); their timing checks (plugin X's work per frame, collage's CPU of a slideshow, chrome's 10 starts against the installed blik) run alone after that phase (`SUITE_TIMED`), as the video suite's SOLO_PARTS (D-303); checks that share a config share one blik launch (T-273, T-275); a check that tests the same behaviour on the same path as another is dropped, the journal naming each drop and its covering check (T-274); after three green runs in a row each suite's budget is its new time + 25 %, desktop's video 150 s (D-300 ends), testpc's from its own fleet run (T-241). Why: 0.6.96's `just installed-test` took 323 s on desktop, 183 s of it the six suites one after another; the launch ledger (journal 0327): 268 launches, 734 s added up, plugin-test 32 launches for 147 checks. Against: suites side by side share the box, so a check that is a timing bar nobody marked may FAIL under the load (the runs find it, it moves alone); a merged launch carries state from one check into the next; tighter budgets FAIL more often on a loaded box (the preflight still guards). Not taken: the six suites at once with the video suite (its bars were measured against four rigs; more load made tiles, collageload and grid FAIL, D-303, T-243) | D-290, D-294, D-300, D-303, T-241, T-273 .. T-276 | the owner, 2026-11-13 ("Both: parallel, then merges"; "Five rows, S first"; "After video, on its lanes"; "Alone, after the parallel phase"; testpc "Yes, through the fleet") |
| D-315 | 2026-11-14 | SUPERSEDED 2026-12-23 by D-441: the cause was egui's blending, the KNOWN mark is gone. AMENDED 2026-11-14 by D-316: "with the GPU loaded by other videos" below is refuted (h140, the owner's display, blik's own cores alone), and the black is libmpv's VA-API decoder, not only its GL interop (vaapi-copy blacks a core too); the heal (D-316) covers the viewer. T-279's black viewer is a written limit in the video suite, KNOWN on its exact signature, and its cause moves up to T-265, the next task after T-241 (amends D-309 for T-265): collagevideo's Enter check reports KNOWN, counted as passed and named in `just installed-test`'s ok line, only when everything else is right (the six cells' cores ended, the clip plays unmuted, its time-pos moves, hwdec-current vaapi, the window painted in the last 500 ms) and libmpv's own render of blik's framebuffer reads lit 0.05 or less at its 1 s sample (the Enter check's blik always logs libmpv for it); any other miss FAILs; desktop's three green runs for T-241's budgets count a KNOWN as green. Why: libmpv's vaapi GL interop on radeonsi draws the full-size video black with the GPU loaded by other videos (16 FAILs in 42 loaded runs, without the interop 0 in 28, collagevideo alone 0 in 9, never on testpc; journal 0332), and no lever in blik was found short of the interop off. Against: a new regression with the same signature hides behind the mark until T-265 places the black; T-265 may end upstream (Mesa, mpv) with no fix in blik. Not taken: the interop off by default (hwdec=no, as mpv's own default, or vaapi-copy: CPU per frame, UNVERIFIED for 4K60; vaapi-copy met a SIGSEGV at q, T-283); waiting for T-265 before the budgets; the budgets with T-279 a plain FAIL (drops D-314's three green runs) | D-305, D-309, D-314, T-241, T-265, T-279 | the owner, 2026-11-14 ("Known mark + T-265 next") |
| D-316 | 2026-11-14 | SUPERSEDED 2026-12-23 by D-441: the cause was egui's blending, the watch is out. AMENDED 2026-12-18 by D-391: two black reads on hardware start a check, not the switch; software for the core's life only when hardware reads black on both sides of a lit software read, and the line names no task id. AMENDED 2026-11-14 by D-317: the heal stays as the net after its known trigger is removed; its "comes out when T-286 fixes the cause" below waits on T-287's mechanism. A video core whose picture reads black on a hardware decoder switches to software decoding, that core alone, for its life (T-285, the heal): every core (viewer, tile, collage cell, view tile) reads three rows of its framebuffer 1 s and 5 s after a size change and after each file's first frame (T-221's samples, now with or without `--log-file`; their lines only with one), and two reads in a row with all three rows under 0.02 while `hwdec-current` names a hardware decoder set `hwdec=no` on it, with a line on stderr and in libmpv's log. The heal comes out when T-286 fixes the cause (T-285's cause, split from T-265 on 2026-11-14). Why: libmpv's VA-API decoder on radeonsi gives black frames in one core of several, always the first started after a close in the owner's route (10 of 10 runs headless, h140 on the owner's display); no order or delay of blik's starts and closes avoids it (both FAIL), vaapi-copy blacks a core too, and the live switch lights the core 1 s later on screen. The other cores keep vaapi: six 1080p cells cost 0.15 cores on vaapi against 1.4-1.5 on software, a 4K60 AV1 / HEVC view 0.04-0.07 against 0.7-1.2 (B-78). Against: a workaround with its cause unpinned (T-286 next); a video that starts on black (a fade-in) also falls to software for its core; the black shows 1-2 s before the switch; one GPU read of three rows per sample. Not taken: hwdec=no for the collage and tiles (1.4-1.5 cores for six cells, 4K tiles 6-8 cores, the viewer still exposed); pinning the cause before any fix (no time bound, the black on screen meanwhile); vaapi-copy (black too, T-283's SIGSEGV) | D-315, D-305, T-285, T-286, T-265, T-279, B-78 | the owner, 2026-11-14 ("Heal now + cause next (Recommended)") |
| D-317 | 2026-11-14 | AMENDED 2026-12-23 by D-441: stays for the upload's 3 ms in a page turn; the black it avoided was egui's blending. While a collage covers the window (open, no cell full size), blik does not upload the list's current picture to the GPU; it uploads when the collage closes or a cell goes full size. D-316's heal stays as the net (T-285, T-286). Why: T-286's experiment build, the heal off: the hidden current picture's upload (a1.jpg, 1888x1416) in the frames of a page turn blacked the first new VA-API core in 3 of 3 runs; without it every core was lit in 2 of 2 (journal 0336); nobody sees that picture under the collage. Against: the mechanism is unknown (T-287), so another upload (a tile's, the viewer's, a still's) could black a core the same way; the owner's h141 black after `-` (v8 current) is not shown to come from this upload; the heal's fade-in cost stays. Rejected: the skip with the heal removed (a black with another trigger stays for good, as on 0.6.97); pinning the mechanism first (no time bound, the heal's 1-2 s flash meanwhile) | D-316, T-285, T-286, T-287 | the owner, 2026-11-14 (option 1: "Skip upload, keep heal") |
| D-318 | 2026-11-14 | blik turns eframe's dithering off (`NativeOptions.dithering = false`) for the whole window: pictures, videos and the UI. Why: egui's shaders add a noise of under half a level by screen position before the 8-bit write (egui_glow fragment.glsl:39-55, egui-wgpu egui.wgsl:36-41, scaled by 0.95), so an exact 8-bit value never moves, but every in-between value (a scaled picture, a video tile's sampled frame) is rounded by its place on screen: two tiles of one clip, mpv's frames byte-identical, differed by 1 in 3586 sampled bytes (journal 0306); a viewer and a compare show the frame rounded to nearest, the same at every place. Against: egui's soft gradients (popup shadows, feathered edges) may show faint bands on an 8-bit screen; the gain is at most 1 level, never seen by eye. eframe 0.36 has one switch for the window, so pictures cannot go without it while the UI keeps it. Rejected: dithering kept and T-245 closed (two tiles of one clip never compare byte for byte); a measurement first (one more round before a one-line change) | T-245, D-292 | the owner, 2026-11-14 ("Off everywhere") |
| D-319 | 2026-11-14 | The fuzz targets (T-295) live in a `fuzz/` crate outside the workspace, with its own committed Cargo.lock and libfuzzer-sys (cargo-fuzz's runtime, the one new crate), built with `RUSTC_BOOTSTRAP=1` on Arch's stable rust, as auditer's `own fuzz` builds a project's targets (auditer:D-121 .. D-123); `just fuzz` runs them. cargo-deny (T-293) fetches the RustSec advisory database at check time; that fetch is the tool's, never blik's. Not taken: nightly rust through rustup (the owner never uses rustup); cargo-afl or honggfuzz (not packaged, and auditer runs cargo-fuzz) | T-107, T-293, T-295, D-171 | the owner, 2026-11-14 (fuzzing by blik first, 15 min a target, auditer the next session) |
| D-320 | 2026-11-14 | An SVG blik shows reads no outside file (T-300): usvg's image reference resolver answers nothing for a path, as a browser shows an SVG in an `<img>`; an embedded (`data:`) picture is held to the decode ceiling (D-202) by its header size before resvg decodes it, and one over it draws nothing while the rest of the SVG draws. Why: usvg's default reads any named path whole, with no size limit (a 160-byte SVG ran `blik check` into a 512 MB cap on 0.6.101; the read-ahead decodes a folder's neighbours). Against: an SVG that names a picture by an absolute path shows without it (relative paths already resolved against blik's working folder, not the SVG's). Journal 0351. |
| D-321 | 2026-11-14 | Ruled 2026-11-14 (T-291, B-79): blik's full-size JPEG decode keeps libjpeg-turbo's accurate DCT. The fast DCT (imv's `TJFLAG_FASTDCT`) shortened the decode by 0.8-1.6 % (0.5-1.1 ms a photo, under one refresh) and put pixels up to 10-19 levels off | 33, T-291 | journal 0348, B-79; the owner, 2026-11-14 ("291 a") |
| D-322 | 2026-11-14 | Ruled 2026-11-14 (journal 0353's option c): blik carries Phosphor's regular font itself (crates/blik/assets/Phosphor.ttf, the 488,636 bytes of egui-phosphor 0.14.0's res/Phosphor.ttf that blik shipped through 0.6.102, MIT, its licence file beside it and in the package) and the 18 code points its toolbar uses, and drops egui-phosphor, whose 0.14.0 needs egui ^0.36, so eframe 0.37 (T-292) builds one egui. The whole font, not a subset: the same size as before, no font tool, a new icon is one constant. Rejected: waiting for egui-phosphor's 0.37 release (no date; the port goes stale), two eguis in the lock (egui built twice, +1.35 MB, Cargo.toml's one-egui rule). Back to the crate once a release supports blik's egui (T-314). Done 2026-12-19 (T-314, journal 0449): egui-phosphor 0.15.0 (egui ^0.38), the same 488,636 font bytes, the 33 code points from its constants, blik's own family kept. Amends D-144's "through egui-phosphor" | 13, T-292, T-314 | journal 0353; the owner, 2026-11-14 ("292 now c, we can do a when 0.37 is ready") |
| D-323 | 2026-11-15 | The UI / UX audit's S rows go in one release, 0.6.105: T-302 (a picture that cannot open on the amber plate), T-303 (a filter that hides every picture says so), T-304 (the `i` panel as wide as its lines), T-306 (F10's floating bar as wide as its menus), T-308 (the tree marks a cut name), T-311 (the clip screens' black), T-312 (the open dialog without raw devices), each with its TASKS done-when as written. The `i` panel takes the plates' alpha 235 (D-150), one plate alpha where it had 170. If T-311's black is blik's (a screen black until play, not a shot taken early), each clip screen draws its first frame before play. The M rows (T-305, T-307, T-309, then T-310) are the next batch (D-270). Against: one release carries seven rows, so a defect in one holds back the others; alpha 235 hides more of the picture under the panel; a first frame per screen is one decode per screen at open (an `opening` label would cost none, but shows no picture) | 35, D-270, D-150 | the owner, 2026-11-15 ("All 7 S rows", "The plates' 235", "Its first frame") |
| D-324 | 2026-11-15 | The UI audit's M rows in two releases: T-305 (`?` in words) + T-307 (the grid's cell size) = 0.6.107, then T-309 (the palette and type scale) + T-310 (themes) = 0.6.108. T-305: each command's phrase with its config id dimmed after it. T-307: `[grid] cell = 160` (strict 96..512), `+` / `=` larger and `-` smaller in the grid, x1.25 a step, and ctrl+wheel (a touchpad pinch the same way, egui's `zoom_delta`) resizes the cells while the plain wheel keeps scrolling rows; thumbnails 256 px up to a 256 cell, a 512 px tier above that, keyed by tier and scale, never the window's width; the keys and the wheel change the cell for the session, `[grid] cell` sets the start (as the chrome modes, D-124). T-309: today's 8 font sizes and 4 plate alphas named first with no pixel moved (the ui-shots set pixel-equal), then collapsed to 3 sizes (11 / 13 / 18) and one plate alpha (235) in a commit of its own, shown before / after side by side. T-310: a theme sets every role, `[colors]` keys override single roles on top of it. Against: two owner tests instead of one; an id after each phrase widens `?`'s lines; the 512 tier costs up to 4x a thumbnail's memory in a zoomed grid (the 256 MiB cap holds); two passes over the ~99 paint sites; a colour can come from two places (the theme or `[colors]`, `--verbose` names which) | 35, D-270, D-323, D-124 | the owner, 2026-11-15 ("Two releases", "Dimmed after phrase", "I agree with proposal, but how about using scroll wheel?", "Name first, then collapse", "Overrides on the theme") |
| D-325 | 2026-11-15 | After 0.6.108: T-321 (the help box grows after it opens) and T-320 (the tree's high-contrast colours) = 0.6.109, then T-318 (a tile's core that never draws). T-320: four new palette roles, `tree_other_fs`, `tree_unreadable`, `tree_gone` and `tree_cursor_idle`, named in every theme file and settable in `[colors]`; dark's and black's values are today's, so dark's tree stays pixel-equal; high-contrast's reach 7:1 on black (the idle cursor's frame 3:1). The scroll-edge fade egui paints is left as it is (the owner sees no dimming). Against: four more `[colors]` keys; a user theme written for 0.6.108 is refused until it names them (a theme is complete or refused, D-324); T-318 is an M video hunt that may end unplaced, like T-280 .. T-284 | 35, D-324, D-270 | the owner, 2026-11-15 ("I just want to fix help window that weirdly grows after it's open", "Four new roles", "Yes, after the S rows") |
| D-326 | 2026-11-15 | With no PipeWire server answering where a PipeWire client looks for one, every blik video core (the viewer's, a tile's, a collage cell's: `Video::new`) sets `ao=pulse,alsa,oss,jack,openal,sdl,sndio` (superseded by D-329: `pulse,alsa,oss,jack,sndio`), mpv 0.41's own probe order (audio/out/ao.c) with pipewire left out, before mpv.conf is read, so a user's own `ao` wins. Where a client looks (pipewire 1.6 local-socket.c): the name PIPEWIRE_REMOTE, or `pipewire-0` when unset or empty; a name from `/` is the path; else the first set of PIPEWIRE_RUNTIME_DIR, XDG_RUNTIME_DIR and USERPROFILE, then /run/pipewire. An abstract (`@`) or JSON-list name leaves mpv's list alone. The probe is a local unix-socket connect to each path, closed at once, once per process; no network. A name this libmpv lacks is skipped (ao's list has no unknown-entry check), and the list has no trailing comma, which would bring pipewire back. Why: T-318, mpv 0.41's pipewire AO fails to connect there, and that failure's cleanup hung one core of a blik starting several (13 of 80 starts in bench_kit's rig, 0 of 40 with pipewire out of the list): the core never drew and its close never returned. Not the cause: which pipewire call hangs is T-324 (placed: `pw_thread_loop_stop`, PipeWire issue 5581, D-329); a server up with no sinks takes the same cleanup (`session_has_sinks`), not covered | 27, D-180, D-195 | T-318's done-when (D-325: fixed or a written limit); journal 0363 |
| D-327 | 2026-11-15 | The unit tests read the CC0 RAW set from a local copy, `bench/local/public-raw` (gitignored, on this disk, kept by `just clean`), never from bench/images on the NAS. `just test-sets` fills it: a copy from bench/images/public-raw when the NAS answers, else `bench/fetch.py --manifest bench/sets/SOURCES-raw.toml` from raw.pixls.us; each file checked against SOURCES-raw.toml's sha256 either way. `just test` sets BLIK_TEST_SETS=1: a missing copy then fails the test and names `just test-sets`; without it (the tarball's check(), a bare cargo test) the test skips and says so. Only public-raw: the suites keep staging their sets from the NAS (D-298). Against: 138 MB on a disk at 99 %; a second copy of one set (the sha256 pins keep it in step) | the owner, 2026-11-15: "Local copy, RAW only"; the RAW test read nine files of the NAS for 927.77 s and held `just test` 16 min (journal 0363) | 31, D-298 | T-325 |
| D-328 | 2026-11-15 | A video core's close is bounded at 2 s. The window thread keeps the OpenGL part (vo_first, the render context's free); a core whose vo is still up at the deadline counts as stuck, and nothing more is called on it. The rest of a close (the calls thread's join, `quit`, the event thread's join, `mpv_terminate_destroy`) runs on a closer thread. At exit blik waits for every open close up to one shared 2 s deadline, then prints `blik: video core NAME stuck in libmpv, left behind after 2000 ms` for each one left and exits. Against: a core that is only slow (a dead network stream) is left behind too; a leaked core holds its memory until the exit | the owner, 2026-11-15: "2 s" (a healthy close takes about 55 ms, T-267); in T-318's misses q and SIGTERM waited on a stuck core until the hunt's SIGKILL | 21, 25, D-326 | T-323 |
| D-329 | 2026-11-15 | With no PipeWire server answering (D-326's probe), every blik video core's `ao` list is `pulse,alsa,oss,jack,sndio`: openal and sdl leave it as well as pipewire. A user's own mpv.conf `ao` still wins. With no server every core walks the whole list, several at once in tiles or a collage: mpv 0.41's openal output allows one instance per process ("Not reentrant!"), and its sdl output checks `SDL_WasInit` before `SDL_InitSubSystem` with nothing locked between them (ao_sdl.c, the same on mpv master), so two cores entered SDL3's process-wide PipeWire start together and one hung for good. Kept: alsa, whose default device is the PipeWire ALSA plugin on a pipewire-alsa box (PipeWire 5581's own route: mpv's alsa output met it in none of 4800 opens here, SDL3's own ALSA backend in 4 of 6 hangs of `scripts/mpv-sdl-race.c`, one more reason sdl goes), with D-328 as the net. Until a libpipewire with 2aee8b43 ships, the pipewire output stays out too (D-326). | the owner, 2026-11-15: "Drop sdl + openal"; scripts/pw-hang-repro.py, three libmpv cores per round, no server: D-326's list 1 of 200 rounds hung (in SDL3, `pw_thread_loop_destroy` on one core, `pthread_cond_wait` on another), `sdl,null` 1 of 200 the same, `alsa,null` 0 of 200, `pulse,alsa,oss,jack,sndio` 0 of 1200; the same race outside blik in scripts/mpv-sdl-race.c on libmpv 0.41.0 and 0.42.0 (docs/upstream/mpv-ao-sdl-init-race.md); journal 0366 | D-326, D-328 | T-324 |
| D-330 | 2026-11-15 | The command palette opens on `:` in every mode and on ctrl+p everywhere except on a video and in the tiles, where ctrl+p stays mpv's (mpv 0.41.0 binds it to its own menu, `script-binding select/menu`; `:` is unbound there). One box behind both keys, matching phrases and config ids at once; O-1's two tools (journal 0007) become one. Against, known: ctrl+p does nothing of blik's on a video | the owner, 2026-11-15: "':' everywhere, ctrl+p on pictures"; journal 0367 | 36, D-180, D-226 | T-332 |
| D-331 | 2026-11-15 | The palette's scope is every part of DESIGN 36: all 176 command rows with their keys, digits to a picture or page, the direct picks as new bindable commands (order, filter, layouts, theme), a file by its name, the CLI verbs on the marked files, session settings. By the size rule it is six rows: T-332 (list, digits, picks), T-336 (file names), T-337 (optimize / strip / orient / recompress), T-338 (datefolders), T-339 (dupes and stats shown), T-340 (colour management and the tiles' sound as commands); T-336 .. T-340 wait on T-332, the releases are ruled at the build plan's start | the owner, 2026-11-15: "eveyrthing a+b+c, d, e and f"; journal 0367 | 36, D-270 | T-332, T-336 .. T-340 |
| D-332 | 2026-11-15 | The palette matches by word prefixes with no new dependency: the typed line is split at spaces, every word must start a word of a row's phrase or config id, any order, case ignored; a whole-id match first. No fuzzy matcher (nucleo-matcher not taken): no tolerance for a typo, accepted. The match for file names is ruled again at T-336's plan start | the owner, 2026-11-15: "Word prefixes, no new crate"; journal 0367 | 36 | T-332 |
| D-333 | 2026-11-15 | The palette opens in every mode. A row that cannot act now (crop while compare is open, a tile command outside the tiles, a cull command on a book's page) is listed after the rows that can, dimmed, and Enter prints its reason. `execute`'s guards move into one function that answers whether a command can act and why not, read by both, so the dimming and the refusal line cannot disagree | the owner, 2026-11-15: "Listed last, dimmed, reason on Enter"; journal 0367 | 36 | T-332 |
| D-334 | 2026-11-16 | A tile is windowed for its progress lines and its core: `[view] slideshow_progress` reads a view tile as windowed, a view tile's core is always told `fullscreen=no`, and a `fullscreen=yes` heard from any tile's core (mpv's `f`, view or plain tile) toggles the tiles window once (as F11) and the core is set back to `no` (a cell is not the screen). Plain tiles gain `f` = the window's fullscreen | the owner, 2026-11-16: "Toggle the tiles window"; the media library organizer's round 0363 (H-176) | 25, D-180, D-260 | T-341 |
| D-335 | 2026-11-16 | The tiles' focus outline (2 px, accent) is drawn outside the focused cell, in the 4 px gap between cells, and the tiles' area keeps a 2 px margin at the window's edges, so the outline never covers a tile's picture, its progress line, title or volume | the owner, 2026-11-16: "Outline outside the tile" | 25 | T-342 |
| D-336 | 2026-11-16 | `[video] tile_outline_secs` (default 0 = always shown): N > 0 hides the tiles' focus outline after N seconds without a focus change, a key or a pointer move; the next one shows it again | The media library organizer's round 0363 (the owner: "configurable to have a timeout"); the default kept as today's (the organizer: "today's always-on is a fine default") | 25 | T-344 |
| D-337 | 2026-11-20 | The right click after mpv 0.42 (its input.conf binds `MBTN_RIGHT` to `script-binding select/context-menu`, 0.41 had `cycle pause`): normal mode follows mpv 0.42 (a right click on a video opens mpv's context menu; on pictures left = next, right = previous stays, `[mouse] click_navigates`). The media library organizer's mode is `--keys=mpv` (the organizer always passes it): there a right click always pauses (a video: `cycle pause`; a picture: the slideshow, as space) and a middle click is the previous picture; Fit leaves the middle button only there | the owner, 2026-11-20: "For [the media library organizer] I don't want it, new decision, right click in [the media library organizer]'s mode always pauses, I repeat only in [the media library organizer]'s mode. For normal the decision is to follow mpv 0.42 and pictures mode right click goes back, left forward"; the previous picture on the middle click (asked: middle, middle + back button, double click; double click fires a single click first) | 15 | T-346 |
| D-338 | 2026-11-20 | A linked library that may go missing pauses its feature instead of stopping blik's start: libjxl (the only 0.x soname, it moves each minor release) goes into a module loaded at first use, after spike S35; libheif.so.1, libwebp.so.7 / libwebpmux.so.3, libturbojpeg.so.0 and libdeflate.so.0 stay linked (sonames stable for years); a watcher compares blik's linked and loaded sonames with pending upgrades before `-Syu` | libjxl 0.13 stopped blik 0.6.112-1 before its first line (POSTMORTEM 2026-11-20); the owner: "allow blik to run and the libraries that are not loaded, for these the functionality would be 'paused'", ruled "libjxl module + upgrade watcher" against all five as modules (2-3 days, turbojpeg alone L) and soname depends (pacman's `-Syu` would stop until a rebuild); "Design this session + spike in next session" | 37 | T-347, T-348, T-349 |
| D-339 | 2026-11-20 | The order of the next sessions: (1) T-322, which waits on bench_kit's B-82 (if B-82 is not filed, the session says so and goes on); (2) spike S35, T-349, then T-347 only on PASS; (3) the Viewer and files S rows T-327, T-329, T-330, T-333, T-334, T-335, rulings at the plan's start (D-270); (4) the M rows over several sessions, T-326, T-328, T-331, T-332, then T-332's waiting rows T-336 .. T-340; (5) the video rows (T-352, T-353, T-280 .. T-284, T-255, T-265 / T-279 and the rest). A video row the viewer work needs goes along with it. T-351 stays open: a release that moves wasmtime forces `SUITES=` meanwhile | The owner, 2026-11-20: "next session plan T-322, then all S tasks from 'Viewer and files', then multiple sessions for M tasks and rest of T-332. Then video tasks, but if any must be done during viewer and files task do them"; asked where S35 goes: "Next session, after T-322" (its earlier ruling, "spike in next session", and the next libjxl soname bump stopping blik's start again) | T-322, T-349, T-347, T-326 .. T-340, ROADMAP Status |
| D-340 | 2026-11-24 | config.toml follows standard rule 32 (2.18.0) in blik's form: a never-known key, a wrong type or a duplicate key stops the start with the file, the line and the key; a key an older blik knew warns and is ignored (a list of retired keys kept in config.rs), so a package upgrade never stops a working config; the shipped template splits `##` prose from `# ` settings, every setting commented out at its default, said in its first lines, and a test turns them all on and gets exactly the built-in defaults; records stay `[x.NAME]` in file order (toml `preserve_order`). Built 2026-11-24 (T-355, DESIGN 39). Against: a typo now stops blik, and the media library organizer's lists with it (the organizer's logs blik's first stderr lines since the organizer's T-779); every user gets one large config.toml.new | the owner, 2026-11-24, approving the plan's R11; standard rule 32 | T-355, journal 0372, POSTMORTEM 2026-11-20 |
| D-341 | 2026-11-24 | Versions of rows that wait on nothing, D-339's order kept: 0.6.114 spike S35 (T-349), T-351, T-327, T-329, T-330, T-333, T-335; 0.6.115 T-347 (only on S35's PASS), T-328; 0.6.116 T-332; 0.6.117 T-340, T-338, T-337, T-336; 0.6.118 T-339, T-326, T-331, T-355; 0.6.119 T-352, T-353, T-354. Within D-339's M rows T-328 goes first (it uses T-327, built just before) and T-332 before T-326 / T-331, so its five follow-ups close sooner. A batch's work never waits for the previous version's owner test; an hNN.sh not yet run folds into the next one (as H-157 into H-158); a version superseded untested stays untagged. The plan's rulings R1 .. R12 and R14 were accepted whole with it (standard rule 29's bulk path) and stand in their rows: T-329 alt+shift+m / ctrl+shift+m (R1), T-330 alt+f and `[grid] stars = true` (R2), T-333 off with `[view] remember` (R3), T-327 after colour (R4), T-328 ctrl+arrows and 3 s (R5), T-331 `a` / shift+a / ctrl+tab, 4 panes (R6), T-336 substring, 50 rows (R7), T-339 stats plate, no dupes walker (R8), T-326 libc inotify, on by default (R9), T-334 waits on winit (R10), T-355 (R11, D-340), T-354 (R12), no row for B-82's rest (R14). Against: untagged versions and bigger owner scripts | The owner, 2026-11-24: "plan next sessions, multiple batches and multiple versions that don't wait on anything, the more tasks closed the better"; the plan approved with R1 .. R14 | D-339, TASKS queue, ROADMAP Status, journal 0373 |
| D-342 | 2026-11-24 | JPEG XL's picture buffer is blik's (T-347, DESIGN 37): the module's decode asks blik for it through a callback with the upright width and height, blik's own `check_size` refuses past `[perf] decode_max_mb` before any pixel buffer exists, and libjxl writes into blik's buffer (`JxlDecoderSetImageOutBuffer`, the module driving jpegxl-sys's calls itself). The small results (an ICC profile, a restored JPEG, an error text) stay the module's buffers, copied by blik and given back through the module's `free`. Against: about 110 lines of the module's own libjxl calls where jpegxl-rs's session served, among the 51 new unsafe sites (37 in the module, 14 in blik's loader; docs/unsafe-inventory.md) | S35's copy-back would hold a 216 MP picture twice (864 MB -> about 1.7 GB), against D-206 and memcap-test's ceiling; taking the module's own allocation would cross allocators, against DESIGN 37.1 | DESIGN 37, D-206, D-338, journal 0381 |
| D-363 | 2026-11-24 | The tiles' new keys (DESIGN 40.7): alt+o `tiles_reorder`, alt+p `tiles_pause_all`, alt+a `tiles_sound` in `[keys.tiles]`; mpv 0.42's input.conf and blik's tiles keymap bind none of them. Against: three more keys taken from what a tile's mpv would get (none bound there by default; a user's input.conf may bind one, which then never reaches that mpv). | T-364, T-365 | house style "every mouse action has a key" |
| D-364 | 2026-11-24 | A clip tile whose frame is unknown is anchored at every barrier op, not only a screen shown (T-372, amends D-312): at the op's frame that tile gets one exact seek to the frame it is on, and a step it would take is an exact seek, so its count starts again and the ring keeps the steps that follow. Why: on testpc under the full video suite a tile's frame 1 rendered while blik's `time-pos` still named 0, 0 drops (`time-pos` comes from libmpv's event queue on the calls thread, the new frame from the render on the window thread, and nothing orders the two), so its count stopped while playing and nothing anchored it until the next seek: no step from the ring after the pause (3 of 15 full runs on 0.6.123); at 4x every wrap of the whole-clip loop shows it (clipback's case, journal 0406). Against: an op on a stopped tile takes one exact seek longer (tens of ms) and that tile still keeps nothing until the op; a step on it is a seek, which decodes from the keyframe. Not taken: accepting `time-pos` one frame behind (a render libmpv did not mark as a redraw would then be filed one frame off, and nothing in blik would stop that count); a pending frame confirmed by a later `time-pos` (a new state, and it tells a late `time-pos` from an unmarked double render no better). The owner's pick, 2026-11-24. | 27 | T-372 |
| D-365 | 2026-11-25 | An SVG's embedded raster picture (`data:` PNG / JPEG / GIF / WebP) is decoded by blik, under the decode ceiling by its header size and the image crate's limits, and handed to resvg as a PNG blik wrote (`ImageKind::PNG`); a nested SVG goes to usvg as before; a picture blik cannot decode draws nothing in its place (T-377, amends D-320). Why: resvg 0.44 decodes with its own older parsers (zune-jpeg 0.4.21, png 0.17.16, gif 0.13.3, image-webp 0.1.3) while blik checked the size with the image crate's newer ones, so the size checked need not be the size decoded (T-299's class, auditer's review 2026-11-24); a PNG blik wrote has one reading. Against: each embedded picture is decoded twice (blik, then resvg's png 0.17 on blik's PNG) and encoded once, more CPU and a second buffer at the picture's size while an SVG draws; an animated GIF or WebP inside an SVG shows its first frame (resvg drew only that already). Not taken: refusing the formats whose parsers differ (every raster format resvg takes differs, so no embedded picture would draw). The owner's pick, 2026-11-25 ("blik decodes, hands a PNG"). | 34 | T-377, journal 0411 |
| D-366 | 2026-11-25 | Each blik feature alone is linted: `just clippy-features` (scripts/clippy-features.sh) runs `cargo clippy -p blik --all-targets --no-default-features --features F -- -D warnings` for every feature in crates/blik/Cargo.toml [features], timed, in every release beside `just deny` and `just unsafe-check` (T-383; replaces its done-when's `just test-features` in the release). Measured 2026-11-25: 13 features in 38 s warm, about a minute cold. Past 5 minutes the owner's rule applies: it runs only for a release whose diff since the last tag changes a feature gate (a `cfg(... feature`, `cfg!(... feature` or `cfg_attr(... feature` line) or a [features] table. Why: the `video` build without `ipc` failed to compile from T-332 (a669807) to T-383 and `ipc` alone warned, while `just clippy` builds only the package's set and the minimal one. Against: lints, not tests, per feature (`just test-features` stays for a feature's own tests, by hand), so a feature alone that compiles clean but behaves wrong is not caught; and a feature pair (two of the 13 together, not the package's set) is never built. The owner's picks, 2026-11-25 ("Fix + clippy each feature", and "Only when cfg lines change" for a run over 5 min). | CLAUDE.md Release / Tests | T-383, journal 0411 |
| D-367 | 2026-11-25 | 0.6.124 is never tagged or installed on its own: its owner test (H-168's three tile scripts) runs on 0.6.125 with that version's own script, and v0.6.125 is tagged once all of them pass (as D-341 R13 for 0.6.114 .. 0.6.119). Why: the owner runs the H item later and asked for one install. Against: no tagged 0.6.124 to go back to; a fault the tile scripts find is fixed in 0.6.125-2 or 0.6.126, not 0.6.124-2. The owner's pick, 2026-11-25 ("Test all in 0.6.125"). | - | H-168, journal 0411 |
| D-381 | 2026-11-26 | The session reads the event log's digest itself (DESIGN 43.4, T-400): the log is numbers and fixed words by construction and the digest's guard stops on any other token, so no record-level data about the owner's files reaches the session; the owner checks with `grep -c / ~/.local/state/blik/events.log` (0). Against: the session sees when blik was used and which kinds of files | T-400, D-380 | the owner, 2026-11-26: "Session runs the digest" |
| D-380 | 2026-11-26 | (AMENDED 2026-12-23 by D-449: off from 0.7.0, the first public version.) blik's event log (DESIGN 43, T-399): `state_dir()/events.log`, one line per event (start, shown, video, tile, stall, minute, quit, panic) of numbers and fixed words only, one O_APPEND write a line, 1 MB then one old file. `[log] events` defaults to true while blik's version major is 0 and to false from 1.0, where only an explicit `events = true` turns it on. A write error is said once and stops the log for that run, never blik. Against: a usage log written by default on development builds | T-394, T-399, D-381 | the owner, 2026-11-26: "Logging only for development version, possible to do in public release, but only when excplitely set" |
| D-383 | 2026-11-26 | The tiles window starts with its bar hidden (T-403, DESIGN 40.2; the media library organizer's round 0374 item 2): `--tiles-bar-hidden` starts the bar's hide mode with the bar already hidden; the pointer in the edge's 36 px shows it and it hides 3 s after leaving, as D-371 / D-376 have it. It needs the hide mode: with `[video] tiles_bar_hide_secs = 0` the flag is a usage error (fail loudly). Feature word `tiles-bar-hidden`. Against: a flag where a config key could do; a controller passes flags per start, and the owner's ask is per start | T-403, D-371, D-376 | the owner, 2026-11-26: "request for blik, option to start with the bottom bar hidden"; "Both in 0.6.131" |
| D-384 | 2026-11-26 | HDR videos tone-mapped with `hable` by default (T-404, B-91): `video::Video::new` sets `tone-mapping=hable` on every viewer, tile and collage core before `config-dir` / `config=yes`, as D-326's `ao`, so a `tone-mapping` line in the mpv.conf of blik's mpv folder (`~/.config/blik/mpv`, or `--mpv-config=DIR`; never the user's own `~/.config/mpv`) wins, and so does a `--mpv-profile` (applied after the start). SDR is untouched: gl_video tone-maps only a source brighter than the screen (B-91: SDR byte-identical twice). The clip compare's screens no longer set `tone-mapping=bt.2390` themselves: they keep `hdr-compute-peak=no` (what holds every tile on one tone-map, D-292) and show the viewer's curve. The grid's keyframe cores (`config=no`, software) are not playback and stay as they were. Against: blik's HDR no longer equals `mpv --vo=gpu`; hable darkens and desaturates a little (mpv's man page) and is measured on two HLG clips only (no CC0 real PQ clip, D-222); the PQ clip's saturated blue stays 56 levels off; the exact match is DESIGN 32's libplacebo build after the release (D-306) | T-404, T-401, B-91, D-179, D-292, D-326 | the owner, 2026-11-26: "go ahead, hable for HDR"; the clip screens' curve (R1) by approving the plan |
| D-385 | 2026-11-27 | blik keeps `PWD` only while it names its cwd (T-407): libmpv makes a relative file name full with `$PWD` before the real cwd (mpv misc/path_utils.c `mp_getcwd`), so a start with a cwd and an old `PWD` played nothing from a relative name. `pwd_follows_cwd` runs first in `main`, before any thread: an absolute `PWD` that is the cwd by another name (a symlink) stays, any other becomes the real cwd, as a POSIX shell's `cd` keeps it. Not taken: absolute names at each `loadfile` (the T-407 row's first wording), because blik matches the names libmpv reports back against its own (T-353's `stray_of`), which a relative list would then miss; blik's names stay as given everywhere, and programs blik starts see a `PWD` that is their cwd | T-407, T-353, D-307 | h176's replay (journal 0426); the mechanism the session's, within T-407's agreed check, 2026-11-27 |
| D-386 | 2026-11-27 | An owner test that compares a look (blik against mpv or another player) opens both at once, side by side, each paused on the same frame, never one after the other; the owner judges them next to each other. Its replay starts both and checks both paused there | CLAUDE.md owner tests, D-096, D-353 | the owner, 2026-11-27, on h177: "I wanted to compare blik's window next to mpv side by side. but h177-hdr.sh written in a way that I have to quit blik to start mpv" |
| D-387 | 2026-11-27 | blik's screenshot of an HDR video (T-409): mpv renders a screenshot under libmpv's render API in software, without HDR tone mapping (RESEARCH_libmpv section 2), so blik's window is tone-mapped and its screenshot overblown. Now: when a screenshot is taken on an HDR video, the status plate says it is not tone-mapped, and the limit is in blik's docs (T-409, with T-369's release; moved to 0.6.137 ahead of T-369, D-394; built 2026-12-19, journal 0450: mpv's "Screenshot:" log line, which a key, uosc's menu and a socket all write). Later: blik renders its own tone-mapped HDR screenshot beside the libplacebo build after the public release (T-410, M) | T-409, T-410, T-405, D-384 | the owner, 2026-11-27: "Limit now, own later" |
| D-388 | 2026-12-14 | The three neighbour projects public_release_standard relabels (its D-064, the owner's ruling of 2026-11-29: they go public under the owner's other account, which the Pulecz account never links to) are written only as their labels in every tracked file and commit message from now on: "a media library organizer", "a video re-encoder", "a video analysis engine". The names already in the tree are fixed before blik's first push, from release-check's `FAIL name:` list (T-413, done 2026-12-22; `just names-check` keeps them out); the history keeps them until scrub-history replaces them at the push. Once those projects are public, their asks reach blik as public issues, answered by the owner's Pulecz account in the owner's words; no sibling handoff goes between the repos then. Against: a label reads longer than a name ("a media library organizer's tiles"), and an old row and a new one name the same project two ways until T-413 | T-413, D-170, D-172 | public_release_standard handoff 2026-11-29 (its D-064, base e768215) |
| D-389 | 2026-12-14 | A tiles window takes up to 99 tiles (T-416, DESIGN 25): `tiles::MOST` 9 -> 99, so a controller's 10th and later `--tile-into` helpers join its window, where the 10th opened a second one; `[video] tiles` takes 1 .. 99; `blik-tile-open` refuses the 100th ("blik-tile-open: 99 tiles at most", `tiles::room`); the clip screens keep 9 clips a screen (`clip_screens::MOST`). Feature word `tiles-most-99`, tied to the number at build time. No resource sets 99: it is the media library organizer's own range (its count per layout, 12 on the owner's 3440x1440); each tile is its own core, socket and texture, and how many stay smooth is a measure (T-417), never a refusal. Against: dozens of cores in one window can run out the memory or the GPU long before 99, and nothing in blik warns; the controller warns past blik's measured count, which T-417 has yet to give | T-416, T-417, D-226, D-255 | the media library organizer's handoff 2026-12-09 (the owner, walking it: "same thing 9 opens and 10th opens in new blik window, I don't want that"); the plan approved 2026-12-14 |
| D-390 | 2026-12-14 | A refused `button_add` replies `invalid parameter: <reason>` (T-419, DESIGN 40.5), the reason as `--verbose` prints it; mpv's word first, so a controller matching the prefix still matches; the socket's other errors stay bare. Feature word `button-add-reason`. With it, `load_icons` answers true only from the pass after it queued the icon font (egui binds it then; `has_glyph` answers false for an unbound family), which its doc already said. The media library organizer's refusals of 2026-12-07 are not reproduced on 0.6.133 (twelve lines in one write all taken, empty window and with a tile playing): their cause is T-431's. Against: a reply longer than mpv's, and a controller comparing the whole string breaks (blik's own suites did, and were changed) | T-419, T-431, D-361, D-377 | the media library organizer's handoff 2026-12-09 item 3 |
| D-391 | 2026-12-18 | SUPERSEDED 2026-12-23 by D-441: the watch is out. D-316's heal checks before it keeps software decoding (T-438): two black reads in a row on a hardware decoder switch the core to software for one more read, at least 0.5 s after the switch and on software (`hwdec-current` `no`). Black there too: the video's own black, the core goes back to its `hwdec` option (read before the switch) and watches again from the next file. Lit there: hardware again for one read; lit on hardware: the video's black, the same; black on hardware: software for the core's life, and only then a line on stderr (`hardware decoding (<decoder>) drew black frames where software decoding drew the picture; this player decodes in software from now on`). The steps before the verdict go to the core's log and, with `--verbose`, to stderr; no line names a task id. Why: the owner's film opens on 2.52 s of black (ffmpeg blackdetect, 2026-12-18), both reads fell in it, and 0.6.134 switched a working VA-API core to software for the core's life, every later video of that window included, with a line that said "(T-285)" to a user (the owner, 2026-12-18: "why do we mention T-285?"). D-316 had named this risk (a video that starts on black) and taken it. A broken decoder reads black whatever the video does; a dark video reads black whatever the decoder: comparing the two decoders on the same core tells them apart, where a longer wait cannot (an opening's black has no bound). Against: a broken core shows black about 2 s longer (three legs of 1 s each, the last back on the broken decoder) before the verdict; two decoder switches more on a dark opening (each a decoder restart in mpv, no frame lost in the rig's clips); a video that turns lit between the hardware reads and the software read and dark again before the second hardware read is judged a broken decoder (two cuts within about 2 s of the start). Not taken: a longer black run before the switch (a film's black opening can run 10 s and more, and the broken core shows black that long); a lit-share bar per video (no bar separates a night scene from a black frame); dropping the heal (T-287's mechanism is still open, D-317) | D-316, D-317, T-285, T-438, T-287 | the owner, 2026-12-18 (the plan's step 4, approved) |
| D-393 | 2026-12-18 | blik raises its soft limit on open files to 8192 at start (the hard limit permitting), and a tiles window refuses a tile two tiles short of the limit (`blik_core::tiles::files_room`). Each video tile holds about 16 files (testpc: 85, 165 and 277 open with 4, 9 and 16 tiles); at the 1024 a systemd unit hands down, the 59th tile took the whole tiles window down (`XIO: fatal IO error 24 (Too many open files)`) four times in four ladders, and at a soft limit of 300 the 17th did, as the count predicts. D-389 promised 99 tiles; 99 need about 1605. 8192, not the hard limit (524288 on Arch): a library that closes every descriptor up to the limit before a spawn stays cheap. Against: a library waiting with `select` breaks on a descriptor past 1024; reached only past about 62 tiles, and checked by T-417 runs past that line | T-417, D-389 | the agent, 2026-12-18 (a shipped crash; plan step 5) |
| D-394 | 2026-12-19 | T-369's rulings, its plan's start: (1) the blik-only video tile draws blik's row (T-366), a bottom timeline (click or drag to seek, the time on hover, in the picture slideshow line's look) and a volume control, no thumbnail preview ("no preview needed at base"); (2) the uosc side puts blik's buttons in uosc's `controls` line, each sending `script-message-to` blik's client, which the tile core handles (grid, info, close, maximize, sound here); (3) judged by measures on testpc's rig (a click to its effect in ms; the window's CPU and dropped frames with 4 and 16 tiles while the pointer moves) and then an hNN side by side on the owner's DP-1; the owner picks, the other UI leaves video tiles; (4) 0.6.137 ships T-465, T-464, T-314 and T-409 first and T-369 gets its own session (T-409 leaves D-387's "with T-369's release"). Against: the blik side lacks uosc's preview, so the comparison is not feature for feature; a `controls` line in the organizer's own uosc.conf and blik's override one another. | T-369, T-366, D-360, D-387 | the owner, 2026-12-19 (AskUserQuestion: "Row + timeline + volume, no preview needed at base", uosc controls + messages, measures + side by side, release first) |
| D-392 | 2026-12-18 | Declined: blik's socket answering before its window maps (the media library organizer's ask of 2026-12-14, point 2: its bench of that night). The socket is bound and listening before the toolkit starts (main.rs, before `run_native`), so a client's connect succeeds at once; what waits for the window is the answer, because every command acts on the app (its list, its player, its window), which exists from App::new. Why: an answer before the app would either queue commands and say success before they ran (a lie to the controller: a refused `loadfile` or `button_add` could not be refused) or answer only the commands that need no app, and the organizer's request would still wait on its `loadfile`; the picture would show no sooner either way, as the organizer says. The time it waits is the start to the map, T-439's. Against: the organizer's `post_ms` stays tied to blik's map (1.3 to 1.5 ms before it on testpc), so its answer comes 230 ms after mpv's until T-439 cuts the start; measured since (B-95): blik's start maps at 52 ms on testpc, and the wait is the organizer's 22 setup commands, each awaited, one window frame each, all answered in one frame (45 ms after the spawn) when sent at once. Not taken: a pre-app command queue (the lie above); binding later (connects would fail and the controller retry) | T-439, D-390, D-212 | the owner, 2026-12-18 (the plan's step 5, approved) |
| D-382 | 2026-11-26 | A controller's button greyed on one tile (T-402, DESIGN 40.5; the media library organizer's round 0374 item 1): `["blik", "button_state", ID, "off" | "on"]` on a tile's own socket changes only that tile. Off draws the button grey and its click sends nothing, in the row and the more list alike; the state holds until the controller changes it, a new file on the tile included (the controller sends at each file and rating change, so no stale-state reset is needed and nothing flickers on a file change); an ID no `button_add` made is an error reply. Feature word `button-state`. Against: a state the controller forgets to send at a file change stays wrong on that tile until it does | T-402, D-361, D-377 | the owner, 2026-11-26: "Both in 0.6.131" (the organizer's ask: "when a media is already 5 starts, there is no point of having rate up button right?") |
| D-395 | 2026-12-19 | T-369's pick after H-183, the owner's rulings: the owner picked uosc's line for now ("slightly better at this point": blik's 4 px line too thin, no feedback on a press, uosc more polished; the volume bar at the right not needed, the wheel over a tile does the volume). The pick is judged again on B-98's numbers (bench_kit's run on testpc), a tie included, when they come. If blik's UI wins, `tile_ui` defaults to "blik" in the release that brings the first polish round (a thick line, press feedback; T-472, T-473), and uosc's tile mode is removed after the owner's look; until then both UIs are polished (T-472 to T-475, /design rounds) | DESIGN 40.10, D-394, T-369 | the owner, 2026-12-19, on H-183: "both views need polish and design"; the B-98 run through bench_kit; the default flip after the first polish round |
| D-396 | 2026-12-19 | T-369's pick, on B-98's numbers (testpc, bench_kit's run): blik's own tile controls are chosen over uosc's line. The clicks are equal (p50 within 0.74 ms, both near 79 ms), blik's window uses less CPU (6.09 against 8.99 % at 4 tiles, 18.43 against 30.26 % at 16), neither drops a frame. `tile_ui` defaults to "blik" in the release that brings T-471's fix (blik's row lost one click in every B-98 window) and the first polish (T-472 press feedback, T-473 a thick line), T-476; uosc's tile mode is removed after the owner's look at that release, T-477. T-474 (uosc mode's doubled controls) is dropped | DESIGN 40.10, D-394, D-395, B-98 | the owner, 2026-12-19: "blik wins, the cpu usage speaks for itself, the times are similar, we need to focus T-471, because misses are an issue" |
| D-397 | 2026-12-19 | T-447 (the owner's H-175 take), amending D-360's "hidden 2 s after it stops": a tile's row and its timeline strip stay while the pointer rests on either (their 2 s count again from each frame the pointer is on them), and a move under 3 pt from where the last counted move ended is no move, so a hand resting on the mouse neither wakes a hidden row nor keeps a shown one. A click on a button the pointer rested on past 2 s was lost to the tile under the row (rowclick on desktop and testpc: the press 2013 and 2020 ms after the last move, `tile 3 (no row ...)`) | DESIGN 40.4, D-360, D-396 | T-447's done-when; journal 0456 |
| D-398 | 2026-12-19 | AMENDED 2026-12-27 by D-503: only a pointer on a tile's buttons holds the bar, and nothing on a tile opens it. T-471, amending D-371's hide ("that many seconds after the pointer leaves"): the tiles bar also holds while a tile's button row shows, so its hide (a reshape of every tile, D-376) never comes while the pointer works a tile; it hides `tiles_bar_hide_secs` after the pointer left it and the last row hid (2 s after the pointer stopped, D-360, D-397). The h168 route's lost pause click (0.6.138, 0.6.139, 0.6.140's first replay): `tiles bar away` reshaped the grid 18 px down between the route's read of the row and its press, which landed 4 px above the moved button (`tiles press MBTN_LEFT at 3253,229: tile 2 (the row on tile 2 ...)`, pause at y 233); a person aiming at a row meets the same jump | DESIGN 40.2, D-371, D-376, D-397 | journal 0456 |
| D-399 | 2026-12-19 | (AMENDED 2026-12-19: the tag no longer waits for the owner's install.) A release is tagged without asking the owner: once the package is built and its suites and replays are green, the agent tags vX.Y.Z on the commit the package was built from, whether or not the owner has run `sudo pacman -U` yet. No owner item asks for an "ok" for the tag; the owner's word that something looked wrong still holds the tag back. Rule 9's confirm is this standing one | docs/working-rules.md Release, D-297 | the owner, 2026-12-19: "0.6.140 installed, tag it, don't ask next time"; amended on 0.6.141: "what is the point of me installing and only then you tag, just tag it straight away" |
| D-400 | 2026-12-19 | Round 1 of blik's own tile controls: each tile's bottom strip holds previous, back, pause, forward, next, a 24 pt band with the elapsed and remaining time, and a sound icon whose rising slider sets the volume; the top-right row keeps the controller's buttons, grid, info, big, maximize, close; every press orange (PRESS-B), info orange while its panel is open; a controller's instant button shows its answer words in a plate, a slow one a ring stepping a quarter a second until the answer or a timeout. Rejected: the shade (EXTRA-1), one plate behind the row (EXTRA-3), the pulsing outline (WAIT-B) | 40.11 | the owner on H-185, the canvas's Round 1 page |
| D-401 | 2026-12-19 | A big UI change is drawn on a canvas and built only after the owner approves the drawing; the picks become TASKS rows that wait on that approval (T-475's "never code straight from the canvas", made a gate) | 40.11 | the owner: "these are big asks so always canvas first, only after approve build" |
| D-402 | 2026-12-19 | The single view gets blik's own controls after the tiles, behind a switch like `tile_ui` (`single_ui = "uosc" or "blik"`), uosc the default until blik's are polished; designed on a canvas first (D-401) | 40.11 | the owner on H-185: "fix tiles now, but we have to fix single too" |
| D-403 | 2026-12-19 | Round 2 of the tile's own controls approved as drawn (R2-1 .. R2-6: 24 pt strip buttons, one dark bar, back and forward first into the more menu under 480 pt, the slider shortened below the row, PRESS-B's amber, a 3 s "no answer" plate); its builds (T-472, T-473, T-479, T-480) wait on the organizer's reply to blik's handoff of 2026-12-19; only T-478's bug fix ships before it | 40.11 | the owner on H-186 |
| D-404 | 2026-12-19 | A controller's answers to its buttons (T-481, DESIGN 40.12), the media library organizer's reply of 2026-12-19 to blik's sketch: `button_add`'s flags after MESSAGE in any order, each once (`keep`, `slow`, `slow=N` with N 1 .. 120 s, a bare `slow` 15 s); a click on a slow button rings until `button_done` or the wait, and a second click meanwhile sends nothing; `["blik", "button_done", ID, TEXT]` (`fail` last for the warning look, 3 s) on the socket the click went to ends the ring and shows TEXT 1.5 s, for instant buttons too, and one past the wait replaces the "no answer" plate; TEXT 1 .. 60 characters, refused past with its reason; `button_state ID lit | unlit` beside `on | off`, independent, held through file changes as on / off (D-382), grey over lit. One feature word, `button-answer`. Against: one word keeps the controller from `lit` until the ring and plate ship; a controller that never answers leaves its button dead for the wait; 60 characters cut the organizer's longer notes (it cuts them, as labels at 40) | T-481, D-400, D-403, D-382, D-390 | the organizer's handoff of 2026-12-19 with the owner's picks there ("Warning look", "[the media library organizer], per button", "Box for clicks"); the plan approved by the owner, 2026-12-19 |
| D-405 | 2026-12-19 | A tile's `shown` line (T-486, DESIGN 25), the media library organizer's ask of 2026-12-19: under `--verbose`, one line per item a tile makes current, at its first drawn frame, in the window's form (journal 0441), `index` the tile's `playlist-pos`, `asked` the window's receipt of `blik-tile-open` for the first item and the core's `start-file` for the next. A helper's tile sends it as a `blik-shown` event on the helper's window connection, whatever the window's `--verbose`, and the helper prints it on its stdout (a helper's window has none); a tile the window opened prints `blik: tile N shown ...` on the window's. Feature word `tile-shown`. Against: one more line per item on that connection; `asked` from `start-file` leaves out the controller's wait before it (its own send time gives that); a helper started without `--verbose` prints nothing | T-486, T-418, D-227 | the organizer's handoff of 2026-12-19 (its "New ask"; the owner, quoted there: "we need maximum debug logs to polish before public release"); the plan approved by the owner, 2026-12-19 |
| D-406 | 2026-12-22 | A tile's sound button flips what its icon shows (T-488, DESIGN 40.4 and 40.10), on the top-right row and on the strip: the tile that has the sound (the focused one under `tile_sound = "focused"`, any under "all") is muted or unmuted, as `m` there (mpv's `cycle mute`; its own mute follows it, D-269); under "focused" another tile's button gives that tile the sound (the focus moves) and clears its own mute, so it is heard; under the default `tile_focus = "pointer"` the tile under the pointer already has the sound, so its button mutes and unmutes, and the taking case is `tile_focus = "click"`'s. The icon is a crossed speaker while the tile is muted; the words say what a click does ("mute (m)", "unmute (m)", "sound here"). Until now the button under "focused" only moved the focus, and on the focused tile did nothing. Against: a tile muted on purpose loses that mute when its button takes the sound (its `m` sets it again); the row's sound button leaves with uosc's mode (T-477), the strip's speaker keeps the rule | T-488, D-269, D-403 | the owner, 2026-12-22: "clicking on the sound icon in the bottom tile bar should mute", then "I don't mean the BOTTOM bar I mean the sound icon in the tile"; the plan approved by the owner, 2026-12-22 |
| D-407 | 2026-12-22 | A control's states come from the palette by one rule (T-441, DESIGN 35.2): `Palette::states(ground)` moves the ground toward `text` by a share (resting 11 %, hovered 17 %, pressed 24 %, a divider 17 %, the line around a hovered button 60 %) or toward `accent` (selected, 30 %), and every word on a state is `text`; egui's widgets, the tree's rows and the palette's lines take them, so a theme that names its 15 roles has its states too. A control that takes a file away (`trash`, `delete_permanent`, a controller's button with the trash icon) draws in `alert` (T-445). Kept apart: a tile's strip and its amber press (D-403), which sit on a video in every theme. | Against: three greys egui picked by eye were right for the dark theme, and a rule moves them by up to 3 of 255; the tree's hover goes from 45 to 63. Rejected: state roles in the theme file (six more keys each owner theme would have to name, D-324's complete-or-refused rule). |
| D-408 | 2026-12-22 | The grey theme and the plates (T-455, DESIGN 35.2): a fourth shipped theme, `grey`: canvas and grid #777777 (18 % grey), panel and plates #161616. No text reaches 7:1 on a mid grey (4.7:1 at most), so no line sits on the canvas or on a picture: every one blik writes there (the waiting and the empty line, the compare's, the grid's corner lines, the marked count, CULL ARMED, SLIDESHOW, the damage note, the crop's size, a start text) goes on the status line's plate (`style::plated`, D-150), in every theme; the 1 px text shadow is gone. The line around what the pointer is on goes further toward the text where 60 % is under 3:1 (D-407's rule on the grey). | Against: on the dark theme the badges get a plate they did not have, a darker patch over a picture. Rejected: text that flips to black on a light ground (4.7:1 at most, and unreadable over a dark picture) |
| D-409 | 2026-12-22 | An information line on the status plate stays max(1.5 s, 0.25 s a word + 0.5 s) (T-451, DESIGN 35.2), a path's parts counted as words, instead of 5 s for every line (H-59). An alert, a question and a progress line (` ...`) stay as before. | Against: a two-word line is gone in 1.5 s, so a glance away misses it, where it had 5 s. Rejected: 5 s as the least (the owner in H-59: "it stayed on for too long") |
| D-410 | 2026-12-22 | What floats over the window, and what shows where no picture is (T-450, T-459, T-443; DESIGN 35.2). A picture on its way is silent for 1 s, then its line shows with a still hourglass; a grid cell and compare's panes the same; one wake at the second's end, no frame loop. A picture that cannot open keeps its amber line (D-150) and gets Reload (`reload`, F5 in the viewer and the grid) and More information (`i`, in place of the facts it does not have): a box with the place and the decoder's whole error, c copies it. A dialog and a floating list name their level (`style::Level`), which gives a two-layer shadow; clippy refuses an `egui::Modal` made elsewhere. | Against: for up to a second an empty canvas says nothing, where the line said it was at work; F5 is mc's copy key, so a later mc profile (DESIGN 11) has to move one of the two; a URL's box names its last part and host only, so a wrong path in the middle is not shown. Rejected: a turning mark (a frame loop for as long as a slow disk takes); the buttons in the middle of the window (T-302 took the words out of there) |
| D-411 | 2026-12-22 | The viewer's zoom steps and limits, loupe's numbers (T-452): a zoom key x1.5 a press and x1.1 a repeat while held, a wheel's detent x1.3, a touchpad 0.5 % a pixel; the most 20 screen pixels a picture pixel, the least 16 px of the short side, the base scale always inside; an input past a limit stretches the picture by the way past it to the power 0.3 (twice at most) and it comes back in 200 ms. With `[mouse] click_navigates = false` a double click goes to 2.5x at the pointer and back to fit. A key holds the middle of the window, where it moved a panned picture off it. A strip's and the collage's zoom stay as they were (x1.1; T-085, D-141). | Against: x1.5 skips sizes x1.1 stopped at, so an exact size is a job for the wheel or a held key; 0.05x to 50x of fit is gone, so an icon that fits at more than 20x cannot be enlarged past its fit. Rejected: loupe's 200 ms ease on every step (blik answers a key in its next frame); x1.5 for a held key's repeats (the whole range in a third of a second) |
| D-412 | 2026-12-22 | A picture's strip (PIC-A, H-190; T-483, T-449, T-457; DESIGN 44.1): the video strip's bar on every picture, in a tile and alone in the window, with no setting to turn it on (`[view] picture_strip = false` turns it off): previous, pause, next, the band is the place in the folder, the slideshow's seconds at its right. The band's hover shows that place's thumbnail. Back and forward have no meaning on a picture and their two places stay empty (ONE-2), so next does not move under the pointer when the list goes from a picture to a video. The picture under previous and next on hover is off (`[view] strip_neighbour_preview`). It hides as a video tile's does, 2 s after the pointer stops. | Against: the same band means time on a video and place on a picture; in a folder of 10,000 a pixel is about 19 pictures; two empty places look like missing buttons. Rejected: the strip behind `single_ui` (that switch keeps uosc's polish, and uosc never draws on a picture; the owner's question, 2026-12-22); ten pictures a press on back and forward |
| D-413 | 2026-12-22 | The end of a folder (CARD, H-190; T-458; DESIGN 44.2): no card in a slideshow. Next on the last picture, and previous on the first, put up a card that always says where the list ends and what the same key does a second time; `[view] list_end` = `folder` (default: the next folder beside this one that holds pictures, its name and count), `first` (round to the other end) or `stop`. Only a fresh press goes on, never a held key; any other key drops the card. | Against: a second press by habit leaves the folder, which the silent stop never did; `stop` gives that back. Rejected: a card in the last seconds of a slideshow picture (over the picture for half its time) |
| D-414 | 2026-12-22 | The loupe in both forms (LOUPE, H-190; T-461; DESIGN 44.3): one key steps off, panel, lens, off; `[view] loupe` = `both` (default), `panel` or `lens` says which it steps through. The panel sits under the histogram, or alone at that corner while `i` is off; the lens rides beside the pointer and needs no `i`. | Against: two forms of one thing to keep; the lens covers part of what it is compared with. |
| D-415 | 2026-12-22 | The single video's controls (ONE-A, H-190; amends D-402; T-495 to T-498; DESIGN 44.4): one strip, 32 pt high at every window size, the tiles' code, on videos behind `[video] single_ui` = `uosc` (default) or `blik`. Pictures have theirs without it (D-412). uosc's title bar and stream heat map have no twin. | Against: until the switch is turned a video and a picture in one window look different; about four rows of work for what uosc does today. Rejected: ONE-B, uosc on videos for good; ONE-C, a floating plate over the subtitles |
| D-416 | 2026-12-22 | The filter and bursts (RATE, BURST, H-190; T-462, T-463): one filter with two hands, icons to click and a typed line with its syntax list, each showing what the other did; the media library organizer's grammar, so it is one language in both. Bursts fold in the grid only behind a switch, off at first; a key acts on the shown picture, never on the hidden ones. Both change the grid, so they are built after canvas round 4 (T-499). | Against: a bar takes 40 px of the grid while a filter is on; a typed language has to be documented; a folded picture can be forgotten |
| D-417 | 2026-12-22 | Themes (T-493, T-494; amends D-408): the grey theme's canvas is #606060 (12 % light), it was #777777 (18 %), too bright for the owner on H-191. A theme file of one's own in `<config dir>/themes/` shows in `:` beside the shipped ones and is read again at each pick; `blik theme NAME` prints a shipped theme as the file to start from. | Against: 12 % is no longer the photographer's grey card; a theme file with an error is refused at the pick, in the middle of work, not at the start only |
| D-418 | 2026-12-22 | Every part of the screen is drawn on the canvas before it is polished (T-499, T-500; widens D-401), the Open dialog too though a library draws it; and a setting or a command is done when the manual names it (T-501): a test fails on one that MANUAL.md misses. The owner, 2026-12-22: "let's make claude design artefacts for all of these", "as long as everything is documented and in manual then great". | Against: a drawing for a part that needs nothing costs an hour of nobody's use; a manual is one more file each change touches |
| D-419 | 2026-12-22 | A video alone in the window has blik's own strip by default: `[video] single_ui` = `blik` from 0.6.148 (T-504; amends D-415). The owner on H-194, after both side by side: `b`; "what is the problem of mpv scripts not running? we don't have 'blik scripts' right?". | Against: a script in blik's mpv folder, or in a profile another program hands over (the media library organizer's has uosc and thumbfast), stops running until `single_ui = "uosc"` is set; uosc is years old, the strip a day |
| D-420 | 2026-12-22 | TREE, H-192 (T-515; DESIGN 46.1): `[tree] start` = `places` (default), `root` or `folder`; targets carry their number on their row; `[tree] count_below` is an option, off. The owner: "Tree B by default, but I want A for my config and while we are doing that we can have C as third mode". | Against: three starts to test where one was drawn as the pick; under `places` a folder elsewhere is one step more and Home no longer goes to /; counting below reads every folder under a closed one, slow on a network disk |
| D-421 | 2026-12-22 | GRID, H-192 (T-512, T-513; DESIGN 46.2): `[grid] shape` = `folder` (default: the average shape of the first 50 pictures) or `rows` (justified). Square cells go: a folder of mixed shapes gets them by itself. The owner on keeping them: "not sure about keeping A, it looks like B at first look". | Against: the cell's shape differs from folder to folder; a folder of landscapes can no longer be forced square; `rows` has no columns, so down is the nearest picture below |
| D-422 | 2026-12-22 | GRID-1, GRID-2, MODE, H-192 (T-514; DESIGN 46.3): names off, a key and `[grid] names` turn them on, `name_format` says what stands there in the rename pattern's `{name}` form; a 24 px line below the grid, `[grid] line`; the toolbar's own set in the grid. | Against: a second pattern beside the rename one, with other fields; 24 px less for pictures; the toolbar's buttons change place between grid and picture |
| D-423 | 2026-12-22 | BAR, H-192 (T-516, T-462; DESIGN 46.4; amends D-416, supersedes D-279's four steps of ctrl+f): a bar with icons and a typed line, one filter. The words are the media library organizer's as its code reads them: `date:`, `format:`, `a\|b`; the board had `taken:`, `type:` and `OR`, which it does not know. blik's own: `label:`, `kind:`, `marked:`. | Against: 40 px over the grid while it is up; ctrl+f no longer steps to "rated" with one key (alt+f still does); two programs' words must be kept the same by hand |
| D-424 | 2026-12-22 | BURST, H-192 (T-463; DESIGN 46.5; amends D-416): open by default with an amber line that joins the pictures, folded by a key or by `[grid] bursts`. Judged by EXIF's taken time, neighbours at most 1 s apart (`burst_gap_s`), 3 pictures or more; without EXIF by the file's modification time, drawn dashed because it is a guess; never by ctime. ctrl+g swaps the marks inside the burst. The owner: "It also better to have such line indicating they are probably burst photos, if there is a mistake". | Against: the taken time of every picture must be read, also for a user who never shoots bursts; three pictures in three seconds by hand count as one; a plain copy resets the file time and can look like a burst up to 50 pictures |
| D-425 | 2026-12-22 | INFO, H-192 (T-506; DESIGN 45.1): the `i` panel with names and two groups; `[info] shows` = `full` (default), `short` or `both`. | Against: as high as before; the one who used the short view must set `both`; the first `i` shows more than it did |
| D-426 | 2026-12-22 | RIGHT, TARG, FIRST, H-192 (T-507; DESIGN 45.2, 45.3): a right-click menu on a picture, in the grid and on a single video; the tree's nine targets as rows of its own menu, no submenu; four distinct little pictures in the first-start question. | Against: two ways to open the menu, by `click_navigates`; the tree's menu is 14 rows high |
| D-427 | 2026-12-22 | CROP, CONV, NAME, RECENT, OPEN, H-192 (T-508, T-509, T-510; DESIGN 45.4 to 45.6): the crop key waits for the picture; a format list to click; the old name over the new; recent folders by name with numbers; recent folders and a preview in the Open dialog. | Against: a crop that starts by itself can come late, when the owner has moved on (Esc ends the wait, so does another picture); a preview on a slow disk comes late |
| D-428 | 2026-12-22 | COMP, COLL, H-192 (T-511; DESIGN 45.7): compare's active side under an accent line, the larger value with a plus; the collage stays as it is, its font follows the rest. | Against: one more line of colour beside the picture's edge while two pictures are judged |
| D-429 | 2026-12-22 | The strip's height is a setting (T-505; DESIGN 45.8; amends D-415's fixed 32 pt): `[view] strip_height` = 32, 24 to 64; the buttons, icons and lists follow it. The owner: "build heigh setting into 0.6.148 T-505 yes". | Against: one more value every part of the strip must be drawn at; at 64 a narrow window drops buttons sooner |
| D-430 | 2026-12-22 | blik unpacks an `.svgz` itself, up to 128 MB of text or `[perf] decode_max_mb` when that is less (T-519). `flate2`, in the tree through usvg and png already, is named directly. | Against: a drawing over 128 MB of text is refused though it might draw; a crate more to keep in step. Rejected: a gzip reader by hand on `miniz_oxide` (checksum and header rules to get wrong); no limit, as usvg has it |
| D-431 | 2026-12-22 | blik sets `XAUTHORITY` to `$HOME/.Xauthority` first thing in `main` when it is unset (T-522): libXau then answers from the environment and never touches the one unlocked buffer that several PulseAudio clients starting at once corrupt. | Against: a variable more for the programs blik starts, though it is the name they would make themselves. Rejected: cores started one after another (slower tiles for everyone, PipeWire users too); pulse out of the `ao` list (no sound without PipeWire); a lock around the start (the call sits inside libpulse) |
| D-432 | 2026-12-22 | The filter bar's keys and places (T-462; DESIGN 46.4; amends D-341 R2 and D-279): Enter keeps, Esc puts back, ctrl+f twice shows all; alt+f after five stars shows all, not 1 again; over a picture in full screen the bar shows only while its line is typed; the command `filter_next` is now `filter_bar`, the old name still reads. | Against: ctrl+f twice drops a long line without asking; in full screen nothing says a filter is on but the place, "3 of 40" |
| D-433 | 2026-12-22 | Bursts as built (T-463; DESIGN 46.5; follows D-424): the taken times are read for the screen only and for the whole list when every burst is folded; a list that is one run of file times and nothing else has no burst; a RAW with its JPEG counts as one picture; a range and an inversion of the marks pass a folded burst's hidden pictures by. | Against: the first alt+g on a large folder on a slow disk waits for all its times (about 9 s for 10,000 over sshfs); a folder that holds one real burst without EXIF and nothing else shows no line; who wants a whole folded burst marked by a range must open it or press ctrl+g on it |
| D-434 | 2026-12-22 | Two corrections to the filter's bar and the bursts (T-462, T-463; DESIGN 46.4, 46.5; follow D-432 and D-433): while the filter's line is typed in, a click on one of the bar's icons leaves the keyboard in the line, and what is typed next is a word of its own; a run of file times less than 0.1 s apart on average is a copy or a download and no burst, where the file system keeps fractions of a second. | Against: after such a click an arrow or `m` goes into the line until Enter; a slow copy of large files still gets a dashed line; a camera without EXIF that writes ten files a second gets none |
| D-435 | 2026-12-22 | The volume's bar on a wheel turn (T-524; DESIGN 40.10, 44.4; follows D-395 and D-415): blik's own slider at the speaker, for 2 s after a wheel turn over the video or a key that changes the volume, on a single video, a view tile and a tile; mpv's bar across the middle is off on all three. D-395 found a standing bar at the right not needed; this one comes only while the volume changes. | Against: it is small and in a corner, mpv's bar is long and in the middle; a tile under 60 pt has mpv's words alone |
| D-436 | 2026-12-22 | Wide colours on screen (T-460): a photo whose profile is wider than sRGB goes to the compositor in BT.2020 instead of being brought to sRGB, through the Wayland colour-management protocol spoken by blik on eframe's own window. Only the picture view, only while such a photo shows, only with the glow renderer; everything else stays sRGB. `[view] wide_colour`: `"auto"` while the compositor says the screen is in HDR (S36: colours are right without asking, but on a plain screen 8 bits over BT.2020 lose up to 6 levels for nothing), `"on"` for a wide screen without HDR, which sway does not tell, `"off"`. Against: BT.2020 at 8 bits has coarser steps, so a sky can band; the whole window has one colour space, so blik's own colours are converted too; on a plain sRGB screen nothing is gained | T-460, D-285, S36 | the owner, 2026-12-22: "Build it, detect HDR, I can enable HDR on this monitor. Philips Evnia 34M2C6500." and "do we even need to detect it?" |
| D-437 | 2026-12-22 | Dependencies (standard rule 20): `wayland-client` =0.31.15, `wayland-backend` =0.3.17 (`client_system`) and `wayland-protocols` =0.32.13 (`client`, `staging`) named in crates/blik, `raw-window-handle` no longer optional. All four are in the tree through winit at these versions, so Cargo.lock gains no package. They speak `wp_color_manager_v1` (DESIGN 30.1). MIT; no network, no build script beyond winit's own. Against: pinned to winit's versions, so an eframe bump moves them too; hand-written protocol code would need none and be ours to keep | T-460, D-436 | DESIGN 30.1 |
| D-438 | 2026-12-23 | Wide colours in compare, and nowhere else (T-527; amends D-436): while the reference, a pinned or the active picture holds colours past sRGB and the screen is in HDR, the whole compare goes out in BT.2020 and its sRGB pictures are converted with it. There colours are judged side by side, and until now `d` on a wide photo took them away. The grid, collage, slideshow fades, spreads and the Vulkan renderer stay sRGB and get no row: the owner called the difference slight and picked the photo without wide colours in the blind test (H-200, journal 0528). Against: an sRGB photo beside a wide one moves by up to 2 levels, since 8 bits over BT.2020 are coarser; its conversion costs time on every upload in such a compare | T-527, D-436, D-136 | the owner approved the plan, 2026-12-23, with the rest closed as not worth it |
| D-439 | 2026-12-23 | An HDR video or photo keeps its real brightness on a screen in HDR (T-526, S37; amends D-384 and D-285 there): the window goes out as PQ in BT.2020, mpv draws PQ, blik's own colours follow with white at 203 nits. `[view] hdr = "auto"` (default) or `"off"`; only for one video or photo alone in the window; `target-peak` is the user's, unset by default. Why: with HDR on, blik still squeezed HDR into SDR, so the one thing the screen can do more was thrown away. `auto` and not off by default: it acts only while the owner has HDR switched on, and there the file's own brightness is what was asked for. Against: sway tells no panel's peak (it says 10,000 nits for every screen), so highlights above the panel are cut by the panel, not rolled off, unless `target-peak` is set; HDR switched on at a desk makes one window much brighter than the rest; blik's letters get slightly thinner edges. Rejected: a peak read from the EDID (455 for the owner's Philips, but a full white screen reaches 254, so one number is wrong in most scenes); an `"on"` without an HDR screen (sway would squeeze it back); a separate surface for the video under the window (egui has none, and the controls would need a second one) | T-526, D-436, D-384, D-285, S37 | the owner asked for it on 2026-12-23 ("T-526 when?") and approved the plan |
| D-440 | 2026-12-23 | The collage stays for viewing: the cull keys 1-9, Delete and u are refused there for good, and the line loses its "yet" (closes T-072, amends D-133). Why: after each key the page would be laid out again and the other pictures would jump while they are compared; the grid sorts with the same keys and shows more at once. Against: from the collage it is w, the key, w again | T-072, D-133, D-262 | the owner, 2026-12-23: "No, let's close it, we will implement it if someone requests it." |
| D-441 | 2026-12-23 | The workarounds for black videos are out (T-529): the watch that switched a black core to software (D-316, D-391), the new texture per size before the first frame (D-305's first half) and the KNOWN mark (D-315). `standard_state` (blending and scissor test off before libmpv makes its renderer and before each draw into a framebuffer) is the fix, held by a unit test that reads the source. The picture under a collage stays unuploaded (D-317), for the 3 ms of a page turn only. D-305's undrawn first take stays: it is about 200 ms, not about black. Why: both routes shown (journal 0535). A tile resized before its first frame, no workaround: black 8 of 8 with blending on, 0 of 20 with it off. The collage page needs Mesa 26.2.7 to fail: 0.6.97 there black in cell 2 (0.015, two of two), the same binary with blending off lit, the new code lit 20 of 20. Against: a black with a second cause heals no more and stays until the file is opened again. Not taken: the watch kept as a net (it read a film's black opening as a fault once already, POSTMORTEM 2026-12-18, and hides the next cause) | D-305, D-315, D-316, D-317, D-391, T-258, T-265, T-279, T-290, T-529 | the plan of 2026-12-23, approved |
| D-442 | 2026-12-23 | Whole videos of any frame rate play in step by time (T-530): `--clip-screens FILE --clips-by-time[=SECONDS]`, or `loadlist FILE clip-screens-by-time [SECONDS]` on the window's socket, feature word `clips-by-time`. An op still names a frame of the reference (tile 1); each tile goes to its own frame at that moment plus its offset, a third field of the list line (`PATH<TAB>LABEL<TAB>OFFSET`, seconds; at the reference's moment T the clip shows its own second T + OFFSET; the reference has none). A clip not begun holds its first picture and starts by itself, one past its end holds its last, the loop is the reference's. A start is staggered by what each clip's picture lies ahead of the moment, and while playing a clip more than 15 ms off the reference runs up to 5 % faster or slower until it is within 4 ms. After an exact jump of 1.5 s or more the next ones on that screen show the nearest keyframe first. The clips keep the hardware decoder, HDR too (D-292 stays for encodes of one clip), and `framedrop=vo`. Why: S38 (journal 0536): exact jumps in hour-long copies take 0.03 to 1.1 s, six 4K ones up to 2.4 s; a player started from its own picture stays 23 ms ahead for good unless its start is held back; two players with the same sound parted by 9 ms in 50 s on this PC. Against: a second meaning of one screen (by frame, by time) that every op has to serve; a step that lands between two pictures of a copy shows its nearest one, up to half its frame away; a muted copy catching up is time-stretched, the one heard as well when it is not the reference. Not taken: time for ffmpegger's clips too (they are judged frame against frame, D-296); a seek for a clip that drifted (a visible stop where a 1 % speed change is not seen); mpv's `--external-file` / `lavfi-complex` (one player for all: one decoder thread chain, no tile of its own); a key in blik for it (T-530 is a controller's, the owner's plan) | D-291, D-292, D-296, D-312, D-364, S38, T-530 | the owner, 2026-12-23 (the plan approved) |
| D-443 | 2026-12-23 | The filter knows a video's languages (T-528, DESIGN 46.4): `subs:` (tracks in the file and subtitle files beside it, as one) and `audio:`, with a code or an English name, `any`, `none`, `und` (a track that names none) and `unread`. The rules are the media library organizer's, down to its own test cases: the shortest code is the one form (`ger`, `deu`, `de`), `pt` finds `pt-br`, a subtitle file is the video's with the longest name it begins with, codes with no two-letter form are not taken (`sdh`, `sub`). Its language table is written into `blik-core/src/languages.txt` from the library it uses. `ffprobe` reads the head of each file (argv, never a shell, `-protocol_whitelist file`), four at once on the filter's own readers, and until a video is read it stays in the list. `unread` is a video that could not be read, since blik has no database where "not yet" could last. A value that names no language is left out and said, the ones beside it stand. Why ffprobe: it comes with mpv's own dependency, a file takes 9 ms here and 13 ms on the NAS with four at once (B-103). Against: one program run a video, 10 to 25 s for a thousand, again for every list; a subtitle file that comes while the filter is on is seen with the next list; `subs:norwegian` finds `no` here and nothing in the organizer until it takes the name. Not taken: libmpv's `track-list` (a player core a file, 0.1 s and more); a Matroska and MP4 reader of blik's own (two formats of many, a parser of foreign files more); a stored index (blik keeps none, D-003) | D-003, D-423, D-434, B-103, T-528 | the owner, 2026-12-23 (the plan approved) |
| D-444 | 2026-12-23 | The files of the public release (T-069): the licence's text is `LICENSE` (was `COPYING`, amends D-129: release-check and every host look for that name); the README opens with who wrote it and compares blik with swayimg, qView and Geeqie on measured numbers, blik's worse ones included; the built-in fonts' licences are in `crates/blik/assets/` and in the package; made-up home folders in tests are `/home/user`; the AUR's PKGBUILD is written from `dist/PKGBUILD` by a script; `docs/public-release.md` has the steps of the day and the rehearsal. This PC's name stays in the files and goes with the history rewrite, by one row of the label map. Against: the README's table ages with every release of the others, and its timings are from one PC; the package now carries four licence texts more. Not taken: a second PKGBUILD kept by hand (two recipes drift apart); the PC's name replaced by hand in 1179 places (the history has it 30,000 times, so the rewrite must do it anyway). | D-127, D-129, D-130, T-069 | the owner, 2026-12-23 (the plan approved) |
| D-445 | 2026-12-23 | The five big source files (input, config, video, video_tiles, main) are SPLIT, not written fresh: ENDS D-293's fresh rewrite and T-109's question. Two halves, each a release: first moves only, every function's text compared before and after by `scripts/moved-only.py` (0.6.154), then the 15 functions over 200 lines cut at their own section comments in the same order (0.6.155). `struct App` stays in main.rs: elsewhere its 323 fields would each need `pub(crate)`. The commands' six lists become one table by a `macro_rules!`, so a command without a group or a phrase still stops the build. Against: the types stay as they grew; `git blame` needs `-C -C` to see past the move; old journals name main.rs for code that lies elsewhere now; a macro is one more thing a reader has to learn. Not taken: a fresh writing (111,000 lines, nothing ships until it matches; docs/module-map.md has the costs); one release a file (five packages with nothing to see). | D-293, D-171, T-109 | the owner, 2026-12-23: "a"; the plan approved |
| D-446 | 2026-12-23 | Where blik is public: the source at https://git.pulec.foo/blik (the owner's public zabagit), a mirror at https://github.com/Pulecz/blik, zabagit first; as bench_kit and auditer. Commits carry the account's noreply address, read from the release clone's git config and never written into a file. Against: the public name is tied to a domain for good (public_release_standard:D-090 weighed that). Not taken: GitHub alone. | T-069, D-127, public_release_standard:D-012, D-090 | public_release_standard, STANDARD.md sections 2 and 3; the owner, 2026-12-23 (the plan approved) |
| D-447 | 2026-12-23 | What an SVG costs is counted before it is drawn (`svg_cost.rs`), all limits in step with `[perf] decode_max_mb`: the text (64 MB at 2048, plain `.svg` too; amends D-430's 128), its elements and attributes, what its entities unfold to, every copy that `use`, `marker`, `pattern`, `mask` and `filter` make, and the layers and patterns alive at one time; 4 billion painted pixels in all. Against: upper bounds, so a drawing that would just fit can be refused (none of 34,809 on this PC is); the numbers are measured on usvg 0.44 and have to be measured again with a new one; time spent on style sheets has no limit. Not taken: a process of its own for each SVG with the system's limits, which would hold time too (a start of about 10 ms each, and the core library would need the program); a limit on the text alone (180 bytes were enough). | T-534 | auditer 079baba7, 2026-12-23 |
| D-448 | 2026-12-23 | A video file opens no other file: libmpv's `access-references` is off for every core, set before the config, so an `mpv.conf`'s own line wins. blik turns it on, for one `loadfile`, for an EDL and for an address the user gave. An EDL's files are looked at first (`edl::check`): no list by its name or by its first 16 bytes, no pipe, no `mp4_dash`, at most 1000. Extends D-211. Against: a Matroska film whose chapters lie in other files plays without them until `access-references=yes` stands in blik's `mpv.conf`; an EDL naming a file of a format that starts with text is refused (two such formats are let through). Not taken: `protocol_whitelist` (auditer tried it, it stops nothing here); refusing every text file named as a video (libmpv would still be asked by its own scripts). | T-535 | auditer 3f382f61, 2026-12-23 |
| D-449 | 2026-12-23 | AMENDED 2026-12-27 by D-508: it is 0.8. The first public release is 0.7.0, called an alpha; 1.0 keeps its meaning (the owner runs out of ideas). Supported: Linux, by packages built from the tag's source and never uploaded from here: the AUR, a Nix flake, a deb (Debian 13 without JPEG XL and libjpeg-turbo's lossless turns, whose libraries are too old there; Debian testing with everything) and an rpm. 0.7 also has a Windows version to try, said to be unsupported: pictures, the grid, the tree, sorting and undo first, videos only if its drawing allows them. Amends D-127 (public only at 1.0), D-130 and D-444 (the same release, now 0.7) and D-151 (its "before 1.0" rows stay before 1.0, no longer before the public release). D-380 (the event log only in development versions) reads "public version" for "1.0", so it is off from 0.7.0. Against: an alpha gets fewer second looks than a finished program; four kinds of packages are four things that break; the screen suites need sway, so no release is checked on Windows by them; auditer reads the Windows code as a second, smaller review. Not taken: Linux alone (the owner wants the Windows readers); waiting for 1.0; Flathub (nobody asked). | D-127, D-130, D-151, D-380, D-444, public_release_standard:D-058, D-059, T-069, T-541 | the owner, 2026-12-23 ("0.7 can be first public release, maybe alpha"; "debian 13 missing features is fine, we can offer debian testing, also rpm"; "let's do windows version") |
| D-450 | 2026-12-23 | The public copy is made, never edited: `just public-copy` writes this repo's whole history into `../blik_public` through `scrub-history` (names and addresses by the owner's lists, this PC's name, the drop list). This repo stays the one that is worked in; `.release-check`, auditer's stamp and the read-through row are committed here too and come across with the next run. The same commits always get the same ids, so a later run only adds, and a run that would change an id is refused; `--anew` was for the time before the first push only, and is gone since (D-527). The order: the copy, `release-check`, the owner's read-through, the last copy, then auditer. Against: a run takes minutes for one new commit, since every commit is written again; the ids depend on three private files outside the repo (`labels.tsv`, and since journal 0551 `blik-words.tsv` with the words and phrases of this repo beside `blik-drop.tsv` with its files and lines), and losing them ends the copy's growth. The rules of `release-drops.py` count too: after the first push they only grow for text that no commit has yet. Not taken: moving the work into the rewritten repo (every note, handoff and id of the past year names the old commits); a fresh repo with one commit, as auditer and bench_kit have it (the owner wants the history); auditer before the read-through (a line taken out afterwards changes every id after it, and the stamp with them). | D-127, D-130, D-446, D-449, T-069, T-107 | the owner, 2026-12-23 ("ok so blik_public and 1750 commits get there, we can clean most of the private things, right?"; the plan approved) |
| D-451 | 2026-12-23 | blik for Windows is one source with Linux: what the two systems do differently is in `os.rs` and three files for what has no meaning there; a question Windows cannot answer is answered "not known". It draws through DirectX 12 (D-456: through OpenGL), keeps its files in Windows' own folders, opens no terminal window, and is built on this PC in a container (`just windows-build`). Against: every change to a path, a file or a window now has a second system it can break, and no suite runs there before T-547; a build of the GNU kind is not what most Windows programs are made with. Not taken: a second front-end or a fork (two programs to fix); Vulkan there (Intel's driver crashed, S18); OpenGL as the default (nothing plays videos there yet, and DirectX is what the drivers are tested with); building on the Windows PC itself (slow, and a release would depend on it); `XDG` folders in the user's home (no Windows program looks there). | D-449, S18, T-541, T-545, T-547 | the owner, 2026-12-23 ("let's do windows version, let's work on it"; the plan approved) |
| D-452 | 2026-12-23 | How people get blik for Windows (T-548): GitHub builds a portable zip from the release's tag, and the README says how to build it with Rust. Portable: no installer, unpack and start; the `lib` folder stays beside blik.exe; settings are in Windows' own folders. The zip lands in a draft release that the owner publishes. Against: it is a binary from us, which public_release_standard:D-058 does not have (its Windows waits); it is not signed, so Windows warns and Smart App Control refuses it; GitHub has to stay the mirror. Not taken: a zip built on this PC and uploaded (nobody could check where it came from); only the source (few people on Windows build programs); an installer, winget or the Microsoft Store (an account and a signature for each); signing by SignPath Foundation, which is free and can follow after the first release, since it asks for one. | D-449, D-451, D-456, T-548, public_release_standard:D-058 | the owner, 2026-12-23 ("GitHub builds a zip, portable exe, and we also add instructions how to build the exe with rust on their own.") |
| D-453 | 2026-12-23 | A list can say how a picture is shown (T-553): a comment line `#BLIK-VIEW turn=90 mirror=1` before an item, which mpv and every older blik skip. The turn belongs to the item's source and is put on where the picture is decoded, so no place that draws one knows about it; the files and the thumbnail cache stay as they are. A write (alt+r, a crop, a marked set) puts what is seen into the file and the item loses its turn; undo gives it back. A line with a mistake refuses the whole list, for a picture shown the wrong way round says nothing about why. Against: a second truth beside EXIF, and a list made before a write is wrong after it, since only its maker can know. Not taken: a turn at the draw, as the key r does (the grid, the collage, the tiles and compare would each need it, and r has no mirror); the turn in a plain tile (libmpv's own window, where EXIF and a mirror do not add up; it says that it does not turn, and the organizer opens pictures in view tiles); a second file format (XSPF, JSON). |
| D-454 | 2026-12-23 | A controller opens a menu on a tile (T-552, DESIGN 49): `menu_open ID TITLE FILE` on the tile's socket, the lines in a file, one event `NAME menu ID KEY` for each menu it took. blik draws it with the list the owner approved for "Open with..." under a search line. NAME is the ID up to its first dash, so blik knows no controller by name. A menu that cannot be shown now (its tile is behind a filled one, a prompt of blik is up) is taken and ends at once with an empty KEY, for a view tile's socket cannot see either. Against: a second way for a controller to draw in blik's window; whoever holds the socket can take the keyboard until Esc. Not taken: the lines as words of the command (5,000 of them in one line); a menu for the bar's buttons (nobody asked). |
| D-455 | 2026-12-23 | Brightness and contrast of what is on screen (T-554, DESIGN 50): alt+1 / alt+2 less and more contrast, alt+3 / alt+4 darker and brighter, alt+0 as the file is; mpv's keys with alt, because 1 to 9 sort. mpv's numbers and arithmetic too (-100 to 100, contrast multiplies, brightness adds), 5 a press, so a picture and a video answer alike. It is gone at the next picture; in compare it stays and is on every pane, as the zoom. Against: a setting that vanishes must be pressed again for each dark picture of a folder. Not taken: gamma, which would lift the shadows better but was not asked for; a line in the panel that says it is on (the status line says it at each press); numbers kept per picture. |
| D-456 | 2026-12-23 | On Windows blik draws through OpenGL by default, as on Linux, and plays videos there (T-543; amends D-451, which had DirectX 12): libmpv has no other way to draw into blik's window. A PC whose driver has no OpenGL 3 gets DirectX 12 and is told why a video does not play. Every library blik uses there is compiled from its own pinned source in blik's container, two of them as files in a `lib` folder that blik.exe can do without. Against: OpenGL is what makers of graphics drivers for Windows test least, so an old driver may draw wrong where DirectX would not (`renderer = "dx12"` is the way out); 24 sources are 24 things to keep up to date by hand. Not taken: DirectX 12 with a second window for videos (blik's controls could not lie over it); ready-made libraries of MSYS2 (147 packages, 1.6 GB, Python among them, for mpv alone) or a stranger's one-file libmpv (gone after 30 days, and it needs Vulkan). | D-182, D-449, D-451, S18, T-543, T-545 | the owner, 2026-12-23 (the plan approved: "the default there changes from DirectX 12 to OpenGL") |
| D-457 | 2026-12-23 | Packages for other distributions (T-549 to T-551, DESIGN 51): the recipes live in this repo, `pkg/rpm`, `pkg/deb` and `flake.nix` with `pkg/nix`, and each is built from a release tag in a container, without network where the distribution's tools allow it, then installed in a fresh one where blik has to show a picture and play a clip (`pkg/smoke.sh`). A distribution whose library is too old gets a blik without that feature, and the README says which: nothing is bundled. No file names an address: the rpm's changelog says `pulec`, the deb's maintainer comes from `DEBEMAIL` at build time, and blik's copy of skill_rpm's `build.sh` differs from the template in two lines, the address it allows (none; D-446) and the image of Tumbleweed, taken by its name since the registry deletes each after some weeks (T-628), until the template has its own answer. Against: people on Debian 13 and Fedora get no JPEG XL until their distribution has libjxl 0.12; three more recipes to keep right at each release. Not taken: libjxl and libjpeg-turbo built into the package (their security fixes would be blik's to ship); a Flatpak (a viewer that moves files all over the disk needs the whole disk, so the sandbox would be open anyway). | T-549, T-550, T-551, D-446, D-449 | DESIGN 51 |
| D-458 | 2026-12-23 | A release is the Arch package and nothing else: no rpm, no deb, no Nix and no Windows zip is built, tried or bumped for it. Those run once, at the public release, and there blik has a package for everyone: Arch, Fedora, openSUSE, Debian, Nix, Windows. Never for macOS. Why: each compiles blik from zero for one more system, and the first round took an evening while nobody but the owner installs a 0.6 version. Against: a change that breaks one of them is found late, at the public release, with several changes to look through. | D-449, D-452, D-457 | the owner, 2026-12-23: next release just Arch, the others only at the full public release; "we provide packages for everyone, except mac users" |
| D-459 | 2026-12-24 | GitHub builds what people download: the deb for Debian 13 and Ubuntu 26.04, the one for Debian testing, the rpms for Fedora and openSUSE and the Windows zip, each by the recipe of D-457 or D-452 on the release's tag, each tried there, all in one draft release that the owner publishes (T-560). Why: without it a user of Debian or Fedora would have to build blik in podman first, and hardly anybody does. Against: no update comes by itself, and nothing signs the files but GitHub's page; the first real run is on the release's day; public_release_standard:D-058 wants a distribution's own build service, so this was an exception like D-452 until the standard allowed it for every project the same day, as an option that blik tries first (llm_vibecoding_standard:D-054; what it asks for is all here). Not taken: openSUSE's build service (updates by itself, but an account whose login has no second factor), a repository of the owner's own (somebody has to host it), an AppImage or a Flatpak (D-457). | T-560, D-452, D-457 | the owner, 2026-12-24 ("get to work") |
| D-460 | 2026-12-24 | Ubuntu 26.04 gets Debian 13's package, tried there at each build, and blik plays videos on X11 as well, decoded by the processor (T-559). Wayland stays what blik is made for: HDR and wide colours are there only. Why: Ubuntu and what is built on it are the largest desktop, and Linux Mint starts X11. Against: one more way to draw that nobody here uses daily, so its faults come from users; Ubuntu's next version may need a package of its own. Not taken: Ubuntu 24.04 (libheif 1.17, mpv 0.37), ARM (no machine to try it on). | T-559, D-457 | the owner, 2026-12-24 ("ok ubuntu then") |
| D-461 | 2026-12-24 | Where OpenGL is drawn by the processor (llvmpipe, softpipe, SwiftShader: a virtual machine, a PC without a driver) blik starts mpv with the scaling options of its `fast` profile; an `mpv.conf` still wins (T-562). Why: mpv's quality scaler comes out black there on Debian 13 and Ubuntu 26.04, in mpv alone as in blik (`--gpu-sw=yes --vo=gpu`; by itself mpv refuses such a renderer), and a virtual machine is where strangers try a program. Against: a video looks a little softer there; the renderer is known by its name, so a new one is not. Not taken: `fbo-format=rgba8` (also works, but costs colour steps and leaves the slow scaler). | T-562, D-460 | DESIGN 51 |
| D-462 | 2026-12-24 | A word of the command line that begins with `-` and is the name of something in the folder is refused, with the two ways out (`--`, `./`); after `--` every word is a name, and no command. `blik undo` is refused where something is named `undo`, since it changes files with no option. A program blik starts gets absolute paths. Why: `blik *` hands over names a stranger chose. Against: somebody who keeps a folder named `undo` starts that command elsewhere. Not taken: options end at the first name (auditer's advice): `blik folder --grid` is how people type, and a name can stand first as well. | T-563 | DESIGN 52, auditer 362b6798 |
| D-463 | 2026-12-24 | libmpv, ffmpeg and ffprobe get every file through `blik_core::playable`: an http address as it is, a file with its whole path, an `.edl` as a list that blik wrote itself into its own folder of the session. blik decides what is an address, by `source::is_url`; every other scheme in a list is an error. Why: both programs read names and lists in their own way, and five earlier checks looked at the text blik read, not at what mpv reads. Against: an `.edl` with a part blik does not know (`!mp4_dash`, `!track_meta`) no longer plays, subtitles beside an `.edl` are not found by themselves, and mpv's own menu shows blik's folder for such a list. Not taken: `edl://` in the command (the text would stand as the title), a check followed by the original (what was wrong). | T-564, T-565 | DESIGN 52, auditer 3f382f61 |
| D-464 | 2026-12-24 | What a decoder keeps counts against `[perf] decode_max_mb`, not only the pixels blik gets (amends D-202), and all decodes of the process share that ceiling (`share.rs`): a worker waits while the others hold too much, the picture on screen never does. libjpeg-turbo and libjxl are told their share, so a file that they read otherwise than blik stops there. Why: a 200 KB progressive JPEG took 8.4 GB for a thumbnail, and six workers each held a ceiling of their own. Against: a HEIF over 195 MP, a progressive JPEG over 214 to 306 MP and a lossless JPEG XL over about 170 MP are refused at the default 2048 MB, where the pixels alone would fit; thumbnails of very large pictures are made one after another. Not taken: a limit for the process from the system (it would end blik, not the picture). | T-566 | DESIGN 52, auditer 3054bde0 |
| D-465 | 2026-12-24 | An SVG is drawn by a helper process: blik itself, started with `BLIK_SVG_HELPER` in its environment, bytes in and pixels out through pipes, one for each worker, let go after a minute without work. The system holds it to 256 MB beside itself, then once more to `[perf] decode_max_mb`; blik holds the clock, 30 s (`svg_helper.rs`). Takes back what D-447 left out; the count before the drawing (`svg_cost.rs`) stays as the first and cheap no. Why: a cost check has to know every form that costs, and auditer found five it did not; a failed allocation or a stack without end inside usvg ends the program it runs in. Against: a second process to start and a copy of the pixels through a pipe (1,000 system icons on 6 workers: 79 ms before, 92 ms after; the same time in the grid); blik-core's own tests draw in their own process. Not taken: another SVG library (each has the same open end), a thread with a large stack (the 425-byte ring has no depth that is enough), an option instead of a variable (a file name could ask for it). | T-567 | DESIGN 52, auditer 272d226a, 4e89349b |
| D-466 | 2026-12-24 | What blik writes with other pixels than it read (crop, turn, re-encode, convert) carries no small copy of the old picture: `previews.rs` takes it out of EXIF (every directory after the first, a JPEG in a maker note), XMP and extended XMP, Photoshop's block, JFXX, FlashPix and the vendors' own segments; the text stays. Why: who crops a face away and sends the file sent the face with it. Against: the file has no small copy for a program that wants one, and content credentials (C2PA) with a picture in them go. Not taken: a new small copy (every file manager makes its own, and blik writes 10 KB less); dropping all metadata (`blik strip` is there for it). `blik optimize` and `blik recompress` keep it: their picture is the same. | T-568 | DESIGN 52, auditer 90b3f2ba |
| D-467 | 2026-12-24 | Files are read through one door, `os::open_file` with `read_most`, `read_file` and `read_text`: a regular file, a link followed, never waited for, of a known greatest size (a picture: `[perf] decode_max_mb`; text: 64 MB). What the user names may be a link and on the command line a pipe; what blik finds by itself is never followed through a link: an image set shows only its own folder and below, the folder watch joins what the scan would list, datefolders, rawsplit and an export folder beside the picture stop at a link. Why: 26 of auditer's findings, one fault: a name in a stranger's folder can be a FIFO (the reader hangs for good), a device (it never ends) or a link (pictures leave the folder). Against: a user with `2026` linked to another disk gets those pictures skipped with the reason and names that disk with `--into`; a picture file larger than the ceiling is refused before it is decoded. Not taken: refusing every link (the user's own folders are full of them); `O_NOFOLLOW` on each read, for a race only a program running as the user can win. | T-569 | DESIGN 52, auditer f09a7208, a655fbf6 |
| D-468 | 2026-12-24 | A new file gives nobody more than the files it is made of gave (`os::like`), and never the bits that run a program as somebody else; it is its user's alone while it is written. An edited file and a copy keep the rights of the original. What blik writes about the user (session, recent folders, undo, targets, logs) is 0600 in a 0700 folder, and is closed at the next write where an older blik left it open. Temporary files stand in `os::run_dir()`, never under a name in `/tmp` that can be guessed. `blik strip` keeps what a list names (what the picture is made of and how its colours are meant) and drops the rest; `--gps-only` follows every directory of the EXIF block. `blik pack -r` leaves folders out whose name begins with a dot, unless one is named | T-570 | auditer 2026-12-24, kind 8 |
| D-469 | 2026-12-24 | `--http-header-fields` (a login) go to one server: the one of the first address that asks, for pictures and videos, on the command line, in a list and over a socket (until they are set anew). mpv sends them to all; a person who names addresses of two servers is told. A video of that server is one file for libmpv: no redirect, no list (HLS) and no yt-dlp, since each could carry the fields on; a picture's redirect is followed as before, without them once it leaves the server. The fields reach libmpv before it starts, and over the socket its log stops for that moment, so they stand in no log; the log is 0600. They go to the tiles window over its socket, not on its command line, and blik wipes them from its own | T-571 | auditer 2026-12-24, kind 9 |
| D-470 | 2026-12-24 | What blik prints goes through `println!` and its sisters of blik's own (`say.rs`): a character a terminal obeys, or one that turns the direction of the text, is written as `\u{1b}`, and a printed line stays one line, also into a pipe; a text of several lines is `print_text!`. A number from outside becomes a time only through `units::wait`; a slideshow takes up to a day, and more is an error on the command line and the socket. Every worker reads a file under `decode::guarded`. The name of a picture from a server is its last part after `/` and `\`, or `picture`; `datefolders` skips a file whose name leads out of the folder | T-572, T-573, T-574 | auditer's letter 2026-12-24, kinds 10 to 12 |
| D-471 | 2026-12-24 | A config that is there and cannot be read stops the start, and `pack`, `check`, `stats` and `dupes` read the config too, so its limits hold there. blik-core checks its arithmetic in the release build. A move on Linux asks the kernel for "rename unless taken" first. ffmpeg writes in a folder of the run's own (`.blik-...`) and only a whole video gets its name. A quit waits for a bulk turn, a rename and a new video; asked again, it stops the video. `libblik_jxl.so` beside a binary counts only in a folder where not everybody can write. A drive's trash counts as the trash spec says, and only when it is the user's | T-575 | auditer's letter 2026-12-24, kind 13 |
| D-472 | 2026-12-24 | The Windows zip of a release is made as the deb and the rpm are: from `git archive` of the tag in a new folder, every crate loaded anew, the crates read-only while the zip is made. Its C libraries are compiled with the stack guard and `_FORTIFY_SOURCE=3`, and the build fails when one of them comes out without (LuaJIT excepted, which leaves the guard out on purpose). A line for the public copy that no rule can clean stops the copy | T-576 | auditer's letter 2026-12-24, kind 14 |
| D-473 | 2026-12-24 | A lossless JPEG is decoded at full size only: `turbo.rs` refuses any scale and any region for one, since libjpeg-turbo takes the scale and then writes the whole picture. Where blik calls a C library itself in place of a crate, every check the crate makes before its own `unsafe` call is carried over | T-577 | auditer's second letter 2026-12-24, kind 1 |
| D-474 | 2026-12-24 | A video's player is told a login by blik alone, right before it opens an address the login is for, and never as an option of the file: libmpv writes those into its log. An on_load hook in each tile's player looks the address up in blik's own queue (`Logins`) and sets the fields for it, or none. A file keeps the login that was set when it was queued. With two servers in one queue nothing is opened ahead of its turn. A socket and a bound key set `http-header-fields` whole, by `set_property`, `set` or `set_property_string`; every other way to name it, to read it, a track of another server, and libmpv's own `loadfile` are refused with the reason. A list picks a server for the login only when all its addresses are of one; an address that somebody typed always does. Changes D-469 | T-578 | auditer's second letter, kind 2; the owner 2026-12-24 (the list) |
| D-475 | 2026-12-24 | What a decode takes is counted before it is taken, its growth too. An animation asks for the memory of each frame before it is made; where that does not fit beside the other decodes, it gives everything back, waits until the whole ceiling is free and starts again. It is never refused for what others hold, and two that grow cannot wait for each other. Whoever shows one picture of an animation decodes one (contact sheet, duplicates, sharpness, PDF, the copy for another program), and a converter that keeps no animation two. The picture on screen is counted and never waits. Changes D-464 | T-579 | auditer's second letter, kind 3 |
| D-476 | 2026-12-24 | JPEG XL keeps its time limit as it is: blik asks between the steps of libjxl whether 60 s are over, so one step that never ends keeps a core busy until blik is closed. The window goes on working. An exact limit needs a process of its own, as SVG has; that made big SVGs 19 % slower. auditer's finding 2a183eb8 stays open for this reason | T-579 | the owner 2026-12-24, with the plan |
| D-477 | 2026-12-24 | A file made out of another one gets the group's rights only while it is in the same group. In another group its members and the others both get what both had: 0644 stays 0644, 0640 becomes 0600. The group is foreseen before the file is made and looked at once more while it is empty. A page saved out of a book gets the rights of the book. A temporary file has a name nobody can guess and is never one that is there. Without a private folder of the session, or with one mpv cannot take, there are no previews over the seek bar. The JPEG XL module beside blik is not loaded when a group may write to it | T-580 | the owner 2026-12-24, with the plan; auditer's second read, kind 4 |
| D-478 | 2026-12-24 | A link between the picture's folder and the place blik writes to is looked for when the plan is made and again right before each write, a redo's too. An instant between that look and the write stays: closing it needs a file call relative to an open folder for every write (`openat2`), on Linux alone. Without `$HOME` a setting that starts with `~/` is a folder beside the picture and is looked at like one | T-581 | the owner 2026-12-24, with the plan; auditer's second read, kind 5 |
| D-479 | 2026-12-24 | A program from the desktop's menu entries whose file code stands inside a longer argument (`sh -c "tool %f"`, `--open=%f`) is not offered; whoever wants it writes a line under `[open_with]`. A path with a character a terminal obeys is not copied, and the notice names the character. The walk that counts pictures below a folder reads the mounts when it starts and asks the kernel about each folder, not for its device number: a btrfs subvolume has one of its own and is no mount | T-582, T-583, T-584 | the owner 2026-12-24, with the plan; auditer's second read, kinds 6 to 8 |
| D-480 | 2026-12-25 | What a video's player may be asked for depends on the login it holds at that moment, not on its queue: a request that names a web address, anywhere in a word, is compared with it on the thread that makes the call, under a lock that lasts as long as the call. A file of this computer is played without a login. Options that name files for later (`sub-files` and five like it) are emptied before a login is put in, when they name another server. A command from outside with `${...}` in its own words is refused, so is a key's command that names an address; a text that is shown may have both. Why: the queue changes before the player does (a new list, a file after an address), and a request can wait in the line; the login of the first server then went to the second | D-474, T-585 | auditer's third read 2026-12-25 |
| D-481 | 2026-12-25 | `just names-check` looks for the names of projects, not of machines. The owner's label map got rows for two of the owner's computers on 2026-12-24; their names stay in this repo, where 171 bench records and the scripts are keyed by them, and the public copy gets their labels, which `release-check` enforces there. D-388 is about projects, and this repo never goes out (D-450). Against: a machine's name that the copy misses is found one step later, by `release-check` and not here. Ruled out: labels here too, 1930 places and 524 file names, which would cut the records off from bench_kit | D-388, D-450 | found 2026-12-25, when no commit went through |
| D-482 | 2026-12-25 | A comic book is read for at most 60 s in one go; then it is an error that says so. A zip is read by its list of contents, and from front to back only when it has none; there blik reads and counts every entry itself, whatever size it claims, and an entry that breaks off or lies ends the pass. Against: a healthy book on a very slow disk could take longer than a minute for one page; at 100 MB a second 60 s are 6 GB | T-586 | auditer's third read 2026-12-25 |
| D-483 | 2026-12-25 | The memory a decode is counted with is measured, not derived: a test starts a process for each kind of picture and compares its peak with the count. An AVIF or HEIC is counted by its bits and colour planes: 11, 16 or 28 bytes a pixel with blik's own copy. Under a `decode_max_mb` of 2048 the largest AVIF with 10 bits and full colour planes is thereby 76 megapixels, with 8 bits and quarter planes 195. Against: the numbers are of libheif 1.23 with today's decoders, and another version may take more; the test then fails where its fixtures are made | T-587 | auditer's third read 2026-12-25, and the measuring after it |
| D-484 | 2026-12-25 | Undo puts a file back only into the folder it was taken from: the place with every link followed is written down when the file moves, and compared before the way back. That holds for `blik undo` and for `u` in the window, trash included. Below the folder given with `--out` no link is followed; the folder itself may be one. A redirect from https to http is refused for a picture; one into the own network is allowed, since a media server is one. Against: whoever moves a folder to another disk and leaves a link in its place has to move the last files back by hand | T-588 | auditer's third read 2026-12-25 |
| D-485 | 2026-12-25 | Between the last look for a link and the write in `batch.rs` `put` a folder can still be swapped, for some microseconds. That stays. Only somebody who may already write into the user's folder can do it, no file is replaced by it, and closing it means another way to write every file, right before the release | T-588 | the owner 2026-12-25, with the plan; auditer 67d2b299 |
| D-486 | 2026-12-25 | blik's icon is a cat in a picture tile: the two mountains of the usual picture icon are its ears. The one with two open eyes is the default, since it is the clearest of the three at 16 pixels; the winking one and the one with a single big eye are installed beside it as `blik-wink` and `blik-one-eye`. Against: a wink on a click would be fun, but a panel draws the icon itself and no desktop hands a program the click; blik's own window can do it (T-589). Against three files: 2 kB more in a package, 90 kB in blik.exe | T-540 | the owner 2026-12-25: "I suggest all 3 B ones", the default left open |
| D-487 | 2026-12-25 | Three findings of auditer's fourth read stay as they are. (1) The moment between the last look for a link and the write, at one more place: as D-485. (2) A proxy that was set before a login is used for the login too: that is what a proxy is for, and blik cannot know who set it. (3) A packed comic book has 60 seconds for each page and not for the whole book: it costs only time, and one limit for the book would cut off honest large ones | T-591 | the owner 2026-12-25, with the plan; auditer a88d11f2, 41a51173, c7bfd5a7 |
| D-488 | 2026-12-25 | The control socket is as trusted as the user, and SECURITY.md says so: a tile's socket hands on mpv's `run`, so no line of it is "crafted". What `for_core` refuses there keeps blik's promises about files and logins (D-474, D-480) against mistakes: every address counts as a server whatever its scheme, and a key's command spells no letter as a number. What libheif may take beyond the picture is counted in: 16 MB for each tile, and for a whole picture an eighth of its own share and 8 MB. A picture that asks for more, a photo cropped without a new encode, is decoded once more with 256 MB. Against: such a photo is decoded twice. Not taken: 256 MB for each, which took a third more time for a folder of 25 megapixel AVIF at `decode_max_mb` 2048 (3.3 s, 2.4 s before). libjxl is not held to its count: it may take the whole ceiling while four times the pixels are counted, since a limit made from the count would refuse pictures that open today | T-591 | auditer's fourth read 2026-12-25: 303f5b8c, 8c45b38f, 7ce5d868 |
| D-489 | 2026-12-25 | Issues, pull requests and private security reports of blik are on GitHub, and only there; the code's home stays zabagit. Every file for strangers names that one place, `repo.toml` leads zabagit's Issues tab there, and GitHub's own form leads a security problem to the private one. Against: without a GitHub account nobody can report | T-069 | the owner 2026-12-25 ("the GitHub holds all the issues"); llm_vibecoding_standard:D-060 |
| D-490 | 2026-12-25 | The README's pictures are JPEG, its logo is a PNG in markdown, and all of them together stay under 1.9 MB: zabagit, where the README is read first, shows png, jpg, gif and svg, 512 KiB each and 2 MiB a page, and prints HTML as text. Against: about a third more bytes than WebP for the same picture. Not taken: waiting for WebP there, which is not decided | T-592 | llm_vibecoding_standard's letter 2026-12-25 |
| D-491 | 2026-12-25 | The rpms come without a debug package, and every package compiles its tests the way `cargo test` does, not with the release's flags. Against: a crash on Fedora or openSUSE cannot be read from a core dump with names; blik's own panics still say file and line. Not taken: leaving the tests out of the packages, where a build room lacks what a test takes for granted only they say so | T-593 | the owner 2026-12-25: "that's horrible" |
| D-492 | 2026-12-26 | What blik cannot write into a record of its own, it says there: an organize log has `real = false` for a folder whose real place nobody could find out or whose name is not UTF-8, and undo leaves such a file where it is. A missing line stands for an older log and nothing else. Against: pictures sorted in a folder that is reached through a link, and whose real name is not UTF-8, have to be put back by hand. Not taken: the name's bytes in the log, for a case that nobody has reported | T-594 | auditer 2026-12-25, 55c289f9 |
| D-496 | 2026-12-26 | ENDED 2026-12-27 by D-508: `next` is in `main`, 0.7.0 does not go out by itself. What comes after 0.7.0 is built on the local branch `next`, version 0.8.0, and is neither tagged nor in `../blik_public` before auditer has looked at it. `main` holds 0.7.0 and takes only what its stamp needs; the public copy is made from `main`. `next` is put on top of `main` after each change there, and goes into it once 0.7.0 is out. Against: two lines at once, and a session has to look which one it stands on. Not taken: waiting for the release; commits on `main`, which auditer would have to read now | T-605 | the owner 2026-12-26: "We can build this only in in local repo for now, then after we do audit it goes to @../blik_public/ ok?" |
| D-497 | 2026-12-26 | No tile is ever cut. The tiles window shows the first 2, 3, 4, 6, 8, 12 or all of its tiles, in every layout, by alt+PageUp / alt+PageDown, alt+wheel and two buttons; the others are held as under a fill (D-276). A fourth layout, `mosaic`, packs the tiles at their own shapes without black between them, the first ones large. Against: a black edge stays at the window's border, and two or three videos of 16:9 cover no more than in `best`. Not taken: a cut of up to 10 % at a tile's edges, which the letter asked for | 56.1, T-604 | the owner 2026-12-26: "You could zoom in and get back the 8,6,4,3,2 easilly and there does not need to be any tiles that are cut in some way." |
| D-498 | 2026-12-26 | A double click fills the window with any tile. On a picture the first click acts at once, as it does alone, so it has gone to the next picture; the second one goes back to the picture that was clicked and fills with that. On a video mpv never sees the second press, whose double click would toggle the window's fullscreen. In a tile the zoom by double click (D-411, `click_navigates = false`) gives way to it. A view's grid and collage keep their own double click, and a window with one tile has nothing to fill. Against: the next picture flashes up for a moment. Not taken: a first click that waits 0.3 s for a second | 56.2, T-600 | the owner's answers in the letter of 2026-12-26: "Videos and pictures"; the single click acts at once |
| D-499 | 2026-12-26 | Every key answers: with what it changes on screen, a panel, a word on the plate, or its button lit when that is on screen. A key whose effect is the picture itself says a word only when nothing changed (the end of the list, the scale it already has). `[view] key_answers = false` turns the plain words off; warnings, questions and what was done to a file stay. blik-core holds the table, and a new command does not compile without its line. Against: more words on screen for somebody who knows the keys | 56.3, T-601 | the letter of 2026-12-26: "we should recheck that if every button provides visual feedback" |
| D-500 | 2026-12-26 | A slideshow reads a page that is taller than the window down to its end: `slideshow_scroll = "steps"` (the default) or `"smooth"`, a step of 75 % of the window (D-191) every `slideshow_scroll_secs` (2.5), smooth at the same speed. The last screen waits `slideshow_secs` like a page that fits. `[` and `]` change the time that runs. Tall pictures (D-174) and, in a comic book, pages at the scale "the width"; those start at their top. Against: a photo at the scale "the width" is still left after its middle, since nobody reads a photo. Amends D-191, whose step took `slideshow_secs` | 56.4, T-602, T-603 | the letter of 2026-12-26: "5s for the next picture, but 2.5s for next scroll, or option for smooth scrolling" |
| D-501 | 2026-12-27 | A scale chosen on a comic's page holds for the whole book, until another is chosen there; other pictures open fitted as before. At "the width" a page taller than the window is a page to read: it starts at its top, the wheel, space and the slideshow go down it (ctrl+wheel zooms), a double page is left out. Why: every page fell back to "fit", so a comic could not be read at the width at all, and D-500 had nothing to act on. Against: the wheel zooms on every other picture and scrolls here | 56.4, T-602, D-177 | found while building T-602; the letter of 2026-12-26, 1 |
| D-502 | 2026-12-27 | While a comic's slideshow runs and the pointer is away, two thin lines stay at the bottom: white the time to the next step, as on every picture, and over it amber the place in the book. The bar itself comes with the pointer. Against: the amber line shows about where one is, not "12 of 48". Not taken: the bar stays up, 32 points over the page's last line of text | 56.5, T-603, D-369 | the owner on the drawings of 2026-12-27: "1. yes all good 2. A" |
| D-503 | 2026-12-27 | The tiles window's bar opens at its own edge only (and for its list and the close-all question). It goes `tiles_bar_hide_secs` after the pointer left it, whatever the pointer does over the tiles meanwhile; while the pointer rests on a tile's row, strip or slider it waits. Amends D-398, whose "a row that shows holds the bar" also opened a bar that was away: a row shows at every move of the mouse. Against: the tiles grow when the bar goes, so a button one is just moving to can shift by 36 points | 57.1, T-606, D-371, D-376, D-398 | the owner 2026-12-27: "used to be that the main bar would disappear after some time and appear ONLY when mouse hovered to the bottom" |
| D-504 | 2026-12-27 | A video has the thin line of a picture's slideshow while its strip is hidden: how far it is. `[video] progress` = `windowed` (the default), `fullscreen`, `always` or `never`, thickness and colour from `slideshow_progress_px` and `slideshow_progress_color`; a tile counts as windowed (D-334). None on a stream without a length, on clip screens, and with `single_ui = "uosc"`, which has its own. Why: uosc drew it (D-369), and with blik's own controls (D-396, D-419) it was gone. Against: 3 points of the picture are covered all the time | 57.2, T-607 | the owner 2026-12-27: "the progressbar on videos doesn't work in new ui, only on pictures" |
| D-505 | 2026-12-27 | The bar's place is `[video] tiles_bar`, as since D-358; new are five direct picks, `tiles_bar_bottom`, `_top`, `_left`, `_right` and `_off`, for this session (as D-344), and the plate names the config line that keeps it. At the top and at the sides the pointer on a tile's own row, strip or slider does not open the bar, since they stand inside its 36 points; the edge beside them does. At the bottom it stays as the owner chose it (D-376). Against: for good it is a line in a file, not a click. Not taken: blik writing the config file (D-340: it is the user's) | 57.3, T-608, D-343, D-358 | the owner 2026-12-27: "I want option to have in top or left or right, there is few icons so it will fit fine" |
| D-506 | 2026-12-27 | A tile says on its own socket that it is out of sight: `blik-tile-held`, a bool that is read and never set. `true` while the zoom (D-497) or another tile's fill (D-276) hides it, whether blik holds it or not (`tile_fill = "play"` too); `false` in the reorder mode, which shows all, on the window's own socket and in a window without tiles. An observer gets the value at once and then each change. Why: a controller that counts watched time reads a video's pause, and a picture has none. Against: a video left playing behind a filled one says it is out of sight as well, and a controller may stop counting it. Not taken: `pause` and `mute` both on as the sign (a silent tile the user holds reads the same) | 58.1, T-609 | the media library organizer's handoff of 2026-12-27 |
| D-507 | 2026-12-27 | `loop-file` on the socket of a blik window and of a view tile says what is on screen: over a video the video's own repeat, whoever set it (blik's menu, mpv's key, a command), over a picture blik's hold on its slideshow. A set is the hold, as before, kept while a video shows. Against: a controller that sets only the hold over a video reads `false` back. Not taken: `inf` when either is on, as asked: a hold set earlier would keep a repeat button lit after the user turned the repeat off | 58.2, T-610 | the media library organizer's handoff of 2026-12-27, 2 |
| D-508 | 2026-12-27 | The first public release is 0.8, not 0.7.0: everything built up to it goes into `../blik_public` and auditer reads it there, once. `next` went into `main` the same day and `main` is the one line again. Amends D-449 (the version; an alpha as before, the same packages) and D-496 (no second branch). Against: auditer reads about 2,300 changed lines more, and what 0.8.2 adds, before its stamp; the public waits longer. Not taken: 0.7.0 first, as planned | T-069, T-107, D-449, D-458, D-496 | the owner 2026-12-27: "Release waits, we are at 0.8 we will put everything into blik public, get auditer stamp, the works." |
| D-509 | 2026-12-27 | How a folder is seen is picked by a selector of four buttons that belong together, picture, grid, rows and details, at the same place over the picture and over the folder; each is a command and a menu row too. Where the window is too narrow for the words, one button with the view's name opens the four as a list. Beside it, in a folder that has both, all / pictures / videos, which writes `kind:` into the one filter. The view used last comes back at the next start (`session.toml`); a `[grid] shape` line in the config wins over it, and a window a controller drives does not read it. Against: four buttons where one was, and a start can look different from the one before. Not taken: icons without words in a narrow window, a switch that steps through the views | 59.2, T-612, D-420, D-422 | the owner 2026-12-27 on the drawings: "1. your pick / 2. a / 3. your pick / 4. your pick / 5. yes good nothing to decide / 6. good" |
| D-510 | 2026-12-27 | The third view of a folder is a list, one line a file: a small picture, name, type, pixels, size, date taken, rating. A click on a heading sorts by it, a second one turns it round; sizes, pixels and ratings begin with the largest. What a line needs from its file is read while this view is open, the lines on screen first; all of them only for a sorting that needs them. Against: the first sorting by pixels or date in a large folder waits for the disk. Not taken: reading every file as the folder opens; columns the user picks (nobody asked) | 59.3, T-613 | the owner 2026-12-27: "List with small pictures, the sizes and dates are read only as the list view is enabled so other views mode are still fast"; the drawings |
| D-511 | 2026-12-27 | Every command has a row in the menu bar, its key beside it, grey with the reason under the pointer where it cannot act; a sixth menu, Tools, holds the modes and the copies, and View's "Chrome" is called "Bars". Without a row: what moves a cursor or scrolls, what is held down, what the folder's own right-click menu or the list of Open with has; a test names each of them and fails for any other. The bars get only what is used most (59.2, 59.4). Against: View has 23 rows, more than half a window of 720 points high; a low window scrolls it. Not taken: only the rows the owner would use, with the rest in `:` alone | 59.1, T-611, D-422 | the owner 2026-12-27: "All in menus so people with mouse and find everything, every time the set key is listed. Only the important thing you and I deem important go on bar" |
| D-512 | 2026-12-27 | `blik --help` is one screen with the everyday flags (40 lines of 100 columns at most, held by a test), `blik --help all` has every flag by group, and `man blik` has these, each command's own help and all commands with their keys. The three come from one table (`usage.rs`), the man page is written by a test into `pkg/blik.1`. A wrong flag prints its error and one line that names the two helps, no longer the whole text. Why: 79 lines in one block, the flags of a controlling program among those of every day. Measured habit: curl 22 and 274 lines, fd 39 and 395, rg 139 and 1,691; curl, rg, fd, mpv, feh, imv and swayimg have a man page. Against: a flag that is not everyday is found with one step more. Not taken: `-h` short and `--help` long as fd has it (one cannot see that they differ) | 59.6, T-615 | the owner 2026-12-27: "Short, and full one" |
| D-513 | 2026-12-27 | Which cat is blik's icon is kept where the desktop reads it, in a menu entry of the user's own, and nowhere else on Linux; the window takes it from there too. blik's copy says so in its first line, follows the package's entry when that changes (a new kind of file would be missing from "Open with" otherwise) and goes when the first cat is picked again. In an entry the user wrote only the `Icon=` line changes. After each change `update-desktop-database` runs on that folder, and where it is missing the pick is taken back with the reason: GLib hides the package's entry behind the user's and looks up the kinds of files in the folder's own list, so without one blik is gone from "Open with" (tried with GLib on 2026-12-27; the by-hand recipe in the manual since 0.7.0 had this fault). On Windows it is a file beside `session.toml`. Without a menu entry (a blik that was only unpacked) the first start does not ask. Against: blik writes a file outside its own folders. Not taken: a config key (the desktop does not read it, so two places could differ), a second `blik.svg` in the user's icon theme (some desktops keep the old one in a cache until it is told) | 59.5, T-589, D-486 | the owner 2026-12-27 on the drawings: "6. good"; 2026-12-25: "could be part of wizzard to choose an icon, why not?" |
| D-514 | 2026-12-27 | What blik leaves to other programs works on Windows without the Linux ones. ctrl+c puts the picture's pixels on the clipboard and ctrl+shift+c its path, through `arboard`, which is in blik already by way of eframe; a program in `[clipboard]` still goes first. Open with has the default app and Windows' own question which program it shall be (`ShellExecuteW` with `open`; `OpenAs_RunDLL`), for names of pictures and videos only, since there the name alone says whether a file is run. Every program blik asks something starts through `os::tool`, which keeps Windows from opening a black window for it; a test fails for a call beside it. The zip has no ffmpeg: a line says what to install, and the manual names the three things that need one. Against: a copy is the picture as it is seen, not the file, so pasted into a folder it is nothing, and its date and camera are gone; one more thing to install for those who cut videos. Not taken: the file itself on the clipboard (`CF_HDROP`: a folder, a mail and many chats take it, Paint does not); ffmpeg in the zip (a larger zip, and one more program to keep safe) | 60, T-619, D-452 | the owner's approval of the plan of 2026-12-27, whose first part names the four |
| D-515 | 2026-12-28 | blik runs on macOS too, from 0.8 on, as a version to try that people build themselves: the branch of a friend of the owner is merged, commits and all. GitHub builds it on a Mac and runs the tests at each release; there is no download, for macOS stops programs without a paid signature. Rehearsed first in a private repo with the code alone. Amends D-458 ("never for macOS") and D-459. Against: nobody here has a Mac, so what it looks like there is his word; 3,200 lines more for auditer. Not taken: after 0.8, as proposed; merged but cut out of the public copy, which would then not be the code that is tested | 1, T-618, T-628 | the owner 2026-12-28: "Now, and public with 0.8"; "Build and test only" |
| D-516 | 2026-12-28 | blik answers the link `blik://show?path=PATH` inside 0.8: the folder opens in the file manager with the file marked. By default through the desktop's own service (`org.freedesktop.FileManager1`, on Windows the Explorer), a setting names another program; where nothing can mark a file, the folder alone opens. A refused link shows a short notice with the setting's name. Off until folders are named. Against: a door that any web page can knock on, in the first public version. Not taken: after the release (my pick); blik's own window for it, which would let a page make blik read files | T-620 | the owner 2026-12-28: "b", "we must have a setting", "a short notice seems fine" |
| D-517 | 2026-12-28 | An edit of a picture that is a link changes the file behind it, the link stays a link, and blik says that it is one and where the file lies; an edit of many says how many are links. Before, the edited picture took the link's place and the file stayed as it was. Against: the picture changes everywhere it is used. Not taken: as it was; a refusal | T-621 | the owner 2026-12-28: "Change the original but warn that it is a link and not a regular file" |
| D-518 | 2026-12-28 | blik gets a settings window inside 0.8, after the repairs: every setting of config.toml in plain words. What such a window has to have and do stands in `../standard_desktop`, rules in text, with the window of ds as its example; each program builds its own. Drawn first (D-401). Against: about 2,900 lines in ds, so as many here, and auditer reads them. Not taken: one library for both, which would tie two programs to one egui and give each public package a third repo | T-627 | the owner 2026-12-28: "yes build that window and start standard_desktop", "Rules in text", "We can do it after the fixes" |
| D-519 | 2026-12-29 | While an HDR video plays, blik sets mpv's `scale-antiring` to 1, and back to 0 for others. mpv enlarges an HDR video in its own values, where dark tones lie close to zero, so the small swing of `lanczos` beside a bright edge came out black, on Linux as on macOS. A value of the user's own stays, unless it is 0, which cannot be told from unset. `dscale-antiring` stays off: mpv's manual says it makes a shrunk picture worse. Against: one more option of mpv's that blik decides; the finest bright lines come out a little softer. Not taken: for every video, since the line in a normal one is faint and mpv leaves it so | T-625, D-439, D-384 | the lead in the read of 2026-12-27; measured on testpc, journal 0587 |
| D-520 | 2026-12-29 | How blik answers a link (D-516). A command, `blik link URL`, that takes exactly one word; a menu entry of its own, `blik-link.desktop`, hidden from the menu. First the link's text, then its path against `[links] folders` by text alone, then the disk, for ten seconds at most, and what the folders really are. The file manager is asked through `dbus-send` or `gdbus`; where none answers, `xdg-open` gets the folder; on Windows the system's own call marks the file, and `blik link on` and `off` write and remove the user's registry key. A refusal is a notice, one in ten seconds, that names the setting and never what the link said. Against: one more file in each package. Not taken: `%U` in `blik.desktop`, since files would then come as addresses too; a D-Bus library for two calls; `explorer /select,`, whose command line has rules of its own | 62, T-620 | the agent, within D-516 |
| D-521 | 2026-12-29 | blik writes single settings into the user's config.toml, for the settings window, and nowhere else. Only the changed value's bytes change (`config/edit.rs`); the parser's own places come from `toml` 1, which replaces `toml` 0.8 at the version ds runs, three crates fewer in the lock file. A setting at its default has no line. Not taken: `toml_edit`, a second reader of the same file; writing the file anew from the settings, which would lose every comment | T-627 | the owner 2026-12-28, with the plan: "`toml` 0.8 becomes `toml` 1 in blik" |
| D-522 | 2026-12-29 | On Windows nothing goes to the Recycle Bin unless its drive has one, it is on, and the file fits. Else blik refuses with the reason and touches nothing; an edit is refused the same way (D-048). Windows itself deletes for good there and reports success. Not taken: Windows' own question, which it leaves out where the bin is off; a question of our own before each delete, against D-018; deleting for good on a stick, which nobody asked for with `Delete` | T-630 | journal 0593 |
| D-545 | 2027-01-02 | The numbers of B-104 and B-105 go into the README before the tag of 0.8.13, not after it, so the page that belongs to a version shows what that version can do. Amends D-541. The README names where blik is behind beside where it leads. Against: the tag waits an hour, and the look of auditer begins at a later commit. Not taken: z20's processor numbers and the seek of 10 s, which nobody should quote | T-652, T-654, T-655 | the owner, 2027-01-02, by the plan of that day |
| D-544 | 2027-01-01 | Where a disk is not known to keep two times for a file, the bytes decide whether an undo may delete it: a copy is compared with its original, an export and the PNG copy for a program with a checksum from when they were made (`written.rs`). That is every disk on Windows and macOS, and on Linux all but ext2 to ext4, btrfs, xfs, f2fs, bcachefs, ZFS, tmpfs and overlayfs. Nobody can tell, such as when the original is gone: the file stays, and the message says why. Amends D-538. Against: the undo of a large copy on a card or a network folder takes as long as the copy took. Not taken: to ask a network folder for its second time, for its disk may be a card; a checksum of every copy when it is made, which reads each video once more though hardly any copy is ever undone | T-649 | auditer's look of 2027-01-01 at 0.8.12 |
| D-543 | 2027-01-01 | Shift+W on a video opens the tiles, as on a picture and in the grid; `--keys=mpv` leaves it to mpv. Amends D-264. Against: mpv's `panscan +0.1` is gone from that key; it is on `e` too. Not taken: another key for the tiles on a video, for one key has one meaning | T-648 | the owner, 2027-01-01: the key for the tiles did nothing on a video |
| D-542 | 2027-01-01 | The fuzz targets run again before a release that changes how blik reads files: 15 minutes each and an hour for the SVG one, on a fleet box, with the corpus that grew so far (`scripts/fleet-fuzz.sh`). The release waits only for a crash. Against: an hour of testpc for a change that may be harmless, and nobody but the session decides what "changes how blik reads files" means, so in doubt it runs. Not taken: fuzzing on GitHub, whose logs are public, so a crash would be too before its repair; fuzzing at every release, for most change only the window | T-653 | a review of the public repo, which found the last runs to be of November |
| D-541 | 2027-01-01 | (done 2027-01-02, B-104 and B-105; amended by D-545.) The comparison with every viewer runs again, with 0.8.13, and closes D-152: twelve image viewers and four players beside blik, on testpc and z20, by bench_kit. The README shows testpc's numbers whichever way they come out, B-rows in docs/BENCHMARKS.md hold both. qimgv joins, for it plays videos too. Against: a night of two boxes, and numbers that are old again some versions later. Not taken: the owner's PC, which is busy; Gwenview, gThumb and SMPlayer, until somebody asks | T-652, D-130, B-2 | the owner, 2027-01-01: with more image and video viewers, through bench_kit |
| D-540 | 2027-01-01 | The root of the repo holds what a tool reads only there or what a stranger looks for; every other page lies in `docs/`, what other viewers do in `docs/research/`. Moved: the RESEARCH files, SURVEY.md, BENCHMARKS.md, ROADMAP.md, HANDOFF.md, CONTRIBUTING.md and SECURITY.md (`.github/`, where GitHub finds them too), the container file of the Windows build (`pkg/windows/`), release.just (`scripts/`). Why: GitHub lists the root before the README and has no setting for it; there were 72 entries, and 34 are left. The names stay, so the journal, HISTORY and the comments, which name a page and no path, stay as they are. MANUAL.md stays: people look for it there. Five records and two files of the standard stay until it can find them elsewhere (asked there). Against: an old link to a page on `main` is broken; one with a tag holds | docs/working-rules.md, CLAUDE.md (Layout) | the owner, 2027-01-01 |
| D-539 | 2027-01-01 | A signed tag lies on the commit that auditer's stamp names, and the stamp on the commit above it. Why: the stamp speaks of that commit, and auditer and the standard do it so for all projects. Against: the source of the tag has no stamp in it, so its SECURITY.md can not show one; the release page links the stamp, and SECURITY.md says where it lies. Not taken: the tag on the commit with the stamp, which docs/public-release.md allowed too | T-107, docs/public-release.md | auditer's letter of 2027-01-01 |
| D-538 | 2027-01-01 | (AMENDED 2027-01-01 by D-544: where a disk shows one time, the bytes decide.) An undo that deletes or overwrites asks for more than size and time. The undo of a copy and of an export deletes only a file that nobody touched since, its rights among it (`os::left_alone`: on Unix the time of the last change of any kind). The undo of an edit in memory mode compares the content, by a checksum of what the edit wrote. Undos that only move a file ask for size and time as before. Why: a program can save as many bytes and set the old time again, and then the undo took that work away. Why not one way for all: each undo changes the time of the last change itself, so of two edits of one picture the second undo would be refused; and a checksum of each copy means reading every copied video once more. Against: a copy that was edited and turned back, or that only got other rights, stays when the copying is undone, with a message | T-645, D-048, D-534, section 71 | the third row of auditer's look at 0.8.11; the plan of 2027-01-01, approved by the owner |
| D-537 | 2027-01-01 | A LOW finding in blik's own code may wait for the next version and holds up no stamp; it is then named in `.auditer-stamp` with its reason. Above LOW nothing waits. Why: every repair is new code for the next look, so a round for each small thing has no end. Against: a version with a stamp can have a known small fault in it. Not taken: every finding before every stamp, as until now | T-107, D-534, docs/public-release.md | the owner, by approving the plan of 2027-01-01 that says so; auditer had asked twice |
| D-536 | 2027-01-01 | The film in the README is a moving picture that links to the film: `[![...](docs/media/film.webp)](docs/media/film.webm)`. GitHub plays no film that lies in a repo: its page for the file says that it is too big to show, and the file itself comes as a download. A moving picture runs there. zabagit makes a player of the same line, with `film.jpg` as its still, and never loads the moving one (zabagit:D-071). So there is one README for both. 800 pixels wide, 10 pictures a second, 3.3 MiB; a GIF of 640 or 800 pixels was 8 and 14 MB. Against: whoever opens the page on GitHub loads 3.3 MiB and cannot pause or seek in it. Not taken: a film put into a GitHub comment, which GitHub does play: on zabagit it would be a bare link, and the file would lie outside of the repo; two READMEs | T-069, D-490, zabagit:D-071 | the owner, 2027-01-01: "there has to be some way to show a video on github, but then it has to work on zabagit as well and then we could have 2 readmes... mess" |
| D-535 | 2027-01-01 | README.md names the mirror in one line near its top: `Mirror: [git.pulec.foo](https://git.pulec.foo/blik)`, as the four other projects do (llm_vibecoding_standard:D-086). Every other link, the clone command, the issues and the private reports lead to GitHub as before. Amends D-525, by which no public text said where else the repo lies. Against: it leads readers to a small machine, which is slow when too many come; the code stays on GitHub then, and the line can go again | T-069, D-525, llm_vibecoding_standard:D-086 | the owner, 2027-01-01: "you also need to add mirror to zaba git like slop rules and others have on github" |
| D-534 | 2027-01-01 | blik 0.8.11 is tagged and goes out with all its packages before auditer's stamp: the signed tag `v0.8.11`, GitHub's two debs, two rpms and the Windows zip as a pre-release, the Nix flake by the tag, and the AUR. SECURITY.md says that there is no stamp yet. auditer reads it afterwards, what it finds goes into the next version, and one of those gets the stamp. Amends D-527, by which the tag and the packages waited for the stamp. Why: four times in a row a look found something small in the repairs of the one before, so the wait had no end in sight. Against: strangers install a version whose last repairs nobody else has read, and a public tag cannot be taken back, so a fault in it costs a new version. Not taken: 0.8.10 as it was, with four findings open, as proposed; waiting for the stamp | T-644, T-069, T-107, D-458, D-527 | the owner, 2027-01-01: fix the four, tag it, put up all packages, and let auditer go on after that |
| D-533 | 2027-01-01 | An entry of `[open_with]` is taken only when it is known that nobody reads the file's name as a command: each option of a shell or an interpreter is known by its whole name or the entry is refused, and beside `{path}` in a longer word only letters, digits and a few signs may stand (section 70). Amends D-530 and D-532, which refused what was known to be harmful: three reads in a row found a spelling that was missing. Against: an entry with an option the table lacks is refused though it does no harm, and the table has to follow new versions of the programs; a program blik does not know at all is still let through. Not taken: no shell and no interpreter in an entry, which would end `sh -c 'tool "$1"' sh {path}` and `python tool.py {path}`; asking the program itself for its options, which would start it | T-643 | auditer's read of 2027-01-01 |
| D-532 | 2026-12-31 | Whether a shell reads the name of a file is found by reading an entry's words as the known programs read them (section 69), not by a list of spellings. Options written together, more options before the text, `env -S`, `cmd /s/c` and PowerShell's order count; so do perl, node, awk and their like, and `ssh`, `watch` and `swaymsg`, which make one text of all words. What stands in doubt is refused. Amends D-530. Against: a harmless entry can be refused, such as `perl -w tool.pl -e {path}`; a program blik does not know is let through. Not taken: allowing only entries without any shell, which would end `sh -c 'tool "$1"' sh {path}` | T-642 | auditer's read of 2026-12-31 |
| D-531 | 2026-12-31 | On Linux blik finds the default app itself: the kind of file by the name's ending in the system's list (`mime/globs2`), the program by `xdg-mime query default KIND`, its `.desktop` entry by blik's own reader. `xdg-open` never gets a picture, for on a desktop it does not know it goes by what is in the file. No program set, one that needs a terminal or one whose entry cannot be read: blik says so and starts nothing. Amends D-528 and D-089. Against: a default that runs in a terminal worked on GNOME; one process of about 16 ms more. Not taken: a look at the file's first bytes, for a file can be two things at once; a table of kinds in blik, for their names change with the version of the system's list | T-642 | auditer's read of 2026-12-31 |
| D-530 | 2026-12-31 | A program of the user's gets the name of a file as a word that no shell reads: an entry whose `{path}` stands in a shell's text is skipped with what to write instead, and so is one behind `cmd /c` or PowerShell without `-File`. Against: an entry that worked until today stops, and a long word such as `--file={path}` is refused behind `-c` or `-e` though the program may be no shell. Not taken: quoting the name for the shell, which each shell does its own way | T-639 | auditer's read of 2026-12-31; the same rule as for `[links] program` (D-516) |
| D-529 | 2026-12-31 | An edit of a picture that is a link asks first when the file lies outside of the picture's folder: the first press says where, the second changes it; many selected pictures get one question with the number of such links. Links inside the folder are changed at once, with the line of D-517, which this amends. Undo of a move leaves what was changed since, as undo of a copy does; a copy takes no companion that is a link. Against: one press more for people who keep their pictures as links; a moved picture that was retouched has to go back by hand. Not taken: the line afterwards alone, as it was; a refusal | T-639 | the owner 2026-12-31, "Ask before it changes"; auditer's read of that day |
| D-528 | 2026-12-31 | An edit, its undo and its redo change the file they read and no other: the name is followed once, and right before the write blik looks whether that file still lies there. On macOS a library comes from the folders of Homebrew or MacPorts or by its whole path, else not at all. The desktop's default app gets pictures and videos only, on every system. An address is shown without its login and without what stands behind its `?`. Amends D-514 (that question was for Windows alone). Against: a picture that another program saves in that moment has to be edited again; an address like `view?id=5` cannot be told from its neighbour in the info panel. Not taken: a lock on the file, which other programs do not respect; asking the system by name a second time and following links | T-638 | auditer's read of 2026-12-31 |
| D-527 | 2026-12-31 | AMENDED 2027-01-01 by D-534: the tag and the packages do not wait for the stamp. blik's source goes public before auditer's stamp: `main` of `../blik_public` alone, to the owner's server and to GitHub, without a tag. The tag, the packages, the zip and the AUR wait for the stamp, each on the owner's yes, and until then README.md says that there is no release and no package, names no address that does not work yet, and SECURITY.md says at its top that nothing after 0.7.0 has been read. From the first push on nothing in that history is rewritten: `--anew` is gone from `public_copy.py`, and it makes no copy from nothing. Each later update of `main` is pushed by the session itself, after it has read what is new and `release-check` has nothing against it but the stamp, never with force. Amends D-449, D-450 and D-508 in when. Against: strangers can run code that opens files from anywhere and that nobody has checked for holes since 0.7.0, and a clone cannot be taken back; the owner sees a commit no longer before they do. Not taken: everything at once after auditer's read | T-637, T-069, T-107, D-449, D-450, D-508, llm_vibecoding_standard:D-072, llm_vibecoding_standard:D-078 | the owner 2026-12-31, asked by llm_vibecoding_standard's session: "Source today (Recommended)"; the plan of the same day approved here |
| D-526 | 2026-12-30 | A thing in blik is called what the programs people come from call it: a command, a setting, a heading, a choice, a button, a box. The name is read in their own files, in this order: XnView MP, nomacs, Geeqie, gThumb, Loupe, qView, qimgv, IrfanView; VLC, mpv and Haruna for videos; KDE for buttons and settings; a name that two of them share goes before one that one has. Where none has the thing, plain words say what it is, and the owner reads them before a release. `docs/names.md` has all of them, and tests hold the program to it. "Mark" is "Select". Command ids and the words in config.toml stay; the searches find the old names. Before the first public release, as 0.8.7 (H-217, a). Against: every package once more, and who learned the old words since 0.6 learns again | T-633, T-635, T-636, standard_desktop:D-007 | the owner after h199, 2026-12-30: "WE HAVE TO RESEARCH WHAT USERS ARE USED TO READ" |
| D-525 | 2026-12-30 | AMENDED 2027-01-01 by D-535: one line in README.md names the mirror. Every link in what goes public names the GitHub page: https://github.com/Pulecz/blik, and the pages of llm_slop_rules and fuguhiki there. No public text says where else the repo lies. The push itself still goes to the owner's own server first, then to GitHub. Amends D-446, which named the server. Against: the links depend on one company; a move would leave the homepage of every package that is out pointing there for good | T-107, T-069, D-446, llm_vibecoding_standard:D-066 | the standard's letter of 2026-12-30; the owner there, after following the public README: "that would point everyone to my vps, it has go to github page" |
| D-524 | 2026-12-29 | Keys, single colours, the folders of the keys 1 to 9 and the user's programs are set inside the settings window, in 0.8, each in an editor of its own that takes the place of the page's rows; the file stays one click away. Drawn before it is built (D-401). A folder set in the tree lies in the state file and wins over config.toml, so the window shows that one and, when it saves a folder, takes it out there. Against: about 900 more lines for auditer, and every package once more, as 0.8.6. Not taken: after the public release (strangers on Windows would get Notepad); never. It should have been asked with the window's first drawing: the doors stood in a technical note, without what it would cost to do away with them | T-632 | the owner, 2026-12-29: "a) a yes, but why did you built the settings page first and only suggest this fix now?" |
| D-523 | 2026-12-29 | Four answers of the owner. The settings window is built as drawn, with the button "Only what I changed" (H-211). Keys that rate a picture come after 0.8: `ctrl+1` to `ctrl+5`, `ctrl+0` takes the rating away, one more key rejects (H-210, a). The friend who did the Mac work is "mac user" in everything public, without a name or an address. A notice of the desktop is a title and one short sentence, for a small box holds no more (H-212) | T-627, T-629, T-620, T-107 | the owner, 2026-12-29: "yes"; "your pick"; "we can just name him as mac user for the mac work"; "it doesn't fit to the whole notification window" |
| D-379 | 2026-11-26 | blik's text fonts include egui's emoji fonts again (NotoEmoji, emoji-icon-font): crates/blik/Cargo.toml names `egui` at eframe's exact version with only `monochrome_emoji_fonts`, which egui 0.37 split out of `default_fonts`; Cargo keeps one egui. Why: from 0.6.103 (eframe 0.37, T-292) to 0.6.129 the media library organizer's U+2605 / U+2606 ratings and every emoji in blik's own text drew as boxes (T-392, POSTMORTEM 2026-11-26). Against: +743 KB of fonts; a second line to keep at eframe's version on each bump; system font fallback (mpv's way, any code point) left for later. | T-392 | The organizer's T-834 |
| D-378 | 2026-11-26 | Spikes S32 (T-262) and S33 (T-263) run now, not after the public release (the owner, 2026-11-26: "do T-262, T-263 now, no reason to wait after release"). Supersedes D-306's order for these two rows only; the hybrid's build (DESIGN 32) still waits on D-309's ruling. Against: two M spikes before the image side's rest; a PASS does not yet move any app code. | T-262, T-263 | the owner |
| D-377 | 2026-11-26 | `button_add`'s optional sixth word `keep` (DESIGN 40.5): a kept controller tile button stays in its row on any width, in add order left of the controller's others, after blik's own buttons (`i` too) went to the more list; at most 3 kept per list, a 4th refused; a tile too narrow for more + kept + maximize + close lists the kept ones, the last added first. Amends D-374. Against: on a very narrow tile the media library organizer's n can still reach the list; buttons that never leave the row would overflow the tile. | T-395 | The organizer's T-837 (round 0372), the owner's approval of the plan |
| D-376 | 2026-11-26 | The tiles bar shrinks the tiles while it shows (DESIGN 40.2): the window less the bar's strip, on every edge; the whole window when it hides; the 36 px reveal zone and the 3 s hide unchanged. Supersedes D-371's "the tiles never reshape for it". Why: one maximized video tile under a bottom bar kept 4 px of uosc's 40 px seekbar (the owner, 2026-11-26: "simply make the tile smaller"). Against: each show and hide reshapes every tile on that edge (a reshape clears and redraws, T-179); the first reach for a bottom seekbar shows the bar and lifts the seekbar 36 px, and it drops back 3 s after the pointer leaves the bar (option A, the owner's pick over a 4 px zone). | T-393 | the owner |
| D-375 | 2026-11-25 | Close every tile (DESIGN 40.2): a bar button (x-square) and NEW `tiles_close_all` on alt+q; NEW `[video] tiles_close_all_confirm = true` asks on the status plate first (alt+q or a second click closes, any other key keeps), false closes at once; every tile closes as q does, the last as q on the last tile. Against: one click (or two) loses the whole set with no undo; the compositor's window close already does it. | T-388, T-368, D-358 | The media library organizer's round 0369 (its 12); the owner, 2026-11-25: "close every tile with confirmation, setting can disable the confirmation" |
| D-374 | 2026-11-25 | The more menu (DESIGN 40.9): a tile row or the bar keeps blik's buttons first and the controller's after them in add order, no rank; what does not fit goes behind a more button (dots-three), a list of icon and label per button, a click runs it. Amends D-360's and D-358's drop rule. Against: a popup over a video, two clicks for a hidden button; the media library organizer's own keeping order (marker, rating, blik's seek) is not taken. | T-390, T-368, D-360, D-358 | the owner, 2026-11-25: "blik buttons first, [the media library organizer]'s keys don't have priority, so some kind of drop down menu if the buttons won't fit" |
| D-373 | 2026-11-25 | `button_add` (DESIGN 40.5): PLACE `tile-video` / `tile-picture`, a tile button shown only while the tile shows that kind; at most 12 per place and list (was 8). Amends D-361. Against: an older blik refuses the new place (the media library organizer gates on the version); a view tile's mixed list changes its row as it moves; 20 buttons do not fit a 640 px tile (the more menu holds the rest). | T-389, T-368, D-361 | The organizer's round 0369 (marker and watch later on video tiles; 9 tile buttons with similar); the owner's picks, 2026-11-25 |
| D-372 | 2026-11-25 | Three more tile buttons (DESIGN 40.4): back / forward on a video tile send the core's `LEFT` / `RIGHT` (mpv's 5 s or the user's input.conf binding, so button and key agree), and the big place (alt+b, D-275) on a tile beside another. Amends D-360. Against: the media library organizer asked 10 s, mpv's arrows are 5 s; uosc's timeline already seeks by click; in grid the big place is only the top-left cell. | T-387, T-368, D-360, D-275 | The organizer's round 0369 (its 7, 8); the owner's picks, 2026-11-25 |
| D-371 | 2026-11-25 | AMENDED 2026-12-19 by D-398: a tile's row showing holds the bar too. The tiles bar hides (DESIGN 40.2): NEW `[video] tiles_bar_hide_secs`, default 3; above 0 the bar is drawn over the tiles' edge while shown (the open, the pointer within its 36 px of the edge or over it, its menu or the close question open) and hidden that many seconds after the pointer leaves; the tiles never reshape for it; 0 = the strip of its own, always shown. Supersedes D-358's "always shown". Against: a hidden bar is found only by moving the pointer to the edge; a bottom bar covers the bottom row's uosc timeline while shown. | T-391, D-358 | the owner, 2026-11-25: "the buttons on bottom should hide after 3 or 5s, hover near bottom shows them again"; the modal: the tiles bar, over the tiles, 3 s with a setting |
| D-370 | 2026-11-25 | The shown file read from `main()` (DESIGN 42): for a viewer start on one picture file, a thread reads its bytes right after the arguments are read; the first decode's read of that file takes them (waiting for the thread if it still reads), and the first read of any other file drops them; no new dependency, no network call. Against: a second path for the first decode's bytes; a file changed between the early read and the decode shows as read, as one changed just after a read (the folder watch reloads it, T-326); a start whose first decode is another file reads the shown one twice. | T-386, T-371, B-89 | the owner, 2026-11-25: "T-386 yes built it and verify the 46-49ms read improvement" |
| D-369 | 2026-11-25 | One progress bar (DESIGN 41, option A): a fill from the left in uosc's colours on pictures and videos. blik's libmpv cores add `uosc-timeline_style=bar` to the `script-opts` blik sets before the config, unless the cores' mpv folder's `script-opts/uosc.conf` names `timeline_style` (an mpv.conf `script-opts-append` sets its own after blik's); a picture's slideshow bar draws a black 90 % track across the width, one pixel taller than `slideshow_progress_px`, under a white fill (`slideshow_progress_color` still recolours the fill). Against: uosc's hover timeline fills too; the accent leaves the picture bar; blik reads one more of the user's files. | T-370, D-138, D-191, D-180, D-254 | the owner, 2026-11-25: "T-370 a" |
| D-368 | 2026-11-25 | A tile's close button (DESIGN 40.4) draws Phosphor's X (`x`, U+E4F6); the trash can stays only on blik's delete of a file (the toolbar's Delete, D-144), so no button that closes a view or a tile looks like a delete. Amends D-360's close, whose 0.6.124 build drew the trash can. Against: an X is also a window's own close, so a filled tile's X in the top-right corner may be read as closing the window. | - | T-385, D-360, D-144; the owner, 2026-11-25: "why is the last button trash icon, why not just 'x'? trash seems like the file itself will be deleted" |
| D-362 | 2026-11-24 | A saved tile set is the controller's (DESIGN 40.6): the window's socket gains `blik-tiles-order` (the tiles' socket paths in place order; get / set / observe), beside `blik-tiles-layout`; each tile's file and time stay mpv's properties on its own socket; blik saves no set. Against: a controller needs several reads to save one set. | T-367, D-229, D-135 | the owner, 2026-11-24: "Lists, order, layout, position" |
| D-361 | 2026-11-24 | The controller's buttons (DESIGN 40.5): `["blik", "button_add", ID, PLACE, ICON, LABEL, MESSAGE]` / `button_remove` on the window's socket (every tile, or the bar) or a tile's (that tile); a click sends mpv's `client-message` event with MESSAGE's words on the window's or that tile's socket, as a `script-message` binding does; ICON a Phosphor code point checked against the carried font; at most 8 per place (12 and PLACE tile-video / tile-picture from D-373). Against: a protocol blik must keep for the media library organizer (D-307's `blik-*` side), and buttons outlive a controller that disconnects. | T-367, D-307, D-322 | the owner, 2026-11-24: "[the media library organizer] adds its own buttons" |
| D-360 | 2026-11-24 | AMENDED 2026-12-19 by D-397: the row stays under a resting pointer. The tile buttons (DESIGN 40.4): one row top-right inside each tile, shown while the pointer moves over it, hidden 2 s after it stops; grid, previous, pause / play (a picture's slideshow), next, info, sound, maximize, close, and the controller's; on a video with uosc the row ends left of uosc's volume column; pictures and videos alike, so a video shows uosc's and blik's controls until T-369. Against: two sets of controls on a video, and the row covers a strip of the picture while shown. | T-366, T-369, D-276 | the owner, 2026-11-24: "2 UIs for video, 1 ui for pictures" |
| D-359 | 2026-11-24 | The reorder mode (DESIGN 40.3): alt+o or the bar's button; each tile shows its place large; clicks give places 1, 2, 3 ...; the last tile takes the last place by itself and the order applies; a right click undoes the last pick, Esc cancels; videos play on. Against: one wrong click in a long row needs right clicks back, and the mode is one more state to know. | T-365, D-275 | the owner, 2026-11-24: "Click in the new order" |
| D-358 | 2026-11-24 | The tiles window's bar (DESIGN 40.2): a strip of its own, `[video] tiles_bar = bottom|top|left|right|off` (bottom by default), always shown (superseded 2026-11-25 by D-371: hidden after `tiles_bar_hide_secs`); grid / centre / best (the current lit), reorder, pause / play all, sound all / focused, grow / shrink on the focused tile (its outline held while the pointer is on the bar), fullscreen, then the controller's. Against: 36 px of the window taken from the tiles at all times, a fill included. | T-364, D-229, D-276 | the owner, 2026-11-24: "Own strip, bottom" |
| D-357 | 2026-11-24 | T-067 part 4 (open, next and grid from the NAS): bench.py's `--nas DIR` writes the set's disposable copies under DIR on the NAS (/mnt/nas, sshfs; a sentinel and the scratch's delete guard, so the bench deletes only what it made there); the XDG dirs stay local. A file-cold run drops only this PC's page cache; the NAS's own cache stays warm (a stated limit). Against: the bench writes on the owner's NAS, outside the repo. | T-067, D-298 | the owner, 2026-11-24: "T-067 part 4 can run, right?" |
| D-356 | 2026-11-24 | `copy = "png"` gives the edit back in the original's format (T-362): at the editor's exit after a save blik writes `<stem> (edit).<original's extension>` (JPEG at `[edit] jpeg_fallback_quality`, WebP / AVIF at `[batch]`'s quality, the PNG's EXIF and ICC carried, D-019 naming), shows it and deletes the PNG outright, no trash; without a save the PNG is deleted; a PNG original needs nothing; a format blik cannot write (HEIC, JPEG XL, ...) keeps the PNG with an alert; blik quitting first leaves the PNG. No new setting. Against: the lossless PNG of the edit is gone (the original stays, so blik can make the PNG again); thin lines and text get JPEG's softening. Refines D-354. | T-362, D-354, D-089 | the owner, 2026-11-24: "don't trash the png, just delete it straight away ... keep it simple dude" |
| D-355 | 2026-11-24 | The grid's shift+click takes shift as held at the button's press, or at its release as before (T-360): egui reports a click at the release, and a shift let go with the button (the bench kit's keyboard and pointer are two Wayland clients, so sway may order shift-up first) read as a plain click, 2 FAILs in about 10 chrome runs on testpc. `--verbose` names both (`blik: grid click shift at press X at release Y`). Against: none found; a press, then shift, then the release still makes a range. | T-360, journal 0400 | chrome-test on testpc: 2 FAILs in about 10 runs with the kit's shift held |
| D-354 | 2026-11-24 | `[open_with]` `copy = "png"` (T-356): the program gets `<stem> (edit).png`, decoded upright by blik's own decoders and written on a worker (EXIF and ICC carried, the orientation tag reset, D-019 naming, the folder watch waits for it), shown right after its original, then the program starts. For PNG-only editors: satty 0.22 refuses to save a `.jpg` (RESEARCH_satty sec 2), so the shipped satty example uses it. A copy value blik does not know stops the start (strict check, D-340) and the parse skips the entry, never falling back to the file itself. An animation gives its first frame, a vector picture is refused. Against: a 20 MP photo's copy is about 40 MB. | T-356, D-089, journal 0401 | the owner 2026-11-24 (batch G: build T-356; "the satty edit worked well" on a PNG); satty's PNG-only save |
| D-353 | 2026-11-24 | Owner tests as one short script per feature (supersedes D-096's "several features per script"): `hNN-<feature>.sh`, one blik start, at most 8 numbered actions, one key or click per line; the CHECKs print as soon as blik quits, a FAIL shows blik's last own lines and offers the step again in a new run folder; y/n only where a count cannot see; a CHECK counts the step's outcome, never the exact keys typed (h165); the headless replay runs each script's exact blik command line, relative paths and cwd included. A batch's unrun test folds into the next as more scripts, never longer ones (D-341 R13). | D-096, D-188, D-341, journal 0399 | h164 (16 steps): redone twice over misreads, 4 FAILs of which 2 misreads; the owner: "let's never do this again!"; T-361 hid behind the replay's absolute path |
| D-352 | 2026-11-24 | uosc's prev / next pressed before blik's neighbours are in the core (T-353): with one entry uosc loads the folder's file itself (`loadfile PATH`), and blik's list follows that load instead of inserting its neighbours around it. The event thread keeps the paths of the core's starts since blik's own last load; a start after blik's own file's start that names another file is the core's own. blik's list goes to that file and the next load takes what plays (no second open), then adds its neighbours; a file the list does not hold gets blik's own file loaded again. Starts before blik's own (a riffle's older loads, heard late) are never the core's. Holding the button was not possible: uosc's binding runs in the core. | T-353, D-192, journal 0396 | 0.6.113's suites on testpc (the core on bb-clip, blik's list on b-clip) |
| D-351 | 2026-11-24 | A config that rule 32 refuses stops a window start in a small window of its own as well as on stderr: the lines with the file, the line and the key, what to do, q / Esc / the close button exits 2; the command-line commands and the selftests print the lines and exit 2. A start from a launcher has no terminal, so a stderr-only stop would look like a blik that never opens (rule 8). Against: a second window path to keep working (it uses eframe's defaults and the build's own renderer, since the refused file may be the one that names another). | DESIGN 39 | T-355, D-340, standard rules 8 and 32 |
| D-350 | 2026-11-24 | Compare with up to four panes (T-331, R6): `a` holds the active picture as a new pane and moves the active pane on; shift+a drops the active pane (two stay); ctrl+tab makes the next pane active, the pictures staying in their places (each role has a screen slot); three in a row (`v` a column), four as 2x2; held panes follow the link and stay decoded; the riffle skips them; pairs (D-217) refuse the three keys. Against: four panes are small, and compare gets one more add key. | DESIGN 17 | T-331, D-136, D-217, the plan's R6 |
| D-349 | 2026-11-24 | The list follows its folder (T-326, R9): an inotify watch through libc (no crate) on a folder's own list (a folder, a file's folder; subfolders too for a recursive list). A file written and closed or moved in joins in its sort place; one deleted or moved away leaves with its mark; a rename inside keeps the item; the shown picture stays. Batches after 100 ms quiet or 500 ms. While a filter is on the new pictures wait for all; while one of blik's own file runs is on its worker the batches wait for it. Another list stops the watch. A folder on sshfs / FUSE, NFS, SMB, 9p, Ceph or AFS is not watched, and the status line says `not watched: ...`. `[files] watch = true` by default. Against: on by default, a folder being written (a camera import) keeps the list growing; a changed file is not reloaded. | DESIGN 38 | T-326, D-056, D-107, the plan's R9 |
| D-348 | 2026-11-24 | `stats_report` (T-339, R8): `blik stats`'s report on a plate, for the marked files, else the list (each item with a file on disk). The files are read on a worker thread (`blik-stats`, D-107), the plate says `stats: reading N files` meanwhile; then a box at its full size from its first frame (T-321) shows the heading (`Stats - N files (the marked | the list)`) and the CLI's own lines (`stats::Stats::render`, counts and spreads, no file names), scrolled by the wheel; Esc closes it. No default key: the palette and `[keys]`. dupes stays alt+d (R8): its plate line already names the groups (T-101, D-271), so neither a group count to add nor a walker. Against: a report view is a step toward a manager (D-003); it shows what the CLI prints and acts on nothing. | DESIGN 36.3 | T-339 (D-331), D-077, D-271, the plan's R8 |
| D-347 | 2026-11-24 | The palette goes to a file by its name (T-336, R7): the current list's names (each item's label, a file's name) match a query by case-insensitive substring (Unicode lowercase), the names that start with it first, each group in list order; at most 50 file rows after the command rows, then one dimmed "+ N more file names" line that is never selected. The names are read once on the window thread at the first non-empty query of an opening and matched on a worker thread (`blik-palette-files`), the newest query of those waiting; an Enter typed before the rows came waits for them, at most 500 ms. A number asks too (IMG_0001 by 0001), after its own line. A pick goes by the item's id, so a list that changed under the box still reaches the file, or says it left. Names are drawn, never logged: the `--verbose` lines carry counts, times and list positions. Against: a typo finds nothing (a fuzzy match would, with a crate and a ranking to rule); 10^5 names read on the window thread once an opening (B-85: 8.7 ms on testpc, one 175 Hz frame; T-358). | DESIGN 36.3 | T-336 (D-331), D-332, the plan's R7 |
| D-346 | 2026-11-24 | `optimize_marked`, `strip_marked`, `orient_marked`, `recompress_marked` (T-337): the CLI's fix verbs on the marked (else the shown) pictures, at the CLI's defaults (optimize level 2 without progressive coding, strip all but the ICC profile, orient losslessly only with an unaligned JPEG skipped, recompress a JPEG into a JPEG XL), written as copies into the export folder alt+s writes to (`[batch] export_dir`, D-070), never over a source. A confirm line on the plate names the verb, the file count, what it makes, the folder and "u deletes the copies"; a fresh Enter runs it, any other key drops it. It runs as alt+s's export does: on a worker, `verb N/M` on the plate, the summary at the end, u / U through `Action::Export`. recompress without cjxl or libjxl refuses before the line. No default keys: the palette and `[keys]`. Against: four more file writers in a viewer (D-003 holds: they write copies, the CLI's batch verbs, no edits). | DESIGN 36.3 | T-337 (D-331), D-070, D-094, D-100 |
| D-345 | 2026-11-24 | `datefolders_marked` (T-338): `blik datefolders` on the marked (else the shown) pictures, run as F2's rename is (T-227, D-281): a worker plans by `[organize] folder_pattern` under each file's own folder, the plate's count line (images, companions, folders, what is skipped) waits for a fresh Enter (no key repeat; any other key drops it), a worker moves, the list follows, u / U undo and redo it. The undo log is named `datefolders`, as the CLI's, so `blik undo` takes it back too. No default key: the palette and `[keys]` reach it. The GUI's history keeps the organize kind with the moves (`Action::Renamed`), so its plate words follow it. Undated files are skipped and counted, as F2's are (no `--mtime-fallback`). Against: a mass move started from a text line; the count line and the second Enter are its guard. | DESIGN 36.3 | T-338 (D-331), D-074, D-281 |
| D-344 | 2026-11-24 | Two session settings as commands (T-340, DESIGN 36.3 item 5): `colour_management_toggle` (a bool, so one toggle; the palette's row says "- on") and `tile_sound_focused` / `tile_sound_all` (direct picks, as D-343's). Neither writes the config file, and each plate line ends "(this session)". Both act with nothing open: the tile sound sets the session's value, and an open tiles window, its view tiles and the collage's video cells follow at once (under "all" each tile gets its own mute back, a tile held for a fill keeps it for the release). Colour management is converted at decode (T-052), so the switch drops every decoded picture, thumbnail and texture of the window and its view tiles, and the shown picture decodes again. The disk thumbnail cache (T-015, off by default) keeps the thumbnails it wrote. Against: a session setting the config does not show; the plate says so. | DESIGN 36.3 | T-340 (D-331), D-285, D-210 |
| D-343 | 2026-11-24 | The command palette as built (T-332, DESIGN 36): eighteen direct picks as five parameterised commands (`order_*` 4, `filter_*` 4, `collage_layout_*` 4, `tiles_layout_*` 3, `theme_*` 3) and `palette` itself, each bindable in `[keys]`; every refusal by state in blik-core's `palette::refusal`, which `execute` asks first and the palette asks per row at its opening, each line `<id>: <reason>` (alt+up's, ctrl+arrows' and the clip keys' plate lines gain the id; every refusal also a `blik: <line>` verbose line); a collage layout left out of `[collage] layouts` joins the cycle for the session when picked; a theme switch keeps the `[colors]` roles the config set; in the tiles window `:` is the window's palette even on a focused view tile; the list 14 rows high with its scroll bar always shown, so the box keeps its size (T-321) | The handlers' state checks that stay their own (the toggles' in-grid checks, compare's two pictures, the tiles' video and glow checks, a running export) leave such a row undimmed with its reason still on Enter; a view tile's own palette is a later choice | DESIGN 36, D-330 .. D-333, journal 0384 |
| D-259 | 2026-11-08 | Esc never quits the tiles window, with blik's own keys and with `--keys=mpv`: `[keys.tiles] escape = "fullscreen_off"`, which returns a filled tile to its cell, else leaves fullscreen, else does nothing; q closes one tile, the last quits (amends D-226's keys). The mpv profile carries the same line for the tiles table, so a config written before 0.6.74 (`escape = "quit"` there, the first start writes every table) cannot undo it for the media library organizer's helpers. Under `--keys=mpv` F8 and Shift+Enter open the grid on a video as on a picture (amends D-247; mpv's F8 playlist overlay no longer reaches a video under the profile); with blik's own keys Shift+Enter is the grid in the viewer, the grid and on a video (beside Enter). A plain mpv tile keeps every other key for its mpv, F8 included: the grid of a tile comes with the view tiles (T-208). `--version` lists `tiles-esc` and `video-grid-keys`. The owner's own config keeps its `escape = "quit"` until merged from `config.toml.new` | 25, 15, T-207 | the owner, 2026-11-08 ("Tiles window, both key sets (Recommended)"; the organizer's round 0342: "I said I don't want esc to close things by accident!", "blik shift+enter opens grid for both videos and images") |
| D-258 | 2026-11-08 | One run per suite in a release: `just test-package` leaves the release flow (makepkg's check() is the package's test gate; a failure there costs one rebuild); the headless suites run once, on the packaged binary inside `just installed-test`, which runs chrome and dialog always and the video, plugin, ipc, compare and collage suites when their files changed since the last tag (`SUITES=` forces, `DRY=1` prints); the code commits keep `just test`, test-minimal, clippy both ways and fmt-check. Measured before (0.6.73): 14 min of runs, the same 546 tests three times, plugin-test four, three release compiles | CLAUDE.md Release / Tests, scripts/installed-test.sh, journal 0264 | the owner, 2026-11-08: "A: one run per suite (Recommended)" after "every release, 20 minutes of tests, this is getting crazy" |

## 12. Extensibility architecture

Two clean tiers; plan the SEAM day-0, build the rest later. The discipline: extensions must
respect the "natural home" boundary (view/riffle/cull/light-edit/batch; delegate
content-work) - the plugin API is where that discipline is most at risk.

- Tier 1 - the SEAM (day-0, cheap): the command/action registry (O-1) + a stable
  named-action vocabulary + a STATE SURFACE (what a hook/plugin sees: current path,
  selection, index, dims, EXIF, ...). BOTH the ':'/Ctrl+P palette AND external hooks target
  it. External hooks = blik invokes a program with the current/selected file(s) as an argv
  vector + a defined stdin/stdout contract, PLUS a BIDIRECTIONAL IPC socket to drive blik -
  commands IN (open / load-playlist, next, prev, goto-index, quit, slideshow,
  overlay-text) + events OUT (current-item-changed(index/id), action-key, exit); imv-msg
  style, fully specced by the media library organizer's use-case
  (a private note / O-3). Any language (Python/Lua/bash/a Rust binary).
  LIMIT: FILE + CONTROL ops ONLY - explicitly NO pixel work (shoving a decoded framebuffer
  over a process boundary is slow).
- Tier 2 - in-process image ops (v1): compiled Rust behind CARGO FEATURES / built-in modules
  (not a runtime ABI). Full pixel/GPU access, safe, fast; cost = recompile to add one. A
  module that proves good enough GRADUATES into blik-core. This is where "Rust submodules
  that do complex image operations" live. The plugins blik 1.0 ships with are these
  (2026-10-11, D-128): cargo features plus runtime off-switches and PKGBUILD presets,
  section 14.
- Post-v1 - WASM as the ONLY runtime in-process plugin path: blik embeds a WASM runtime
  (wasmtime); a plugin is a single `.wasm` (compiled from any language) dropped in a plugins
  dir, run SANDBOXED via host functions (it can only do what blik grants). Pixel-capable at
  near-native speed with no process-boundary copy - the one thing Tier 1 cannot do and Tier
  2 needs a recompile for. THE example [owner]: a G'MIC filter plugin - gmic-qt's 500+
  filters (G'MIC already has WASM/emscripten builds) packaged as one sandboxed `gmic.wasm`,
  so the palette gains the whole filter library while blik-core NEVER grows a filter engine
  (keeps "not an editor"). Others: an exotic-format decoder, a U2Net background remover, a
  local "describe this image" model, a perceptual-hash near-dup grouper - each one sandboxed
  file, no C-ABI, no marketplace.
- SEPARATELY (the mirror): blik-core + egui/wgpu/image all target wasm32, so blik itself can
  compile to a CLIENT-SIDE WEB VIEWER (drag photos into a browser tab, decoded + displayed
  locally, nothing uploaded). Viewer-only on the web: no filesystem, no Wayland, no cull.
  The symmetry - ONE platform-agnostic blik-core powers native GPU / CPU / TUI / WEB builds
  AND hosts WASM plugins; a Rust->wasm filter can run in native blik (via wasmtime) and web
  blik (the browser's engine): write-once, run-both.
- REJECT: Rust-dylib plugins (Rust has no stable ABI - fragile, unsafe, version-locked; the
  nomacs/pqiv dlopen trap) and a plugin marketplace/downloader (nomacs had one).
- Trust: external scripts + Tier-2 modules run with full user privilege (fine for a personal
  tool - your own code); WASM is the sandboxed path for running OTHERS' plugins safely. Do
  not pretend un-sandboxed hooks are safe to share.

## 13. Chrome modes and the first-run choice (T-062; D-124, D-125, D-126)

The owner, 2026-10-11: blik shows only the picture, so a mouse user sees no way in. "I
agree with [ui] chrome = "minimal" | "menus" | "toolbar". where toolbar allows menu to apear
on key press and another mode that has toolbar and menus visible all the time. Wizzard
happens only on the very first start with no config created, then it's gone. ... we only
select the icons for existing features once ... the one command list to maintain and menu
and toolbar grow from that."

- **`[ui] chrome`**, four modes (D-124):
  - `minimal`: today. No bars; the keys, `?` help, the one context menu.
  - `menus`: a menu bar, always shown.
  - `toolbar`: an icon toolbar, always shown; the menu bar appears on a key (Alt or F10, as
    in Firefox) and hides again.
  - `full`: toolbar and menu bar, both always shown (name confirmed 2026-10-11).
- **One source.** The command registry (key -> named command, section 4, O-1) gains, per
  command: a label, a menu path (File / Edit / View / Go / Organize ...), an icon and a
  toolbar flag. The menu bar and the toolbar are generated from it, and every entry shows
  the command's current key from the live keymap, so a rebinding shows there too. Icons are
  chosen once for the existing commands; a new command brings its own row. A command with no
  icon is never on the toolbar.
- **The first-run choice** (D-125, D-126): on the first GUI start with no `config.toml`,
  the picture opens at full speed and the choice is an overlay over it: the four modes with
  a preview each, picked by keys 1-4 or a click; Esc or closing it answers `minimal`. The
  answer writes `config.toml` once, ds's way: the full commented template with `[ui] chrome`
  uncommented to the answer, create_new (never overwrites), the template marker advanced as
  `init` does. It never comes back; the mode stays changeable through the config key, a menu
  entry and a palette command.
  - Existing users with a config file: no overlay, `minimal` (a config without the key).
    Existing users without one see it once after the upgrade, and then have a config.
  - A failed write never stops the start: the status line says the file could not be
    written, the answer holds for the session and the overlay comes back next start.
  - SUPERSEDED 2026-10-11 (D-126): the open storage question (H-49) and its proposal, a
    `<state>/ui.toml` overridden by the config key, which put one setting in two files.
    blik's init-only rule (the `crates/blik-core/src/config.rs` module doc, after
    the packaging standard's xdg-config-defaults sec 2) gives way to ds's rule; the module
    doc changes with T-062's code, and that standard is asked to adopt ds's rule by handoff.
  - Never shown and never written by: CLI subcommands, `--selftest*`, and bench runs (the
    bench seeds `[ui] chrome = "minimal"` in its private config: every published number
    stays minimal; a toolbar would shrink the picture as XnViewMP's does, D-123).
- **BUILT 0.6.32 (journal 0135; H-58 ruled 2026-10-12: Phosphor, the switch for the session
  only, the done-when agreed). The plan as built:**
  - **Registry:** `Command` in blik-core (`crates/blik-core/src/input.rs`, 95 commands, its
    `group()` already sorts them for `?`) gains `label()`, `menu()` (File / Edit / View / Go /
    Help and an optional submenu), `icon()` (an icon NAME such as "trash", so blik-core stays
    toolkit-free; the front-end maps names to glyphs) and `toolbar()`.
  - **Menus:**
    - File: Recent folders...; Open with... (the chooser, which lists the `[open_with]`
      entries); Shrink, Shrink to..., Convert...; Copy image, Copy path; Quit.
    - Edit: Undo, Redo; Move to > 1-9 and Copy to > 1-9, named by their target folders, an
      unset slot greyed ("no target"); Trash, Delete permanently; Mark, Clear marks, Arm cull;
      Rotate file / Flip file / Crop (they change the file).
    - View: Zoom in / out, Fit, Scale > (fit, actual, fill, width, height); Rotate view; Full
      screen, Info, Filter; Grid, Folder tree, Compare, Collage; Slideshow > (start / stop,
      slower, faster, shuffle); Animation > (play, frame back / forward); Chrome > (minimal,
      menus, toolbar, full).
    - Go: Next, Previous, First, Last.
    - Help: Keys (`?`).
    - A mode's own keys (compare, collage, grid rows, pan, tree) stay keys and `?` only.
  - **Toolbar** (17, left to right): Previous, Next | Zoom out, Zoom in, Fit, Full screen |
    Rotate view left, right | Grid, Folder tree, Compare, Collage, Slideshow | Undo, Trash |
    Info, Keys. Each shows its tooltip with the label and the live key.
  - **New commands:** `chrome_minimal`, `chrome_menus`, `chrome_toolbar`, `chrome_full`
    (switch for the session; the status line names the config key that keeps it, as blik
    never rewrites config.toml after the first run) and `menu_bar` (F10: shows and hides the
    menu bar in `toolbar` mode).
  - **Icons:** D-144 (PROPOSED; amended by D-322, the font carried in blik while the crate
    lagged egui; back on the crate since T-314): Phosphor, regular weight, through egui-phosphor
    0.15.0 (egui ^0.38, MIT / Apache-2.0, +489 KB), behind the cargo feature `chrome-icons` (default on);
    the font is added to egui's fonts only when a bar first shows, so `minimal` and the bench
    pay nothing. Without the feature the toolbar shows short labels. The survey:
    RESEARCH_icons.md.
  - **As built, beyond the plan:**
    - F10 floats the menu bar over the picture wherever it is not shown already: in
      `toolbar`, in `minimal` and in full screen. It moves nothing (the GUI KB's "chrome does
      not move under the pointer"); Esc or F10 hides it.
    - The bars hide in full screen.
    - The first-run question never comes with `--config` or `--input-ipc-server`: the media
      library organizer starts blik with the socket and binds 1-5 (ratings), which the
      question's 1-4 would take.
    - The icon font is live one pass after it is added: the toolbar draws words for that one
      frame.
  - **After the owner's H-59 (journal 0136):** 1-4 show the choice behind the question and OK /
    Enter writes it (Esc writes `minimal`); F10's bar floats below the toolbar; information
    lines on the status line fade after 5 s while failures stay until the next command.
  - **After the owner's H-60 (journal 0140, D-147):** in `toolbar`, F10's menu bar is the top
    panel and the toolbar moves below it while it shows ("The menu has to appear on very top,
    the toolbar has to shift bellow it"); in `minimal` and full screen it still floats at the
    top. Supersedes the two F10 placements above for `toolbar`.
- **Costs:** an icon set is a new dependency (D-144 PROPOSED, after the survey in
  RESEARCH_icons.md: an icon font crate or bundled SVGs); egui has menu bars built in. The GUI house style holds
  (`../gui_lessons_learned/house-style.md`): every mouse action has a key, context menus
  belong to the GUI.
- Tier 2. T-062's `done when` is agreed before code. Placement: before 1.0 (D-127), in the
  unordered group after IPC, the collage and S17 (D-131).

## 14. Plugins and build presets (T-066; D-128, D-016, D-087)

The owner, 2026-10-11: blik 1.0.0 ships "with set of plugins that can be turned on/off along
with the PKGBUILD to allow building with minimal or all or something in between features".
Ruled: build-time plus runtime, one PKGBUILD with a preset switch. BUILT 0.6.31 (T-066,
journal 0130): `[plugins] http` and `ipc`, `[ipc] server = "auto"`, `blik --version` naming
the features, dist/PKGBUILD `_preset=all|default|minimal` with the `_features=()` override;
WASM (S19) joins when the owner rules on D-143; `video` (S17) is not built (D-142, closed
2026-10-12: the media library organizer routes videos to mpv).

- **A plugin is a cargo feature** (D-016's tier 2: compiled Rust, no runtime ABI, no
  dylibs). Not compiled in = the feature's surface says "not compiled in" (as `jxl` and
  `avif-out` do today, D-087).
- **A runtime off-switch** in a `[plugins]` config section for a feature that acts on its
  own: opens a socket, makes network calls, or lists new kinds of files. On when compiled
  in. Formats and encoders get none: a decoder that is present costs nothing until a file of
  its kind is opened. Proposed, UNVALIDATED until T-066:

| feature | what | weight / dependency | default build | `[plugins]` switch |
|---|---|---|---|---|
| `turbo` | lossless JPEG edits, faster JPEG decode | system libjpeg-turbo | yes | no |
| `avif-out` | AVIF output | rav1e, 3.4 MB | yes | no |
| `heif` | HEIF / AVIF view | system libheif | no (PKGBUILD: yes) | no |
| `libwebp` | lossy WebP output | system libwebp | no (PKGBUILD: yes) | no |
| `png-squeeze` | `blik optimize` PNGs | oxipng + system libdeflate, 0.4 MB | yes | no |
| `jxl` | JPEG XL view + `recompress` | system libjxl through jpegxl-rs (T-105, D-168; jxl-oxide until 0.6.39) | yes | no |
| `ipc` (T-063) | control socket | NEW | yes (proposed) | `ipc` |
| `http` (T-074, T-064) | http:// and https:// pictures (the command line, a controller's list) | ureq + rustls with ring (C, so dist/PKGBUILD has `!lto`, D-140), system certificates (D-134) | yes (built, journal 0128) | `http` (built, journal 0128) |
| `video` (T-070, S17) | video first frame / preview: NOT BUILT (D-142 closed 2026-10-12) | - | - | - |
| `chrome-icons` (T-062) | toolbar icons | NEW (the icon set's D-row) | yes (proposed) | no (the chrome mode is the switch) |
| `wasm` (T-090, D-167) | WASM plugins: the histogram (T-098), then the plugin line | wasmtime 48, its long-term line (49 until 0.6.134, T-433), +11.3 MB; the build needs `rust-wasm` | no (PKGBUILD: yes) | `wasm`, plus one key per plugin (built, journal 0156) |

- **PKGBUILD presets:** `_preset=all` at the top (today's package already builds every
  feature), `minimal` = `--no-default-features`, `default` = cargo's default set;
  `_features=()` non-empty overrides the preset for an in-between build. `check()` tests the
  same set (D-051). One AUR package.
- **What a build has:** `blik --version` lists the features compiled in, so a bug report
  names its build (proposed).
- D-016's WASM runtime plugins stay post-v1; nothing here needs them. SUPERSEDED 2026-10-12
  (D-151): before 1.0; three proposals and a survey in RESEARCH_plugins.md, the owner picks (H-66).

### 14.1 WASM plugins (T-090; D-160, D-166, D-167, D-143, O-9)
BUILT 2026-10-14 (journal 0156). The runtime is wasmtime 49 (S19; 48, its long-term line,
since 0.6.134, T-433), behind the cargo feature `wasm`, which only the package carries
(PKGBUILD `all`, not cargo's default set; D-167).
blik's own plugins are compiled to wasm32-unknown-unknown when blik is built (blik-core's
build.rs, the `rust-wasm` package) and embedded in the binary. A user plugin folder comes
later as its own task.
- **The three contracts.** Every plugin exports `alloc(len) -> ptr` and one of:
  - **measure** (a frame in, numbers out): `measure(px, w, h, out, cap) -> n`. It reads
    RGBA8 at `px` and writes up to `cap` f32 values at `out`; a negative n is an error. Used
    by the histogram (T-098), and later the assess plugin, tilt, screenshot-or-photo and
    dominant colours.
  - **pixel** (a frame in, a frame out, drawn while viewing, never saved; O-9): `pixel(px,
    w, h) -> status`, in place, same size.
  - **metadata** (EXIF fields in, a string out): `metadata(inp, len, out, cap) -> n`. The
    input is UTF-8 `key=value` lines; the output is UTF-8, a name or a badge.
- **Imports, nothing else** (module `blik`): `params_get(name, len) -> f64` (NaN when
  unset), `data_get(name, len, ptr, cap) -> n` (a named byte block blik hands this call,
  copied into the plugin's memory; n its full size, -1 when there is none; D-221, for
  T-093's LUT), `log(ptr, len)` (a line for `--verbose`), `progress(f32)`. No files,
  network, clock or WASI.
- **Isolation per call:**
  - a fresh instance for every call, so no state carries from picture to picture;
  - the module is compiled once, on its first use, and nothing at start;
  - a memory cap (256 MiB) and a deadline (2 s, epoch interruption armed by a watchdog
    thread that exists only during a call, so idle stays at 0 %).
  A trap (a crash, `unreachable`, a panic) or the deadline ends that call with an error that
  blik shows where the plugin's result would be (the histogram's panel). blik itself never
  goes down.
- **Switches:** `[plugins] wasm = false` turns the runtime off at run time; one key per
  plugin (`[plugins] histogram = false`, `shake = false`). Both parse in every build, as `http` and `ipc` do;
  without the feature the overlay simply has no histogram, and `blik --version` lacks
  `wasm`.
- **The histogram (T-098, measure):** RGB, 256 bins per channel, from a copy of the shown
  picture of at most 512 px on its long side. It is drawn in the `i` info overlay.
- **The shake risk (T-100, metadata; D-163 K):** blik reads `ExposureTime`,
  `FocalLengthIn35mmFilm` and `FocalLength` from the file's EXIF
  (`stats::shake_fields`). The plugin returns "shake risk: 1/30 s at 50 mm" when the shutter
  was slower than 1 / the 35 mm focal length, and nothing otherwise.
  - Without the 35 mm field it uses the lens's own focal length and adds "(no 35 mm focal
    length)".
  - The line is read once per picture and sits in the `i` overlay's text panel;
    `[plugins] shake = false` turns it off.
- **The tilt hint (T-099, measure; D-163 J):** "tilted 2.3 degrees clockwise" in the `i`
  overlay's text panel when the picture's dominant lines run 0.4 to 20 degrees off level or
  upright; a hint only, blik never straightens. `[plugins] tilt = false` turns it off.
  - Its copy is 1024 px on the long side and averaged (`plugin::shrink_area`), not the
    measure contract's 512 px nearest-pixel copy: a line under a degree off rises only a
    pixel or two over 512 px, and a nearest-pixel copy's skipped rows and columns make
    upright and level seams in fine texture that outvote the picture's lines (journal 0210).
  - The plugin: Sobel edges (the top tenth, none within 1 % of the frame's edge) vote for
    the turn that lines them up, level and upright lines alike (a Hough vote over -20..20
    degrees, 0.1 then 0.02 degree steps); the confidence is how far the best turn stands
    above the mean.
  - Shown at confidence 0.2 or more: on the ten CC0 camera photos and turned copies of four
    of them, every reading at 0.2 or more was right within 0.3 degrees, every wrong one
    under 0.12; a short horizon and turns under a degree mostly read level (no hint).
  - It runs on the window thread the first time `i` shows a picture, about 90 ms on a
    17.7 MP photo (release, desktop).
- **The phone-processing line (T-095, metadata; D-161):** "phone processing: Google (HDR+
  multi-frame merge)" in the `i` overlay's text panel when EXIF Make / Model / Software say
  a phone's computational pipeline made the picture; nothing for a camera. `[plugins] phone
  = false` turns it off.
  - The rules are Luminary's `comp_photo::detect` (D-161's grant, the header names the file
    and commit): Google, Apple, Samsung and OnePlus by name, then a list of phone makes; the
    line names the vendor and the one method that tells its pipeline apart. One change: a
    Sony camera (ILCE, DSC, ZV, ...) is not a phone, which Luminary's list says of every
    Sony. T-205 (2026-11-10): HDR- (Handycam, action cams) and ILX- (ILX-LR1) are
    cameras too, as exiftool 13.55's Sony tables name them; FDR-, MVC- and UMC- are not in those
    tables and stay out until a public source shows them (Luminary told by handoff).
  - The EXIF is read once per picture for both EXIF plugins (`stats::exif_fields`, a text
    value cut at its first line break so it cannot pose as another line).
- **The genre word (T-094, metadata; D-272, D-161):** `blik rename`'s `{genre}` token
  (journal 0278): landscape, portrait, street, macro, wildlife, architecture, night, astro,
  sports, event or uncategorized, from EXIF focal length, ISO, exposure, lens, GPS and flash
  (`stats::genre_fields`). The tree is Luminary's `genre::classify` (D-161's grant, the header
  names the file and commit); one change: the flash is EXIF's Flash tag (its fired bit), where
  Luminary reads exiftool's maker-note summary. `[plugins] genre = false` refuses a pattern
  with `{genre}`; the other tokens (`{make}`, `{model}`, `{lens}`, `{n}`) are built in.
- **The dominant colours (T-103, measure; D-163 N, D-220):** up to five swatches in a row
  under the histogram, the largest share first, each with its share. `[plugins] colours =
  false` turns them off. Sorting or filtering the list by colour is T-200's (D-253; was
  T-164's, D-220).
  - k-means (k = 5) on at most 16384 of the 512 px copy's pixels, transparent ones left out;
    the seeds are the fullest cells of a 16-level colour histogram, each at least 40 (RGB
    distance) from the ones before, so the swatches never change between runs and a picture
    of two colours shows two; a cluster under 0.5 % is dropped.
- **Screenshot or photo (T-102, measure; D-163 M, D-220):** "looks like a screenshot: 84 %
  flat, no camera EXIF" in the `i` overlay's text panel; nothing for a photo. `[plugins]
  screenshot = false` turns it off; the filter that hides screenshots is T-200's (D-253; was
  T-164's, D-220).
  - The plugin measures two shares on the 512 px copy: flat (pixels equal to their right and
    lower neighbours, exactly) and edges (neighbour pairs whose luma steps by more than 48).
    blik calls it a screenshot when flat times edges is 0.006 or more and the file has no
    camera EXIF (a Make, Model, exposure or focal length; `stats::camera_exif`).
  - Either share alone fails (journal 0213): a dark photo saved small as JPEG is 0.39 flat,
    a textured one 0.23 edges, and JPEG trades a screen's flat for edges. The product: the
    CC0 photos at most 0.0026, screens of text 0.014 and up. A drawing or a cartoon of flat
    fills and outlines reads as a screenshot: the hint says "looks like".
- **Assess (T-091, measure; D-160 A E F, D-161, D-251, D-252):** BUILT 2026-11-07 (journal
  0259). Luminary measures the same input since 2026-11-08 (`blik-assess-v1`, luminer:D-019).
  "sharp 436, mean 117, blown 0.0 %, crushed 0.0 %, noise 3 / 3 / 3" in the `i`
  overlay's text panel, under the tilt hint. `[plugins] assess = false` turns it off. The
  numbers, all raw:
  - sharpness: Luminary's variance of the Laplacian;
  - mean: the mean brightness, 0 to 255;
  - blown and crushed: the shares at luma 250 or more and at 5 or less;
  - noise: per channel, the MAD of that channel's Laplacian.
  - Its input is the 512 px area-averaged copy with the aspect kept (D-252), not Luminary's
    300 x 300 squeeze. The functions are Luminary's (D-161's grant, the header names the
    file and commit), and so is the grey: image 0.25.10's `to_luma8`, its f32 path with
    moxcms's BT.709 coefficients. On generated frames the seven numbers equal Luminary's own
    exactly. On the CC0 camera set blik's copy of the shown picture reads within 2.4 % of a
    512 px copy of the full decode, in the same order.
  - No threshold and no "blurry" word until Luminary's O-4 calibration. Sorting by
    sharpness and marking below one are T-164's, the BRISQUE score T-199's (D-251).
  - It runs on the window thread the first time `i` shows a picture: 12-15 ms on a 17.7 MP
    photo, 31 ms for the first (the module compiles).
- **BRISQUE (T-199, measure; D-287):** BUILT 2026-11-11 (journal 0295). A WASM plugin
  `brisque` (`[plugins] brisque`), its line in the `i` overlay's plugin lines ("BRISQUE 23.4 (0
  best, 100 worst)"; "BRISQUE not rated (no texture)" for one flat colour, whose score is NaN in
  OpenCV too), measured on the same 512 px area copy as assess (D-252), on the plugin lanes'
  fast lane (35 ms headless with the module's first compile). The arithmetic is OpenCV
  contrib's quality module (modules/quality/src/qualitybrisque.cpp, read 2026-11-10,
  Apache-2.0), written fresh in Rust:
  - grey by OpenCV's BGR2GRAY (fixed point: R 4899, G 9617, B 1868, rounded, 14 bits), then
    0-1; two scales, the picture and a bicubic half (OpenCV's INTER_CUBIC, a = -0.75);
  - MSCN: (I - mu) / (sigma + 1/255), mu and sigma from a 7 x 7 Gaussian of sigma 7/6 with
    replicated borders, sigma = sqrt(E[I^2] - mu^2); where rounding makes that negative
    `cv::pow(x, 0.5)` gives NaN (cv2 5.0.0, not the absolute value its documentation names),
    and such pixels count in a fit's total only. The blur rounds as OpenCV's AVX2 code does,
    a fused multiply-add a tap (equal to cv2's on every pixel; a plain sum flips the sign of
    flat areas' MSCN); the half-size resize goes through Intel IPP in OpenCV and differs by
    about 1e-7 a pixel;
  - an AGGD fit (gamma searched 0.2 to 10 by 0.001) of the MSCN and of its four neighbour
    products (right, down, down-right, up-right), 18 features a scale, 36 in all;
  - each feature scaled to -1..1 by the LIVE range file, then the RBF support-vector
    regression of the LIVE model file (`sum alpha_i exp(-gamma |x - sv_i|^2) - rho`), clamped
    to 0..100.
  - The weights come from the installed OpenCV 5.0.0-13's
    /usr/share/opencv5/quality/brisque_model_live.yml and brisque_range_live.yml, converted
    by scripts/brisque-weights.py into a committed asset with their notice (the LIVE
    database's authors acknowledged). Its done-when: within 1 point of
    `cv2.quality.QualityBRISQUE` on 5 or more CC0 photos given the same pixels; met by
    scripts/brisque-check.py: the ten CC0 camera photos within 0.0234 points, four generated
    frames within 0.001.
  - The plugin returns the score and the 36 features (37 values); blik shows the score.
- **Sort and mark by sharpness (T-164; D-251, D-253, D-257):** BUILT 2026-11-08 (journal
  0263, B-66). A folder pass measures every picture of the list with the assess plugin, off
  the window thread (`[perf] thumb_workers` wide), the results in memory for the session.
  shift+o (`sort_next`) cycles the list's own order -> sharpest first -> back (by colour and
  by capture time joined the cycle with T-232 and T-327); alt+m
  (`mark_below`) marks every picture less sharp than the shown one, so the line between sharp
  and blurry is the user's eye, not a number. About 16 ms of wall time a 17.7 MP photo on
  desktop. The filters by rating, label, screenshot and colour are T-200's.
  alt+d (`mark_dupes_keep_sharpest`, T-101, D-271, journal 0277) marks every picture of a
  near-duplicate group but its sharpest: the same pass hashes its decode with blik-dhash-v1's
  arithmetic, pictures 4 bits or fewer apart group through each other (`dupes::near_groups`, as
  `blik dupes`), a tie keeps the first; on an unmeasured list it starts the pass and marks when it
  ends, without sorting.
- **XMP sidecars (T-096, built in, no WASM; D-160 G, D-161, D-220):** "XMP: rated 4 of 5,
  label Blue" in the `i` overlay from an `<image>.xmp` next to the picture (xmp:Rating: -1
  is "rejected", 1 to 5 "rated N of 5"; xmp:Label; darktable:rating_stars when xmp:Rating is
  missing). `[plugins] xmp = false` turns it off. blik only reads (whether it writes when
  its user marks: Luminary's answer, asked by handoff); the filter by rating or label is
  T-200's (D-253).
  - The reading is Luminary's `read_sidecar` (D-161's grant, header), with three changes:
    the file is opened non-blocking and read only when it is a regular file of at most 1 MiB
    (a FIFO under the name hung the reader), a label's XML entities are decoded, `'` quotes
    are read. Lightroom's `<stem>.xmp` (`DSC_0001.xmp`) is not looked for.
- **LUT preview (T-093, pixel; D-160 D, D-221):** shift+l (`lut_next`) walks the `.cube`
  files in `luts/` of the config folder by name: off, each LUT, off again; the status line
  says "LUT: NAME (preview, not saved)". `[plugins] lut = false` turns it off. A preview
  only: the file on disk never changes, and the collage, compare and grid show no LUT.
  - blik parses the file (`lut::parse`: Adobe's Cube 1.0 as Resolve writes it, 3D only, 2
    to 128 points a side, a regular file of at most 32 MiB) and hands the plugin the table
    as f32s through `data_get`; the plugin interpolates each pixel between the eight grid
    points around its colour (trilinear), alpha kept.
  - A file that does not parse is named with its line in an amber status line and skipped;
    the folder is read again after the cycle comes back to off, so a LUT added meanwhile
    shows.
  - The LUT runs on a copy of the shown frame (shrunk to the GPU's `max_tex` first), at
    every upload of the picture, on the window thread: about 80 ms on a 17.7 MP photo's fit
    copy, 570 ms once zoomed in to the full decode (journal 0215). A window that grew no
    longer leaves the full frame as the shown entry (T-166, journal 0217: 579 -> 95 ms on a
    one-photo folder headless). A tiled strip
    (T-115) shows none, and its status line says so.
- **Focus peaking and clipping (T-092, pixel; D-160 B):** shift+f (`peaking_toggle`) marks
  the shown picture: in-focus edges green, blown highlights (a channel at 253 or more) red,
  crushed shadows (every channel at 2 or less) blue; clipping wins over an edge. The status
  line names the colours, "(preview, not saved)". `[plugins] peaking = false` turns it off.
  The collage, compare and grid show no marks, nor does a tiled strip.
  - An edge is where the 3 x 3 Laplacian of the luma (Rec. 601 weights) is at least 40. The
    Laplacian, not the slope (Sobel): a step blurred by a Gaussian of 2 pixels keeps about
    1/18 of its Laplacian but 1/5 of its slope, so a soft edge of high contrast stays
    unmarked while a sharp one of 40 levels is marked (the plugin's `threshold`, `blown`
    and `crushed` parameters; no config keys).
  - It runs like the LUT: on a copy of the shown frame (at most `max_tex`), at every upload,
    on the window thread, after the LUT when both are on (the marks over the LUT's
    colours). 19 ms the first time on an 800 x 600 picture (the module compiles), 3 ms after
    (plugin-test S).
- **Where the `i` overlay's plugins run (D-267, T-210, BUILT 2026-11-10):** not on the window
  thread (B-68: 52-105 ms of it per new picture). blik-core's `plugin_jobs` runs them on two
  lanes, tilt alone and the rest by speed, each lane with its own runtime. The overlay asks once
  per picture for the kinds it lacks; each line shows when its result comes (B-69: shake and
  phone 3 ms after the key, histogram 4, screenshot 8, colours 13, assess 28, tilt 81). A new
  picture drops the old one's queued jobs and late results. The LUT and focus peaking stay on
  the window thread: they change the picture itself, at upload.

## 15. IPC control protocol (T-063, T-064; D-015, D-131, O-3)

BUILT 2026-10-11 (T-063 + T-074, journal 0124; `just ipc-test`). RULED 2026-10-11 (D-132:
the mpv subset, the socket only when asked, T-063's done-when;
D-134: the HTTP source after it; D-135: plain `http://` ships with T-063 as T-074, because
the media library organizer's pictures are loopback `/blob` URLs; `[ipc] server = "auto"`
and `[plugins] ipc` wait for T-066). The organizer is the first controller: it drives mpv
today over mpv's JSON socket (`--input-ipc-server`, one socket per instance) and wants blik
to be its image player "with minimal change" (its handoff of 2026-08-27). So blik speaks a
subset of mpv's protocol, names and shapes included: a controller that drives mpv for
pictures changes its launch line (binary, flags) and keeps its socket code. blik accepts
`--image-display-duration` and, with T-064, `--http-header-fields`; the mpv-only flags the
organizer passes (`--idle`, `--force-window`, `--keep-open`, `--load-unsafe-playlists`,
`--hwdec`) are refused like any unknown flag, so the controller drops them.

- **Socket.** `blik --input-ipc-server=PATH` (mpv's flag name) creates a Unix socket at
  PATH, owner-only (the umask 077 at bind, never a chmod: 0700, the x bit means nothing on a
  socket; 177 for 0600 would make a folder another thread creates in that moment unusable,
  journal 0124), removed on exit; a stale file is replaced only when nothing answers on it,
  a plain file is never touched. Without the flag there is no socket, unless
  `[ipc] server = "auto"` puts one at `$XDG_RUNTIME_DIR/blik/blik-<pid>.sock` (T-066,
  D-135). `[plugins] ipc = false` (T-066) and a build without the `ipc` feature refuse the
  flag loudly (D-128). Each instance has its own socket (D-015's multi-instance;
  single-instance stays optional and later). With the flag and no file named, blik starts
  with an empty list and waits, as mpv's `--idle` does; no session is resumed or written.
- **A hidden window (D-215, T-163):** lines are read on their own threads and answered by the
  window thread, once per frame. On glow (the package default, D-179) a hidden blik answers at
  once; on `[perf] renderer = "vulkan"` (wgpu) a blik whose Wayland window nobody shows answers
  only once it is shown again, because no frame runs while it is hidden.
- **Framing.** One JSON object per line. A request is `{"command": [name, args...],
  "request_id": n}`; the reply is `{"request_id": n, "error": "success" | "<reason>",
  "data": ...}`. Events are lines with an `"event"` key and no `request_id`.
- **Commands (mpv names):**

| command | what blik does |
|---|---|
| `loadlist PATH replace\|append\|compare-pairs` | a playlist file, one path or URL per line, becomes the nav set; `compare-pairs` (blik's own, T-159, D-217; mpv refuses the word) replaces the list and opens it as compare pairs, an odd count refused with the list kept |
| `loadfile PATH replace\|append\|append-play` | one item |
| `playlist-next`, `playlist-prev` | next / previous |
| `set_property playlist-pos N`, `get_property playlist-pos\|playlist-count\|path` | go to / read the position |
| `observe_property ID NAME` | `playlist-pos`, `playlist-count`, `path`, `pause`, `focused`, `image-display-duration`, `force-media-title`, `loop-file`, `blik-collage` (T-158), on a tile's own socket `blik-tile-held` (T-609, 58.1): an event at once with the current value, then one on each change; any other name is accepted and stays null (the media library organizer observes `time-pos`) |
| `set_property loop-file inf\|no` | `inf` holds blik's own slideshow on that item, as mpv never ends a looping GIF; the controller decides when to move on. A read over a video is the video's own repeat (T-610, 58.2) |
| `keybind KEY CMD` | a key sends `CMD`; `script-message WORDS...` comes back as a `client-message` event |
| `show-text TEXT MS`, `osd-overlay ID none\|ass-events TEXT` | a text overlay; ASS markup is reduced to plain text and line breaks |
| `set_property image-display-duration SECS\|inf`, `set_property pause BOOL` | the slideshow (mpv's own image option) |
| `set_property force-media-title TEXT` | the title |
| `quit` | close |
| `blik COMMAND ARGS...` | any named command of blik's registry (O-1), e.g. a cull target or a collage layout |

- **Events:** `property-change {id, name, data}`, `client-message {args}`, `shutdown`.
  The media library organizer's two must-haves map onto these: its `current_item` is the
  `playlist-pos` change, its `action_key` a `keybind` to `script-message`.
- **Inside blik.** A listener thread parses lines into the same named commands the keys use
  (the registry is the one dispatch; IPC is a second driver into it), sends them over a
  channel to the window thread and wakes it; replies go out after the command ran. The
  window runs them in eframe's `App::logic`, which runs even while the window is hidden on
  another workspace, so a controller never waits on a hidden window. The
  parser, the reply and event encoding live in blik-core with unit tests; the GUI side stays
  thin.
- **URLs (T-074, D-135).** `http://` lines (and `blik http://...`) become a URL `Source`:
  fetched in memory by the prefetch worker with `--http-header-fields`, 5 redirects, 10 s
  connect / 60 s total, `[http] max_mb = 200`; view-only. `https://` since T-064 (journal
  0128, D-134): `rustls` with the ring provider, the system's certificates through
  rustls-platform-verifier (`SSL_CERT_FILE` / `SSL_CERT_DIR` override them), the TLS setup
  made on the first URL only; `[plugins] http = false` refuses URLs. Later: Range and
  `Accept: image/jxl` per D-101; only URLs a controller or the command line sends.
- **Trust.** Whoever can open the socket drives blik, as with mpv: the socket is the user's
  own (0600, in the user's runtime dir or the path the controller chose). No network
  listener.
- **Key profiles (T-080, D-154).** `--keys=mpv` (or `--keys mpv`) gives a list the mpv keys
  for the same actions, for the media library organizer's picture lists (its T-368). The rule,
  H-67 ruled 2026-10-13 "where it shows": a key whose mpv action shows on a picture does that
  in blik; a key mpv spends on video, audio or subtitles keeps blik's action. Order: the
  defaults, then the config's `[keys.*]` (the first start writes the full default tables),
  then the profile, then a controller's `keybind` (wins in every view). The keys, the viewer
  table unless named:
  - `>` / Enter next, `<` previous, Shift+Home / Shift+End first / last;
  - f fullscreen; Esc `fullscreen_off` (NEW: off when on, else nothing; viewer and grid), so
    Esc never quits;
  - Space pause (`toggle_play`, D-138's pause; p already); Shift+Q and Ctrl+W quit; Shift+I
    info;
  - Alt+arrows pan in mpv's direction (Alt+Left moves the picture right, the opposite of
    blik's Shift+Left); Alt+Plus / Alt+Equals zoom in, Alt+Minus zoom out; Alt+Backspace
    fit;
  - F8 and Shift+Enter the grid (viewer and grid; Shift+Enter since D-155); Delete unbound
    (viewer and grid: mpv's on-screen-controls key never trashes); compare Ctrl+D links the
    panes (Shift+D is the media library organizer's dataset key).
  `<` and `>` are read from the text the key types (egui has no key for them, and an ISO
  layout's `<>` key sends none), so they work on any layout; the same frame's Comma / Period +
  Shift key event is dropped. Keys only: the mouse is unchanged. Other profiles are added by
  name.
  - On a video (D-247, T-195): the profile edits `[keys.video]` by the same rule, Esc
    `fullscreen_off`, Enter next, Delete unbound (mpv's DEL reaches its on-screen controls).
    BUILT (journal 0256; `PARTS=mpvkeys just video-test`).

## 16. Collage and slideshow (T-065; D-131)

RULED 2026-10-11 (D-133, T-065's done-when agreed); BUILT 0.6.30 (journal 0129: blik-core
`collage` and `slideshow`, `crates/blik/src/collage.rs`, `just collage-test`). The owner's
answers: several layouts, a
key cycles them, more later; the slideshow gains collage pages, a rolling collage,
transitions, order and timing control; pictures from the folder or the marks, a set over
IPC, or an image set. No cull keys inside a collage (D-440).

- **Layouts** (a key cycles, `[collage] layouts` lists and orders them):
  - `justified`: rows of equal height, each picture at its own aspect, no cropping (Flickr /
    Google Photos);
  - `grid`: equal cells, each picture fit inside its cell;
  - `masonry`: equal-width columns, pictures at their own heights (Pinterest);
  - `featured`: one large picture plus a strip of the next ones;
  - these four to start (owner: "good start, possibly add more later"); each layout is a
    function from (screen size, the pictures' aspect ratios, N) to rectangles, so a new one
    is one function and its test.
  - videos (D-219, amended by D-226): the tiles are DESIGN 25, each tile an mpv laid out by
    these layout functions, `grid` by default, with two layouts of the media library
    organizer's beside it: `centre` (#2 big in the middle, the rest at the sides) and `best`
    (the biggest smallest tile). S27 PASS (journal 0228, D-225): six 1080p tiles with sound
    in one glow window, one libmpv core and render context each, drop no frame at 0.74x the
    CPU and 0.86x the VRAM of six blik windows placed by the organizer; what one window adds
    is organising the tiles inside blik.
- **How many:** `[collage] count = 6`, changed by keys; provisional until the owner has
  tested it ("have to test, not settled"); a layout may fit fewer when pictures are very
  wide or tall.
- **Slideshow** (today: one picture, a fixed time):
  - `single` (today), `pages` (N at once, all change together), `rolling` (one cell changes
    at a time, oldest first);
  - transitions: `none` (the default), `fade` (cross-fade, `fade_ms = 500`, configurable,
    e.g. 1000); `pan` (a slow pan / zoom, Ken Burns) later, not in T-065; per picture or per
    page;
  - order: in order, shuffle (each picture once per round), loop on / off;
  - timing: seconds per picture or page, pause, faster / slower keys, pause while the
    pointer is over the window (optional).
  - a progress bar (D-138, the media library organizer's handoff 2026-10-11, the owner: "the
    5s some configurable progressbar similar to current mpv"): a thin line along the bottom
    edge fills over the current picture's or page's time (`slideshow_secs`, or
    `image-display-duration` from a controller) and starts again on the next one; a manual
    next / previous restarts it; on pause it stands still, and resume continues where it
    stopped (mpv's way; until T-065 a resume restarts the interval); hidden while the
    slideshow is off, at `inf`, and while `loop-file inf` holds a GIF. Settings in `[view]`:
    `slideshow_progress = "windowed"` (also `fullscreen`, `always`, `never`; the owner's
    uosc has `progress=windowed`, and the organizer starts blik tiled, so it shows there),
    `slideshow_progress_px = 2`, `slideshow_progress_color` (R,G,B, default the accent).
    While it shows, blik repaints at most 30 times a second; no slideshow, no repaint (idle
    stays 0).
- **Sources:** the folder in view, or the marked pictures when there are marks (blik's usual
  "marked if any, else all"); a set sent over IPC (`loadlist`, section 15); an image set
  file in T-022's SET.toml shape.
- **Memory:** each cell decodes at cell size through the scaled decode path (T-050), not at
  full resolution, so N pictures cost about one screen of pixels plus the cache; the next
  page is prefetched like the next picture today.
- **Shared with compare (T-051):** both draw N rectangles at once. One layout and cell
  renderer serves both; compare adds linked zoom / pan and the cull keys for its two cells.
- **Bench:** a collage page time (key -> every cell shown) is a candidate T-067 measurement.
- **The media library organizer over IPC** (the organizer's answers, its handoff 2026-10-11,
  the owner in the organizer: "a cursor cell"): a collage has a CURSOR CELL, one highlighted
  picture moved by the arrow keys; keys a controller binds (the organizer's 1-5, j, Tab, a,
  n; the organizer no longer binds `c` on pictures, the organizer's 91c8119, so blik's own
  `c` stays) act on it; `playlist-pos` is the cursor's picture, with an event on every
  cursor move as on every picture change today; `time-pos` stays null; the organizer needs
  no command for the layout or the count (blik's own keys); a page change in a slideshow of
  pages moves the cursor to the page's first picture (the organizer counts a view per
  picture by its dwell rule, the pictures beside the cursor are not counted). blik's
  own cull keys never act on that cell (D-440).
- **The pictures on screen (T-158, D-211; the media library organizer's T-513):** the property
  `blik-collage` is a JSON array of the playlist indexes the collage draws, in placement order,
  `[]` when no collage page is up (the single viewer, compare, the grid, a cell open full size).
  `get_property` answers it any time; an observer gets one event per change (open, close, a page
  turn, a rolling cell replaced, `+` / `-`). The organizer shares engaged time over those
  pictures (the organizer's D-217); `playlist-pos` stays the cursor.

- **Keys and settings** (D-141, the owner 2026-10-11; every key rebindable in `[keys.*]`):
  - `w` opens and closes the collage, Esc closes it; inside, a `[keys.collage]` table sits
    over the viewer's (as compare's does): left / h and right / l move the cursor to the
    previous / next picture and turn the page when it leaves the page (a controller's
    `playlist-next` does the same), up / k and down / j move it a row, space / backspace turn
    the page, `+` / `-` change the count, `v` the layout, `r` the slideshow between pages and
    rolling, Enter shows the cursor's picture full size and back;
  - the slideshow keys, in both views: `[` slower, `]` faster by `[view] slideshow_step =
    0.5` seconds; shift+s shuffle on / off; `p` pauses the slideshow and the animation
    together, the same state as a controller's `pause` (so the media library organizer sees
    it change);
  - settings: `[collage] count = 6` (1-24), `layouts` (the cycle order), `slideshow =
    "pages"` or `"rolling"`; `[view] slideshow_order = "in-order"` or `"shuffle"`,
    `slideshow_transition = "none"` or `"fade"`, `slideshow_fade_ms = 500`,
    `slideshow_hover_pause = false` (pause while the pointer is over the window), and the
    progress bar's three.
- **How it behaves** (the LLM's calls, 2026-10-11):
  - the cursor IS the playlist cursor: the read-ahead centres on it, and `playlist-pos`
    events come as they do for the single viewer;
  - manual paging shows contiguous pages of the list; a slideshow page takes the next
    `count` pictures of the slideshow's order, shuffled or not; rolling gives the oldest cell
    the next picture and moves the cursor to it;
  - the layout uses each picture's decoded size, 3:2 until it is known (the next page is
    read ahead, so a jump is rare); cells decode at the largest cell's size, not the
    screen's, and a JPEG through libjpeg-turbo's 1/8-1/2 scaling when that covers its cell
    (six 24 MP JPEGs: a page in 48 ms instead of 194, 13 MB; `--selftest-collage`);
  - cull and edit keys, crop, compare and the grid are refused inside the collage, with a
    status line (D-440);
  - a pause keeps the elapsed time of the picture or page, and resume continues from there.

- **Video cells (T-209, D-262; the media library organizer's round 0342 item 4, its
  T-719):** a video in the collage plays in its cell, each a libmpv core of its own drawn
  into the cell (S27 and S28 measured it: six 1080p cores in one window drop no frame, the
  cells cost 1.02x the tiles' CPU).
  - At most 6 cells play (the owner, 2026-11-08: "6"): the cursor's cell first, then the
    page order; the other video cells show the video's still frame, the one the grid shows.
    A playing cell shows that still too until its core has drawn a video frame (T-277: mpv
    reports a position before its first frame, and the texture is black up to it).
  - Sound follows the window's `[video] tile_sound` (`--tile-sound` over it, D-230):
    `focused`, the default, unmutes the cursor's cell only; `all` sets no `mute`, so a
    controller's own holds. The wheel over a playing cell goes to its core, where mpv's own
    binding (`add volume 2` / `-2`) lowers or raises that cell's volume (the owner: "user
    hovers over to each tile and scrolls wheel down to lover their volume or mute them
    themselves").
  - A video loops in its cell (the owner: "Loop in its cell"); the page stays the page.
  - The collage's keys are unchanged; marks act on the cursor's cell, the cull keys are
    refused as for pictures (D-440). Enter plays the cursor's video full size in the
    viewer's core, with mpv's keys, and back; the cells' cores close meanwhile and start
    again on return. While full size the collage's `collage_open` (Enter, back to the page)
    and `collage` (w, Esc, out) come before `[keys.video]`, where Enter opens the grid and Esc
    quits (found by the suite part, 2026-11-08); Shift+Enter / F8 still open the grid. No other
    key reaches a cell's core. `w` on a video opens the collage too, so a folder of only
    clips opens it by key; mpv's own `w` (panscan) is given up there (D-264).
  - The slideshow replaces a video cell only after its video played once to its end (pages:
    the page waits for its longest playing video; rolling: the oldest cell waits for its
    video), never cut by a picture's seconds.
  - A cell's core renders only once its cell's rectangle is known, at that size (H-112), and
    a reshaped cell is cleared and drawn again (the tiles' rule, journal 0236).
  - While the collage covers the window, the list's current picture is not uploaded; it goes up
    when the collage closes or a cell goes full size (D-317): nobody sees it, and its upload
    takes 3 ms of a page turn. Cells that went black after a page turn did so because libmpv
    drew with egui's blending on (D-441, T-529).
  - Limits: each view tile's collage has its own cap (two view tiles, up to 12 cores); six
    4K cells are not measured.

## 17. Compare view (T-051; D-136)

RULED 2026-10-11 (D-136, T-051's done-when agreed); BUILT the same day (journal 0125,
0.6.27; `just compare-test`). Two pictures side by side: Photo
Mechanic's 2-up (an active pane and a fixed reference), FastRawViewer's padlock (linked zoom
and pan), darktable's culling sync (RESEARCH_culling-tools.md 2.1, 2.2, 2.5).

- **Open / close:** `d` (as `vim -d`). The picture on screen becomes the REFERENCE (right,
  or bottom when stacked); the ACTIVE pane shows the next picture. Exactly two marked
  pictures open as the pair instead (the first in list order is active). `d` or Esc closes
  and the viewer shows the active picture; Esc does not quit blik while comparing.
- **Riffle:** next / prev (and every navigation key) move the active pane only; the
  reference stays until it is swapped or replaced.
- **Keys** (a keymap mode `compare` = the viewer's keys plus these; `[keys.compare]`
  rebinds):
  - `x` swaps active and reference; `shift+x` makes the active picture the new reference
    (the active pane then shows the next one);
  - hold `b` for the other picture in the same place: the reference is drawn in the active pane at the same view,
    released it goes back (finds a 1-pixel shift or a re-encode);
  - `v` flips the split (side by side / stacked);
  - `shift+d` unlinks / relinks zoom and pan; `z` switches the link between same region and
    same pixel scale.
- **Link:** zoom, pan, `f`, `0`, the wheel and a drag act on the active pane; while linked
  the reference follows:
  - same region (the default): the zoom relative to each pane's fit is equal and the same
    fraction of each picture sits at its pane's centre, so a 6000 px original and its
    1500 px copy show the same crop; for two files of one size this is pixel-linking;
  - same pixel: one picture pixel covers the same screen pixels in both panes, centred on
    the same fraction;
  - unlinked: the reference keeps its view; `x` makes it the active one to move it.
  - view rotation (`r`) follows the link too;
  - the active pane keeps its zoom and pan from picture to picture while comparing (the
    single viewer opens each picture at fit): the same eye checked across a burst; `f` goes
    back to fit (journal 0125).
- **Cull:** 1-9, shift+1-9, Delete and shift+Delete act on the active picture only, marks
  ignored; after a move or trash the active pane shows the next picture and the reference
  stays; `u` undoes as usual. When the reference leaves the list (trashed after a swap, a
  new list over IPC) compare closes with a status line.
- **Split:** automatic, the one that gives the two pictures the larger shown area (side by
  side on a wide screen, stacked for two panoramas); `v` overrides it until compare closes.
- **Strip** under each pane, one line: ACTIVE / REF, name, WxH, file size, date taken; the
  larger WxH and the larger file in the accent colour.
  The status line and the other bottom overlays sit above the strips, the marked dot in the
  active pane's corner (0.6.28: the hint covered the ACTIVE strip, the owner's H-52).
- **Memory:** the reference joins the prefetch want list, so it stays decoded while the
  active pane riffles; each pane decodes at its own size (T-050's fit copies).
- **Pairs (T-159, D-217):** `blik --compare-pairs A1 B1 A2 B2 ...` or a controller's
  `loadlist PATH compare-pairs` opens the list as pairs: pictures 1-2 the first pair (1 the
  reference, 2 the active pane), 3-4 the next. Every navigation moves both panes to a whole
  pair: next / prev one pair, first / last the end pairs, a jump (`playlist-pos`) the pair
  holding it; the ends hold. `x` swaps within the pair and the side is kept on later pairs.
  The link, `z`, blink and the strips are compare's own; the view is kept from pair to pair.
  An odd count is refused with a line (the command line exits 2; over IPC the list stays).
  The pairs end, compare staying, when the two panes stop being one pair of an even list (a
  cull, an append, `shift+x` makes a new reference); `d` / Esc closes and leaves the list as
  plain pictures. Every argument of `--compare-pairs` must be a picture blik lists (no folder,
  no `--grid` / `--single` / `--recursive`), so a missing one cannot shift the pairs after it.
- **Refused while comparing** (a status line says so): crop, the slideshow, the grid view.
- **Up to four panes (T-331, D-350, BUILT 2026-11-24):** `a` holds the active picture as a
  new pane in the next free place and the active pane moves on to the next picture no pane
  holds; three panes sit in a row (`v`: a column, the automatic split as for two), four as
  2x2 (the split does not apply). A fifth is refused with a line. ctrl+tab makes the next
  pane the active one, round: the pictures stay where they are, the role moves (the picture
  there becomes the shown one, the old active picture is held in its place, as the reference
  if that pane was the reference). shift+a drops the active pane: the next one is active,
  the panes after it close up, and a dropped reference's role goes to the first held pane;
  two panes stay (refused below three). Every held pane follows the active view while
  linked, as the reference does, and stays decoded; the riffle, a cull and an undo never
  land on a held picture; a held picture that leaves the list closes its pane. Each pane's
  strip: ACTIVE, REF or PIN. x, shift+x and the blink act on the active pane and the
  reference as before. Pairs (`--compare-pairs`, D-217) refuse the three keys: their two
  panes stay as they are. Against: four panes on one screen are small (2x2 on 3440x1440
  gives each about 1718x696).
- **Not now:** per-pane offsets (post-1.0, 2026-08-29), compare from the grid view. (More
  than two panes, here since 2026-08-29, is T-331 above.) (Superseded 2026-11-02: the media
  library organizer sending pairs is T-159, D-210, built 2026-11-03 as the pairs above,
  D-217; it was "with [the media library organizer]'s dupe mode, its T-007".) Collage
  (section 16) reuses the pane layout and the per-pane texture code.

## 18. File dialogs: Open and Save a copy as (T-079; D-145)

BUILT 0.6.33 (journal 0137). As built, beyond the plan: Esc closes the picker in one press (blik
catches it); a `~` in the picked path means home (ctrl+s, Home, `~/Desktop/`, Enter saves there);
a name taken at save time reopens the picker in that folder; Open is refused while compare or the
collage is up.

The owner, 2026-10-12: "I think we will also need file dialog picker, open and save path,
right? because if you want to save current image to e.g. ~/Desktop how would you do it?" The
tree can do it today only through a target slot (walk to the folder, a digit sets target N,
shift+N copies), without a name of your own, and a URL picture cannot be saved at all (T-073).

- **The picker** (D-145): egui-file-dialog, drawn inside blik in its dark look, keyboard first
  (`/` types a path, `~` goes home, arrows walk, Enter opens, Esc cancels; alt+up the parent)
  and mouse. Not the desktop's portal dialog: blik's look on sway, a headless test, no D-Bus,
  and it would build on Windows (T-071). While it is up it owns the keyboard.
- **File > Open...** (ctrl+o): a picture opens within its folder at that picture (as a dropped
  file does); **File > Open folder...** (ctrl+shift+o): the folder becomes the list, with its
  subfolders (D-146, the same walk as `--recursive`); `[view] open_folder_recursive = false`
  loads only that folder. A folder holding more than `[advanced] open_folder_limit` pictures
  (default 20000, 0 = off) is refused with a line saying why, the list kept (D-148; read on a worker since
  T-626, as every folder opened with its subfolders: the window goes on, Esc stops the read): a pick of
  home walked about 95,700 pictures in H-62.
  After H-64 (journal 0146): Open and Open folder open with the picker's path line ready
  (D-149, `[ui] picker_path_line`); the refusal reads "cannot open: ..." in amber on a dark
  plate (D-150).
- **File > Save a copy as...** (ctrl+s): the shown picture's bytes, unchanged (no re-encode,
  metadata kept), to any folder and name:
  - prefilled with the picture's name (a URL picture: its URL's last segment), in the last
    folder used this session (first: the shown picture's folder; a URL picture: XDG Pictures,
    else home);
  - never replaces a file (D-019): a taken name is refused with a line and the picker comes
    back; a name without an extension gets the one its bytes say (the media library
    organizer's `/blob/<hash>`);
  - written off the window thread (D-107); the list and the shown picture do not change;
  - `u` trashes the copy if it is unchanged since, `U` brings it back from the trash.
  - A URL picture saves the bytes fetched again with the list's headers (closes T-073).
- **Not now:** Save as with a re-encode (that is `convert`, alt+x), the picker for export and
  target folders (later rows), a multi-file Open.


## 19. Big pictures: the viewer's JPEG decoder and first paint (T-081)
Status: AGREED 2026-10-13 (the owner: "T-081 sounds good"); built, journal 0151 (D-162):
decode 31-42 % shorter, upload under 1 ms; the parity bound measured at 3 levels, not 2; the
first want waits for the first frame. DP-1 screen times: bench_kit's next run.
- **Why.** The public baseline (journal 0149): blik opens the 50 MP JPEG in 508 ms, qView in
  375. Of blik's time, 343 ms is decode and 73 ms the upload. qView decodes at full size
  too, but through libjpeg-turbo; blik's viewer decodes full JPEGs with the image crate's
  zune-jpeg, and uses libjpeg-turbo only for scaled decodes (D-031, RESEARCH_qView round 2).
  The decode_crates spike measured libjpeg-turbo 30 % faster on a full 16 MP decode, a 1/2
  scale another 16 % faster, a 1/4 scale 21 %.
- **1. The decoder.** With the `turbo` feature (default), the viewer's full JPEG decode goes
  through libjpeg-turbo (`turbojpeg`, already linked); zune-jpeg stays for the minimal
  build. Same outputs as today: EXIF orientation applied, CMYK and grey handled, the
  damaged-JPEG note (S12, journal 0057) kept: a cut file that zune-jpeg pads must still show
  with its note.
- **2. First paint for a picture bigger than the window.** The shown picture is first
  decoded at the largest libjpeg-turbo scale (1/2, 1/4, 1/8) that still covers the window
  (`jpeg_thumb::scaled_cover`, today the collage's), uploaded and drawn; the full decode
  follows on the worker and replaces it the moment zoom needs more pixels than the scaled
  one has, or when it is ready. Prefetched neighbours keep only the scaled copy until shown:
  a 50 MP picture holds 200 MB as RGBA at full size, 50 MB at 1/2.
- **Expected** (UNVERIFIED until measured): 50 MP decode 343 -> about 240 ms (1.), first
  paint about 200 ms + an upload 4x smaller (2.).
- **Not now:** tiles for pictures over the GPU texture limit (T-085, spike S21, Loupe's
  design); other formats (JPEG XL T-082, WebP T-083).
- **Done when (draft):**
  - fixture tests: the libjpeg-turbo path gives the same pixels (within 2 levels) and the
    same orientation as zune-jpeg on blik's JPEG fixtures, a cut file keeps its damage note,
    and `--no-default-features` still decodes with zune-jpeg;
  - a headless check: with `--verbose`, a 50 MP file shows first with a scaled texture and
    then the full one after a zoom to 100 % (the `showing` lines' texture sizes);
  - headless `blik_decode_ms` / `blik_upload_ms` on the sizes and camera sets lower than
    journal 0149's, none higher (the internal timers stand in for DP-1, bench_kit:D-040);
  - the screen times (open on 50-58 MP and panoramas) from bench_kit's next DP-1 run, by
    handoff.

### 19.1 blik's own decode ceiling (T-140, D-202)
Status: AGREED 2026-10-25 (the owner: "Own camp, 2 GB, configurable"); built, journal 0183.
- **Why.** The owner's 12000 x 18000 PNG (216 MP, 18.9 MB on disk) showed "decode error:
  Memory limit exceeded". blik never chose a limit: the viewer's PNG decode took the image
  crate's default `Limits`, 512 MiB of allocations (image 0.25.10 `src/io/limits.rs`), and the
  picture's RGB pixels alone are 648 MB. JPEG and WebP had no limit at all (libjpeg-turbo,
  libwebp).
- **The rule.** `[perf] decode_max_mb` (default 2048, 256 .. 65536; out of range warns and
  falls back) is the most one picture may take as RGBA (width x height x 4). It is checked
  from the header before any decoder allocates (image crate formats and the libjpeg-turbo /
  libwebp fast paths through the image crate's header reader, HEIF / AVIF through libheif's
  handle), and the image crate's own `max_alloc` is set to it. Over it the picture shows "W x
  H needs N MB decoded, over the M MB limit ([perf] decode_max_mb)". `config::load` sets the
  ceiling for the whole process; the edit paths (crop, rotate rewrite) decode under it too.
- **Not covered:** scaled JPEG decodes (thumbnails, first paint) are small by construction and
  skip the check. JPEG XL was not covered until T-149 (D-206, journal 0193): it is checked at
  the basic info now, before libjxl gets a pixel buffer.
- **Cost.** An RGB PNG peaked at its RGB buffer plus the RGBA copy (about 1.5 GB for 216 MP;
  superseded by T-143 below: its RGBA size since journal 0188); the grid decodes up to
  `thumb_workers` pictures at once, each under the ceiling. Decoding such a picture in less
  memory (rows to screen size, tiles on zoom) is T-142.
- **Sized to the machine (T-141, D-203, built, journal 0184).** The first config write (the
  first-run question, `blik init`) puts down `decode_max_mb` as a quarter of the RAM, counted
  in whole GiB: 8 GB -> 2048, 32 GB -> 8192, this 96 GB box (92 GiB usable) -> 23552. The
  compiled-in default stays 2048 for a machine with no config or an unreadable /proc/meminfo.
- **Less memory for huge PNGs (T-142, spike S24 PASS, journal 0186): RULED 2026-10-25,
  D-205: A' (in place, all image-crate formats) as T-143 with a memory-cap test; B parked as
  T-144; C not taken. The options as proposed, kept for the record:** The viewers read
  (RESEARCH_big-pictures.md) decode whole; only libvips / vipsdisp decode less. S24 on two
  216 MP PNGs (medians of 3, desktop): today 1.0-1.3 s at 1444 MiB;
  rows streamed into the screen-size picture 1.19-1.35x the time at 8-10 MiB; a full-size
  3440 x 1440 window 21 MiB, 0.5-1.2 s (a re-decode down to its rows); one pass making the
  screen-size picture and a raw RGBA file 1.3-1.6 s, 823 MiB of disk, then 2 ms per window;
  rows into one RGBA buffer 827 MiB at 1.11-1.14x. Today a grid cell of any non-JPEG is a
  whole decode (`thumbs.rs` `decode_bytes_thumb`), six at once. Options, none built:
  - A. Rows into one RGBA buffer for a PNG's whole decode: 1444 -> 827 MiB. Against: a second
    PNG path beside the image crate's; 11-14 % slower on every big PNG.
  - B. Streamed to the shown size: grid cells of PNGs, and the viewer's fit of a PNG over the
    ceiling (shown at fit instead of refused, zoom past fit refused with the ceiling's line).
    Against: zooming a big PNG under the ceiling decodes it twice (fit, then whole); a box
    filter beside the current scaler; interlaced PNGs keep today's path.
  - C. B plus full size over the ceiling from a raw file in $XDG_CACHE_HOME (vipsdisp's way).
    Against: the largest: the viewer draws windows instead of one texture, w x h x 4 bytes of
    disk per open (a free-space check, removal on exit and after a crash), a cold read is
    unmeasured.
  - D. Nothing: D-203's ceiling already opens 536 MP on an 8 GB machine. Against: the grid's
    six workers can still ask for 6 x 1.4 GB at once; a 4 GB machine (ceiling 1024 MiB) opens a
    216 MP PNG (824 MiB as RGBA) but peaks at 1.4 GB, and refuses one over 268 MP.
  - A + B combine (A where a whole decode stays, B for the grid and over the ceiling); the
    session's first recommendation, withdrawn: it rested on the grid's worst case (six huge
    PNGs at once, seen nowhere) and missed A' - the image crate's own decoder reading into an
    RGBA-sized buffer, widened in place, the same 864 MB with no second PNG decoder.
- **One RGBA buffer (T-143, D-205, built, journal 0188).** `decode_image_crate` asks the image
  crate's decoder for its colour type: RGB8 is read into the first three quarters of a
  w x h x 4 buffer and widened in place from the back; RGBA8 is read straight in; other types
  keep `into_rgba8`. The buffer is reserved from the decode limit and the decoder gets the rest.
  Proved by `just memcap-test` (each picture under `systemd-run --user --scope -p MemoryMax=`
  512 MB .. 2 GB, `blik --selftest-decode`, which now reads the config's ceiling): a 216 MP PNG
  1868 -> 1250 MB, shown under 1.5 GB where the old build is killed; TIFF 1745 -> 1540.
- **The formats left at 2x (T-148 .. T-151, 2026-10-29, journals 0191-0194).** JPEG XL: one
  buffer and under the ceiling (T-149, D-206; 216 MP 1800 -> 1483 MB). EXIF orientations 2 / 3
  / 4 in place and the flip of 5 / 7 (T-151; orientation 3 1748 -> 926 MB). Orientations 6 / 8
  keep a turned copy under 100 MP; from 100 MP they decode in 4 strips straight into the turned
  picture (T-154, D-209; 216 MP 1748 -> 1133 MiB at 1.6x the time; S26 found no in-place quarter
  turn within 1.3x the time, and the owner took the strips above the size). HEIF / AVIF grid
  pictures decode tile by tile into the one buffer (T-148, D-216, journal 0206; 216 MP 1857 ->
  1052-1054 MiB, 1.28x RGBA, shown under 1.5 GiB; a 12 MP phone grid 0.83x the time, B-41); a
  one-tile or transformed HEIF keeps
  libheif's picture plus blik's copy (S25 had FAILed its 1.10x bar at 1.37x; D-207 SUPERSEDED by
  D-213, the build ran in Next). Lossless WebP
  stays at 2x: libwebp's decoder keeps its own ARGB picture (vp8l_dec.c), lossy WebP is 1x
  (B-34, T-150 closed).
  Unchanged at about 2x their RGBA, each a row: HEIF (T-148), JPEG XL with no ceiling check
  (T-149), lossless WebP (T-150), EXIF-turned pictures (T-151). (Each row since done or closed:
  T-148 0206, T-149 0193, T-150 closed, T-151 0194.)

## 20. Strip view (T-085; D-156, D-174, D-177)
BUILT 2026-10-16 (journal 0163). A tall strip (blik-strip-v1, D-174: on the displayed size,
`height >= 3 x width` and `height >= 3000`, shared with the media library organizer) is read
top to bottom, not fitted whole. `[view] strip_detect = false` turns it off.
- **Opening:** the strip opens in Width mode at its top (`blik_core::view::strip_pan_limit`,
  `ViewState::strip_end`). The decode is kept at the window's width (`Limits::strips`) at its
  full height; the full-size request (zoom past the copy) keeps a strip whole too. Past the
  texture limit (8192) it is drawn in tiles (T-115, below).
- **Keys inside a strip** (D-177):
  - the plain wheel scrolls; Ctrl+wheel (egui's zoom gesture) zooms 0.25x-4x of the width
    fit;
  - PageDown / Space go a screen less a tenth down (`strip_page`), and at the bottom to the
    next picture;
  - PageUp goes a screen up, and at the top to the previous picture;
  - Home / End go to the strip's top / bottom.
- **Everywhere else** the same keys keep their meaning: Space / PageDown next, PageUp prev,
  Home / End first / last. The commands are `scroll_page_down`, `scroll_page_up`,
  `scroll_top`, `scroll_bottom`; `g` / `shift+g` stay `first` / `last` everywhere.
- **Not a strip in:** the collage and the compare view.
- **Tiles (S21 PASS, D-178; BUILT 2026-10-16, T-115, journal 0165):** a strip over the
  texture limit (one frame, not rotated, its width within the limit) is cut into tiles of
  4096 rows (`view::strip_tiles`), each holding one row of each neighbour and drawn through
  the UV. Only the tiles in view plus one each side are on the GPU (`view::tiles_near`); the
  decoded copy stays in the prefetch cache (its centre entry is kept above the budget). Tiles
  in view are made at once; a neighbour's pixels are prepared on a worker thread, one at a
  time. Each tile is drawn as the same two triangles as the one-texture picture, so they
  sample alike. A rotated strip falls back to one shrunk texture.
- `--verbose` prints `blik: strip <open|key|wheel|zoom> at <pos> of <range> zoom <z>`, `texture
  WxH tiles N`, `blik: strip tile <n> upload_ms <x>` and, leaving a tiled strip, `blik: strip
  frames <n> late <m>`; bench-knobs' `BLIK_BENCH_TILE_ROWS` tiles any strip (D-176). `just
  strip-test` (27 checks; needs `just bench-build` and `just bench-build-knobs`) replays the
  keys, the wheel and Ctrl+wheel (bench_kit 0.2.33's `VirtualPointer.scroll`), scrolls a
  generated 1600 x 32000 strip and compares a tiled screen with a one-texture one.


## 21. Videos (T-116, T-117; D-164, D-179, D-180, D-181, D-182)
BUILT 2026-10-16 (journals 0170, 0171; `just video-test` 51 checks); the owner's H-75 open.
PLANNED 2026-10-16 (journal 0169). A video in a list plays in blik's own window through libmpv,
the core of the mpv program, so a folder of pictures and videos is one list (D-181).
- **Renderer (D-179, T-117):** blik's window runs on eframe's OpenGL backend (glow); libmpv
  draws each frame into a framebuffer whose texture egui shows, with VA-API frames passed on
  the GPU (S22: no copy through the CPU, mpv's smoothness). wgpu stays as `[perf] renderer =
  "vulkan"` and for `--no-gpu`. glow becomes the default only if pictures are no slower on it
  (start, open, next, zoom and VRAM within 5 % of wgpu, headless, 3 runs). Measured (journal
  0170): idle VRAM +16.5 % on camera photos, so glow is the default of a build with `video`
  only; `renderer = "vulkan"` there shows an alert on a video instead of playing it.
- **One mpv core per session**, made on the first video (a still picture's start does not load
  it): hwdec vaapi, the Wayland display passed for VA-API, keep-open, never waiting for a
  frame's display time on the window thread. A video plays with sound; leaving it stops it;
  volume and mute carry over.
- **Input (D-180):** libmpv's own bindings switched back on; blik hands keys and the mouse to
  mpv by name, so mpv's defaults and the input.conf in blik's mpv folder apply at once. blik
  keeps its file actions (`[keys.video]`, default `<` `>`, Delete / Shift+Delete, u / U,
  Enter, t, Tab, the digits while the cull is armed, F10 / F11, ?, q). m mutes, Ctrl+M marks.
  Right at the end of a video goes to the next file. The first video of a session shows one
  line: "video: mpv's keys - arrows seek, space pause, m mute, 9 / 0 volume, < > next file,
  ctrl+m mark". Built: also Esc (quit), c (cull arm), Ctrl+O / Ctrl+Shift+O reserved.
- **OSD and config (D-180):** mpv's OSC and OSD; config from `~/.config/blik/mpv/` (mpv.conf,
  input.conf, scripts/; empty by default). `--mpv-config=DIR --mpv-profile=NAME` load another
  folder and profile (the media library organizer: the owner's mpv folder with its uosc +
  thumbfast `[player]` profile).
- **IPC (T-063):** while a video is current, blik's mpv JSON socket passes the commands and
  properties it does not handle itself (seek, pause, time-pos, volume, ab-loop ...) to libmpv,
  so the media library organizer drives a video in blik as it drives mpv; blik can be the
  organizer's player for every list.
- **EDL (T-157, D-211):** an mpv EDL file (`.edl`, first line `# mpv EDL v0`, then
  `path,start,length` lines) is a video in the list: libmpv plays its ranges back to back as one
  video, and `time-pos` / `duration` answer on the EDL's own timeline (the media library
  organizer's marker sessions, the organizer's T-552). blik reads the file first (at most 1
  MiB): no header, or `://` anywhere in it (a URL or a nested protocol libmpv would open itself,
  a network path no D-nnn covers), and the plate says "cannot open" with the reason, the grid
  cell fails with it, and libmpv's playlist never gets it as a neighbour. The file tools and
  `blik sheet` refuse an EDL (a list of ranges, not a video file). `edl://` (the ranges inline
  in one string) is not taken: "perhaps later if needed" (the owner, 2026-11-02).
- **Off:** `[plugins] video = false` or a build without the `video` feature lists no videos.
- **Done when (T-116, agreed 2026-10-16):** `just video-test` on bench_kit's headless rig: the
  S22 clips in a mixed list; next / previous into and out of a video; every key of D-180 and a
  right click read back over libmpv; Right at the end goes to the next picture; Ctrl+M marks,
  the digits act only when armed; 0 dropped frames at 1080p60 and 4K60 within 1.5x mpv's CPU;
  `video = false` hides them; `just ipc-test` passes and IPC seek / pause / time-pos reach a
  video. The glow check of T-117 passes or its fallback applies. The owner's package test:
  smooth, picture and sound in sync by eye, keys and mouse like mpv, the OSC shows, the media
  library organizer's previews show with its flags.
- **After H-75 (T-124; D-184, D-185, D-186):** a video's end moves on by itself (`[video]
  at_end`, "stay" for 0.6.43's way); `<` `>` are previous / next on pictures too; Left held a
  second at a video's start goes back; the grid shows the keyframe near 10 % of each video
  (libmpv in software, one core per grid worker), never reading a video's bytes itself; the
  status line (the hint, "1 marked", alerts) draws over a video. Built (journal 0172): the
  grid core never reads a property while a frame is out (the size comes as observed-property
  events), because libmpv's core waits up to 200 ms for the renderer then; 17-94 ms a video
  alone, median 119 ms with six workers on the S22 clips. The core takes frames unturned and
  turns them by the file's rotation flag itself (D-198): libmpv 0.41's software renderer
  aborted the whole process on a clip flagged 90 or 270 degrees (every portrait phone video),
  0.6.43 to 0.6.47 (journal 0179).
- **One frame per video frame (T-126, journal 0226):** libmpv's update callback asks egui for
  `request_repaint_after(1 ms)`, never `request_repaint()`: egui answers a zero-delay request with
  a second "settle" frame, so until then blik drew every video frame twice (120 frames a second
  on a 60 fps clip). `--verbose`'s `blik: why:` line ends with the frames and egui passes drawn
  that second, which shows a frame no cause asked for.
- **The window thread never waits on libmpv's core (T-192, D-243):** blik's window thread is
  libmpv's render thread; libmpv's render.h forbids any wait from it on the core, and blik's
  reads of `playlist-pos` / `eof-reached` every frame did wait: during a seek the core waited on
  the render while the window thread waited on the core, until libmpv's vo gave up after 200 ms
  (B-63: every seek mpv's time + 200 ms a wait, since 0.6.43). BUILT (journal 0250, B-64: 0 vo
  waits, seek 10 s 107 / mpv 104 ms): the frame's reads (`playlist-pos`, `eof-reached`, `pause`,
  `time-pos`, a socket's observed properties) come from the event thread's record (`Mirror`);
  keys, the pointer, the playlist inserts, the tiles' mute and the slideshow's pause go to a
  `blik-mpv-calls` thread; a socket's `seeking` comes from T-188's seek count's own event, read
  after the count. A socket's own requests, `loadfile`, stop and close stay synchronous (a written
  limit; for a socket's requests superseded by D-310, the next bullet). `--verbose` prints `blik:
  mpv wait <call> <name> ms=<n>` for a call on the window thread over 5 ms; `PARTS=keys just
  video-test` checks for none during its 14 seeks.
- **A socket's requests to a video's core off the window thread (T-264, D-310):** the written
  limit above cost every socket client 200-600 ms at a video's start. mpv's core holds a property's
  answer until a frame is shown after a load, and only the window thread renders it; a client
  polling `time-pos` from the start (the media library organizer, the bench) blocked that thread one
  to three times a start until vo_libmpv's 200 ms timeout (B-75; placed by `--verbose`'s `vupdate` /
  `vpass` lines and a `mpv wait get_json time-pos ms=202.6` ending as the timeout did, journal 0319).
  BUILT: what the core answers (`get_property`, `get_property_string`, `set_property`, `cycle pause`,
  a command passed to libmpv) goes to the core's `blik-mpv-calls` queue with its reply, written to
  the client from there; the client's later lines and its close wait until then (`Turns` in ipc.rs),
  so each client's replies keep mpv's order and other clients go on. A call dropped unrun answers
  "unavailable" or mpv's "uninitialized". `PARTS=firstframe just video-test`: no vo wait in 10
  starts while a socket polls, launch to `time-pos` moving within mpv's + 50 ms. `loadfile`, stop and
  close stay synchronous; a close can still wait the 200 ms (T-267).
- **The last item's end quits, as mpv's (T-193, D-244):** a video that ends (or is sought past
  its end) on the list's last item quits blik, exit 0, as `mpv --no-config`; with
  `--input-ipc-server` (a controller) the last frame holds; `[video] at_end = "stay"` holds
  everywhere; a running cull lands first and changed targets ask to save, as q does. BUILT
  (journal 0251): a keyframe seek past the end (mpv's Right / Up) under keep-open landed on the
  last keyframe paused, with eof-reached false, so no end came, mid-list too; the viewer's core
  now plays with `keep-open-pause=no` (a controller keeps libmpv's default), so the last stretch
  plays to the real end and the rule acts there: up to one keyframe interval later than mpv.
- **A seek past the end acts at once (T-197):** H-107 found that tail 0.3 to 2 s behind mpv
  (0.6.70: Up to exit 284 / 2036 / 2036 ms, `mpv --no-config` 51 ms). blik reads mpv's own key
  bindings once per core (`input-bindings`, its defaults and input.conf, on the calls thread):
  a key bound to a relative `seek N` ahead whose target is past the duration (both from the
  event thread's values, D-243) runs the end rule at once in place of handing the key to mpv;
  without a controller and with `at_end` next only. BUILT (journal 0255): Up on the last item
  to exit 20 ms (mpv 51), mid-list to the next picture 20 ms; a socket and "stay" hold as
  before.
- **mpv's keys, measured (T-194, D-246):** `PARTS=parity just video-test` presses the same keys
  in `mpv --no-config` and in blik on one CC0 clip and prints both states per key; the written
  differences are D-246's. mpv's f and double click set libmpv's `fullscreen`, which blik's window
  follows, and the window's own changes go back to libmpv (T-196, journal 0253).
- **The video hint and `?` (T-128, D-245):** the first video's hint shows once per list and ends
  "? lists them"; `?` lists mpv's keys as blik hands them over wherever the list holds a video;
  `[video] hint = "help"` keeps the hint off the screen. BUILT (journal 0252): one rule
  (`Keymap::video_takes`) routes a video's keys and lists them, so a key bound in `[keys.video]`
  (or a digit while the cull is armed) drops out of the section.
- **Grid keyframe slideshow (T-139, D-201, D-224):** `[grid] video_slideshow` = `selected`
  (default: the cursor's cell), `hover` (the pointer's), `both`, `off`. An active video cell gets
  its own worker (`blik-slideshow`) with its own software core and D-201's options (thumbfast's,
  2 decoder threads): the keyframes before 3, 5, 7, 9, 11 and 1 twelfths of the clip (the grid
  frame is the one before 10 %, so the cycle starts at 25 % and changes at once), each handed
  over as it lands with one repaint. The cell shows the first keyframe as it lands, then cycles
  through those landed every 0.7 s, one repaint per switch (asked a frame time plus 2 ms late:
  egui wakes a delayed repaint one predicted frame early). Leaving the cell (or the grid) stops
  the worker: its core ends with it, its textures go, the grid frame shows again; with no
  active video cell there is no worker, no core and no repaint. At most two cells (`both`). An
  EDL gets none. Measured (journal 0227): the 4K HEVC clip's six keyframes in 0.41 s on
  desktop, the cell's first change 0.13 s after the key.
- **Later (TASKS):** the grid core's own decoder threads and memory (T-138); the video file
  tools (T-118, T-120, T-121, T-122) are DESIGN 22.

## 22. Video file tools (T-118, T-120, T-121, T-122; D-182, D-197)
BUILT 2026-10-24 (journal 0179; the owner's pick; the plan's approval agreed the keys and the
done-when).
Searches and the two tools read are in DESIGN 1 and SURVEY "Video file tools".
- **Keys (D-197):** on a video, alt+x opens a chooser (a picture keeps the convert chooser):
  `c` cut A-B fast, `C` cut A-B exact, `w` A-B as an animated WebP, `g` A-B as a GIF, `r` turn
  the rotation 90 degrees right, `R` 90 degrees left, `m` MKV <-> MP4, `a` a copy without audio,
  `s` a contact sheet, Esc cancels. The chooser's line puts each key beside its own word (`r
  rotate right   R rotate left`; "r / R rotate right / left" read as if `R` turned right, the
  owner at H-82, T-134). alt+x is free in mpv's default input.conf and in the owner's.
  The A-B tools refuse with a line until mpv's `l` has set both A and B.
- **How (D-182):** the `ffmpeg` program, an argv vector (never a shell), `-n` so it never
  writes over a file, on the export worker with the status line, beside the video:
  - fast cut: `-ss S -i FILE -ss 0 -t B-K -map 0:v -map 0:a? -c copy -avoid_negative_ts
    make_zero`, same container. K is the last keyframe at or before A (ffprobe's packets), S
    just before its decode time. LosslessCut's plain `-ss A -i` is not enough: ffmpeg moves
    an input seek 3/23 s earlier when the video has B-frames, so an A up to 0.13 s after a
    keyframe started the H.264 / HEVC copies a whole keyframe interval early (measured
    2026-10-24, journal 0179); the output `-ss 0` drops what that seek read before S;
  - exact cut: the same range re-encoded, H.264 (crf 18) + AAC in an MP4;
  - WebP / GIF: 15 fps, long side at most 640 px, no sound; GIF through `palettegen` /
    `paletteuse=diff_mode=rectangle` (mpv-webm), its length `-t` before the input
    (`palettegen` gives out its palette only when its input ends, and an output `-t` trims
    after the graph: 0.6.48-0.6.49 decoded from A to the end of the file, T-136), WebP `libwebp_anim` at `[batch]
    webp_quality`, `compression_level` 4 (ffmpeg's default; 6 took 55.5 s against 2.4 s for 18
    s of a 1080p60 clip, for a file 3 % smaller, journal 0180), looping;
  - rotation: `-display_rotation:v:0` before the input on a stream copy; the flag is absolute,
    so blik adds 90 to the current one. ffmpeg n9.0.2 writes it into MKV and MP4 alike and mpv
    0.41 shows both turned (probe 2026-10-24: `rotate=90`);
  - MKV <-> MP4: video and audio streams copied; subtitles and attachments dropped, said on
    the status line; a copy without audio keeps every other stream.
- **Contact sheet (T-120):** 16 frames evenly spaced (the middle of each sixteenth), each
  labelled with its time (tenths when frames are under a second apart), boxes as tall as the
  frames, 4 a row, through
  blik's sheet code; the frames come from libmpv's software render (the grid's core and
  colours, S17: ffmpeg's scaler takes an untagged HD stream as BT.601). CLI: `blik sheet
  VIDEO -o DIR [--every SECONDS]`. The other tools are GUI only (T-121's CLI half cut: it
  would wrap one ffmpeg line).
- **Names:** `<stem>-clip-<A>-<B>.<ext>` (seconds, one decimal; `.mp4` for the exact cut,
  `.webp` / `.gif`), `<stem>-rot-right.<ext>` / `<stem>-rot-left.<ext>` (the turn pressed,
  relative to how the video showed; 0.6.48's `-rot<degrees>`, the new flag's absolute angle,
  read `-rot270` for a left turn as another action, T-134; `.mkv` for a container that keeps no
  turn flag, and RealMedia refuses every copying tool, D-208), `<stem>.mp4` / `<stem>.mkv`,
  `<stem>-noaudio.<ext>`, `<stem>-sheet.jpg`. A taken name refuses (D-019); `u` trashes the
  file a tool made (as Save a copy, D-145).
- **Done when:** unit tests (each tool's argv, the names, a taken name refused, A-B unset
  refused; `blik sheet` on pictures unchanged); `just video-test` part `tools` on the S22
  clips with A at 2 s and B at 5 s: `c` 3 s or a little more by ffprobe, `C` within 0.1 s of
  3.0 s, `w` / `g` 45 frames (+-1) and a long side at most 640, `r` the rotation turned by 90,
  `m` the other container with the same video and audio streams, `a` no audio stream, `s` 16
  cells each close to ffmpeg's frame at the same time, a second `c` refused, `u` trashes the
  last file, `c` without A-B refused, Esc closes; a CLI test of `blik sheet VIDEO`; just test,
  test-minimal, clippy x2, fmt, the full video-test; the owner's package test (a clip of their
  own: the cut plays in mpv, the sheet looks right, mpv shows the turned copy turned).
- **Progress (T-133, D-200):** the owner at H-82: "gif and webp take a long time, they could use
  a progress bar of some kind". The share done, over the whole the tool writes (the A-B range,
  the fast cut from its keyframe; the video's duration for `r` / `R` / `m` / `a`): ffmpeg's
  `-progress pipe:1` output time for the copies and the exact cut; for WebP, frames into its
  encoder (`-stats_enc_pre`: libwebp's animation encoder writes the file as one packet at the
  end, so the output time reads N/A until then); for a GIF, frames read (a third branch of the
  split into a `null` output) as the first half and frames into the GIF encoder as the second
  (`palettegen` holds every frame until the range is read); the sheet counts its 16 frames.
  blik passes on a new whole percent at most every 150 ms. The
  status line reads `NAME -> FILE  N % ...` (the percent padded, so the plate keeps its width)
  and a 3 px bar in the accent colour runs along the bottom of its plate, only while the plate
  shows that tool's line. ffmpeg's stderr drains on its own thread, so a long error stream
  cannot stop it. Done when (agreed 2026-10-24, the plan's approval): video-test: `w` over 18 s
  of the 1080p60 H.264 clip prints at least 3 rising progress lines, the last >= 90 %, before
  the file is made; `s` says each of its 16 frames, the last at 100 %; unit tests for ffmpeg's
  progress lines; the owner's package test sees the bar fill.

## 23. Bench: the held-key riffle (T-146; D-183)
Ruled 2026-11-05 (the owner agreed the done-when in the plan's questions). Searches: none new;
the tools are bench.py's own (bench_kit's probe and keyboard).
- **What it asks:** how a viewer keeps up when its next key is held: how many pictures a
  second reach the screen, how many key repeats it drops, how long it runs on after the key
  comes up, and how much memory the riffle leaves behind.
- **The set (`public-riffle`):** 300 distinct JPEGs cut from the ten CC0 camera photos of
  `public-camera` (4 to 12 MP crops, quality 85 to 92, a fixed seed), so neighbours always
  differ on screen and no viewer's cache serves one file under two names. 300, not the 200
  first ruled: a 10 s hold at sway's 600 ms delay and 25 repeats a second makes 236 keys, and
  blik stops at the last picture (swayimg and qView wrap), so 200 measured the folder's end
  (B-44's first batch: blik at 200/200, 39 keys "skipped"). bench.py refuses a riffle whose
  hold makes as many keys as the folder has pictures.
- **How (`bench.py --riffle`):** a warm open of the first picture, 1.5 s, then the viewer's
  next key held for 10 s through the kit's keyboard, then 3 s for it to settle (longer while
  it still changes). The probe region (off-centre, inside the picture) is sampled throughout.
- **Numbers, per run:**
  - `riffle_pps`: changes of the probe region during the hold, per second. A picture shown
    for less than one probe sample can be missed, so the probe's median sample time is in the
    note (the resolution, not a guess);
  - `riffle_keys`: the key events the hold makes: 1 + (10 s - delay) x rate, from sway's
    `repeat_delay` / `repeat_rate` of the keyboard device (the client repeats, sway tells it
    how fast). `riffle_skipped`: keys minus the changes seen (an upper bound: a change the
    probe missed counts as skipped); for blik also its own count of pictures shown (its
    `showing` lines) and the last one's place in the list;
  - `riffle_late`: gaps between changes longer than two key intervals, during the hold, and
    `riffle_gap_p95_ms`;
  - `riffle_settle_ms`: key up until the last change (0 when nothing changed after it);
  - `riffle_vmhwm_kb` growth (VmHWM after the settle minus before the hold) and
    `riffle_cpu_ms` (the process tree's CPU time over the hold and the settle).
- **Viewers:** blik, swayimg and qView headless, 10 runs each (a B-n); the fleet's screens by
  bench_kit (handoff). A viewer whose next key is not a plain key (a modifier) is skipped with
  a row that says so.
- **Not measured:** frame pacing inside a picture change (the probe sees content, not
  vsync), and the order of pictures shown (a viewer that skips shows the right ones later).
- **What blik does while a key is held (T-185, D-240; ruled 2026-11-07):** a repeat of a list
  move waits for the picture: while the picture under the cursor is not on screen, the repeat
  is dropped, so the cursor never runs past what was shown (B-57: z20's cursor ran 180 places
  ahead and showed 17). The headless check (`just ipc-test`, `riffle:`) reads its pictures from
  a loopback http route that answers after 150 ms.
- **Why a held arrow steps about 20 a second on a 60 Hz screen (T-187, D-250):** the client
  makes the repeats on Wayland, and winit counts each one from the moment its timer was
  served, about once a refresh while blik redraws: every repeat lands on the third refresh
  (B-60: 52.0 ms at 57.7 Hz, 50.0 at 60 Hz, sway's gap 40). Fixed upstream or not at all;
  the issue text is docs/upstream/winit-key-repeat.md.

## 24. Bench: videos against Celluloid, Haruna and VLC (T-147; D-183, D-190, D-223)
Ruled 2026-11-05 (the owner agreed the done-when). Searches: DESIGN 1's 2026-11-05 line, the
three players read in RESEARCH_video-players.md and SURVEY "Video players for the bench".
- **What it asks:** where blik's video playback stands against the desktop players people
  use, beside mpv (T-130's `bench/video-bench.py`, D-190's verdict stays blik against mpv).
- **How (`video-bench.py --players blik,mpv,celluloid,haruna,vlc`):** the same clips,
  conditions (fullscreen, a 1280 x 720 floating window) and play window (12 s), each player
  a fresh process with scratch XDG folders; the order turns round each pair.
  - **Celluloid and Haruna** are libmpv players and answer mpv's JSON IPC, so every number
    is read exactly as for mpv (first frame, drops + delayed frames, A/V sync, seeks, hwdec,
    CPU). Celluloid gets `--mpv-input-ipc-server`, `--mpv-mute=yes`,
    `--mpv-hwdec=auto-safe`, `--mpv-keep-open=yes` and an empty settings store
    (GSETTINGS_BACKEND=memory); Haruna has no mpv option on its command line, so a scratch
    `custom-commands.conf` sets the same four as startup commands.
  - **VLC** has no mpv IPC: its old rc interface on a socket (`-I dummy --extraintf oldrc
    --rc-fake-tty --rc-unix`, `--gain 0`, `--play-and-pause`) and its `stats`. First frame =
    launch until `frames displayed` > 0; drops = `frames lost` over the play window; frames
    = displayed + lost over it. No A/V sync row (VLC reports no figure). No seek rows: the
    agreed plan was the screen probe, but rc refuses a seek while paused (measured
    2026-11-05: "Press pause to continue.", `get_time` unchanged), and on a playing video
    the probe cannot tell a seek from the next frame. hwdec is VLC's own choice, not read.
    Every VLC row's note says so. The owner kept it so (D-223).
- **Verdict:** none for the desktop players; `--judge` prints their drops, CPU, first frame
  and seeks beside D-190's blik / mpv verdict.
- **Preflight:** each player installed (its package version), VLC's `libavcodec_plugin.so`
  (vlc-plugin-ffmpeg: without it Arch's VLC decodes no H.264), and on a screen box no
  running Celluloid (one process per session bus: a launch would hand its file over).
- **Not measured:** VLC's seeks (above, D-223), and what each player's own defaults would do: the
  bench sets the same mute and hwdec on all four mpv-IPC players.

## 25. Video tiles (T-161, T-169, T-170, T-176, T-178, T-207, T-208, T-271)
Decisions: D-210, D-219, D-225 .. D-227, D-229, D-230, D-232, D-259, D-260, D-313.
RULED 2026-11-06 (D-226, D-227, D-229; the done-whens of T-161, T-169 and T-170 agreed); T-161 BUILT the
same day (journal 0229, 0.6.58; `PARTS=tiles just video-test`, 23 checks); T-169 BUILT the same day
(journal 0230, 0.6.59; `PARTS=tilesock just video-test`, 17 checks); T-170 BUILT the same day (journal
0232, 0.6.60; tiles 29 checks, tilesock 18); T-176 and T-177 BUILT the same day (journal 0233;
tiles 31 checks, tilesock 20); T-178 BUILT the same day (journal 0234; `PARTS=tilehttp just
video-test`, 6 checks). T-202 and T-203 RULED 2026-11-08 (D-254, D-255); T-202 BUILT the same day
(journal 0261; `PARTS=thumbnames just video-test`, 3 checks); T-203 BUILT the same day (journal 0262;
`PARTS=logfile just video-test`, 5 checks).
Several videos play side by side in one
blik window, for the media library organizer (its T-530: "each tile with its own list ... each tile
driven as one mpv is today") and for the owner's own lists. Spike S27 PASSed first (D-225, journal 0228:
six 1080p tiles with sound in one glow window, 0 drops, 0.74x the CPU of six bliks placed by
the organizer). Searches: DESIGN 1's 2026-11-06 line, SURVEY "Several videos in one window".
- **A tile is an mpv:** its own libmpv core with its own render context and its own list,
  drawn into its own framebuffer at its tile's size (S27's pattern). mpv's own playlist plays
  the tile's list through (keep-open holds the last file's last frame); pictures in a tile
  show the way mpv shows them. blik's marks, cull keys and its own list do not reach inside a
  tile. The layouts are the collage's functions (D-133, blik-core `collage`), so D-219's "the
  collage itself" is now "the collage's layouts"; trying the collage's cells as playing tiles
  over blik's one list was T-171 (S28 PASS; not built, D-248).
- **Open:** `blik --tiles[=LAYOUT] FILES` (`grid` without a layout; `[video] tiles_layout`
  sets it); shift+w in the viewer or the grid opens the marked videos, else the folder's
  videos from the cursor on, and shift+w again goes back. N = the least of the videos,
  `[video] tiles` (default 6) and 9. More files than tiles are dealt as the media library
  organizer deals them (its `Deal`): tile k plays files k, k+N, k+2N, ... Needs the OpenGL
  renderer (videos do, D-179): on wgpu `--tiles` refuses with a line.
- **Layout:** T-161 has `grid` (the collage's grid: equal cells, the column count that gives
  the best result, each video at its own shape, 16:9 until the core first reports it, then the
  last shape reported between files, D-268). T-170 (D-229,
  RULED 2026-11-06) adds the media library organizer's two templates (its
  `internal/mpv/tile.go`), BUILT (journal 0232):
  - `centre`: tile 2 in the middle at twice a side tile's width, tile 1 left top, tile 3 right
    top, then down the sides (4 under 1, 5 under 3, ...); a side tile is a quarter of the width,
    or less when its column holds more; 8 tiles or more keep going down the sides (the media
    library organizer stops at 7, its own limit); the whole centred across the window.
  - `best`: of the grids (1 to N rows, a short last row centred) and "one big, the rest stacked
    beside it", the layout whose smallest tile is biggest, ties to the most screen covered; the
    oldest tile takes the big place; a closed tile lays the rest out again.
  - Both size their cells for 16:9, as the media library organizer's windows are, and fit each
    video inside its cell, so a list looks the same in one blik window and in the organizer's
    several (D-219).
  - alt+l (`[keys.tiles]`, command `tiles_layout`) cycles grid -> centre -> best; blik's
    status plate says `tiles: layout NAME` (T-177: the focused tile's mpv OSD text of 0.6.60
    went unseen in H-97). `--tiles=LAYOUT` and `[video] tiles_layout` take the three. The
    picture collage keeps its four layouts.
  - The property `blik-tiles-layout` (get / set / observe, grid | centre | best) answers on the
    window's socket and on every tile's socket, and a set changes the whole window's layout: the
    media library organizer sets its selection's template from the code it has for a player.
- **Focus and keys (`[keys.tiles]`):** Tab / shift+Tab focus the next / previous tile,
  alt+arrows the neighbour in that direction, a click focuses a tile and also goes to its mpv
  (its OSC and uosc's buttons work); the focused tile has an accent outline when there are two
  or more. The pointer moving into a tile focuses it too (T-271, D-313: `[video] tile_focus =
  "pointer"`, the default; `"click"` leaves it to a click, Tab and alt+arrows); only a move
  inside the window counts, never its enter or a layout moving under a still pointer, and not
  while a button is held. A double click, or alt+enter, fills the window with the tile and again returns.
  q closes the focused tile (as q closes an mpv window) and the others lay out again; a core
  that quits by itself (a binding, a script) closes its tile the same way. Esc never quits the
  tiles window, with blik's keys or `--keys=mpv` (T-207, D-259): it returns a filled tile to
  its cell, else leaves fullscreen, else does nothing (`[keys.tiles] escape =
  "fullscreen_off"`; the mpv profile sets it over a config written before 0.6.74). The last tile's q
  quits blik, or, when shift+w opened the tiles, returns to the viewer. Every other key goes
  to the focused tile's mpv by its input.conf name (D-180's rule for one video).
- **Sound:** `[video] tile_sound = "focused"` (the default: only the focused tile has the
  sound; blik mutes a tile when the focus leaves it and, when the focus comes back, gives it
  the mute the user left it with: a tile's own `m` holds across focus moves, D-269; until
  0.6.79 it held only until the next move) or `"all"` (every tile, mixed by PipeWire; the media library organizer's setting)
  (D-210). T-176 (D-230, RULED 2026-11-06): `--tile-sound=all|focused` on `blik --tiles` or `blik --tile-into` sets
  one window's sound over the config, so the organizer's selections play every tile while the owner's
  own tiles keep `focused`; a helper passes it to the window it starts.
- **A tile's own header fields and duration (T-178, D-232, RULED 2026-11-06):** a helper
  sends its `--http-header-fields` and `--image-display-duration` with `blik-tile-open` as
  option words before the files; the tile's core gets them before its list loads, so the
  media library organizer's `/blob/` picture URLs carry that player's own credential. A tile
  whose helper named none sends no header (never the window's: the organizer revokes a
  credential at its player's end); the window's own first tiles take the window's flags.
  Before T-178 a tile's core sent no header and changed pictures at mpv's default (5 s in
  mpv 0.41): `--image-display-duration` reached only blik's own slideshow.
- **Socket:** the window's `--input-ipc-server` answers for the focused tile: every line
  goes to that tile's core, except `focused` (blik's window focus) and `quit` (quits blik).
- **A socket per tile (T-169, D-227, RULED 2026-11-06):** blik serves each tile's socket
  itself. mpv's own socket in a tile's core cannot: mpv 0.41's `vo_libmpv.c` control() has no
  focus request (only reset, pause, panscan, render options, screenshot, performance data), so
  `focused` is unavailable under libmpv, and the media library organizer counts watch time
  only while `focused` is true (its `internal/mpv/mpv.go`, the engagement gate).
  - The window's socket takes `blik-tile-open SOCK FILE ...` (`["blik-tile-open", SOCK,
    ...]`): a new tile whose list is the files (empty until a `loadlist`), answering on SOCK
    (`""` = no socket of its own). A plain viewer (no tiles) refuses it with a line.
  - `blik --tile-into=WINDOW_SOCK [--input-ipc-server=SOCK] [FILE ...]` is the helper the
    media library organizer starts in place of a player: it sends `blik-tile-open`; when
    nothing answers on WINDOW_SOCK it starts that window itself (`blik --tiles
    --input-ipc-server=WINDOW_SOCK` with the helper's own config / keys / mpv flags), and of
    several helpers started at once one window wins the bind and the others connect to it;
    then it waits until its tile closes and exits 0 (a refusal: exit 1 and its line). So the
    organizer's spawn, dial, observe, keybind, loadlist and reap-on-exit stay what they are
    for one player.
  - A tile's socket speaks as one mpv: every line goes to the tile's core, except `focused`
    (true only while the window has the keyboard and the tile the outline), `quit` (closes
    that tile), `keybind` and `script-message` (the tile's own, a bound key acting while the
    tile has the focus), `observe_property` (the tile's own observers, polled each frame) and
    `loadlist` / `loadfile` (the tile's list, through blik's EDL check, D-211).
  - A tile closes by q, by `quit` on its socket, by its core quitting, or by its helper's end
    (killed, or its connection gone): its socket sends `shutdown`, the socket file goes, and
    its helper gets `shutdown` and exits. A tiles window started with no files waits like
    mpv's `--idle` and quits at the close of its last tile.
  - A tile's socket answers from its core's start, in the drawn frame after `blik-tile-open`; a
    window on another workspace draws no frame, so a tile added there answers once it shows
    (a written limit). Each helper holds about 15 MB (VmRSS, journal 0230).
- **thumbfast in tiles (T-202, D-254, RULED and BUILT 2026-11-08, journal 0261):** mpv scripts assume one core per
  process; thumbfast names its helper's socket and its thumbnail file by the pid, so blik's
  tiles shared one file (the media library organizer's SIGBUS in `overlay-add`, 2026-11-07). Each core gets
  `thumbfast-socket` / `thumbfast-thumbnail` of its own unless the config or profile names them.
- **libmpv's log (T-203, D-255, RULED and BUILT 2026-11-08, journal 0262):** `--log-file=PATH` for the viewer's core,
  `--tile-into ... --log-file=P` for a helper's tile, PATH-tileN for the window's own tiles; the
  grid's cores never log; `log-file` in `--version`'s features.
- **View tiles (T-208, D-260, RULED and BUILT 2026-11-08, journal 0267):** a tile can be a whole
  blik view instead of a bare mpv (the media library organizer's round 0342; the owner: "Blik
  views beside mpv tiles"; blik views playing video-only lists are a later try). The mpv tiles
  stay what they are.
  - **Open:** `blik --tile-into=WINDOW_SOCK --tile-view [--input-ipc-server=OWN] [FILE ...]`,
    which sends `blik-tile-open OWN --view ... -- FILE ...`. The controller picks per list: the
    tile exists before its list (`loadlist`), so blik cannot pick by content.
  - **Inside:** what a blik window shows of the list: the viewer (zoom, pan, the strip), the grid
    (Enter, Shift+Enter, F8 under `--keys=mpv`), marks and the cull keys on local files, the
    collage (w), the slideshow, the `i` overlays, the status plate, and the list's videos in
    blik's own libmpv core (D-179), a mixed list both. The same code as the window: one blik
    view (`App`) per tile, drawn in a child Ui at the tile's rectangle, clipped to it, its
    egui ids salted with the tile's number.
  - **Not inside:** the tree panel (`t`, Tab, ctrl+r say "no tree in a view tile"), the menu bar
    and toolbar (F10 is the window's), the window's title, files dropped on the window, the
    targets prompt at its close (a view's changed targets are not saved), session and recent
    folders.
  - **Keys:** the window reads the keyboard once. A view's open prompt, picker, chooser or help
    takes every key; else `[keys.tiles]` acts (Tab, alt+arrows, alt+enter, q, alt+l, shift+w,
    F10, F11, Esc), except `?` / F1, which show the view's own keys; every other key goes to
    the focused view's own table. alt+Up (leave a comic book) moves the tile focus there: a
    written limit. A quit reaching the view (shift+q or ctrl+w under the profile, `quit` on its
    socket) closes that tile. A press on a view tile focuses it (its widgets take the click);
    alt+enter fills the window with it.
  - **Socket:** OWN is the view's own blik socket: everything a blik window's socket answers
    (`loadlist`, `keybind`, `observe_property`, `blik-collage`, `playlist-pos`, ...), with
    `focused` true only while the window has the keyboard and the tile the focus. The window's
    socket does not forward to a view tile. `blik-tiles-layout` on OWN is not the window's
    (a written limit; the window's socket and the mpv tiles' sockets set it). The same for blik's commands
    for the tiles, `["blik", "tiles_fewer"]` or `tiles_bar_top`: on OWN they reach the view, not the window.
  - **Sound:** `tile_sound = "focused"` mutes a view's video while another tile has the focus,
    as a tile's core; the view's own `m` holds across focus moves (D-269).
  - **Memory (B-67):** four view tiles on ten CC0 photos each hold 1.01-1.03x one window's RSS
    (each decodes for its own cell); each view has its own read-ahead and thumbnail pool.
  - **Feature word:** `view-tile` in `blik --version`.
- **Tiles past 9 (D-389, T-416, 2026-12-14):** a window takes up to 99 (`tiles::MOST`, the
  media library organizer's own range; it was 9, its grid template's most, until its count
  went to 12 on the owner's 3440x1440). `blik-tile-open` refuses the 100th with
  "blik-tile-open: 99 tiles at most" (`tiles::room`); its helper exits 1 with that line.
  `[video] tiles` takes 1 .. 99; a clip screen keeps 9 clips at most (`clip_screens::MOST`).
  Feature word `tiles-most-99`. The logfile part opens 12 in one window; how many stay
  smooth is T-417's measure.
- **A tile's `shown` line (D-405, T-486; the media library organizer's ask of 2026-12-19):**
  one line per item a tile makes current, at its first drawn frame (the core's `first_frame`,
  as the window's video line), in the window's form (journal 0441): `blik: shown index=I
  kind=K asked_unix_ms=A shown_unix_ms=S ms=D`. `index` is the tile's `playlist-pos`, `kind`
  `video` or `picture` by the file; `asked` is the window's receipt of `blik-tile-open` for the
  tile's first item and the core's `start-file` for each next one. A tile a `--tile-into`
  helper asked for sends it as an event, `{"event": "blik-shown", ...}` with the same fields,
  on the helper's own window connection, whatever the window's `--verbose` (a window a helper
  starts has no stdout); the helper prints the line under its own `--verbose`. A tile the
  window opened itself (`--tiles FILES`, shift+w) prints `blik: tile N shown ...` on the
  window's stdout under `--verbose`. A view tile's own lines (T-418's, from its `App`) go to
  its helper the same way. An older helper ignores the event (it reads only its request's
  reply and `shutdown`). Feature word `tile-shown`. Built 2026-12-21 (0.6.142, journal 0462):
  the core's `START_FILE` time is taken first on its event thread; a first frame with no start
  said since the frame before reads 0 ms; the window reads each tile's first frame once a frame,
  after the tiles' frames.
- **Lines, outline and the pointer (the media library organizer's round 0363, 2026-11-16; D-334 ..
  D-336):** a tile is windowed for its lines: a view tile's slideshow line follows `[view]
  slideshow_progress` as a window that is not fullscreen, and every tile's core hears
  `fullscreen=no`, so uosc's `progress=windowed` bar shows; mpv's `f` on a tile toggles the tiles
  window, the core is told back (T-341). The focus outline sits outside the cell, in the gap, with
  a 2 px margin at the window's edges (T-342). The tile the pointer leaves hears the leave, so
  uosc and mpv's OSC hide their bars there (T-343). `[video] tile_outline_secs` hides the outline
  after a while (T-344). A motion that moved no device pixel (a sub-pixel step; sway drops a
  repeat at the same pixel) is no pointer at work (T-448, loupe#1, 2026-12-21): it keeps no
  outline, and a core that has the pointer gets no `mouse` at the pixel it was last sent, so
  uosc's bar under a still pointer stays asleep (on a tile and on the single video); a tile's row
  needs 3 points already (T-447), and the tiles bar follows the row.
- **Limits:** a closed tile's texture stays eframe's (eframe 0.36.2 has no call to free a
  registered texture): blik shrinks it to 1 x 1 pixel; each core keeps a few bytes of wake
  state for the process. Not measured: 4K tiles, more than six, a slower GPU (S27 ran on
  desktop's RX 9070).

## 26. Comic archives (T-086, T-182, T-183, T-189, T-180, T-181; D-157, D-233 .. D-239, D-241, D-242)
Ruled 2026-11-06 (the owner agreed T-086's done-when: "Split, T-086 first (Recommended)").
BUILT 2026-11-07 (journal 0237, 0.6.64).
Searches: DESIGN 1's 2026-11-06 comics line. T-086 is the command line only; books in the
tree, Open and a folder's list are T-182, spreads T-180 (D-233), manga T-181 (D-234).
- **Build:** a cargo feature `comics` (blik-core and blik; in blik's default set, the
  package and `just test`); the PKGBUILD's preset can drop it. The system libarchive is
  opened with `dlopen` (`libarchive.so.13`) at the first book, not linked: linked, it maps 12
  more libraries (libcrypto, libxml2, ICU, ...) on every start, about 1.3 ms (dlopen timed in
  a fresh process, 1.2 to 1.7 ms; D-214's way for libmpv). Each reading thread switches its
  own character type to C.UTF-8 (`uselocale`) around libarchive's calls, or a 7z's names
  outside ASCII come back empty (the Rust KB; the test fails without it). blik's own small
  FFI (`blik_core::archive`), no -sys crate:
  `archive_read_new`, `_support_filter_all`, `_support_format_all`, `_open_filename`,
  `_next_header`, `_read_data`, `_free`, `archive_error_string`, `archive_format_name`,
  `archive_entry_pathname_utf8`, `_size`, `_filetype`, `_is_encrypted`.
- **Which argument is a book:** one argument, a file whose name ends in `.cbz`, `.cbr`, `.cbt`
  or `.cb7` (any case). The format comes from its content (`support_format_all`): a `.cbr`
  that is a zip inside opens (2 of the owner's 6 were, bag's H-9). A book among other
  arguments is refused with a line (one book at a time). A build without `comics` refuses it:
  "comic archives not compiled in (cargo feature `comics`)".
- **The page list:** one pass over the headers at the start. A page is a regular file whose
  name blik lists as a picture (scan's picture extensions; videos and everything else,
  ComicInfo.xml included, skipped), not hidden, not under `__MACOSX/`; sorted by blik's
  natural order on the whole name inside the archive (`page2` before `page10`, folders in
  order). Each page is a `Source::Archive` (book path, entry number, name). A book with no
  page: "no pictures in BOOK". The book's folder is the current folder; nothing is written to
  the session (a page has no path, the resume's gate).
- **Reading a page (D-236):** open the archive again, read forward to the page's entry number
  (its name checked), refuse it when the entry is encrypted, read its data into memory; a
  page over 256 MiB is refused (T-566). Nothing goes to disk: the disk thumbnail cache keys on a file
  path, which a page has none of.
- **Refusals, blik's own words** (libarchive's rar4 texts mislead, bag's S5):
  - encrypted (an entry flagged, or a first header that fails on an encrypted header): "BOOK:
    the comic archive is encrypted (blik opens no password-protected books)"; any encrypted
    page refuses the whole book at the start;
  - anything else that fails to list: "BOOK: blik cannot read this comic archive (damaged, or
    a format libarchive does not read; libarchive: TEXT)".
  A page that fails later (a damaged entry) shows the viewer's usual cannot-open plate.
- **View-only, like a URL picture (D-134):** a page has no path. Write-back (rotate / flip),
  crop, open with and the file tools already refuse with "... needs a file on disk"; the cull
  keys (1-9 and their copies), Delete / trash and the bulk tools refuse with "a page inside
  a comic archive is view-only".
- **Labels:** a page's label is its file name; its location (logs, the socket's `path` and
  `playlist`) is `BOOK:NAME`. The grid shows each page's thumbnail through the same read.
- **Written limits:** a solid cb7 with LZMA1 is slow late in the book (D-236: page 100 about
  4.4 s); multi-volume books are refused as damaged (libarchive needs every part named in
  order, bag's S5); encrypted books are refused, never asked a password; no `.zip` / `.rar` /
  `.7z` / `.tar` name is taken as a book (T-182 may widen it).
- **Tests:** `just test` makes books with bsdtar (cbz stored and deflated, cbt, cb7, a zip
  named .cbr) and reads libarchive's rar4 / rar5 fixtures (D-235); `just ipc-test` opens a
  book over the socket on the rig (page count, names, next, a refused cull key).

### 26.1 Books in a folder (T-182, D-237; ruled 2026-11-07, BUILT 2026-11-07)
- **Listed by the GUI only:** `scan::set_list_books`, a process-wide switch like
  `set_list_videos`, set at the GUI start after the config (a build with `comics`); `is_listed`
  then takes books. The batch CLI tools (check, shrink, convert, pack, ...) run before it, so
  they never list a book.
- **A book in the list is a file** (`Source::File`, its path the book): its cover is its first
  page in natural order. `Source::read_bytes` on a file named as a book returns the cover's
  bytes (`archive::cover`), so the read-ahead, the grid's thumbnails and the viewer read it
  off the window thread with no other change; decode sniffs the bytes. The page count is kept
  per book path and mtime as the cover is read; the viewer's status line says "NAME: a comic
  book, N pages - Enter opens it" (the count once the cover is read).
- **Open:** Enter on a book (viewer or grid) opens it, as `blik BOOK.cbz` does: the pages
  replace the list, the mode is kept, the session remembers the folder at the book first.
  Open (ctrl+o) on a book opens it the same way. Built as the grid toggle's command
  (`toggle_grid`) on a book, so the key bound to it opens the book: Enter by default; in
  `--keys=mpv` Enter is next (D-154) and Shift+Enter / F8 toggle the grid (D-155), so there
  those open a book. In the viewer on a book the grid is one step away (move off the book
  first; a written limit of Enter's two meanings). The compare view, the collage and the tiles
  keep their own Enter.
- **The return spot:** a book opened from the list it sits in goes back to that list (its
  folder, recursive as it was); a book opened by Open or on the command line goes back to its
  own folder. Any other new list (a folder, a socket's loadlist) forgets the return spot.
- **Back:** alt+Up (`leave_book`, in `[keys.viewer]` and `[keys.grid]`) loads the book's folder
  (recursive as it was) with the cursor on the book; after `blik BOOK.cbz` it loads the book's
  folder. Outside a book: "not inside a comic book".
- **Cull:** the cull keys, Delete and undo act on the book file as on a picture. Rotate, flip,
  crop, shrink, convert, the video tools, copy image and save a copy refuse it (a book's read
  gives its cover's bytes): "NAME is a comic book, not a picture". A marked book inside a bulk
  rotate or an export fails as a file those tools cannot read (a written limit).
- **The book mark (T-183, D-238; ruled 2026-11-07, BUILT 2026-11-07, journal 0240):** a dark plate in the bottom-right corner
  of a book's cover, Phosphor's book glyph and the page count, on each book cell of the grid and
  on the cover in the viewer (not in compare, the collage or tiles). H-102 found the grid gave
  no sign of a book and the viewer's 5 s line went unseen; the line stays. The icon font loads
  at the first book mark, as the toolbar's (D-144); without `chrome-icons` the plate says
  "book"; the count shows once the cover has been read (it is read with the thumbnail).
- **The way back shown (T-189, D-239; ruled 2026-11-07, BUILT 2026-11-07, journal 0242):** H-103
  found alt+Up shown nowhere. When a book opens (Enter, Open, `blik BOOK.cbz`), its line says
  "NAME: N pages - alt+up goes back", the key as the menus write it, read from the viewer's table
  (no clause when `leave_book` is unbound). The Go menu (F10) holds "Leave the comic book" with
  its key, greyed outside a book.

### 26.2 Spreads and right to left (T-180, T-181; D-233, D-234, D-241, D-242; BUILT 2026-11-07)
- **On a key, off by default (D-233, D-241):** `b` turns spreads on or off for the session, in a
  book or in a folder ("spreads on" / "spreads off"); every start is one page at a time.
- **Which pages pair (D-233):** going forward from a page, it pairs with the next page when it
  is not the first page (the cover), the next page is not the last, both are portrait (taller
  than wide), both are still pictures that fit one texture, and neither was made to show alone
  by `shift+b`. Otherwise it shows alone. The rule is a plain function in blik-core
  (`spread`), unit-tested; the viewer gives it each page's decoded size.
- **Going back:** a spread already shown comes back as it was (a pair as that pair, a page
  shown alone alone: the rule read backwards could pair it with the page before); otherwise the
  page before shows with the one before it when the rule pairs those two.
- **`shift+b`:** on a pair, its first page shows alone from now on and the pairing after it
  moves by one page; on a page alone by that shift, the pair comes back; on a page alone by
  the rule, a line says why ("the cover", "a landscape page", "the last page", "not a still
  picture").
- **Drawing:** the two pages side by side, the second scaled to the first one's height, as
  one picture: fit, zoom, pan and the view's turn act on the pair. The second page's texture
  is a second handle beside the current one (as the compare view's reference). The partner
  stays in the read-ahead (it is the next item). While the partner's size is unknown the
  spread waits as a decode does ("decoding 5-6/24 ..."); a held key waits for it (D-240).
- **Position:** "5-6/24" in the info overlay's index and the window title; the socket's
  `playlist-pos` stays the first page of the spread.
- **Refusals on a pair (D-241):** the cull keys, Delete, write-back, crop and the file tools:
  "a spread shows two pages - b shows one". In a book they refuse as view-only anyway.
- **Not in spreads:** the grid, the compare view, the collage and tiles (each keeps its own
  keys; `b` in the compare view stays its blink); videos; a comic book in a folder's list.
- **Right to left (D-234, D-242):** a book whose ComicInfo.xml (at the archive's top level or
  in its one folder, any case) says `Manga` `Yes` or `YesAndRightToLeft` opens right to left;
  `alt+b` flips the order for the session. Right to left swaps Left and Right (Left = next)
  and the two pages of a pair; Page Down / Up, the socket and a click keep their direction.
  The opening line: "NAME: N pages, right to left - alt+up goes back". A damaged or missing
  ComicInfo.xml reads as left to right. ComicInfo.xml is read in the same pass as the page
  list (one more entry's data, under 64 KiB, larger refused as missing).
- **Tests:** blik-core unit tests of the pairing (cover, landscape, last page, shift, going
  back, unknown sizes) and of the ComicInfo read (Yes, YesAndRightToLeft, No, missing,
  damaged); `just ipc-test` `spread:` and `manga:` checks on books of mixed portrait and
  landscape pages.

## 27. Clip compare for ffmpegger (T-215 .. T-219; D-265)
Ruled 2026-11-11 (D-291, D-292): S29 FAILed both ways (journal 0272), the tiles went on to spike
S29b (D-266, T-220), which FAILed on drops alone (journal 0299); T-216 (screens) is built now,
spike S29c (T-240) chases the drops before T-217 (the transport), HDR clips decode in software.
S29c FAILed too (journal 0304); T-217 is built on its shown-frame barrier with `framedrop=no`, the
drops reported (D-296).
Searches: DESIGN 1's 2026-11-10 line, SURVEY "Compare encodes of one clip".
ffmpegger (../filmclub_ffmpeger) encodes films; its CRF is picked by eye,
VMAF only recommending (filmclub_ffmpeger:D-033, D-034). Its `--crf-trial` (filmclub_ffmpeger:T-013)
encodes a film's hardest 10 s at a ladder of CRFs and shows every pairing in blik; the owner
picks and the film is encoded at the pick. The owner, 2026-11-08: "frame against frame doesn't
tell whole story, we need to pick ideally fast paced scene, maybe panning scene of the video and
compare each next to next", and "original and crf1, next screen, original and crf2, then crf3
and then crf1 vs crf3, every option".
- **Asked** (the handoff of 2026-11-09):
  1. screens, each 2..N clips with a label per clip; the first clip is the reference; next /
     prev screen (T-216);
  2. the screen's tiles in lockstep: play, pause, seek, frame step both ways, one looped range
     (the whole clip by default), 0.25x (T-217); motion damage shows only in playback;
  3. hold a key to flash the reference in the focused tile's place, and the still compare's
     linked same-pixel zoom (T-218; DESIGN 17's `b` and `z`);
  4. a pick: the focused tile preferred, or "no visible difference"; over IPC to a controller,
     else to a file the owner names (T-219);
  5. the clips: 10 s of one window, one size and frame rate, timestamps from 0, Matroska;
     1080p 8-bit H.264 and 4K 10-bit HDR HEVC (AV1 later). Every tile renders HDR the same
     way, or the tone-map reads as an encoding difference;
  6. still pairs stay on `--compare-pairs` (DESIGN 17); nothing asked there.
- **Today:** blik has no lockstep: the tiles (DESIGN 25) are independent cores, each with its
  own keys and socket (`crates/blik/src/video_tiles.rs` has no sync, checked 2026-11-10).
- **The two ways S29 measures:**
  - (a) one libmpv core per clip (DESIGN 25's tiles, S27's pattern), blik sending pause, seek,
    step and speed to every core and holding the playing ones to the reference core's frame;
    a flash or a per-tile zoom is a tile's own drawing;
  - (b) one mpv core composing the clips with ffmpeg's `xstack` (`--external-files`,
    `--lavfi-complex`): in step by construction, one video output and so one tone-map; a
    tile's own zoom or a flash means a new filter graph, and hardware decoding may not survive
    the composition (UNVERIFIED until S29).
- **Prior art (SURVEY "Compare encodes of one clip", read 2026-11-10):**
  - pixop/video-compare (AUR `video-compare`) already plays a reference against several
    renditions in step, two on screen at a time, with speed, a loop, frame steps, pixel zoom,
    subtraction and one tone-map for both; it has no screens, no labels beyond file names, no
    controller and no pick. It runs its own decoders and shows a pair only when their timestamps
    agree.
  - ezcomp keeps two libmpv cores on one frame only while paused: an exact seek of both to a
    frame index, the master's `estimated-frame-number` read at pause; its playback is unchecked.
  - GNOME Identity puts every clip in one GStreamer pipeline, so one clock drives all.
  - So way (a) has a paused pattern to take (ezcomp) and its playing half unproven anywhere;
    way (b) is Identity's one clock in mpv's terms.
  - An option outside blik, for the owner after S29: ffmpegger runs video-compare for each pair
    and asks the pick itself (against: two clips on screen at a time, no sound, a seek resyncs at
    a keyframe, and the owner's "blik could do that as well").
- **S29 (journal 0272, FAIL both ways, 2026-11-10):** on generated 10 s clips at 2, 4 and 6
  tiles, the headless rig:
  - way (a) tiles: 6 x 4K HEVC 10-bit with 0 drops at 11 % of a core, vaapi on every core;
    1x and 0.25x within 1 frame on every window frame. FAILs: a pause or a step leaves the
    cores 1-5 frames apart (the exact-seek snap and step do not show the new frame while
    paused); mpv's per-core `ab-loop` drifts at each wrap (13 frames after one at 1080p); the
    4K HDR source shown twice differs by up to 0.8 levels in a channel mean on one vaapi core
    (`hwdec=no` identical; cause UNVERIFIED);
  - way (b) stack: 0 frames apart after every op and in the loop; FAILs the load, 46 drops at 4
    x 4K and 11 at 6, CPU 36-54 %, no `hwdec-current` reported; 1080p holds (6 tiles, 27 %, 0
    drops);
  - both: a 4K `frame-back-step` takes about 1.8 s and a step sent meanwhile is lost; native
    `frame-step` / `frame-back-step` are exact at 1080p;
  - lifted for any build: draw every core on every window frame while comparing (libmpv's
    update flag missed paused frames with several cores); every core call async, the position
    observed (D-243).
  - not tested: the stack on the GPU. The spike's graph stacked full-size frames with the
    CPU's `xstack`, no scale first; ffmpeg 9 also has `xstack_vaapi` (UNVERIFIED inside mpv's
    `lavfi-complex` with hardware frames). Even with the load met, a flash, a zoom or a pan on
    the stack means a new filter graph.
  - Ruled (D-266): the tiles, spike S29b (T-220, delayed until the owner names its turn),
    pixop/video-compare read from its source first, plus a GPU arm of the stack.
  - video-compare read from its source (cc23e74, 2026-11-11; GPL-2.0, patterns only, no code):
    one loop per window frame; a side whose timestamp is behind another's by more than 0.8 of
    the smaller frame duration (at least 1/480 s) drops a frame, and the sides take their next
    frames together only on a pass where none had to catch up: a barrier per shown frame. A
    back-step never seeks: each side keeps its last 50 decoded frames and a step moves an index
    within the frames all sides hold; its loop plays that buffer forward or ping-pong. HDR goes
    through one libavfilter chain per side (`zscale` + `tonemap`, on whenever the transfer is
    HDR; a "relative" mode scales a dimmer side by the two peaks). For S29b: the barrier in
    blik's terms is pause all, seek all exact, wait until every core reports the frame shown,
    resume all; a back-step from a kept frame has no libmpv equivalent (mpv's own
    `frame-back-step` decodes back from the keyframe), so queued steps carry it.

- **S29b (journal 0299, FAIL on criterion 5 alone, 2026-11-11):** S29's clips, the tiles under
  blik's control: an op names a frame, each core walks to it by native steps (one in flight, the
  next once the last shows), a barrier waits until every tile shows it; blik's own A-B loop pauses
  all at B, seeks all to A, waits, resumes all in one window frame.
  - PASS: spread 0 after every pause, seek and step at 2, 4 and 6 tiles in both formats; steps
    exact both ways; playing, 0.25x and the loop over three wraps 100 % within 1 frame, each wrap
    from spread 0; 0 invalid reads.
  - FAIL: 1-2 drops a core at 4 and 6 tiles of 4K on vaapi, at the start and a wrap's resume (14-20
    a core in the matrix run with a busier box); `hwdec=no` drops none at 6-8 cores of CPU.
  - Reported: time to show a pause 0.15 s, a seek 0.2-0.8 s, a step forward 10-56 ms, a step back
    0.7-1.1 s at 1080p and 1.3-2.3 s at 4K (`hwdec=no` 0.6-1.0 s), a wrap 0.2-0.45 s; vaapi 7-16 %
    CPU; the 4K HDR source twice still differs on vaapi (up to 47 levels in a byte, byte-identical
    on `hwdec=no`).
  - mpv's `frame-drop-count` restarts at some seeks: an end-of-run read is not a total (S29's
    "0 drops" was one).
  - The stack's GPU arm: mpv refuses it. Inside `lavfi-complex` the decoder finds no vaapi device
    ("Could not create device"), so frames arrive in software and `scale_vaapi` cannot take them;
    `hwupload` fails too ("A hardware device reference is required"). The stack stays on the CPU.
  - Ruled (H-126, D-291, D-292): a follow-up spike S29c on the resume (T-240) before T-217,
    T-216 built now; HDR clips on `hwdec=no`, SDR on the hardware decoder.
- **S29c (journal 0304, FAIL, 2026-11-11):** S29b's barrier on the configs T-217 ships (D-292),
  arms: base, the decoder queue, a staggered resume, `framedrop=no`; no config at 0 drops a core.
  - With a barrier that waits until every tile shows the frame (`--read bars`): 4K HDR on
    `hwdec=no` and 1080p drop 1 a core at the start only, then 0 through every op, three wraps
    and 0.25x; 4K SDR on vaapi 1-2 a core more at loop-wrap resumes; criteria 1-3 hold.
  - The spike's `--read none` barrier counts an op done on the reported position, before the
    frame is drawn, so it resumes cold; its runs dropped 727 frames while playing at 6 x 4K SDR
    (21 with `framedrop=no`), cause UNVERIFIED (the suspect: the headless rig's window loop at
    80-190 fps with no vsync).
  - The queue (`vd-queue-enable`) drops hundreds and breaks the loop's step on vaapi; the stagger
    gains nothing at 6 tiles. Ruled (D-296): T-217 is built on the shown-frame barrier with
    `framedrop=no`, its drops reported per op and read by `clipsync`.
- **T-216 built (journal 0303, 2026-11-11):** the screens as DESIGN 25's tiles, no lockstep yet.
  - The list: `blik --clip-screens FILE` or `loadlist FILE clip-screens`; one clip a line,
    `PATH<TAB>LABEL` (no label: the file's name), a blank line between screens, a relative path
    from the list's folder, URLs refused; 2 to `[video] tiles` clips a screen (2..9, 6 by
    default), the first the reference. The whole list is checked before anything opens; the
    first fault is the error with its line number (`blik-core` `clip_screens::parse`).
  - A screen: its clips as tiles in `best`, each label on a plate (the palette's panel colour) at
    the tile's top left, the reference's prefixed `REF`; the status plate `screen K of M`.
  - PageDown / PageUp (`[keys.tiles]` `clip_screen_next` / `clip_screen_prev`) step the screens
    only while screens are open; otherwise the key is the focused tile's mpv's, as before. A
    step reuses the cores the next screen needs (`load_list` on each), closes the rest, starts
    the missing ones, moves the focus to tile 1; at either end the plate says so and nothing
    changes.
  - The socket: `blik-clip-screen` reads the screen (1-based, null without screens) and sets it
    (outside 1..M `invalid parameter`, without screens `property unavailable`). A tile's own
    socket refuses `loadlist ... clip-screens` (the window's socket opens them).
  - Built below: the pick (T-219), one transport for a screen (T-217), the flash and the zoom
    (T-218).
- **T-219 built (journal 0305, 2026-11-11):** the pick.
  - `y` (`clip_pick`) marks the focused tile's clip preferred, `=` (`clip_pick_same`, config key
    `equals`) the screen "no visible difference"; both `[keys.tiles]`, blik's only while screens
    are open (mpv 0.41 binds neither; without screens the key is the tile's mpv's). A new pick on
    a screen replaces that screen's pick. The pick names the clip (its place in the list's screen,
    1 the reference), never the tile's place, which alt+b and the moves change (T-225).
  - The status plate `screen K of M, picked: LABEL` (or `same`); `--verbose` prints `blik: clip pick
    K: tile T LABEL` or `blik: clip pick K: same`.
  - The socket, both read-only: `blik-clip-pick` the newest, `{"n", "screen", "tile", "label",
    "path"}` or `{"n", "screen", "same": true}`, null before the first; `n` counts the picks, so a
    pick repeated is still a change to an observer. `blik-clip-picks` each screen's last pick in
    screen order, null where none. A new list (`loadlist ... clip-screens`) starts afresh.
  - `--clip-picks FILE`: each pick appended as `K<TAB>T<TAB>LABEL<TAB>PATH` or `K<TAB>same` (a tab or
    newline in a label becomes a space), the replaced ones too: the file is the log, the socket the
    state. FILE is made new before a window opens; an existing one is refused (D-019). It needs
    `--clip-screens FILE` or a socket.
  - The tiles window's own properties are one list in blik-core (`Prop::is_window_own`): T-216's
    socket bug was a second hand-kept list that missed `blik-clip-screen`.
- **T-217 built (journal 0306, 2026-11-11, D-296):** one transport for a clip screen.
  - On clip screens mpv's default transport keys are blik's for every tile at once, whatever a
    user's input.conf binds: Space / p pause and play, `.` / `,` one frame forward / back, Left /
    Right 5 s and Up / Down 60 s made exact, `[` `]` `{` `}` the speed (x 1/1.1, 1.1, 0.5, 2),
    Backspace speed 1, `l` the A-B loop (A, then B, then off; off and A alone loop to the clip's
    end). Without screens these keys stay the tile's mpv's.
  - An op names a frame (position x fps, ffmpegger's clips: one rate, timestamps from 0). Each core
    walks there: native `frame-step` up to 30 frames forward, an exact seek back or further. A
    barrier waits until every tile has DRAWN that frame: its position there, not seeking, a frame
    drawn since the op, then drawn once more (the update flag, then the render; never the position
    alone, S29c). Then every core plays again in one window frame. A pause snaps: every core
    paused, 120 ms to settle, the furthest frame the target. 6 s unmet: reported `(not met)`, and the
    transport goes on.
  - The loop is blik's: the reference at B pauses every core, sends them to A through the barrier,
    and resumes them. The whole clip loops by default, so a screen never ends playing.
  - A core of a clip screen starts paused with `keep-open=yes` and `framedrop=` `[video]
    clip_framedrop` ("no" by default, "vo" mpv's own; D-296), and one tone-map for every tile
    (`hdr-compute-peak=no`, `tone-mapping=bt.2390`, as S29b measured D-292). Its position counts
    only once its new file loaded (a `FILE_LOADED` count): a reused core reports the old file's for a
    moment.
  - Every tile (clip screens or not) is drawn on whole physical pixels, its texture made at that
    size and drawn 1:1; a fractional layout rect had egui resample each tile by a shift that differed
    between columns (one HDR source's two tiles 23 levels apart at edges, journal 0306). On screen two
    places still differ by eframe's dither, 1 level at most (T-245).
  - D-292: once a tile's transfer is known (`video-params/gamma`), pq or hlg sets `hwdec=no`; a
    barrier waits until `hwdec-current` says no, so the decoder restart never falls mid-play.
  - A screen left keeps its frame, playing or paused, speed and loop; shown again it goes back
    there through the barrier, paused or playing as it was; one left paused on its last frame
    starts from frame 0 (the owner, h128).
  - The window socket on clip screens: `set pause`, `cycle pause`, `seek` (relative or absolute;
    a percent seek goes on to the focused tile), `frame-step`, `frame-back-step` and `set speed` are
    the screen's ops; `time-pos` (get and observe) is the reference's.
  - `--verbose`: `blik: clip transport OP: spread S frames, T ms[ (not met)], frame F`, `blik: clip
    drops OP: D1 D2 ...` (each core's `frame-drop-count` since the op began, summed per rise),
    `blik: clip tile N decoder: HDR, in software (D-292)` or `SDR`.
- **T-218 built (journal 0307, 2026-11-11):** one view for a clip screen, the flash.
  - mpv's zoom keys are the screen's: Alt++ / Alt+- `video-zoom` +- 0.1 about the centre, Alt+BS zoom
    and pan back to 0; Ctrl+wheel zooms 0.1 a notch about the pointer's point (as mpv's
    positioning/cursor-centric-zoom), Ctrl+left drag pans (its drag-to-pan). Every clip core gets
    the same `video-zoom` / `video-pan-x` / `video-pan-y`; zoomed, a smaller tile zooms further by
    log2(reference's fitted width / its own), so every tile shows the reference's pixel scale and the
    same source pixel at the same place. The view stays across screens (the clips' shapes alike).
    None of these keys or pointer moves reach a tile's own mpv on clip screens.
  - Holding `b` draws the reference's picture and plate in the focused tile's place (the still
    compare's blink, D-136); release, or the window losing the key, shows the tile's own again. With
    the reference focused `b` does nothing. On clip screens `b` never reaches mpv's `cycle deband`.
  - `--verbose`: `blik: clip view zoom Z pan X Y`, `blik: clip flash on|off`.
- **The step back, a written limit (S31, T-259, journal 0317, 2026-11-13).** `,` steps back by an
  exact seek, and libmpv decodes from the keyframe before the frame. So a step back is slower than
  a step forward, more so with keyframes far apart and with more tiles. On laptop (i5-1345U, Iris
  Xe, vaapi), median per step back against 14-83 ms forward:
  - 1080p60 H.264, keyframes 2 s apart: 50 ms with 1 tile, 251 ms with 6;
  - 4K30 HEVC, keyframes 10 s apart: 327 ms with 1 tile, 1064 ms with 6.
  No libmpv way does better for a frame not yet drawn (S31: `frame-back-step`, the back cache,
  backward playback, a seek without frame drop are all as slow or slower). Frames already drawn
  could be kept as textures and shown again in 10 ms (S31's ring, 60 frames: about 1.1 GiB of
  video memory at the rig's window): ruled D-308, built as T-266. Blik's own path after
  the public release keeps decoded frames instead (DESIGN 32, S33).
- **The frame ring (T-266, D-308, D-311).** Each clip tile's core keeps copies of frames it
  drew, in plain OpenGL textures of its own at the tile's size (never textures registered
  with eframe, which cannot be freed). Which frame a copy holds is known two ways only
  (D-312, which replaced 0.6.93's keep at the barrier): an exact seek's new frame is its
  target, and each new frame the core renders after it (libmpv's next-frame info: present,
  not a redraw, not a repeat) counts on. `time-pos` alone cannot name it: mpv sets it from
  the frame it queues (player/video.c:1264, before `vo_queue_frame`), which can be the one
  after the frame drawn. So the count is checked against `time-pos` (the counted frame or
  the next) and against the core's drops (none since the anchor), and stops at the first
  miss until the next seek. A step (`,` or `.`, the socket's frame steps) whose frame every
  tile has kept, or holds live, is shown at once: the kept copy goes into the core's own
  texture and the core draws nothing over it until the transport moves again, and mpv is
  sent nothing. Any other op shows each core's own frame again first and runs as before. The
  budget `[video] clip_back_frames_mib` (default 512, 0 = off) is split across the screen's
  clip tiles; a full ring drops the frame furthest from the one kept. The ring empties when
  its tile's size changes, the clip view's zoom or pan changes, or the screen's file
  changes; a tile that lost the frame shown that way walks there through the barrier. Which
  frame a texture holds is known by construction only (D-312): an exact seek's new frame is
  its target, and each new frame after counts on while `time-pos` and the drops agree; a
  redraw shows the frame already known. The barrier meets on that number (on `time-pos` only
  where none is known), and a tile whose frame is unknown seeks exactly to its frame once at
  any op, a screen shown or a pause or step (D-364; a step on it is a seek), so a count that
  stopped while playing starts again there. mpv sets `time-pos` before it queues the frame, so
  a redraw of the frame before can render under the new number (journal 0321); blik also
  reads `time-pos` from libmpv's event queue on another thread than the render, so it can
  name the frame before as well, which stops the count (journal 0406). A seek keeps the ring
  (its frames are named by number). The socket's `time-pos` on a clip screen is the
  screen's, a frame shown from the rings included, for `get_property`, `get_property_string`
  and `observe_property` alike (before T-266 a get went to the focused tile's core, which
  agreed after every barrier). `--verbose` prints each step shown from the ring and the
  rings' bytes; `PARTS=clipback just video-test` judges it on the band-read clips (journal
  0320: key to screen 47 ms back from the ring against 87 ms forward).
- **By time (T-530, D-442, journal 0537):** the clips are whole videos of any rate, size and length.
  - `cs::Pace` turns a frame of the reference into the clip's own frame at that moment and its
    offset; everything a tile's `CoreSync` holds (the known, awaited and drawn frame, the ring's
    keys) counts in the tile's own frames, so the barrier, the rings and the count by construction
    (D-312) are the ones above.
  - A video may have no picture where its rate says there is one (uneven frame times, a last
    picture before the file's end): a seek that ended elsewhere stands there for that op. mpv
    shows the first picture at or after the moment, and counts from the file's first one.
  - Playing again: each clip's start waits by what its picture lies ahead of the moment; the last
    40 ms are waited out on the core's calls thread, not on the window's. A clip with a negative
    offset waits on the window's frames until its start.
  - Drift: every window frame each clip's second (the last `time-pos` plus the time since) is
    compared with the reference's at one instant; the middle of a second of these decides.
  - The barrier waits up to 20 s here (6 s by frame).
  - `PARTS=cliptime just video-test`: band clips at 25, 50, 29.97 and 30 a second, offsets +1.5
    and -5 s, one that ends early, one with uneven times, one that slips while playing.

## 28. List filter, colour order and rename from the GUI (T-200, T-232, T-227; D-279 .. D-281)
Ruled 2026-11-10 at the 0.6.83 plan's start. Searches: none new (areas blik has: the XMP
sidecar T-096, the plugin pass D-253, organize D-074 / D-272).
- Filter (D-279). ctrl+f steps all -> rated -> labelled -> no screenshots -> all.
  - The list a key sees is the shown one: the hidden pictures leave the playlist and wait
    aside with their marks (blik-core `filter`, `Playlist::set_aside` / `put_back`); nothing
    else in blik learns about a filter, so every key, the grid, the counts and the sort act
    on the shown pictures by construction.
  - Back in order: when the filter steps on or ends, the hidden pictures return in the order
    the list had when they left (the list's own order, or shift+o's order over all of them
    when it is on); a picture that came back by an undo meanwhile keeps its place.
  - Rated / labelled: the XMP sidecar (`xmp::read_sidecar`, T-096) of every picture, read
    once per list on a worker; a picture without a sidecar is neither.
  - The star threshold (T-330, D-341 R2, journal 0377): alt+f (`filter_stars`) steps
    `rated`'s lowest rating 1+ -> 2+ -> ... -> 5+ -> 1+ and turns `rated` on from any state;
    the threshold stays for the session, ctrl+f's `rated` uses it, and the plate says
    `filter: rated 3+, 9 of 120` (at 1+ too, where it used to say `rated`).
  - The grid's stars (T-330): `[grid] stars = true` (default) draws a plate in the top-left
    corner of a cell whose sidecar holds a rating of 1 to 5, the star glyph and the number
    (the word "rated" in a build without the icon font, `chrome-icons`). The sidecars come
    from the filter's one read per list, which the grid starts when it is shown; unrated 0
    and rejected -1 show nothing. Read only, as all of blik's XMP (D-256).
  - No screenshots: shift+o's folder pass (D-253) runs the screenshot plugin on its decode
    and keeps a yes / no per picture with the camera EXIF test (T-102); ctrl+f starts the
    pass when it has not run and filters as the numbers come.
  - A new folder (the tree, Open, a book) starts unfiltered; the plate says `filter: STATE,
    N of M` at each step.
- Colour order (D-280). shift+o's third state; the pass also runs the colours plugin
  (T-103) and keeps the largest swatch. Key: hue in 0..360 for a swatch whose chroma (the
  largest of R, G, B less the smallest) is 0.15 of 255 or more, red first; then greys, dark
  to light; then pictures without a swatch, in the list's order. With `[plugins] colours`
  off the step is left out and the line says so. blik-core `sharpness::colour_order`,
  unit-tested on plain numbers.
- Time order (T-327, D-341 R4). BUILT 2026-11-24 (journal 0375, B-83). shift+o's fourth
  state, after colour: oldest first by EXIF DateTimeOriginal, else DateTimeDigitized, else
  the file's modification time (a copy resets it, so the plate counts those); equal times
  keep the list's order (a burst in one second stays in the camera's numbering); a file
  with no time goes last. A pass of its own reads the times on `[perf] thumb_workers`
  threads (blik-core `capture::Pass`), so it needs no plugin: with the assess plugin off,
  or in a build without plugins, shift+o goes from the list's order straight to this one
  and the line says what was left out. The order re-sorts at most every 500 ms while the
  pass runs, the cursor staying on its picture. kamadak-exif reads a JPEG with no EXIF to
  its end, so such files cost their whole size on a slow mount.
- Time groups (T-328, D-341 R5). BUILT 2026-11-24 (journal 0382). Only in the time order:
  a gap of more than `[cull] group_gap_s` seconds (default 3, 0 .. 86400) between two
  neighbours starts a group, so equal times never split one; the pictures without a time
  are one group, last. ctrl+right / ctrl+left go to the first picture of the next /
  previous group, from anywhere inside one; the plate says "group N of M, K pictures", or
  "the last time group" at an end; outside the time order an amber line says it needs it.
  The grid draws a bar in the left margin of each group's first cell, the theme's `text`
  colour. On a video the two keys stay mpv's subtitle seek (`[keys.video]` binds neither).
  The groups are counted again at each reorder (the pass's re-sorts, a filter, a Delete),
  never per frame. blik-core `capture::group_starts` / `group_of` / `seconds`, unit-tested
  on gaps, equal times, midnight, leap days and missing times. A file whose time came from
  its modification time (a copy) can land in the wrong group; the time pass's plate counts
  those.
- Rename (D-281). F2 -> a worker plans (`organize::plan_with`, `[organize] rename_pattern`,
  the companion rule of the cull keys, `{genre}` with the genre plugin) -> the plate shows
  the count, the first old -> new name and the skipped counts -> Enter applies on a worker
  (`organize::apply`, the log from `organize::new_log_path(log_dir(), "rename")`) -> the
  list's items take their new paths, the caches forget them -> `history::Action::Renamed`
  (the log) -> u: `organize::undo(log)`, `Redo::Renamed` (the moves) -> U applies them again
  with a new log. Esc or any other key while the plan shows drops it. Nothing renames while
  a cull op, an edit or an export runs (the disk-busy rule).

## 29. The info views (T-106; D-282)
Ruled 2026-11-10 at the 0.6.83 plan's start. Searches: none new (the overlay since v0.1,
EXIF reads in `blik stats` D-077).
- `i` on a picture: short -> full -> off (`InfoLevel`), in the viewer and the grid.
- `[info] fields` (short) is unchanged. `[info] full_fields` (new; default below) picks and
  orders the full view: every short field name, the EXIF fields `camera` (Make + Model, the
  model alone when it starts with the make), `lens`, `exposure` (`1/250 s`), `aperture`
  (`f/2.8`), `iso`, `focal` (`35 mm`, with the 35 mm equivalent when the file has it),
  `taken` (the capture date), the XMP fields `rating` (`rating 3`) and `label`, and
  `plugins` (the plugin lines, the histogram and the swatches, where it stands).
  Default: name, index, path, dims, format, size, mtime, zoom, rotation, frame, camera,
  lens, exposure, aperture, iso, focal, taken, rating, label, plugins.
- The EXIF fields come from blik-core `stats::facts` (exposure added), once per picture,
  on a thread off the window's; the lines show when it lands. XMP from the sidecar as T-096.
- The grid: the selected picture's panel at the grid's top left (`i` added to
  `[keys.grid]`); dims from the file's header; zoom, rotation, frame and `plugins` show in
  the viewer only (the grid holds no decode of the picture for the plugins to read).
- Every field name works in either list: `camera` in `fields` shows it at the first `i`,
  `plugins` in `fields` brings the plugins back to it. The XMP line of `plugins` is left
  out while the list shows `rating` or `label` (the same values).
- A video and the tiles: `i` on / off with `[info] video_fields`, unchanged (D-274, D-278).

## 30. Colour management in the viewer (T-052; D-285, D-105)
A picture that carries a colour profile other than sRGB is shown converted to sRGB, in the viewer
and in the grid's thumbs; one without a profile, or with an sRGB one, is shown as decoded. The
conversion is `srgb::convert` (D-105, spike S13: moxcms in floating point, relative colorimetric,
within 1 of lcms2), the same `--srgb` uses; one thread under 1 MP, row bands on up to four above.
- **Where the profile comes from.** ICC in JPEG (APP2), PNG (iCCP), WebP (ICCP), TIFF (tag 34675,
  read through kamadak-exif: the image crate 0.25.10's TIFF decoder answers None for it), HEIF /
  AVIF (libheif's profile) and JPEG XL (libjxl's); a HEIF / AVIF without ICC but with a colour
  tag (CICP primaries and transfer, phones' Display P3) gets moxcms's profile for those values,
  BT.709 or unspecified primaries count as sRGB. A JPEG's scaled fit copy is converted after the
  scaling (fewer pixels), as is a grid thumb.
- **sRGB skips.** A profile whose conversion moves no colour of a 27-colour lattice by more than
  1 step is sRGB in effect and skips the conversion (glycin converts every profile, sRGB
  included).
- **Refused, shown as decoded.** PQ / HLG (no tone mapping), CMYK (the decoder made it RGB
  already), a profile moxcms cannot read; the plate says why once per picture.
- **The switch.** `[view] colour_management = true` (default); false shows every picture as
  decoded.
- **`i`.** A `colour` field in the full panel: `colour: Display P3 -> sRGB`, `colour: sRGB
  IEC61966-2.1`, `colour: no profile`, `colour: <name>, shown as decoded`, `colour: not managed
  ([view] colour_management = false)` (the profile's description, ASCII, at most 40
  characters); `--verbose` prints the same line once per picture.
- **Cost.** The conversion runs on the decode's worker, never the window's thread; its time is
  inside the decode time `--verbose` prints, measured on / off (B-73: +3.3 ms at a 24 MP
  JPEG's scaled first paint, +21.9 ms for its full decode; sRGB and untagged files +0).
- **Thumbs on disk.** The disk cache (T-015, off by default) keeps the thumbs it stored before
  0.6.84 as decoded; they convert once the cache is cleared.
Against: about 43 ms more per 16.7 MP wide-gamut picture on one thread (S13); the monitor's own
profile is not read (the screen is taken as sRGB, as glycin and Loupe do).

### 30.1 Wide colours on screen (T-460, T-527; D-436, D-437, D-438; spike S36)
A Display P3 or Adobe RGB photo holds colours past sRGB, and section 30 cuts them to it. In the picture view,
on a screen that can show them, it is shown whole.
- **The way.** The compositor takes a window whose colours are BT.2020 with gamma 2.2 through Wayland's
  `wp_color_manager_v1`. egui and eframe do not speak it, so `wide_colour.rs` does, on eframe's own window and
  winit's own connection, with an event queue of its own. The tag is double-buffered: it goes out with the frame
  that draws the converted picture, so no frame shows one without the other (S36: 0 wrong of 308 grabs).
- **When.** `[view] wide_colour = "auto"`: while the compositor says the window's screen is in HDR (BT.2020 or PQ).
  `"on"`: always, for a wide screen without HDR (`color_profile --device-primaries`), about which sway says sRGB.
  `"off"`: never. Detection serves against loss only: the colours are right on any screen, since the compositor
  converts for the mode the screen is in, but 8 bits over BT.2020 are coarser, and on a plain screen a photo would
  move by up to 6 levels and a sky get steps twice as big, for nothing.
- **What.** Only a profile with colours past sRGB, in the picture view and in compare. Collage, spreads, tiles, the
  grid, a slideshow with a fade, a LUT and the peaking marks stay sRGB, ruled (D-438): the window has one colour
  space. Only with the glow renderer. An sRGB photo takes the tag off and has the same pixels as before.
- **In compare** one wide picture, held or active, makes the whole window wide; the sRGB ones are converted at their
  upload (`Space::picture_from_srgb`) and move by up to 2 levels. A pane's texture is keyed by it, so it is made anew
  when the riffle meets the first wide photo or leaves the last one.
- **The conversion** (`blik-core/src/wide.rs`): the profile's curves and primaries to linear sRGB past 0..1 (Display
  P3's red fits no space there is a profile for, so moxcms's own transform cuts it), sRGB's encoding, decoded with
  gamma 2.2 as sway does with an untagged window, then BT.2020 with gamma 2.2. A picture decoded for one kind of
  window is decoded again for the other: at the first wide photo of a session and when HDR is switched.
- **blik's own colours** are converted with it, on egui's finished shapes (`output_hook`, `adjust_colors`). egui's
  `PLACEHOLDER` is a mark and no colour: converted, every text turned green. Strip thumbnails and the dialog's
  preview are converted, the loupe says and draws a pixel's sRGB values.
- **The link is made with the window**, before it is on a screen: sway tells a window its screen's colours when it
  enters the screen, and a link made later is told sRGB for good. It costs no measurable start time. HDR switched
  while blik is idle: it follows at its next frame.
- **On macOS** (`wide_colour_mac.rs`, journal 0580) the wide window is Display P3 with sRGB's curve, and `"auto"` means that
  the window's screen shows Display P3, which macOS tells for each. An HDR video (30.2) is not in the window there but in a
  layer beneath it, drawn by the screen's refresh signal (`video/layer_mac.rs`, journal 0581); an HDR photo is squeezed.
- **`i`** says `colour: Display P3, wide`; `--verbose` says what the screen is and each change of the tag.
- **Proof.** `just wide-test`: 8 P3 colours read from an HDR screen within 2 of the calculated value. The screen is a
  headless one that a preload lets claim HDR; the owner's monitor is H-200.
Against: 106 against 87 ms for a 24 MP JPEG's decode; no picture gets brighter (that is 30.2); soft edges of coloured icons
move by up to 10 levels beside a wide photo, since the card blends them in the other primaries.

### 30.2 HDR on screen (T-526; D-439; spike S37)
An HDR video or photo says how bright each spot is, in nits (PQ, or HLG after a formula). Alone in a window on a
screen that is in HDR it is shown with that brightness; everywhere else a video is tone-mapped by mpv (D-384) and a
photo shown as decoded, as before.
- **The way.** 30.1's window tag, with PQ in place of gamma 2.2. A video: mpv draws PQ in BT.2020 (`target-trc=pq`,
  `target-prim=bt.2020`). A photo: PQ in BT.2020 goes up as it is, other primaries and HLG are converted
  (`blik-core/src/hdr.rs`; HLG for a 1,000 nits screen, as mpv does). `colour::Space` is the one word for what
  pixels and window are in: sRGB, wide, HDR.
- **When.** `[view] hdr = "auto"`: while the compositor says the window's screen is in HDR. `"off"`: never. blik never
  switches the screen. Only one video or photo alone in the window: no tiles, collage, compare, spread or fade.
- **How bright.** blik sends the file's light and squeezes nothing; what the panel cannot show is the compositor's and
  the panel's to cut. `target-peak=455` in blik's mpv.conf makes mpv squeeze only what is above 455 nits instead
  (`bt.2390`; a `tone-mapping` of the user's own stays). SDR's white is 203 nits, where sway puts it in any window.
- **When to switch (`video/hdr.rs`).** mpv says what a file is, and takes options, when its own thread gets to it. So
  blik asks without waiting, the tag follows mpv's answer, and until then a new frame is taken undrawn (S37: waiting
  for the draw costs 600 ms). At most 500 ms; on a screen without HDR nothing waits.
- **blik's own colours** become PQ as 30.1's do, white included, but a picture's tint stays: its white means "as it is".
  A see-through plate gets a colour and an alpha that come out exact over black and over a middle grey, because the
  card mixes PQ codes, which are spread otherwise.
- **Enlarged** with mpv's `scale-antiring=1`, on every screen, or bright edges get black lines beside them (D-519).
- **`i`** says `HDR pq bt.2020`, with ` -> SDR` when it is tone-mapped, and `colour: ..., HDR` for a photo.
- **Which photos.** A colour tag (HEIF, AVIF) or a profile with one (`cicp`). A PNG's `cICP` chunk is not read.
- **Proof.** `just wide-test hdr`: eight patches from 0 to 400 nits, as PQ and HLG, video and photo, within 2 of the
  calculated code; a ramp without steps; 10 changes between HDR and SDR without a wrong screen; SDR files to the pixel
  as with `"off"`. The owner's panel is H-201.
Against: letters' soft edges come out slightly thinner in an HDR window; an HDR file opens one refresh later; a paused
window follows a switched screen at its next frame; mpv's `screenshot` of an HDR video is not tone-mapped (D-387).

## 31. RAW files by their embedded preview (T-053; D-286, D-288)
A camera RAW (CR2, CR3, NEF, ARW, RW2, ORF, RAF, PEF, DNG) opens by the largest JPEG the camera
stored inside it, turned by the RAW's own orientation; blik develops no sensor data (D-003: no
editor). The preview is the camera's own rendering of the shot (its picture style), the same
picture a camera's screen shows.
- **The reader (D-288, S7).** blik's own walk over the container: TIFF IFDs (eight of the nine
  formats; ORF's and RW2's variant headers), RAF's header, CR3's CMT1 box for IFD0; a JPEG marker
  scan finds what the tables do not name (ORF's maker-note preview, CR3's full-size JPEG track).
  Only baseline / progressive JPEGs count (the sensor data of CR2 / DNG is a lossless JPEG); the
  largest wins.
- **Decode.** The found JPEG goes down the JPEG path (libjpeg-turbo, the scaled first paint of
  D-165, colour management of D-285 when it carries a profile); the RAW's IFD0 orientation
  turns it (RAF: its JPEG's own EXIF, which is the RAW's).
- **In the list.** A RAW with a same-named viewable image in its folder stays that image's
  companion, as today (D-056: the pair shows once, moves and comes back as one); a RAW alone is
  a picture of the list. The cull keys move it with its own companions (`.xmp`, `.json`), u
  brings it back.
- **The grid.** Its thumb is made from the same preview (the JPEG thumb path).
- **`i`.** The format line names the RAW and the preview: `RAW (RW2), preview 1920 x 1440`.
- **Small or none.** A RAW whose largest JPEG is under 1024 px shows it and the plate says so;
  one without any JPEG gets the "cannot open" plate.
Against: an old camera's preview is small (the Kiss F's 1936 x 1288 for 10 MP, the FZ83's
1920 x 1440 for 18 MP) and looks soft at 1:1; edits made in a RAW developer are not shown (their
sidecar is not read); a camera's Adobe RGB setting is marked in EXIF, not by a profile, and is
shown as sRGB.

## 32. After the public release: blik's own video path (T-260; D-306, D-307)
A design for after the public release (D-306); the owner rules it and its dependency rows at the
release (D-309), before any build. Searches: DESIGN 1's 2026-11-13 line; the findings are RESEARCH_libmpv.md sections
7-10.
- **Why.** Three libmpv limits stay public until this path exists (D-306):
  - N clips in exact step: each core has its own playloop and clock, and the client API has no
    shared one (S29, S29b, S29c FAIL; RESEARCH_libmpv 7);
  - the render API draws with `gl_video`, not gpu-next, and has no Vulkan type, on master too
    (blik's HDR differs from standalone mpv's, D-179);
  - frames reach blik only already drawn, and each cell costs a whole core (the grid's flips run
    one each, T-138).
  A step back is a decode from the keyframe before (RESEARCH_libmpv 8; S31's numbers).
- **What uses it:** the clip compare (DESIGN 27), the grid's keyframe flips (D-224) and the video
  sheets (alt+x `s`, `blik sheet VIDEO`; their frames come from libmpv today, T-120). libmpv keeps
  the single view (DESIGN 21: subtitles, scripts, uosc, EDL, ytdl, streams, `--keys=mpv`), the tiles
  (DESIGN 25, a socket per tile, D-227) and the collage's videos (T-209), so the media library
  organizer's paths do not change.
- **The pieces** (RESEARCH_libmpv 9, sized in session time):
  1. Demux: libavformat per clip, a packet queue per clip, its own back cache: M.
  2. Decode: libavcodec, vaapi for SDR. A frame goes into libplacebo by `pl_map_avframe`, which
     derives a vaapi frame to a DRM PRIME dmabuf (libplacebo 7.360,
     utils/libav_internal.h:1093-1115, 1311-1319); a software frame is uploaded: L.
  3. Render: libplacebo's OpenGL backend on eframe's own glow context (`pl_opengl_create`; its
     `egl_display` and `egl_context` are "Required when importing/exporting dmabufs as
     textures", opengl.h:84-85). blik's renderer stays glow (D-179) and the pictures' path is
     untouched; `pl_render_image` draws into each screen's texture: L.
  4. One clock for N clips. Every screen shows the frame whose timestamp the shared clock
     reaches, at the same refresh, and play, pause, seek and step act on the clock, never per
     clip. A ring of decoded frames per clip serves a step back as fast as a step forward
     (vivictpp keeps 50, RESEARCH_libmpv 10); a step past the ring seeks every clip at once: M.
  5. Audio: the focused clip's sound, synced to the shared clock, if clip screens keep sound
     (today the tiles' `[video] tile_sound`); none for the grid's flips and the sheets: M.
  6. mpv's protocol for the path (D-307), below: M.
  Together about 2 L + 4 M, 3 to 4 working days of session time, after the spikes.
- **The protocol it serves (D-307).** The clip screens' transport as DESIGN 27 lists it, by mpv's
  names:
  - commands: `seek` (absolute, relative, exact), `frame-step`, `frame-back-step`, `set` /
    `cycle pause`, `ab-loop`, `set speed` / `multiply speed`, `quit`;
  - properties: `pause`, `time-pos`, `duration`, `percent-pos`, `speed`, `ab-loop-a`,
    `ab-loop-b`, `filename`, `width`, `height`, `estimated-frame-number`, `hwdec-current`;
  - events: `seek`, `playback-restart`, `end-file`, `property-change`;
  - input.conf's names for those keys; blik's own extensions stay `blik-*` (`blik-clip-screen`,
    `blik-clip-pick`, `blik-clip-picks`).
  An mpv option or command the path cannot honour (filters, subtitles, scripts) answers an error
  naming it, never a silent ignore.
- **Colour.** libplacebo is the renderer of mpv's gpu-next; libmpv's view draws with mpv's own
  `gl_video` shaders. So one clip can look different in the compare and in the view:
  - SDR: expected the same within rounding (BT.709 both ways; S32 measures it);
  - HDR: tone mapping differs (gpu-next's against `gl_video`'s), the compare then matching
    standalone mpv rather than blik's view.
  With one decoder per clip and one libplacebo instance per screen set, D-292's software decode
  for HDR clips can drop; S32 checks the vaapi HDR frames of two clips against each other.
- **Dependencies to rule** (each a D-row once the owner rules it):
  1. libavformat, libavcodec and libavutil linked directly (ffmpeg 9, Arch's `ffmpeg`, installed
     with mpv today; blik links no libav now, its file tools run the `ffmpeg` program, D-182):
     through `ffmpeg-next` (crates.io 9.1.0) or a hand-written FFI for the few calls, as blik's
     libmpv layer is. Against: each ffmpeg soname bump rebuilds blik (mpv has the same), and
     `ffmpeg-next` can lag a new ffmpeg major.
  2. libplacebo (Arch's 7.360, installed with mpv) by a hand-written FFI: crates.io's
     `libplacebo-sys` is 0.1.0 and `ffcine-libplacebo-sys` 0.4.0 names the Vulkan backend only.
     Against: libplacebo renames calls between majors, and the FFI must follow.
  Both are loaded at the first compare screen, as libmpv is (D-214), so a start costs nothing.
- **Spikes first** (each a TASKS row, after the release):
  - S32 (T-262), libplacebo on eframe's glow context. One 4K HEVC SDR and one 4K HDR clip, vaapi
    frames mapped as dmabufs into an egui texture. PASS when all of these hold:
    - no CPU copy of a frame;
    - a 4K60 SDR clip plays with 0 drops, at no more than 1.25x a libmpv tile's CPU on the same
      rig;
    - SDR pixels match standalone mpv's gpu-next within 2 levels per channel;
    - two vaapi HDR clips of one source show the same levels; the HDR tone map is written down
      against mpv's.
    - **FAIL 2026-11-26** (journal 0418, spikes/libplacebo_glow/RESULTS.md; this PC, radeonsi): no CPU
      copy (every plane a dmabuf), 4K60 with 0 drops at 0.72x the CPU of blik's libmpv tile, two
      decoders of one HDR clip within 1 level, but SDR within 3 levels of mpv gpu-next's, not 2: G 0.5
      low on average in dark G, the decode bit-exact, the render parameter not placed. HDR differs by
      30-58 levels with libplacebo's defaults: the build copies mpv's render parameters, which S32b
      (T-398) would check first, the owner's call.
    - **S32b FAIL 2026-11-26** (T-398, journal 0425, spikes/libplacebo_mpv/RESULTS.md): mpv 0.42's own
      render parameters copied (update_render_options, the screenshot path) leave both gaps as they were
      (SDR max 3, HDR mean 57.8 / 39.2 / 30.4); the frame's HDR description is the same on both sides and
      peak detection alone is not the cause. The HDR gap is not placed (T-405), so copying mpv's
      parameters does not make the build match mpv. T-405 is the build's first step (the owner,
      2026-11-26); until then blik's HDR is gl_video's with `tone-mapping=hable` (D-384).
  - S33 (T-263), N clips on one clock: 6 x 4K clips stepping both ways, seeking, looping and
    resuming. PASS when all of these hold:
    - every op lands every clip on one frame at one refresh;
    - inside the ring, the step back is within 1.25x of the step forward (S31's bar);
    - a resume drops 0 frames at 6 x 4K (S29b: 1-2 a tile).
    - **PASS 2026-11-26** (journal 0419, spikes/clip_clock/RESULTS.md; this PC, RX 9070 XT), with each
      decoder thread mapping its vaapi frame to the DRM PRIME dmabuf (`av_hwframe_map` waits for the
      decode there): 60 of 60 pixel checks on the clock's frame, step back in a 40-frame ring 5.0 ms
      against 5.0 forward, 0 drops at both resumes and the loop. Mapped on the window thread instead,
      18 and 8 drops. A step past the ring is an exact seek, about 2 s with a 2 s GOP at six 4K
      decoders.
- **The switch.** The compare moves to this path only after S32 and S33 PASS and the built path
  beats the shipped compare on S29b's and S31's bars on the same rig. A feature has one path, so
  nothing falls back silently. The grid's flips and the sheets follow the compare, each its own
  row.
Against:
- two video stacks in one program: two sets of bugs, and two colour paths, so a clip can look
  different in the compare and in the view (written down per release);
- two direct dependencies that change their ABI;
- 3 to 4 working days plus two spikes, after the release;
- the shipped libmpv compare (D-296's barrier, S31's outcome) stays until the switch and is then
  deleted, its work lost.

## 33. The cull loop measured (T-067 part 3; D-131)
What a culling session waits for, per picture: the key, the file leaving the folder, the next
picture on screen. bench.py's `--cull` times both ends of one cull on a viewer's own move key.
- **The run.** A warm run (run 1 on) starts the viewer on picture 1 with a config the driver
  writes: the viewer's seed config plus its `cull_config` from viewers.toml, its target an empty
  folder under the bench's scratch (the same filesystem as the copies, so the move is a rename,
  as a cull into a sibling folder is). blik's: `[cull] arm_on_start = true` (the digits move
  without `c` first) and `[targets] 1`. After the dwell and the focus guard the driver taps the
  cull key.
- **The numbers.** `cull_moved_ms`: key -> the source name gone and the target name present (both
  polled every ms; what a file manager or a second viewer sees). `cull_t_image`: key -> the next
  picture's content on screen (the probe, as `next_t_image`). `cull_cpu_ms`: the viewer's CPU
  time over the same span.
- **The sandbox.** The driver moves the file back right after the measurement, before the
  integrity check; a file the viewer moved elsewhere, or did not move, is drift and the set is
  rebuilt (the existing check).
- **Other viewers.** A viewer joins with a `cull_cmd` / `cull_key` / `cull_config` of its own:
  swayimg's `exec` binding (`mv` then `skip_file`) and the GUI viewers' copy / move-to-folder
  actions are candidates, each read first (UNVERIFIED which of them move without a dialog).
Against: the run measures a rename on one filesystem; a cull to another disk is a copy whose time
is the disk's, not the viewer's. One cull a run, so a held cull key (a run of moves) is not
measured. The headless rig's numbers stand in for blik's timers, never screen times
(bench_kit:D-040).

## 34. Threat model (T-107; D-171)
What blik trusts, what it does not, and where a crafted input is held. The claim blik wants to make at 1.0 is narrow: a
crafted file or URL should not run code or exhaust the machine; it is not "blik is safe on hostile input". Until
2026-12-25 the claim named a socket line too, which a tile's socket contradicts (below). The code was vibecoded (the
README's first block), so this is the shape of the defence, not a proof.

### The attack surfaces
- **A crafted image file** (the main one: blik opens whatever the user points at, and the
  read-ahead decodes the neighbours of the shown picture). Decoders run in-process:
  libjpeg-turbo, libwebp, libheif, libjxl (system C libraries through blik's own FFI), the
  pure-Rust `image` crate, resvg for SVG. A bug in any of them is a bug in blik's address
  space; blik has no per-decoder sandbox (Loupe's glycin runs each decoder in a sandboxed
  process; blik does not). blik's lever is the decode ceiling (D-202, `[perf]
  decode_max_mb`): the pixel count times four is checked against it before any buffer, with
  the size from both the `image` crate's header reader and the C library's own (T-299), so a
  crafted size is refused, not allocated.
- **A URL picture** (`http(s)://`, D-134, D-135). ureq with rustls and the platform's root
  certificates; connect 10 s, the whole request 60 s, at most 5 redirects, at most `[http]
  max_mb` (200) read. A default feature with a run-time switch (`[plugins] http = false`).
  The fetched bytes are then a crafted-image input like any other.
- **The control socket** (mpv's JSON protocol, D-132). A Unix socket at the path given to
  `--input-ipc-server`, bound under umask 077 so only the owner connects (ipc.rs; never a
  chmod); a line is at most 1 MiB (`MAX_LINE`). The commands are a fixed list
  (`ipc::parse_command`): loadfile / loadlist, playlist moves, get / set / observe of named
  properties, keybind, script-message, show-text, osd-overlay, quit, `blik` with one of
  blik's own commands, blik-tile-open. None of these runs a program; a keybind binds a key
  to a script-message. A tile's own socket,
  and a tile's key, hand on mpv's other commands too, and mpv's `run` starts any program. So a
  peer is as trusted as the user (it can load any file the user can read, cull, and start
  what the user could); the boundary is other users on the box. What `ipc::for_core` refuses
  there keeps blik's own promises about files and logins against mistakes, not against a peer
  that means harm.
- **WASM plugins** (D-160, D-167). Built in only: the eleven plugins under `plugins/` are
  compiled at build time and embedded (plugin.rs `include_bytes!`); blik loads no `.wasm`
  from disk. Each runs in wasmtime with a 256 MiB memory cap and a 2 s epoch deadline, and
  four host functions (data_get, params_get, log, progress) that hand over only the pixels
  and parameters blik gives it: no files, no network.
- **A link in a web page** (`blik://show?path=...`, D-516, section 62). Any page can hold one, and the browser asks the user
  before it starts blik. Off until `[links] folders` names folders; nothing outside of them is looked at, no file is opened,
  and the page learns nothing. What it can do at most is open a file manager's window on a file inside.
- **A comic archive** (.cbz / .cbr / .cbt / .cb7, D-157). The system libarchive through
  dlopen at the first book. A page is at most 256 MiB (`PAGE_MAX_BYTES`), ComicInfo.xml at
  most 64 KiB (`COMICINFO_MAX_BYTES`); pages are view-only and never written out. A bomb is
  bounded per page, not across the book.
- **What blik parses itself** (config.toml; EXIF, MPF, XMP, RIFF, ComicInfo, the RAW walk,
  IPC lines, URLs): Rust without `unsafe` on these paths; a malformed one errors, it should
  never crash. These and the C decoders' wrappers are T-295's fuzz targets.
- **The config** is the user's own file and trusted: `[open_with]` runs the programs it
  names (D-089). Unknown keys warn (strict config).

### Gaps (what the claim does not cover)
- No decoder sandbox: a memory-safety bug in a system C decoder (libheif, libjpeg-turbo,
  libwebp, libjxl, libarchive) runs with blik's rights. blik relies on the distribution's
  updates and does not isolate them.
- An SVG's image references: resvg's default options read a local file by path with no size
  limit, and embedded images are decoded by resvg outside blik's ceiling (T-300, found
  2026-11-14: `blik check` on a 160-byte SVG ran into a 512 MB cap; fixed in 0.6.102).
- The ceiling counts the output picture, not a decoder's working memory (a VP8L transform, a
  progressive JPEG's coefficients); a decoder can still use more for a while.
- Fuzzing (T-295, journal 0357) reaches the system C decoders through blik's wrappers only:
  their copies carry no coverage counters, so libFuzzer cannot steer inside them; their own
  projects' fuzzing covers their insides. image_svg's runs never found their planted crash in
  15 minutes, so its clean runs prove less (auditer's longer run is asked).
- Videos (the `video` build) are decoded by libmpv / FFmpeg in-process, with the user's mpv
  config and scripts (D-180); blik adds no limit there beyond mpv's own.
Against a sandbox now: it is a large change (a helper process per decode, or seccomp) for a
tool with one owner and a handful of users, and blik is rewritten after the polish (D-293);
the ceiling plus fuzzing is the bar before 1.0 (D-171). The sandbox stays named here as the
gap.

## 35. The UI / UX audit and the overhaul's proposal (T-272)
Every view, overlay, dialog and plate was shot by `scripts/ui-shots.py` (25 shots at
1280x720 and at DP-1's 3440x1440, scale 1.0, on bench_kit's headless sway; the CC0 set
public-camera, pictures and a book made by the script, the S22 test clips; the 0.6.102
build). Each shot was read against gui_lessons_learned's house-style.md and its lessons, the
web KB's house-style (its look rules A1-A11 are the nearest written yardstick for colours,
type and spacing), and PIC, Loupe and gThumb read from their own repositories (SURVEY "UI /
UX of viewers"). The side-by-side page for the owner: bench/scratch/ui-shots/t272.html
(local, gitignored).

### 35.1 Findings
Each with its shot (bench/scratch/ui-shots/<size>/<name>.png) and the code, or UNVERIFIED.
- F1 A picture that cannot open shows the decoder's own text in grey, centred, without a
  plate or the words "cannot open", with an escaped `\n` from the image crate's message
  (alert-cannot-open; main.rs's `painter.text(view_rect.center(), ..., from_gray(180))`). It
  departs from D-150 and the GUI KB's error-line lesson (amber, on a plate, plain words, the
  way out). A defect, not a look.
- F2 A filter that hides every picture leaves "no images in <the folder's full path>" in the
  middle, while the status line says "filter: rated, 0 of 10" (filter; main.rs and grid.rs's
  `no images in`). The centre line blames the folder for the filter's choice and says no way
  out.
- F3 The `i` panel is 420 px wide whatever it holds (`draw_info_panel`): the path line and
  the assess line run past it onto the picture (info-full, both sizes). It lets 33 % of the
  picture through (black at alpha 170; measured over the video's red bar: (85, 8, 0) against
  (255, 24, 0)), the status plates 8 % (alpha 235, D-150): the panel takes the picture's
  colour.
- F4 `?` help lists the config's action ids (`cmd.name()`: `spread_toggle`, ...) where a
  word would do, and each group is its own grid, so the key column moves from group to group
  (help). The list goes on past the fold at 1280x720; whether egui's scroll bar shows before
  the pointer moves is UNVERIFIED.
- F5 F10's floating bar in `minimal` paints a 600 px strip behind 172 px of menu titles
  (menu-bar-f10).
- F6 The grid's cell is 160 px on every screen (grid.rs `CELL`): at 3440x1440 ten pictures
  fill half a row at ~150 px each; no key or setting sizes it (grid, both sizes). gThumb has
  a thumbnail size setting, PIC a zoom.
- F7 The folder tree cuts a long name at the panel's edge with no mark (tree); a tooltip
  with the whole name is UNVERIFIED.
- F8 No palette and no type scale: 8 font sizes typed where they are used (monospace 11, 13,
  14; proportional 11, 12, 13, 14, 18), 4 plate alphas (120, 170, 200, 235), 10 greys and 7
  RGB colours inline in crates/blik/src. A theme cannot exist until these are named (the web
  KB's A10: every colour a named token, a check fails on one typed by hand).
- F9 The clip screens show black at both sizes (clip-screens). UNVERIFIED whether the shot
  came before the cores' first frames (it waits for 30 of blik's frames, not for a frame of
  each core) or a screen stays black until something plays. (T-311, journal 0358: neither;
  a tile's core sometimes never draws, T-318.)
- F10 The open dialog (egui-file-dialog) lists raw block devices and network mounts as
  wrapped `user@host:path` lines under "Devices", and its path field shows the path's end,
  hiding the start (open-dialog). Which of these egui-file-dialog's options turn off is
  UNVERIFIED. (T-312, journal 0358: `show_devices` and its kin turn the lists off; the
  dialog still reads its disks at every refresh, a `statvfs` per mount, so blik gives it a
  file system without disks. The path field's hidden start stays.)
- F11 Spreads on a book's cover show one page with the toggle's line ("spreads on - shift+b
  shifts the pairing by a page"), as D-233 rules for a cover; D-241's "a page alone says
  why" is not on screen in that shot (UNVERIFIED which line wins when both apply).
- Ruled out: the 24 px black band at the bottom of every shot is the rig's reservation of
  the owner's bar (bench_kit rig.py, the DP-1 bar of 2026-10-08), not blik.
- Reads well, kept: the one-line hint and status plates (collage, video, tiles, cull,
  rename, book, clip screens), compare's strips, the toolbar's Phosphor icons in groups
  (D-144), the menus, the first start's question.

### 35.2 Proposal (each part a TASKS row; the owner's rulings at that plan's start, D-270)
- **Layout:** kept: the picture first, the chrome modes (D-124 .. D-126), plates
  bottom-left. The `i` panel as wide as its longest line up to a cap, a path cut in its
  middle (F3); the grid's cell sized by a key and a setting (F6), on PIC's rule: a zoom
  changes geometry only, never rebuilds the list, and the thumbnail cache's key holds only
  what the raster depends on (the cell size and the scale, never the window's width; PIC's
  render log of 2026-11-12). Ruled (D-324): `+` / `=` / `-` and ctrl+wheel (a pinch too),
  x1.25 a step, 96..512 px; thumbnails in two tiers, 256 and 512 px. Done (T-307, journal
  0359): a step anchors the cell under the pointer (the wheel) or the cursor's (a key).
  The width left over by whole cells goes into the gaps, up to a quarter of a cell each, with
  equal margins (T-442); a waiting cell is a gradient (T-444), a hovered one lifts (T-454).
- **Type scale:** three sizes at scale 1.0, small 11 (counters), body 13 (plates, the panel,
  help, menus), large 18 (a centred message); proportional for words, monospace for numbers,
  keys and paths. The 12 and 14 px uses move to one of the three, after a pass that names
  today's sizes with no pixel moved (D-324).
- **Colours and themes:** a palette of named roles (background, panel, plate, text, dim
  text, accent, focus, alert, ok) in one module; every paint site reads it; one plate alpha;
  a test fails on a colour typed elsewhere, and clippy refuses every colour constructor
  outside that module (T-470, `clippy.toml`). Hover, pressed, selected and divider colours
  are made from the roles by one rule (T-441, D-407). Named (T-309 part 1, journal 0360):
  `crates/blik/src/style.rs` holds the sizes, alphas and fixed colours, the palette grows
  `text`, `dim_text`, `ok` and `armed`, the ui-shots set pixel-equal; then the sizes 11 / 13 /
  18 and every plate at alpha 235 (part 2). Themes are then whole
  palettes in a file (`[ui]
  theme = "NAME"`, `<config dir>/themes/NAME.toml`), PIC's way without its 16 layered CSS
  priorities: a theme is complete or refused (strict config); `[colors]` keys override
  single roles on top of it (D-324). Done (T-310, journal 0360); the tree's row states join
  the palette as four roles (D-325, T-320). Shipped: today's dark, a black
  one for OLED screens, a high-contrast one (the GUI house style's screen-reader line, D-019
  there), a mid-grey one for judging colour (T-455, D-408).
  No light theme: the house style's dark ruling (D-018 there). Against: a theme file
  is one more format to keep strict; egui 0.37's `StyleProvider` styles egui's own widgets
  only and is experimental, and blik paints its plates, panel, grid and strips itself, so a
  palette of its own is needed either way.
- **Spacing:** steps of 4 px (the web KB's A5); today's 8 px pad and 10 px margin named,
  values kept unless a finding moves them.
- **Icons:** Phosphor kept (D-144); its egui 0.37 gap is T-292's.
- **Motion:** none added; the help box that grew a line a frame after it opened opens at
  its size now (T-321, D-325, journal 0361). Loupe fades its on-screen controls after 3 s; blik's `minimal` has
  no on-screen controls to fade, and a culling viewer's speed (D-169) wants no transitions.
- **Discoverability:** `?` in words, one key column (F4); failures and empty states with the
  way out (F1, F2); the hint plates kept.
- Rows: T-302 (F1), T-303 (F2), T-304 (F3), T-305 (F4), T-306 (F5), T-307 (F6), T-308 (F7),
  T-309 (F8, the palette), T-310 (themes, after T-309), T-311 (F9), T-312 (F10). The look
  rows (T-304, T-309, T-310) are retaken with `scripts/ui-shots.py` before and after; T-309
  by itself changes no pixel.

## 36. The command palette (T-332) - RULED 2026-11-15 (D-330 .. D-333), BUILT 2026-11-24 (D-343)
Status: BUILT 2026-11-24 (T-332, D-343, journal 0384): `:` in every mode, ctrl+p but on a video and in
the tiles; 200 rows (`Command::all`), word-prefix match, digits to picture N, eighteen direct picks,
blocked rows last and dimmed through `palette::refusal`, which `execute` reads too. The text below is
the design as ruled; where it says "NEW" or "proposed", D-343 holds what was built.
Searches: DESIGN 1's 2026-11-15 line, SURVEY "Command palettes". The owner, 2026-11-15: "what
all commands could we have under `: / ctrl+p` today? what makes more sense to add?". O-1's
ruling of 2026-08-27 (journal 0007) stands behind it: one command vocabulary, `:` types a
known command, ctrl+p finds commands and files; `Mode` still carries the line `// Command
(palette) - reserved for later`. This section says what that means on today's code. Nothing
in it is built; the owner's rulings are in 36.9, and where a part above them says
"proposed" or "ruling 4", 36.9 holds what was ruled.

### 36.1 What is there today
- `Command` (crates/blik-core/src/input.rs) has 141 variants; with the numbered ones spelled
  out (move / copy / set target 1-9, open with 1-9, the four chrome modes) 176 rows.
- Each has a config id (`Command::name`, what `[keys]` binds), a phrase in words
  (`Command::phrase`, T-305, what `?` shows), a group (`Command::group`, the 11 of
  `Command::GROUPS`) and its keys per mode table; some have a menu place (`Command::menu`,
  blik-core chrome.rs).
- By group: navigate 16, view 36, compare 7, collage 12, tiles 21 (17 for the tiles, 4 for
  the clip screens), cull 12, edit the file 5, export copies 7, open with 2, folders 21,
  app 2.
- One sink runs them all: `execute` (crates/blik/src/main.rs). It already refuses with a
  reason line ("crop: close compare first (d)", "...: not in the collage - close it first
  (w)", a book's page is view-only). The menus go through it and bring three helpers in
  crates/blik/src/chrome.rs: `entry_label` (a target's folder name, "no target" greyed),
  `key_of` (the shortest key, rebinds included) and `command_on` (a toggle's state).
- Text entry exists: the tree's `Prompt` (tree.rs), `ShrinkPrompt` and `BulkPrompt`
  (main.rs), each an egui `TextEdit::singleline`.
- Missing: a public list of every command (`every_command()` is a test helper; a
  `Command::all` is NEW) and any command that takes a typed argument.

### 36.2 What the palette lists today, with no new command
All 176 rows, each by its phrase, with its key beside it:
- navigate: next / previous / first / last, scroll and pan, the grid's moves, recent
  folders, leave the comic book;
- view: zoom, the scale modes, the view's rotation, fullscreen, the `i` panel, a video's
  stats, the LUT preview, focus peaking, the grid's cell size, spreads and reading order,
  the order (shift+o) and the filter (ctrl+f), the chrome modes, the menu bar;
- the modes: the grid, compare (7), the collage (12), the tiles and clip screens (21), the
  slideshow;
- cull: trash, delete, undo / redo, the marks (toggle, clear, below, near duplicates), the
  cull arm, move / copy to target 1-9, set target 1-9, new folder, rename;
- file work: rotate / flip written to the file, crop, shrink, convert, the video tools;
- the rest: copy the picture or its path, open with 1-9, open a file or folder, help, quit.
What this alone gives: a command without a key becomes reachable from the keyboard, and
every row shows its key, so the palette teaches the keys the way the menus do. How many
commands have no default key is not counted yet (UNVERIFIED; counted when built).

### 36.3 What it can add that a key cannot
None of these is a command today. In the order proposed:
1. A direct pick where a key only cycles: the order by name (list, sharpest, colour; by time
   with T-327), the filter (all, rated, labelled, no screenshots; a star threshold with
   T-330), the collage's and the tiles' layout by name, the theme (dark, black,
   high-contrast; config only today). Each pick is a NEW `Command` variant with a config id,
   so `[keys]` can bind it and the palette holds no action a key cannot have. Cost: a
   variant, its id, phrase and group and one arm in `execute` each, about 15 in all; the
   tests without a wildcard force every one. S.
2. Go to a picture by number: a query of digits only puts "go to picture N of M" first (page
   N inside a book). Cost: one argument, no grammar beyond digits. S.
3. Go to a file by name: the current list's names matched after the commands (O-1: "commands
   and files"), capped with "+ N more". Cost: a list can hold 10^5 names, so the match runs
   off the window thread or is capped; names are drawn, never logged. M, its own row. Built
   2026-11-24 (T-336, D-347).
4. The CLI verbs on the marked files: optimize, strip, orient, recompress, datefolders,
   dupes, stats (the GUI has shrink, convert and rename). Cost: each needs the status plate's
   progress, the file work off the window thread (D-107) and undo where it writes; dupes and
   stats print a report the GUI has no place for. M to L, its own rows, later. datefolders
   built 2026-11-24 (T-338, D-345); optimize, strip, orient and recompress the same day
   (T-337, D-346); stats as a report plate the same day (T-339, D-348). dupes stays alt+d
   (the plan's R8): its plate line names the groups since T-101, so no group walker.
5. Session settings: colour management on / off, the tiles' sound, the slideshow's interval
   (a number). Last, and only when asked: each is a config key with a restart-free path to
   prove. Built 2026-11-24 for the first two (T-340, D-344); the interval keeps its
   `[` / `]`.

### 36.4 How it behaves (proposal)
- An overlay on a plate inside blik's window, as `?` is: no second window, nothing that takes
  the compositor's focus (house style). It opens at its full size from its first frame
  (T-321's lesson) with the text line focused.
- A row: the phrase, the config id dimmed after it, the key right-aligned, a toggle's state
  as the menus show it (`command_on`). Target rows carry the folder's name (`entry_label`).
- An empty line shows the commands run through the palette in this session, newest first (up
  to five), then every command in `?`'s group order. Typing filters; the best row is selected.
- Up / Down / PageUp / PageDown move, Enter runs the selected row through `execute` and
  closes, Esc closes and never quits (house style). These keys are fixed while it is open, as
  in the file dialogs; no `[keys]` table applies there. A mouse click on a row runs it; a
  menu entry opens the palette, so the pointer reaches it too.
- A row that cannot act now (crop while compare is open, a tile command outside the tiles)
  says why: `execute` already prints the reason. Whether such rows are dimmed, hidden or
  left as they are is ruling 4.
- Screen readers: rows are egui labels with their text, as the menus' are (the house
  style's line, gui_lessons_learned:D-019); how a test reads egui's accesskit tree on the
  headless rig is not known yet (UNVERIFIED).
- The logic (the row list, the match, the order, the digits rule) is a NEW blik-core
  `palette.rs` with unit tests; the overlay is drawn in crates/blik; `just chrome-test` gains
  its cases (open, type, Enter, Esc, a refused row's line) on the headless rig.

### 36.5 The match
- A, word prefixes, no dependency: the line is split at spaces; every word must start a word
  of the phrase or of the config id (`so sh` finds "order: sharpest", `rot` finds every
  rotate), any order, case ignored; a whole-id match first, then phrase order. Against: no
  tolerance for a typo or a skipped letter (`fscr` finds nothing).
- B, fuzzy subsequence with nucleo-matcher 0.3.1, as Rerun does: `fscr` finds fullscreen.
  Against: a new dependency (MPL-2.0, allowed by deny.toml; its own dependencies not read
  yet, UNVERIFIED), and on 176 short rows a subsequence match ranks rows nobody meant.
- C, A first and B's rows after them. Against: carries B's dependency and two orders in one
  list.
Proposed: A for the commands; the question returns with the file names (36.3 item 3), where
a fuzzy match earns more. Ruled for the names 2026-11-24 (the plan's R7, D-347): a
substring, no fuzzy match, no crate.

### 36.6 Keys and modes
- `:` and ctrl+p are bound in no default table and not in `--keys=mpv` (there `p` alone
  pauses).
- mpv 0.41.0 binds ctrl+p to its own menu (`script-binding select/menu`) and leaves `:`
  unbound. On a video and in the tiles only `[keys.video]` / `[keys.tiles]` stay blik's and
  every other key goes to libmpv (D-180, D-226), so a ctrl+p taken by blik there hides mpv's
  menu. Whether blik's cores load mpv's select script at all is UNVERIFIED.
- One box behind both keys is proposed: O-1's two tools (`:` for ids, ctrl+p for a fuzzy
  find) differ only in what they match, and 36.5's match reads the phrase and the id at once.
  Against: a vim user expects `:` to take a command line with arguments; the digits rule is
  the only argument here.

### 36.7 The case against the whole thing
A second way to find what `?` and the menus already list; about 15 more commands for the
direct picks; one more overlay to keep right in every mode and theme. For it: the cycles
(shift+o, ctrl+f, alt+l) grow a state with every feature (T-327, T-330), and a pick by name
is the way out the rows themselves name.

### 36.8 Slices (D-331: every part is wanted; six rows by the size rule)
- T-332 (M): the overlay, every command with its key, the digits rule, the direct picks
  (36.3 items 1 and 2), the blocked rows (D-333).
- T-336 (M): go to a file by its name (item 3); its match is ruled at its plan's start.
- T-337 (M): optimize, strip, orient and recompress on the marked files (item 4's writers).
- T-338 (S): datefolders on the marked files (item 4's move).
- T-339 (M): dupes and stats shown in the GUI (item 4's reports; they need a text plate).
- T-340 (S): colour management on / off and the tiles' sound as commands (item 5; the theme
  is in T-332, the slideshow's interval has its `[` / `]` keys already).
  T-336 .. T-340 wait on T-332. Whether they ship in one release or several is ruled at
  the build plan's start (D-270).

### 36.9 Rulings (the owner, 2026-11-15)
- D-330, the keys: `:` opens the palette in every mode; ctrl+p too, except on a video and
  in the tiles, where ctrl+p stays mpv's. One box behind both keys.
- D-331, the scope: "eveyrthing a+b+c, d, e and f": every part of 36.3 and 36.2 is wanted.
  T-332 holds the list, the digits and the direct picks; the rest are T-336 .. T-340.
- D-332, the match: word prefixes (36.5's A), no new dependency.
- D-333, a row that cannot act now: listed last, dimmed, its reason printed on Enter; the
  palette opens in every mode. `execute`'s guards move into one function that says whether
  a command can act and why not (NEW), read by `execute` and by the palette, so the
  dimming and the refusal cannot disagree.

## 37. Libraries loaded at first use (T-347, T-349; D-338) - DESIGNED 2026-11-20

Status: BUILT 2026-11-24 (T-347, D-342, journal 0381): crates/blik-jxl-abi (the repr(C) types),
crates/blik-jxl (the module, cargo's name `libblik_jxl.so`), blik-core's `jxl` (the loader).
Where it departs from 37.1: the picture's RGBA buffer is blik's, asked for through a callback
(D-342); a blik-core test binary also looks in the workspace's target/debug and target/release
(cargo puts it under target/<profile>/build/); `blik recompress` checks the module in its run,
so a missing one exits 1 without the usage text. Spike S35 (T-349) PASS 2026-11-24 (journal
0374, spikes/jxl_module/RESULTS.md): the shape below held; T-347 built it. Measured: decodes
through the module within 2.2 % of the linked build (noise, the lead swaps between rounds); a
start without libjxl linked 0.51 ms against 1.40; opening the module about 0.9 ms, so
`--version` may open it for `jxl-paused`.

The problem (POSTMORTEM 2026-11-20): a linked library whose soname moves stops blik before
its first line, and a caller such as the media library organizer sees only that blik exited.
libmpv and libarchive already load at their first use (D-214, T-086), so videos and books
pause without them. D-338 moves libjxl, the one linked 0.x soname, the same way. libheif,
libwebp, libturbojpeg and libdeflate stay linked, since their sonames have held for years.

37.1 The shape, after gdk-pixbuf's loaders (SURVEY "Libraries loaded at first use"):
- **A module.** `libblik-jxl.so` is a cdylib crate in the workspace (NEW,
  `crates/blik-jxl`). It links libjxl through jpegxl-rs as blik-core does today and exports
  one C symbol, `blik_jxl_vtable(abi: u32) -> *const Vtable`, gdk-pixbuf's `fill_vtable`
  idea. The vtable's functions are: decode a buffer to RGBA8 / RGBA16 with its ICC profile;
  `recompress --restore` (the JPEG reconstruction); free a result. Its ABI number is blik's
  own; module and binary come from one build, and a mismatch refuses the module.
- **Where.** /usr/lib/blik/libblik-jxl.so in the package; beside the binary in a dev build
  (target/<profile>/). blik looks in the dev place first only when the binary is not
  /usr/bin/blik.
- **When.** At the first JPEG XL decode or `recompress`, never at start, so `--version` and
  every other format pay nothing: dlopen with `RTLD_NOW | RTLD_LOCAL`, once, the answer
  kept, as video.rs does for libmpv.
- **Paused.** When the module or libjxl is missing, dlopen's error names the library, and
  blik keeps running. The viewer's plate reads "JPEG XL paused: libjxl.so.0.12 is missing
  (the system has a newer libjxl); a blik rebuild brings it back". `blik recompress` prints
  the same and exits 1. `--version` adds `jxl-paused` to its feature words. `just
  soname-watch` names the module's NEEDED too.
- **Panics.** Every vtable function catches a panic inside the module and returns an error
  code: a panic never crosses the C boundary.

37.2 What spike S35 (T-349) answers before any app code (tier 3: a new loading boundary):
1. a test binary with no libjxl in its NEEDED decodes the T-105 fixtures through the module;
2. with libjxl hidden (a scratch library path holding everything but libjxl), the binary
   starts and prints the paused line naming the library;
3. the decode time through the module equals the linked build's within noise;
4. the module's size, and whether the jpegxl-rs / std copy inside it costs a measurable
   start.

37.3 Not taken: separate loader processes as glycin does (an RGBA copy across processes per
picture, and a sandbox blik does not need for this); Implib.so's generated stubs (assembly
trampolines over every libjxl symbol, kept in step by hand); all five libraries as modules
(D-338: two to three working days, turbojpeg alone L, more FFI surface for the audit).

## 38. The list follows its folder (T-326; D-349) - BUILT 2026-11-24

38.1 Prior art. Searches: none run (the comparable tools are SURVEY rows read from their own
repositories: Loupe, nsxiv, swiv, Emulsion, imv, pqiv, vimiv). The closest is Loupe: one
directory monitor on the open folder (GFileMonitor, WATCH_MOVES), a new image inserted in
the sorted model, a deleted or moved-out one removed by its path, a rename as a remove plus
an insert [reference/loupe/src/file_model.rs:174-196, 426-496]. nsxiv and swiv reload the
shown file only [RESEARCH_nsxiv.md sec 5, RESEARCH_swiv.md]; Emulsion re-reads the folder
when its window gains focus [RESEARCH_Emulsion.md].

38.2 What blik does (`blik_core::watch`, `crates/blik/src/folder_watch.rs`):
- The watch starts with a folder's own list: `load_dir` (the tree, File > Open folder,
  alt+Up from a book) and the start on a folder or a file. An explicit file list, an image
  set, a book, a URL list and the socket's lists are not watched. The playlist's generation
  counts its replacements, so any other list stops the watch.
- A thread reads inotify: `IN_CLOSE_WRITE` and `IN_MOVED_TO` join (never `IN_CREATE`, so a
  copy is not decoded half-written), `IN_DELETE` and `IN_MOVED_FROM` leave, a from / to pair
  by cookie is a rename. For a recursive list each subfolder is watched as the scan walks it
  (one file system, dot-folders left out); a new folder brings its pictures. It sends a
  batch after 100 ms quiet, or 500 ms after the batch's first event; the last word on a path
  wins.
- The window thread applies a batch each frame. Leavers go as a filter's hidden ones do (the
  shown picture stays, or the next takes its place); a rename keeps the item, its id, mark
  and place; a new picture goes into its sort place (`[view] sort`, after the equal ones). A
  RAW whose picture is listed stays its companion (D-056), and a listed RAW leaves when its
  picture joins. The status line says `the folder changed: 1 new, 2 gone`.
- While ctrl+f filters the list, new pictures wait and join when it shows all again; the
  hidden ones that go away leave the filter's list too.
- While one of blik's own file runs is on its worker (a cull, an undo, a write-back, F2 or
  datefolders, a bulk turn, an export), the batches wait: blik's own update lands with the
  run, and the batch then finds those files where blik put them, so nothing counts twice.
- A queue overflow rescans the folder against the list; the folder deleted or moved, or its
  disk unmounted, says so and ends the watch.
- Not watched: a folder whose `statfs` type sends no events for changes made elsewhere
  (FUSE, which sshfs is, NFS, SMB, 9p, Ceph, AFS), and the system's inotify limit reached.
  The status line names the reason: `not watched: an sshfs or other FUSE mount`.

38.3 Limits, written down:
- A changed file is not reloaded (nsxiv's autoreload; the owner, 2026-11-24: not wanted, `e` / `o`
  reload what blik opened, D-089); a hard link or symlink made in the
  folder sends only `IN_CREATE` and is seen at the next open; a file written into a
  subfolder while a recursive watch is starting is seen at the next open (`--verbose` says
  `blik: watch ready N folders` when every watch is in place).
- A folder renamed inside a recursive tree: its pictures leave and join again, unmarked.
- The window thread's cost: one map of the list's paths per batch, and one insert into the
  list per new picture. A burst of 500 into a list of 100000 moves the list 500 times.

38.4 Not taken: the `notify` crate (R9: libc is a dependency already); polling the folder's
mtime; watching an sshfs mount for the changes made through it (the changes made on the
server would still not show, so the list would follow only half of them).

## 39. The config file under rule 32 (T-355; D-340, D-351) - BUILT 2026-11-24

39.1 What stops the start. `config::parse_in` reads the file once; a TOML syntax error or a
key written twice (the toml crate refuses both, with the byte offset) is an error with its
line. Then `strict_check` walks the table before any setting is read:
- a table blik does not read, or a key it does not read inside a known table, is an error;
- a value of the wrong TOML kind is an error. Each known key carries its kind in
  `KNOWN_TABLES` (true / false, a whole number, a number, a string, a list of strings);
  three keys take a whole number or one with a point (`[view] slideshow_secs`,
  `slideshow_step`, `[video] tile_outline_secs`);
- `[keys.NAME]` must be one of the seven key sets, each binding a command name in quotes;
  `[targets]` holds slots 1 .. 9, each a folder path in quotes; `[open_with.NAME]` is a list
  of strings or a table of `command` (a list of strings) and `copy` (true / false).

Each error reads `config: FILE:LINE: [table] key ...`. The line comes from blik's own scan
of the text (the header, then the `key =` line under it); a key written dotted or inside an
inline table names no line. Any error stops the start: the command-line commands and the
selftests print the lines and exit 2; a window start prints them and shows them in a small
window of their own (D-351), and q, Esc or the close button exits 2.

39.2 What only warns. A value of the right kind that blik cannot use (a sort name it does
not know, a number out of its range, a chord or a command name it does not know) warns and
keeps the default, as before: the chords and the command names are the user's own words,
checked by the keymap. A key an older blik read and this one does not is in `RETIRED` (the
table, the key or `*` for a whole table, the version that stopped reading it); it warns with
its line and the start goes on, so a package upgrade never stops a file that worked
(POSTMORTEM 2026-11-20's organizer fallback). `RETIRED` is empty: a scan of config.rs over
its history (92 commits since `KNOWN_TABLES` began in v0.4.1, 2026-08-28) found no key ever
taken out. The test `a_key_blik_read_once_is_read_or_retired_never_unknown` holds the frozen
list of every key of 0.6.118: a key that leaves `KNOWN_TABLES` without a `RETIRED` row fails
it, and a new key fails it until it is added.

39.3 The template. Its first lines say the split: `##` explains, `# ` is a setting at its
default, and deleting those two characters turns it on. The live keymap of the old template
(345 lines) is commented out like every other setting, so a file written from it holds only
what the user changed (the first start's `[ui] chrome` and `[perf] decode_max_mb` are the
two live lines it writes). Examples that are not defaults (`[targets]` slots, `[open_with]`
programs) are `##` prose. Three keys have no literal default and are told in prose: `[view]
slideshow_progress_color` (unset = white, D-369; the accent before 0.6.127) and `[sheet] background` / `ink`
(unset = the sheet theme's own). The test
`every_setting_turned_on_gives_exactly_the_defaults` takes every `# ` off, drops the `##`
lines, parses with no error and no warning, and compares the whole `LoadedConfig` with the
built-in one (the keymap as maps; the colour overrides cleared, since the template names the
dark theme's own colours; `renderer = "glow"` as the package's default, D-179; the sheet's
`theme = "dark"` as its unset value, D-102). It also checks that every known key but those
three is in the template, of the kind `KNOWN_TABLES` gives it. chrome-test starts blik with
that all-on file: it shows a picture with no config line on stderr.

39.4 Not taken: `toml_edit` for exact spans (a new direct dependency, and blik's own line
scan finds every key the template writes); a refused file falling back to the built-in
defaults with a warning (rule 32: the start stops); refusing an unknown chord or command
(they are values, the user's own words, and the keymap names them in a warning).

## 40. The tiles by mouse (T-364 .. T-367, T-387 .. T-393, T-395; D-358 .. D-363, D-368, D-371 .. D-377) - DESIGNED 2026-11-24
Searches: DESIGN 1's 2026-11-24 line, SURVEY "The tiles by mouse".

40.1 The ask. The owner, 2026-11-24: "viewing 2 or more tiles at once requires user to pause
often to verify things that seem important ... there is very little user can [do] only with
mouse. the controls on each tile are ok, but they're incosistent only libmpv for video has
them, picture only works left click, right click and middle click ... we should try to make as
many as possible with mouse." Answered in three modals the same day (journal 0403's day):
a window bar of its own, buttons in each tile, a reorder mode, buttons the controller (the
media library organizer) adds, and the window's state readable for a saved set. Every button
has a key (house style: "every mouse action has a key"), and every button carries a label a
screen reader reads (house-style.md section 3, AccessKit through egui).

40.2 The window bar (T-364, D-358).
- **Where:** `[video] tiles_bar = "bottom"` (default) | `"top"` | `"left"` | `"right"` | `"off"`.
  Superseded 2026-11-25 (D-371, T-391): "a strip of its own, never over a tile ... always shown".
  NEW `[video] tiles_bar_hide_secs`, default 3: the tiles take the whole window and the bar is
  drawn over their edge while it shows; it shows at the window's open, while the pointer is within
  its 36 px of the window's edge or over it, and while its more menu (40.9) or the close-all
  question (40.2's close every tile) is open; it hides that many seconds after the pointer leaves
  it (a scheduled repaint, never a frame loop). While the pointer works a tile's buttons it waits,
  and never opens for them (57.1, D-503; D-398 had it wait for a row that only showed).
  Superseded 2026-11-26 (D-376, T-393): "The tiles
  never reshape for it". While the bar shows, the tiles take the window less the bar's strip (the
  area they have at 0), and the whole window again when it hides: one reshape per show and per
  hide, on every edge, so no bar covers a tile's uosc seekbar or button row. The arrangement (how
  many rows, one big or not) is always the one the shown bar's area gets, so no tile changes its
  place with the bar (T-525). Pointer events over
  the shown bar reach no tile. At 0 the bar is today's strip of its own, always shown, the tiles'
  area the window less the strip. A fill keeps the bar's behaviour. Superseded 2026-11-26
  (D-376): the limit "a bottom bar covers the bottom row's uosc timeline while it shows" (the
  owner, with one maximized tile: the seekbar's 40 px held 4 px clear). The status plate and the
  socket's text stay above the strip, shown or not, so they never jump with the bar.
  `--verbose`: `blik: tiles bar shown` / `blik: tiles bar away` as it changes (`away`, since
  `blik: tiles bar hidden NAME,...` is the more menu's line). Built 2026-11-25 (journal 0416).
  NEW `--tiles-bar-hidden` (D-383, T-403; the media library organizer's round 0374): the hide mode
  starts with the bar away instead of shown for its seconds, so the tiles take the whole window
  from the first frame; the edge and the more menu show it as above. With `tiles_bar_hide_secs =
  0` the flag is a usage error, checked by a `--tile-into` helper too (it passes the flag to the
  window it starts, whose errors go nowhere). Built 2026-11-26 (journal 0423); `--version` names
  `tiles-bar-hidden`.
- **Size:** 36 px across (its icon buttons 28 px, the chrome's icon size); a left / right strip
  is 36 px wide with the buttons in a column.
- **Buttons, in order** (Phosphor icons, D-322; each with a tooltip of its words and its key):
  | button | does | key |
  | --- | --- | --- |
  | grid / centre / best / mosaic | four buttons, the current layout lit; a click sets that layout | alt+l cycles |
  | fewer / more | two magnifiers, one step of the zoom each (56.1); fewer is lit while tiles are out of sight | alt+PageUp, alt+PageDown |
  | reorder | the reorder mode (40.3) | alt+o (NEW `tiles_reorder`) |
  | pause all / play all | one button: any tile playing -> pauses every tile; all paused -> plays every tile | alt+p (NEW `tiles_pause_all`) |
  | sound all / focused | toggles `tile_sound` for the session | alt+a (NEW `tiles_sound`) |
  | grow / shrink | the focused tile larger beside a column of the others, or back | alt+] / alt+[ |
  | fullscreen | the window's fullscreen | mpv's f on a tile (T-341) |
  | close every tile | asks first (below), then closes every tile as q does | alt+q (NEW `tiles_close_all`) |
  Then a gap and the controller's bar buttons (40.5), at the strip's far end.
- **Close every tile** (T-388, D-375): Phosphor's x-square (U+E4FA). With NEW `[video]
  tiles_close_all_confirm = true` (default) the status plate asks "close all N tiles? alt+q or a
  click again closes them; any other key keeps them" and the bar stays shown; the question stays
  on the plate until it is answered, never faded (h171 run 1, 0.6.128: it faded after the plate's
  5 s and the next click closed every tile with nothing asking; POSTMORTEM 2026-11-25); false
  closes at once. The last close does what q on the last tile does: `--tiles` quits, a window opened by
  shift+w goes back to the viewer.
- **The focused tile:** grow and shrink act on it; while the pointer is over the bar its outline
  stays shown (the `tile_outline_secs` timer is held), so the button says which tile it moves.
  Moving the pointer onto the bar changes no focus.
- **Limit:** a window too narrow for every button draws those that fit, blik's first, the rest
  in the more menu (40.9, D-374). A window under 72 px across the bar's edge shows no bar.
- **Clip screens** (`--clip-screens`, T-216) show no bar: they keep their own transport, and pause
  all or a layout change would bypass the clip barrier (D-296). Built 2026-11-24 (journal 0407).

40.3 The reorder mode (T-365, D-359).
- **Enter:** the bar's reorder button or alt+o. Each tile dims and shows its place number large
  in its middle (a third of the tile's height); the status plate says "reorder: click the tiles
  in their new order; right click undoes, Esc cancels".
- **Picking:** a click on a tile gives it the next place, 1, 2, 3 ...: its number turns to the
  accent colour and shows the new place. When one tile is left unpicked it takes the last place
  by itself and the order applies at once (so N tiles need N - 1 clicks). A right click undoes the
  last pick; Esc leaves with the order unchanged; a click on a tile already picked does nothing.
- **While it runs:** the videos and slideshows go on (no hold); a click reaches no tile's mpv;
  keys other than Esc go where they go now. The tile buttons (40.4) are hidden.
- **Applied:** the tiles take the picked order in one move; best's first cell and centre's
  middle go to place 1, as alt+b does (D-275). `--verbose`: `blik: tiles order 3,1,2` (the old
  places in their new order). `blik-tiles-order` changes (40.6).
  Built 2026-11-24 (journal 0408); a fill ends when the mode starts.

40.4 The tile buttons (T-366, D-360).
- **Where:** one row at the tile's top-right, inside the tile, drawn by blik over its
  picture or video. Shown while the pointer is over the tile and has moved in the last 2 s;
  hidden 2 s after the pointer stops off it, shown again at the next move (the hide is a
  scheduled repaint, never a busy frame loop). It stays while the pointer rests on it or on
  the tile's strip, and a move under 3 pt from where the last counted move ended is no move
  (T-447, D-397). Hidden in the reorder mode and in a tile under 60 px tall.
- **Beside uosc:** on a video tile whose core runs uosc, the row ends 64 px in from the right edge,
  left of uosc's volume column (40 px wide, 20 px in, SURVEY); elsewhere 8 px in. Built: 64 px on
  every video tile, since blik cannot tell which cores loaded uosc (a core without it loses 56 px);
  hidden on clip screens too, whose transport keeps the tiles on one frame (D-296; journal 0409). uosc's top bar is
  off in a tile (its cores are not fullscreen), so nothing else sits there. A video tile shows
  two sets of controls, uosc's and blik's, until T-369 compares them and picks one.
- **Buttons, left to right:**
  | button | picture tile | video tile | key on the focused tile |
  | --- | --- | --- | --- |
  | (the controller's tile buttons, 40.5) | | | |
  | grid | the tile's list as a grid | the same | F8 (view tiles; a plain tile has no grid) |
  | previous | the previous picture | its list's previous | the tile's own key |
  | back (rewind, D-372) | - | the core's `LEFT` (mpv's 5 s, or the user's input.conf) | Left |
  | pause / play | starts or stops the slideshow; its progress bar shows it runs | pauses / plays | space (video), the slideshow key (picture) |
  | forward (fast-forward, D-372) | - | the core's `RIGHT` | Right |
  | next | the next picture | its list's next | the tile's own key |
  | info | blik's info panel (T-231) | the same | i |
  | sound (speaker, crossed while the tile is muted; T-488, D-406) | the tile that has the sound (the focused one under `tile_sound = "focused"`, every one under "all"): muted / back, as its `m`; another tile under "focused": the sound moves to it and its own mute is cleared, so it is heard | the same | m on a video |
  | big (number-square-one, D-372; beside another tile) | the big place: best's first cell, centre's middle, grid's first (D-275) | the same | alt+b |
  | maximize | fills the window with the tile, and back (the fill, D-276) | the same | alt+enter |
  | close (an X, D-368; never the trash can, which is a file's delete) | closes the tile | the same | q |
  A click on a button focuses the tile and reaches no mpv. A row too wide for its tile keeps
  blik's buttons first, then the controller's in the order they were added, with no rank; what
  does not fit goes into the more menu (40.9, D-374): the controller's first, then grid, info,
  big, previous / next, back / forward, sound, pause; maximize, close and the more button stay.
  Superseded 2026-11-25: "drops buttons from the left" (the dropped ones had no mouse way).

40.5 The controller's buttons (T-367, D-361).
- **Add / remove,** on the window's socket (every tile, or the bar) or on one tile's socket (that
  tile only):
  `["blik", "button_add", ID, PLACE, ICON, LABEL, MESSAGE]`, `["blik", "button_remove", ID]`.
  - PLACE: `"bar"` or `"tile"`; NEW `"tile-video"` / `"tile-picture"` (D-373, T-389): a tile
    button shown only while the tile shows a video / a picture (a view tile's mixed list changes
    its row as it moves);
  - ICON: a Phosphor code point as `"U+E3D4"`, checked against the carried font; an unknown one
    is an error reply;
  - LABEL: its tooltip and its screen reader label, at most 40 characters;
  - MESSAGE: words, at most 200 bytes;
  - NEW an optional sixth word `keep` (D-377, T-395; the media library organizer's T-837): the
    button stays in its row on any width as maximize and close do, in add order, left of the
    controller's other buttons; blik's own buttons (the `i` info button too) go to the more list
    (40.9) before a kept one; a tile too narrow for more, the kept ones, maximize and close puts
    the kept ones in the list, the last added first. At most 3 kept per list, a 4th refused; a
    blik before 0.6.130 refuses six words.
  The same ID again replaces the button. At most 12 per place and list (8 until D-373), refused
  past that. Buttons stay
  until removed or the window closes (a controller that reconnects adds them again).
- **A click** sends mpv's own event for a `script-message`, `{"event": "client-message", "args":
  [MESSAGE's words]}`: a bar button's on the window's socket, a tile button's on that tile's
  socket. The media library organizer's Tab binding already reads that event there
  (`script-message ctl info`), so the organizer handles a button as it handles its key. The
  organizer's `n` (a new tile with this actor) is a tile button: `["blik", "button_add",
  "ctl-n", "tile", "U+E3D4", "New tile with this actor", "ctl new-tile"]` (the icon is an
  example).
- **Errors** come back as mpv's do, `{"error": "invalid parameter", "request_id": N}`;
  `button_add`'s with its reason after the word (D-390, T-419, 0.6.134): `"invalid parameter:
  button_add: icon 'U+0041' is not a Phosphor code point U+E000 .. U+F8FF"`, the same text
  `--verbose` prints. Feature word `button-add-reason`.
- NEW **Greyed on one tile** (D-382, T-402; the media library organizer's round 0374): `["blik",
  "button_state", ID, "off" | "on"]` on a tile's own socket. Off draws that tile's button grey and
  its click sends nothing, in the row and the more list (40.9); the row keeps its place. The ID may
  be the tile's own button or one of the window's tile buttons; the state holds until the
  controller changes it, a new file included. Refused: an ID no `button_add` made, a word other
  than off / on, and the window's socket (it has no tile to grey it on; a view tile's socket is its
  view's and works). `--verbose`: `blik: tile N off ctl:ID,...` beside the row's line. Built
  2026-11-26 (journal 0423); `--version` names `button-state`.
- **Built** 2026-11-24 (journal 0410). The window's tile buttons show only in tiles with a socket
  of their own, since a click's message has nowhere else to go. A view tile's socket is its view's,
  so its buttons are kept by the view. The icon is checked against the carried font once the font
  is live (the first pass checks the range only). A build without `chrome-icons` shows the label's
  first word as the face.

40.6 The saved set (T-367, D-362). A controller saves a tile set from what it can read:
- the window's socket: `blik-tiles-layout` (D-229, as now) and NEW `blik-tiles-order`, the
  tiles' own socket paths in place order (get / set / observe; a set with the same paths in
  another order reorders, anything else is an error reply);
- each tile's socket: mpv's `playlist`, `playlist-pos`, `path` and `time-pos`, as now.
To restore, the controller starts the tiles in the saved order and seeks each; blik keeps no
saved set itself. Built 2026-11-24 (journal 0410): a set with a path missing, doubled or not a
tile's is refused, so is any set while a tile has no socket of its own (its `""` names no tile).

40.7 Keys (D-363). alt+o `tiles_reorder`, alt+p `tiles_pause_all`, alt+a `tiles_sound` and
(D-375) alt+q `tiles_close_all` join `[keys.tiles]`; mpv 0.42's input.conf binds none of them
(its alt bindings are alt+arrows, alt+- / alt++, alt+BS, alt+0 .. 2, alt+v, alt+s, alt+keypad),
nor does blik's tiles keymap.

40.8 Not taken: GridPlayer's swap by dragging a tile with a modifier held (the owner chose clicks
in the new order); Madamiru's buttons shown for as long as the pointer is over the tile (the owner
chose a 2 s hide); the bar over the tiles (the owner chose a strip of its own); the bar hidden
until the pointer reaches its edge (always shown, so nothing is found by accident; superseded
2026-11-25 by D-371, the owner: "the buttons on bottom should hide after 3 or 5s, hover near
bottom shows them again"); blik saving
tile sets itself (the controller holds the lists; D-135).

40.9 The more menu (T-390, D-374). The owner, 2026-11-25: "blik buttons first, [the media library
organizer]'s keys don't have priority, so some kind of drop down menu if the buttons won't fit". A
tile row or the bar that cannot draw every button ends with a more button (Phosphor dots-three) at
its start (a row's left end, the bar's far end), shown only when something is hidden. A click opens
a list below it (above it on a bottom bar): one line per hidden button, its icon and its label; a
click on a line runs what the button runs (a controller's sends its message, 40.5); Esc or a click
outside closes the list. The row stays shown while the list is open; pointer events over the list
reach no tile. `--verbose`, printed when they change: `blik: tile N hidden NAME,...` (the listed
buttons), `blik: tile N more open|closed`, `blik: tile N list NAME at x,y,w,h; ...` (the open
list's lines, pixels), `blik: tile N button NAME (more)` for a click through the list; the bar's as
`blik: tiles bar hidden|more|list ...` and `blik: tiles bar click NAME (more)`. Built 2026-11-25
(journal 0416); the presses over a row, its list or the bar's list are kept from a view tile drawn
under them; by the code a view tile's video handed a press on its row to its mpv before (read,
UNVERIFIED by a run; T-390). Against: a popup over a video, and two
clicks for a hidden button; the organizer asked for its own order (marker, rating, blik's seek, the
rest) and gets none.

40.10 The tile's own controls (T-369, D-394). The owner, 2026-11-24: "make video with 'empty'
libmpv UI and do all blik view AND model the same buttons in uosc and compare what is
better/faster". Two UIs stood behind `[video] tile_ui = "uosc" | "blik"` until the owner picked
blik's (D-396); uosc's left in 0.6.147 (T-477, journal 0491) and the key with it: a config that
still has `tile_ui` starts, and one line says what a video tile has instead.
- What a tile has (built 2026-12-19, journal 0454): a tile's core starts with `osc=no` and
  `load-scripts=no` (no uosc, no thumbfast from the folder), a `--mpv-profile`'s scripts are not
  loaded, and `osc` is set off again after its mpv.conf and profile. Limit: a `scripts=` line in
  the folder's mpv.conf still loads. blik draws a 24 pt strip along the tile's bottom while the
  tile's row shows (2 s after a move over it) and while the pointer is on the strip or holds a
  press there. Built 2026-12-21 as 40.11's round 2 (T-479, T-473, T-480; journal 0460), in place
  of the first build's 4 pt timeline and 80 pt volume line: one bar at 60 % black, the tile's
  whole width; at its left previous, back, pause, forward and next, each a 24 pt square with a
  14 pt icon; then the band (the played part 25 % white, a 2 pt white head at the played point,
  the elapsed time at its left, the remaining `-MM:SS` at its right, 13 pt, 12 under 480 pt,
  both left out on a band too short for them); then the sound icon (speaker, crossed when
  muted). A press or a drag on the band seeks there (`seek S absolute`, once per pointer
  place); the wheel there is the core's own as anywhere on the tile; the pointer on the band
  draws a line there and a plate above it with its time, `MM:SS`. A click on the sound is the
  row's sound button (T-488, D-406: mutes / unmutes the tile that has the sound, gives the
  sound to another). The pointer on the
  sound raises its slider: a 24 pt column over the sound icon, 60 % black with a rounded top,
  min(130, tile height - 24 - 44) pt high so it stays under the top row's place, none under
  48 pt; the level on top (11 pt, "muted" when muted), a 12 pt track at 90 % black filled white
  from its bottom (mpv's 0 .. 100). It stays while the pointer is on it; a press or a drag on
  it sets the volume (`volume`, once per pointer place), the wheel on it or on the sound icon
  steps 5 (up stops at 100 unless the core is louder already). Under 480 pt wide back and
  forward go to the top row's more list, then previous and next once the band would be under
  80 pt; pause stays. The strip's and the slider's presses and wheel reach no mpv; a press
  there focuses the tile. The row sits 8 pt from the tile's edge, no uosc column to clear, and
  shows none of the strip's buttons. The strip waits, as the row (T-478), for the icon font.
  T-524 (D-435): a wheel turn over the picture, and a key that changes the volume (`9`, `0`, whatever
  input.conf says), raise strip and slider for 2 s, on the tile that heard it, wherever the pointer
  is; at 0 and at the top too. mpv's words stay, its own bar is off (`osd-bar`), so a seek by key
  raises the strip. A volume set over the socket raises nothing. A clip screen's tile has no strip and
  keeps mpv's bar.
  Under `--verbose`: `blik: tile N strip prev at x,y,w,h; ...; band at ...; sound at ...`
  (pixels, once per change), `blik: tile N slider at x,y,w,h` while raised, `blik: tile N seek
  S`, `blik: tile N volume V`, `blik: tile slider hidden`, `blik: tile strip hidden`; a press's
  line (T-471) names `strip N` or `slider N`.
- A view tile's own video plays as a single video does, with the profile's scripts (uosc), its
  buttons in the row at the top; under `single_ui = "blik"` it has 44.4's strip (T-495). A collage's
  cell keeps its core's osc and scripts too.
- Until 0.6.146 uosc's side was: the core's scripts as on a single video, blik's buttons in uosc's
  `controls` line through `script-opts`, each `command:ICON:script-message blik-tile WORD`.
The owner's look (H-183, D-395): uosc's line for now; judged again on B-98's numbers; both
UIs polished meanwhile (T-472 press feedback, T-473 a thick line, T-474 the doubled controls
in uosc mode, T-475 /design rounds); if blik's UI wins, its default comes with the first
polish. B-98 (D-396): blik's controls chosen, equal clicks, less CPU; the default flips with
T-471's fix and the first polish (T-476), uosc's tile mode goes after the owner's look
(T-477). The owner's look at round 2 (H-188 on 0.6.143, 2026-12-22: h184's 13 checks ok,
amber presses yes, the strip the default yes): "blik" is the default from 0.6.144 (T-476);
uosc's mode was kept behind the key until T-477. The owner's look at the default
and at the speaker's rule (H-189 on 0.6.144, 2026-12-22: h185's 6 checks ok, "speaker mutes"
and "mute kept" both yes).

40.11 Round 1 of the tile's own controls (T-475; D-400, D-401). The owner picked on the canvas
(2026-12-19, a private page, private to the owner; its Round 1
page keeps every option, its Round 2 page draws the picks together):
- **Each tile's own strip, one row along its bottom:** previous, back, pause, forward, next,
  then a 24 pt band (uosc's band look, LINE-B at 24) with the elapsed and the remaining time
  inside it, then a sound icon. Fixed 24 pt on every tile size. These six leave the top row.
- **The top-right row keeps** the controller's buttons (place "tile", no protocol change),
  grid, info, big, maximize, close.
- **Volume:** no line at the bottom; a vertical slider rises from the sound icon (VOL-B).
- **Presses:** every button turns orange with a dark icon while held (PRESS-B; PRESS-A, a
  lighter fill with a ring, if it proves too much). info stays orange while its panel is
  open; other toggles wait for days of use.
- **A controller's buttons:** an instant one (rate up / down) shows the controller's answer
  words in a plate under it for 1.5 s; a slow one (a new playlist) shows a ring that fills a
  quarter a second and starts again every 4 s until the answer (one redraw a second), ended
  by a timeout set from the organizer's measured times. The protocol is T-481's DESIGN, after
  the organizer answers blik's handoff of 2026-12-19.
- **Rejected:** a shade behind the controls (EXTRA-1), one plate behind the row (EXTRA-3, it
  merges the controller's icons), a pulsing outline (WAIT-B).
- **Not here:** the window bar stays one bar (`tiles_bar = "top"` already moves it); picture
  tiles get a strip of their own design (T-483); the single view later, behind a switch
  (D-402, T-482).
Round 2 (H-186) draws these together at 320 x 180, 636 x 358 and 1716 x 966, with six points
for the owner (R2-1 .. R2-6: 24 pt strip buttons, one dark bar, the overflow order, the
slider's height, the orange's shade, the timeout's end). Nothing is built before the owner
approves it (D-401).
Approved 2026-12-19 (H-186, D-403): R2-1 .. R2-6 as drawn. The strip's buttons stay 24 pt;
their size is one `style.rs` token, so 28 later is a one-line change. The builds wait on the
organizer's answer to blik's handoff of 2026-12-19 (the owner: "before building more things,
let's finalize handoff to [the media library organizer] and wait for its reply"). The answer
came the same day (40.12); the waits are lifted.
Built 2026-12-21 (0.6.142): the strip and the slider (40.10's "blik" bullet, journal 0460);
the presses (T-472, journal 0461): every tile button, the row's and the strip's, is one painted
button (`buttons::glyph_button`): held, amber #f0b44c with the #141416 icon, a point smaller
each side; lit, amber at rest (info while its panel shows: a bare tile's the window's panel on
the focused tile, a view tile's its view's); greyed, grey whatever its lit state; at rest the
row's on its plate, the strip's bare on its bar. The tooltip and the screen reader's label stay;
the bar's own buttons keep egui's look. Under `--verbose` the row's line adds `blik: tile N lit
info,ctl:ID,...` for what it draws lit.

40.12 The controller's answers (T-481, D-404). The media library organizer's reply of 2026-12-19
takes blik's sketch with the owner's three picks ("Warning look", "[the media library
organizer], per button", "Box for clicks"). Its buttons by kind: slow (a new tile with this
actor, a random actor, every tile's search again), toggle (info panel, watch later),
instant with a plate (marker, rate up / down, O +1, save the set), plain (the file's and the
actors' pages in the browser).
- **Slow:** `["blik", "button_add", ID, PLACE, ICON, LABEL, MESSAGE, FLAG ...]`, the flags after
  MESSAGE in any order, each at most once: `keep` (40.5), `slow` or `slow=N` (N whole seconds,
  1 .. 120; a bare `slow` waits 15 s, the organizer's own note's length today). A click on a
  slow button sends its message and starts the ring (40.11: a quarter a second, again every
  4 s) until its answer or its wait runs out, then the "no answer" plate for 3 s (R2-6). A
  click while its ring runs sends nothing: one wait per button and tile.
- **The answer:** `["blik", "button_done", ID, TEXT]` or `[..., TEXT, "fail"]`, a command on the
  socket the click's message went to: a tile's socket for a tile button (the tile's own or one
  of the window's tile buttons, as `button_state`), the window's for a bar button. It ends a
  running ring and shows TEXT in a plate under the button, 1.5 s; with `fail` in the warning
  look, 3 s. A tile, and the bar, shows one plate at a time: a new one takes the older away
  (0.6.152), another button's ring stays. An
  instant button gets it the same way (no ring before). One that comes after the wait ran out
  replaces the "no answer" plate (the work did finish). TEXT is 1 .. 60 characters on one line,
  refused past with its reason (D-390); an ID no `button_add` made is refused. A plain button
  gets no answer and shows none.
- **Lit:** `["blik", "button_state", ID, "lit" | "unlit"]` beside `on | off` (40.5, D-382), on
  the same socket rule, independent of it: a lit button draws in PRESS-B's amber with a dark
  icon until unlit; it holds through file changes as on / off does (the controller sends the
  state at each file change anyway); a greyed button draws grey whatever its lit state, and lit
  again when it is on.
- **A click against a key** is the controller's to tell (a last word only the button's MESSAGE
  carries); blik asks nothing of it.
- **Feature word:** `button-answer` names all of it (`slow`, `slow=N`, `button_done`, `fail`,
  `lit`): one row ships it (T-481). An older blik refuses each word with its reason.
- **`--verbose`:** `blik: tile N ring ID start|done|timeout`, `blik: tile N ring ID still
  waits` (a click while it rings), `blik: tile N plate ID TEXT [fail]` ("no answer fail" at a
  timeout), `blik: tile N lit info,ctl:ID,...` with the row's line (what it draws lit); the
  bar's as `blik: tiles bar ...`, its lit list `blik: tiles bar lit ctl:ID,...` (`none`) at each
  change.
Built 2026-12-21 (0.6.142, journal 0461). The ring: a 1.5 pt circle 2 pt outside the button at
25 % white, the amber arc from the top clockwise, a quarter more each second, one repaint a
second. The plate: 92 % black, 12 pt text (`fail`: the note amber), under the button inside its
tile; on the bar toward the tiles. Rings and plates show while their row shows; a running ring
holds no row. A bar button lit draws in the bar's own lit look, as its layouts' buttons. Every
refusal of `button_state` and `button_done` replies `invalid parameter: <reason>` (D-390's form,
`button_state`'s plain word before); `off | on` on the window's socket is refused (the bar greys
nothing), `lit | unlit` there takes a bar button.
Against: one word for three commands keeps a controller from using `lit` before the ring and
plate ship; a controller that never answers leaves a ring until the wait ends, and its button
dead for that long; the 60-character cap cuts the organizer's longer notes (it cuts, as it does
labels at 40).

## 41. One progress bar for videos and pictures (T-370; D-369) - ruled 2026-11-25, option A
41.1 Why. The owner, 2026-11-24: "the progrssbar is different in video and pictures, let's unify
it. video has few white pixels on whole line, pictures have progressbar that continiously grow
to 100%". Read at the code (2026-11-25):
- **A picture (blik, D-138, D-191):** `App::draw_progress` (crates/blik/src/collage.rs) fills a
  2 px line along the bottom edge from the left, `[view] slideshow_progress_px = 2`, in the theme's
  accent (`slideshow_progress_color` unset); only while a slideshow runs; `slideshow_progress =
  "windowed"` by default. No track: the unfilled part is the picture.
- **A video (uosc 5.13.0, its defaults in src/uosc/main.lua):** `progress=windowed`,
  `progress_size=2`, `timeline_style=line`, `progress_line_width=20`: a 2 px black track at 90 %
  across the whole width, and a 20 px white segment riding along it at the position; nothing is
  filled. On hover the track grows into the 40 px timeline (`timeline_size=40`), still the line
  style. blik's cores set `script-opts` before the config (crates/blik/src/video.rs, D-254), and
  a script-opts key wins over uosc.conf. A core with mpv's OSC and no uosc shows no bar at rest.

41.2 Options (each with its case against; the canvas draws each on a picture and a video tile,
a private page, private to the owner).
- **A. A fill on both, in uosc's colours (recommended).** Videos: blik's cores get
  `uosc-timeline_style=bar` in the `script-opts` blik already sets, so uosc fills from the left;
  not when the user's own uosc.conf or an mpv.conf `script-opts` names `timeline_style` (theirs
  wins). Pictures: blik's bar draws uosc's look, a white fill over a 90 % black track across the
  whole width, 2 px; `slideshow_progress_color` still recolours the fill. Against: uosc's hover
  timeline becomes a bar too; the accent leaves the picture bar; blik reads one more file of the
  user's (uosc.conf) to stay out of their way.
- **B. uosc's line on both.** The picture bar becomes a 20 px white segment at the position over
  the same track; videos unchanged. Against: a picture's time left reads from a segment's place,
  not from a fill; it departs from the bar the media library organizer asked for (D-138).
- **C. blik's own bar on both.** blik turns uosc's resting line off on its cores
  (`uosc-progress=never`) and draws its 2 px accent fill on videos too, from `time-pos` /
  `duration`. Against: blik's video departs from mpv's look (D-180's parity); the bar must hide
  while uosc's hover timeline is up, which blik cannot see; a core with mpv's OSC gets a bar mpv
  never draws.
- **D. A fill on both in blik's accent.** As A, and blik tells uosc `color=foreground=<accent>`.
  Against: uosc's foreground also colours its buttons, sliders and menu selection, so all of uosc
  turns blue.
- **E. As now.** Against: the owner asked for one bar.

41.3 Ruled (D-369, the owner 2026-11-25: "T-370 a"): option A; the build row T-370: a picture's bar
and a video's (uosc's) look the same at rest (one height, a fill from the left, white over a dark
track) in a picture tile, a video tile, the single view and a slideshow of both; checked by
pixels at the bottom edge on the headless rig; a user's uosc.conf `timeline_style=line` kept.

- **the Rust GUI study's second batch of bar tips (2026-11-26, base 601fd81, T-382):** for the next look at the
  bar, as picked on the T-382 page, which the owner rules (H-175).
  - ModernZ ships one bar for pictures and videos, with the slots both layouts share kept in place (modernz#1).
    That goes with T-369's question, blik's own buttons against uosc's.
  - tsukimi#1: the hide waits while a popover or a dialog is open or the pointer is on a control; a 3 px
    motion threshold.
  - loupe#1: motion events that did not move the pointer are ignored.
  - kadr#2: a hit area larger than the drawn bar.
  - viewskater#1, later: a folder slider whose hover shows that picture.
  - uosc already does uosc#1 / #2 / #3 / #5, tsukimi#2 and video-trimmer#2 on blik's videos.

## 42. The shown file read from main() (T-386; D-370) - 2026-11-25
42.1 Why. On the NAS (sshfs) blik's open waits for the shown file's whole read, 46-49 ms of a
7.5 MB photo against 1.7 ms locally, and that read starts only 23-24 ms after `main()`, after the
config, the folder scan and the window (B-89, journal 0413). The file's path is known from the
command line at once.

42.2 How. Right after the arguments, `blik_core::source::preread(path)` starts a thread that
reads the file (`std::fs::read`, as the decode would) into a one-slot store. The first
`Source::read_bytes` of a `Source::File` empties the slot: when its path names the same file by
a lexical compare (both made absolute, `.` parts dropped, no stat on the mount), it takes the
bytes, waiting for the thread if it still reads; otherwise it drops them and reads its own file.
After that first read the slot stays empty, so later reads pay one uncontended lock.

42.3 When. Only a plain viewer start on one path whose name `scan::is_image` lists: no comic
book, video, URL, folder or image set file; not `--grid`, `--tiles`, `--tile-into`,
`--compare-pairs`, a selftest, `init` or a subcommand (those return or exit before it, or open
something else first).

42.4 Seen. blik's `--verbose` first-paint line names it: `preread=taken` (the decode took the
early bytes), `unused` (another file's read dropped them), `off` (not started). `read_ms` then is
the wait left at the decode for the early read. Done when (T-386, its benchmark row): on the NAS copy of
B-89's first photo, `read_ms` and the first paint each fall by 15 ms or more (median, 10 rounds,
interleaved) against 0.6.126; the local first paint within 3 ms of 0.6.126; every launch
`preread=taken`.

42.5 Limits. The read still runs whole before the decode starts: the overlap hides at most the
time blik spends before its first decode (about 23 ms here). A decoder that streams the file
would hide more; mapping the file instead is refused (SIGBUS when the file changes on the
mount, T-202).

## 43. The event log (T-394, T-399, T-400; D-380, D-381) - DESIGNED 2026-11-26
43.1 Why. The owner's daily use, mostly through the media library organizer's tiles, is blik's
real test. Without `--verbose` blik prints warnings and panics only; with it, a line a frame. The
owner, 2026-11-26: "Let's gather logs from my daily usage and keep reading them a.s.a.p."; the
pattern is the organizer's H-4: the owner names a time ("slow at 14:32"), the session reads the
lines around it.

43.2 What blik writes (T-399). `state_dir()/events.log` (`~/.local/state/blik/events.log`), one
line per event, built from numbers and fixed words only: no path, file name, URL, title or hash
ever reaches a line.
- The shape: `2026-11-26T14:32:05 pid=1234 EVENT key=value ...`, local time to the second; the
  pid tells apart the several bliks the media library organizer runs at once.
- The events:
  - `start`: ms from `main()` to the window's first frame, and the version (built: journal 0420);
  - `shown`: a picture after a key, ms from the start of the frame that took the key to the
    screen, its format word, its megapixels, and whether the read-ahead had it (`ahead=1`); the
    process's first picture carries `first=1` and counts from `main()`;
  - `video`: a video file's first drawn frame, ms from libmpv's `START_FILE`, a codec word, a
    height class (480 / 720 / 1080 / 1440 / 2160 / 4320) and `kind` (viewer, tile, cell);
    `video_end`: the core's close, with its dropped frames;
  - `stall`: a window-thread pass over 100 ms, its ms and the screen word (view, grid, tiles,
    collage, compare, strip);
  - `minute`: RSS MB, CPU % of one core over the minute, paints;
  - `quit`: ms from q to the end of `on_exit`;
  - `panic`: blik's own source location (file:line in blik's tree), never the message.
- Each line is one write on a file opened with O_APPEND and is under 512 bytes, so lines of
  several bliks never interleave. At 1 MB the file moves to `events.log.1` (one old file kept,
  2 MB at most).
- A write that fails says so once on stderr and stops the log for that run; blik itself goes on.

43.3 When (D-380). `[log] events`: default `true` in a development version (blik's version
major is 0, every build before the public release) and `false` from 1.0, where only an explicit
`events = true` turns it on. `events = false` turns it off in a development version too.

43.4 Who reads it (T-400, D-381). `scripts/events-digest.py`:
- a per-day summary (starts, `shown` ms medians and p95 by format, stalls by screen and the
  worst, RSS peak, CPU, panics by location, the count of the media library organizer's crash
  logs by time);
- `--at HH:MM`, the lines within 2 minutes of that time.
Every printed token passes a guard shaped as tile-log-digest.py's: a number, a time, or a word
of the digest's own vocabulary; one other token and nothing is printed (exit 2). `--selftest`
plants a path, a name and a URL and checks none reaches the output. The session runs it on the
owner's log itself. The owner's own check: `grep -c / ~/.local/state/blik/events.log` prints 0.

43.5 Not taken. mpv's `--dump-stats` (raw samples truncated each run, for debugging only); the
profilers sysprof, heaptrack and Perfetto (a run a developer starts, not daily use); any report
over the network (never).

43.6 Against. The log holds when blik was used and which kinds of files (JPEG, 4K HEVC), never
which files. A user of a development build writes it by default; the owner ruled that for
development versions only.

## 44. Pictures' strip, the folder's end, the loupe, the single video (H-190; D-412 .. D-415) - DESIGNED 2026-12-22
Closest tools, all known here: mpv's uosc (the strip's family, DESIGN 40.10), viewskater (a folder
slider, viewskater#1), oculante (a pixel readout, oculante#5), delfin (a next card, delfin#4); drawn as
canvas round 3 (journal 0468). Searches: none new.

44.1 The strip on pictures (D-412). `video_tiles/timeline.rs`'s layout with a picture's parts.
- **Where:** a view tile that shows a picture (24 pt, the tiles' height) and the single view's picture
  (32 pt). Not in compare, the collage, a spread or a strip fitted to its width, which have their own
  bottom line or scroll, and not with fewer than two pictures.
- **When:** in a tile with its button row (the pointer moved over the tile in the last 2 s, or rests on
  the strip); in the single view while the pointer moved in the last 2 s within the window's bottom
  quarter, 96 pt at least, or rests on the strip. A press on the strip is no click on the picture.
- **Parts, left to right:** previous, an empty place, pause (the slideshow: `s`'s command), an empty
  place, next; the band with "118 / 340" at its left and the file's name at its right, the name cut in its
  middle; the slideshow's seconds ("4 s"), whose wheel is `slideshow_step` (`[` and `]`) and whose click
  starts or stops the slideshow.
- **The band** is filled up to the shown picture's place. A press or a drag goes to the place under the
  pointer, once per picture; the hover plate has the thumbnail (at most 192 x 128 pt) over "211 / 340 NAME".
  A thumbnail not there yet: the plate comes at once with its words and the picture when it is read
  (`Thumbnailer`, the place asked for in front of the grid's list).
- **The slideshow's line** (D-369) runs along the strip's top edge while the strip shows.
- **Narrow:** under `TILE_NARROW` the empty places go, then previous and next, as on a video.
- **Config:** `[view] picture_strip = true`, `strip_neighbour_preview = false`.

44.2 The end of a folder (D-413). The card is a plate (`style::plate`) at the bottom's middle, above the
strip: "Last of 340. Press right again for rocks, 214 pictures. g: the first one" with the key that was
pressed ("Click again" for the mouse). It goes on to that folder's first picture, back to the last one.
The next folder is the next one in the tree's order beside this folder that holds a file blik lists;
hidden ones only while the tree shows them; it never climbs to another parent and looks into no mount
(their number is said). It is looked for on a thread, and until it is known the card says
"Looking for the folder after this one ...". None: "No folder with files after this one". A press within
0.3 s of the one before is still the riffle and goes nowhere; Esc takes the card away and quits nothing.
A filter's list, a book and files named on the command line have no next folder: the card says where the
list ends (`first` goes round there too). No card in a slideshow, compare, the collage or a list a
controller owns, and none at a video's own end.

44.3 The loupe (D-414). 16 x 16 screen pixels a picture pixel, 11 x 11 of them, the middle one framed; under
it "x 2121 y 931", "79 87 76" and "#4f574c". The values are the decoded picture's (8 bit, before the
screen's colour conversion); past the picture's edge the squares are the canvas. Nothing is read or drawn
while it is off or the pointer is off the picture.

44.4 The single video (D-415). A core of its own role (`Role::Strip`: no osc, no scripts, no `osd-bar`) and
44.1's strip at 32 pt with the video's parts: chapter marks on the band, "1x", the audio, the subtitles, the
list, more, the sound with its slider, fullscreen. The rows' order: T-495, T-496, T-497, T-498.
Built with T-495 (0493): previous, back, pause, forward, next, the band, the sound, fullscreen. Back and forward
are the Left and Right keys, with their rules at the video's two ends. It shows as a picture's does, near the
window's bottom, and for 2 s after a key that seeks or, with its slider up, a wheel turn or a key that
changes the volume (T-524, D-435). A press that starts on it, its release, and the wheel over
the sound reach no mpv; the wheel over the band is mpv's. Too narrow, its buttons leave for more's list;
pause stays. In a view tile it is 24 pt high, without fullscreen, and
the tile's row leaves its buttons out. `--verbose`: `blik: video strip at x,y,w,h; prev at ...; band at ...;
marks N`, `... plate 00:30  NAME`, `... slider at ...`, `... seek S`, `... volume V`, `... runs NAME`,
`... hidden`.
The lists (T-496, 0494; `strip_lists.rs`): audio, subtitles, the files and more, over their buttons, inside
the video, at most 320 pt wide, 28 pt a line, what plays now amber. Audio and subtitles: off, the tracks (the
language and the title; the codec at the right), "load a file ...". The files (blik's list) and the chapters
(in more) filter as you type and take every letter; under the others only Up, Down, Page Up, Page Down, Enter
and Esc are the list's. A press outside closes it and reaches no mpv. More has first the buttons a narrow
strip dropped: back, forward, the speed, the files, audio, subtitles, previous, next, fullscreen, the sound, in
this order of leaving. `--verbose`: `blik: video strip list NAME at x,y,w,h; line K at ...; lines N; on K`,
`... sets sid 2`, `... list closed` (a file's name is never in a line).
The rest (T-497, 0495): "1x" is the speed, the wheel over it a tenth, a click 1x. More's lines after the
dropped buttons: chapters, video track, edition (greyed with nothing to choose), audio device, loop this file
(mpv's `loop-file`), loop the list and shuffle what comes next (blik's, for the session: what follows a
video's end, whatever `at_end` says; `<` and `>` keep the list's order). The right-click menu: 45.2.
The frame under the pointer (T-498, 0496, B-102): the plate over the band has the keyframe before the place,
192 pt wide in the video's shape, over the time and the chapter. `PlaceFrames`: one worker thread and one
software core per shown video, made at the first place asked for; the newest place wins, the frame before
stays until the next is there; "no frame" after 5 s without one. An area too low for it has the words alone.
`--verbose`: `blik: video strip plate 00:30  NAME, frame at x,y,w,h`, `... frame before P % in N ms, WxH`.

## 45. The screens of canvas round 5 (H-192; D-425 .. D-429) - DESIGNED 2026-12-22
Drawn on the private canvas, page "Round 5: the rest"; every point was picked by the owner on 2026-12-22.
All of it goes into 0.6.148.

45.1 The `i` panel (D-425, T-506). The name and the place ("1 of 10 in Pictures / 2024") on top, then two
groups: taken, camera, the exposure on one line, lens; size, shown at, colour, quality. The names of the
fields stand dim at the left, the values at the right. The file's own date shows only when the picture has no
taken one. Below: the histogram, the colours, the loupe. `[info] shows` = `full` (default), `short` or `both`
(short, full, off). `fields` and `full_fields` keep saying which fields there are. The grid has the same panel,
and so has a video and a tile. Built, journal 0502 (`info_panel.rs`); one row more than drawn: `light`, the
assess plugin's brightness, which the drawing left out.

45.2 The right-click menu (D-426, T-507). Next, Previous / Mark, Move to, Copy to / Edit, Copy the picture,
Open with / Information, Move to the trash in its own colour. On a picture where a right click does not step
(`[mouse] click_navigates = false`), else on ctrl + right click; in the grid on ctrl + right click, since a
right click marks there; on a single video under blik's strip on a right click. The folder tree's menu has the same
look and its nine target rows are lines of the menu itself: "1  now _keep". No submenu there (the owner: "there is
enough space for 9 targets, no submenus for this"). Built, journal 0503 (`context_menu.rs`; the rows in blik-core's
`chrome::context_items`), with four things the drawing left open: in the grid Open stands for Next and Previous; a video
has Video tools... for the picture's edits; Move to lists only the slots that have a folder, then "Choose a folder...";
with marked pictures the rows say whose they are ("Move the 3 marked to"). ctrl + right click opens it everywhere, also
where a plain right click does. It closes when another picture comes up under it. Not in the collage and not on tiles.

45.3 The first-start question (D-426, T-507). In line, four little pictures that differ: nothing, a menu bar,
icons, both. Built, journal 0503; the button says which one it keeps ("Use minimal").

45.4 Crop (D-427, T-508). The key waits for the full picture and starts by itself; Esc ends the wait. The line:
"crop 2208 x 1240  16:9  at 1104, 96", then the keys. Thirds inside the frame, `[edit] crop_thirds`. Built, journal 0504
(`crop.rs`); the small label on the frame went.

45.5 Convert, rename, recent folders (D-427, T-509) on one list. Convert: a line per format with a phrase,
a click or its letter picks it, and the folder it writes to. Rename: the old name over the new one, the added
part lit, "Enter renames 40 pictures". Recent: the name first, the path dim, `1` to `9` opens, "not there now".
Built, journal 0505 (`list_box.rs`); "Open with..." is drawn by the same list.

45.6 The Open dialog (D-427, T-510). The recent folders at the side, a preview at the right from the grid's
thumbnails. The preview comes when it is there; the list never waits for it.
Built, journal 0506 (`dialog_preview.rs`); in a window at least 900 points wide. Every side row has the icon of its
kind (home, pictures, disk, folder) and stays on one line; a longer name is cut in its middle (T-521, journal 0511).

45.7 Compare and collage (D-428, T-511). The strips take the panel's colour; the active side has a 2 px accent
line, the larger value a plus and full ink; the line names x, b, z and ?. The collage stays, its font follows.
Built, journal 0507; every line of words over a picture has the one font now (it was monospace).

45.8 The strip's height (D-429, T-505). `[view] strip_height` = 32 (24 to 64), for the window's strip on pictures
and videos. Its buttons are as wide as it is high, an icon takes 9/16 of it, a list's line 7/8
(never under 28), its words a point more for every 4 over 32 (21 at 64). A tile stays 24. Built, journal 0501.

## 46. The grid and the tree (H-192; D-420 .. D-424) - DESIGNED 2026-12-22
Drawn on the private canvas, page "Round 4: grid and tree". All of it goes into 0.6.149.

46.1 The tree's start (D-420, T-515). `[tree] start`:
- `places` (default): the place that holds the open folder (Pictures, home, or its disk) is open; every other
  place is one row below, the Open dialog's list; "Computer" opens /. Home goes to the place's first row.
- `root`: the whole tree from /, as before 0.6.149.
- `folder`: only the folders beside the open one, no indent; the path above them goes up.

Rows in all three: 24 px high (20 before), arrows as icons, no zeros, a disk's mark on another disk, the open folder's
name and count in the header. A target's number stands on its folder in the marks' colour, and the
header's targets line goes. `[tree] count_below` (off) lets a closed folder count what lies below it, never into a mount.
Built, journal 0516: `places.rs` (the list, the Open dialog's too), `tree.rs` (what is open is kept by place and path: one
folder can have two rows), `tree_rows.rs` (the drawing). A folder opened from its row moves no row; `folder` has the set
targets as rows at the bottom. A count is what opening the folder lists.

46.2 The cells (D-421, T-512, T-513). `[grid] shape`:
- `folder` (default): every cell has the folder's shape, the geometric mean of the first 50 pictures' height over
  width. A folder of 4:3 landscapes gets 4:3 cells and about 30 % more pictures; one with as many portraits gets
  square cells by itself. A picture of another shape is fitted, never cut. The shape is decided once per
  folder and the cell under the cursor keeps its place when it comes.
- `rows`: rows filled to the edge, each row its own height, nothing cut. A picture whose size is not read yet
  counts as the folder's shape; what is on screen never moves when it is read.

The arithmetic is `blik_core::grid_layout`, tested without a window; drawing, clicks, up / down and the zoom's
anchor all ask it. `folder` built, journal 0513: the headers of the first 50 (`sizes.rs`, `grid_shape.rs`), the first
thumbnails where no header tells; no cell is painted in the first 100 ms of the reading. `rows` built, journal 0514:
every size is read, the nearest to the cursor first; rows on screen keep their shape until they are scrolled away.
Drawing 10,000 pictures costs 0.67 ms a frame with an arrow held (`rows` 1.18; 0.6.147 0.88), journal 0520.

46.3 Names, the line, the toolbar (D-422, T-514). Names are off; `shift+n` shows them, `[grid] names = true` starts with
them. `[grid] name_format` = `{name}` with `{ext} {size} {dims} {date} {time} {rating} {label}`; one line, cut at its
end. Below the grid a 24 px line: "7 of 118  NAME  2 marked, 13 MB", the order at the right (the filter has its bar, 46.4);
`[grid] line = false` turns it off, and `minimal` keeps its plate and shows the line only while something is marked.
The toolbar has a set of its own in the grid (size, order, filter, marks), since zoom, fit and rotate act
on a picture nobody sees there. Built, journal 0515: `cell_name.rs` (the format), `grid_names.rs`, `grid_line.rs`,
`TOOLBAR_GRID`; `palette::turns_the_view` refuses the view's commands in the grid. `{name}` is the whole file name.

46.4 The filter (D-423, T-516, T-462). ctrl+f opens a 40 px bar over the grid or the picture: five stars, five colour
dots, picture, video, marked, the typed line, "40 of 118", x. It stays while a filter is on. An icon writes its word
and a typed word lights its icon: one filter. The words (`blik_core::query`), the media library organizer's where it
has them:

| Word | Finds |
|---|---|
| `coast`, `"two words"` | the text in the file's name |
| `path:2024` | the text in the whole path |
| `rating:>=3`, `rating:2..4` | stars, 0 to 5 |
| `label:red\|blue` | the XMP label |
| `format:png` | the file type |
| `kind:raw` | picture, video, raw, gif, screenshot, book |
| `date:2026-10`, `date:2024..2026` | the day it was taken |
| `size:>5mb`, `res:>=1080`, `orient:portrait` | size on disk, the smaller side, the shape |
| `subs:en`, `audio:japanese` | a video's languages (D-443): a code or English name, `any`, `none`, `und`, `unread` |
| `marked:yes` | the marks |
| `-WORD`, `a\|b` | not; one of them |

Words stand beside each other as "and". One that cannot be read filters nothing and says why. `has:label`, `no:rating`: it
has any, it has none. Built as `query.rs`, journal 0517: what a file does not tell yet is "not known", and it is shown.

The bar is built as `filter_bar.rs` (what it shows) and `list_filter.rs` (what the list does), journal 0518, D-432. Enter
keeps, Esc puts back, ctrl+f in the line or x ends it. A click on an icon leaves the keyboard in the line (D-434). While a
word is on its way to one of the filter's (`ra`, `label:gr`) the list stays as it is. The picture a filter hides comes
back when the filter goes, if its stand-in is still the one shown. Marks count at once: a picture unmarked under
`marked:yes` leaves. The line below the grid no longer repeats the filter.

The languages (T-528, D-443, journal 0538): `tracks.rs` in the core reads them, `query.rs` asks. Each folder is listed once a
reading for the subtitle files. A picture has no languages: `subs:en` hides it, `-subs:en` shows it. Without `ffprobe` one
alert says so, and every video counts as `unread`.

46.5 Bursts (D-424, T-463). A burst is a run of at least 3 neighbours in the list, each at most `[grid] burst_gap_s`
(1) seconds after the one before, in the name order and the time order. By EXIF's DateTimeOriginal; a picture without
EXIF goes by its file's modification time, and such a burst is a guess: its line is dashed, its plate says "by file time",
and a run of more than 50, or of files written less than 0.1 s apart on average, is a copy and none (times in whole
seconds, a card's, tell nothing about that). Never by ctime, which a rename or a move sets.
`[grid] bursts` = `line` (default: a 3 px amber line joins an open burst's pictures, a plate has their number),
`folded` (one cell with the number), `off`. `alt+g` folds or opens all, a click on the plate one, Enter opens a
folded one. A key acts on the shown picture only; `ctrl+g` swaps the marks inside the burst: mark the two to keep,
ctrl+g, and `1` moves the others away.

Built as `burst.rs` in the core (the rule) and `bursts.rs` (the times, what is folded, the drawing), journal 0519, D-433.
What was measured first: 10,000 taken times take 1.6 to 2.2 s from a cold local disk, 1,000 take 0.9 to 2.2 s over sshfs.
So only what is on screen is read, and on from there while a burst goes on; all of them when alt+g or `folded` asks,
with a line that counts after 0.3 s, and the bursts fold at once when the last one is in. A RAW and its JPEG are one
picture of the three. A list with nothing in it but one run of file times is an unpacked folder and none. A folded cell
shows the cursor's picture if it is one of its own, else the first; marking a range or inverting the marks passes the
hidden ones by, and the plate counts the marked: "12, 10 marked".

## 47. blik on Windows (T-541, T-543 to T-546, T-556; D-449, D-451, D-456) - DESIGNED 2026-12-23
**What it is.** A version to try, said so wherever it is offered; the supported system stays Linux (D-449). It shows
every kind of picture the Arch package shows, plays videos, has the grid, the folder tree, sorting into numbered folders
and its undo. Closest tools: qView and ImageGlass run there; none of them sorts by keys.

**What it leaves out:** the control socket (only the media library organizer uses it, a Linux program), colours past
sRGB and HDR on the screen (both go through Wayland). blik says so where one of them is asked for.

**One source.** What the two systems do differently is in `crates/blik-core/src/os.rs`, and nowhere else unless a
whole file is another one there: `watch/windows.rs`, `recycled.rs`, or has no meaning there: `signals_none.rs`,
`wide_colour_none.rs`. Linux runs the code it ran before.
What Windows cannot answer is "not known", never a zero: S18's patch told every file's number as 0, by which
any two files are the same one.

**Where things are:**
| what | folder |
|---|---|
| settings (`config.toml`) | `%APPDATA%\blik` |
| undo log, recent files, sessions, event log | `%LOCALAPPDATA%\blik\state` |
| thumbnails | `%LOCALAPPDATA%\blik\thumbnails` (Windows has no cache that programs share) |

`BLIK_CONFIG_HOME`, `BLIK_STATE_HOME` and the `XDG_*` variables win there as they do on Linux.

**The drawing** is OpenGL, `[perf] renderer = "glow"`, as on Linux, because libmpv draws videos through it (D-456).
S18's white window had one cause: the PC had no screen at all, not even a virtual one. Before the window opens blik asks
the driver for its version in a window nobody sees. Windows' own OpenGL, what a PC without a graphics driver has, is
1.1; under 3 blik takes DirectX 12 (`"dx12"`, refused on Linux) and a video says "videos need OpenGL 3, and this PC's
graphics driver has none". On the test PC Vulkan died in Intel's driver before the first frame. `--no-gpu` takes the
processor's own DirectX 12 device.

**Videos** are libmpv's, as on Linux: decoded by the graphics card through Direct3D 11 and copied back
(`d3d11va-copy`), sound by WASAPI. mpv's own settings go into `%APPDATA%\blik\mpv`.

**The `lib` folder** beside blik.exe holds what is opened only when it is needed: `libmpv-2.dll`, `libarchive-13.dll`,
`blik_jxl.dll`. blik.exe starts without it and shows the other pictures; a video, a book or a JPEG XL then says "...
the lib folder beside blik.exe: libmpv-2.dll is missing". Each is opened by its whole path, never by its name, or Windows
would also take one lying beside the pictures. HEIC, AVIF, WebP and the lossless turns are inside blik.exe.

**Where the libraries come from.** `scripts/windows-libs.tsv` names 24 sources with version, checksum and licence;
`scripts/windows-libs.sh` compiles them in blik's container, once (about 8 minutes), then keeps them in
`~/.cache/blik/windows-libs`. The two DLLs need nothing but Windows' own. The licence texts are collected on the way.

**A folder that is followed** (T-544): `ReadDirectoryChangesW` on the open folder. Windows says "added" when a copy
begins and never that it ended, so a new file joins the list once nobody has it open for writing any more; it is looked
at again every 250 ms until then. The rest (batches, renames, the shown picture stays) is Linux' code. If the open folder
itself is renamed, Windows says nothing.

**A new window** is kept out of sight for its first 4 frames (T-556, the desktop's cloak attribute): with `--no-gpu` it
was white for about 60 ms. With OpenGL and DirectX 12 there was no white to see on the test PC, with or without it.

**Keys.** egui makes a "cut" of Shift+Delete on Windows and sends no key; blik gives the keymap its Shift+Delete back
while Shift is held. A tap so short that Shift is up before the frame deletes nothing.

**No terminal window.** blik.exe is a window program. Started from a terminal it writes there, but the terminal does
not wait for it, as with every such program. Started by a double click it has no terminal: a config it refuses has its
own window already (D-340); any other start that cannot go on (no graphics device, no picture in what was opened, a
book without the `lib` folder) says so in a small window.

**Files.** A move is a hard link and an unlink, as on Linux, so nothing is ever replaced; to another drive it is a
copy that must not exist yet, then the delete. Delete goes to the Recycle Bin and `u` takes it out again (T-546): blik
notes which entry the file became, by the notes the bin keeps beside each file (`$I...`), so nothing is listed. The same
way an edit of a file keeps its original, as on Linux.

**The tree** has each drive as a root, by the system's table; no drive is looked at before it is opened. A folder's
hidden attribute counts as a dot in front of its name does.

**The build** is `just windows-build`: a container on this PC, `x86_64-pc-windows-gnu`, the folder
`target/windows/blik`. `just windows-test` uses it on the Windows PC (T-547; by mouse too since T-616, sec 60): files on its
disk, the window's title, blik's own lines, the frames of two clips counted, the middle of a new window looked at 60 times a
second.

**How people get it** (T-548, D-452): `just windows-zip` makes
`blik-VERSION-windows-x86_64.zip`, one folder to unpack and start: blik.exe, `lib`,
MANUAL.md, a README.txt, and every licence (blik, the 24 libraries with the addresses of
their sources, each crate, the fonts, gcc and MinGW-w64). The same commit gives the same
`blik.exe`, byte for byte, on any PC; the libraries differ from build to build, since some
of them write down when they were made. On a release tag GitHub runs the same script
(`.github/workflows/release.yml`, D-459) and puts the zip with its checksum into a draft release,
which is out only when the owner publishes it. The README says how to build it at home: with
Rust and Microsoft's compiler on Windows (what needs no other library), or the same zip on
Linux with podman. `just windows-test` tests the unpacked zip.

**Done when** (T-541): on the Windows PC a folder opens, next and previous, the grid, a move to a numbered folder and
its undo work, and a setting is still there after a restart, each with a screenshot or the files on its disk; Linux'
tests and lints pass.

## 48. A list that says how its pictures are shown (T-553; D-453) - DESIGNED 2026-12-23
The media library organizer keeps a turn for a picture without touching its file. Its lists carry that turn, in
`loadlist` on a socket and in `blik --playlist=FILE`:

```
#BLIK-VIEW turn=90 mirror=1
/pictures/a.jpg
/pictures/b.jpg
```

**The line.** `turn` is 0, 90, 180 or 270, clockwise; `mirror` is 0 or 1 and is done first; both come after the file's
own EXIF turn. It is for the next path or URL only, here `a.jpg`. A word or a number blik does not know refuses the
list with the line's number, and the list that is open stays. Before a video it does nothing.

**Where it shows.** Alone, in the grid, a collage, a compare, the filmstrip and the loupe, for all of them take the
decoded picture. A tile of `--tile-view` is a whole blik and does the same. A plain tile is libmpv's and does not
turn: blik says so on the tiles window and shows the picture as its file is. The short panel's `rotation` field reads
"turned 90 degrees, mirrored by the list".

**Keys.** `r` goes on from there. alt+r, alt+h, alt+v, a crop and the same for a marked set write what is seen: EXIF,
the list's turn, the view's, then the key's, in one lossless step; after it the item is shown as its file is. `u`
brings back the file and the list's turn, `U` does both again. A copy in another size or format is made of the file as
it is, as it always was with `r`.

**Feature word:** `list-view` in `blik --version`.

**Done when** (T-553): one list with all eight positions is right in each place, by the colours of the four corners on
the screen, in the ipc suite.

## 49. A menu a controller opens on a tile (T-552; D-454) - DESIGNED 2026-12-23
The media library organizer's user presses a tile's button or a key, picks a tag, and a new tile plays its files. The
organizer knows the tags; blik has the screen and the keyboard.

`["blik", "menu_open", ID, TITLE, FILE]` on a tile's own socket. FILE is read before the reply, so it may go right after:

```
<TAB>On this file
7<TAB>Harbour<TAB>12
9<TAB>Red car<TAB>340
```

**The file.** UTF-8, one `KEY<TAB>TEXT<TAB>NOTE` a line, 5,000 lines at most. KEY is 1 to 64 ASCII characters, TEXT 1 to
200, NOTE up to 20 and grey at the right. An empty KEY makes a heading; it shows while one of its entries does.

**The box.** The list of "Open with..." (`list_box`), a search line over it, the title above, and below it how many
entries show. It hangs under the button ID of that tile, whose row stays; under the more button while ID waits in the
list; in the tile's middle when ID is no button. It never leaves the tile: a low tile loses the last line, then the
title. It is as high as the whole list wants, so it stands still while the search shortens it.

**The keys.** All of them are the menu's, and the video plays on. Typed words filter: each must be in TEXT, in any
place, case ignored, the file's order kept. The first entry is marked at the start and after each letter. Up, Down,
PageUp, PageDown move the mark, Enter or a click picks, Esc or a click beside the box ends it.

**The answer.** For each command that got `success` exactly one `client-message` event on the same socket, `[NAME,
"menu", ID, KEY]`. NAME is the ID up to its first dash. KEY is empty when nothing was picked: Esc, a click beside it,
another menu in the window, its tile closed or behind a filled one, a prompt of blik. A `slow` button's ring stops when
its menu opens and starts at the pick, for the wait is the controller's from there (40.12).

**A refusal** is `invalid parameter: menu_open: REASON`, with the line's number for a wrong FILE, and no event comes.

**Feature word:** `tile-menu`. **`--verbose`:** `blik: tile N menu ID at X,Y,W,H, S of T, on KEY at X,Y,W,H` when it
changes, `... picked KEY`, `... closed: WHY`.

**Done when** (T-552): each sentence above is a check in the ipc suite.

## 50. Brightness and contrast on screen (T-554; D-455) - DESIGNED 2026-12-23
For a picture too dark to judge, asked for by the media library organizer's user. Nothing is written.

| key | what |
|---|---|
| alt+1, alt+2 | less, more contrast |
| alt+3, alt+4 | darker, brighter |
| alt+0 | as the file is |

**The numbers** are mpv's: brightness and contrast from -100 to 100, 5 a press, a held key goes on. A colour value
becomes `value * (100 + contrast) / 100 + brightness * 2.55`, cut to 0 to 255.

**Where it happens:** in the copy of the picture that goes to the graphics card (`texture_of`, and the tiles of a tall
strip). The decoded picture stays as it is, and with it all that reads it: the histogram, the main colours, the loupe,
the clipping marks, every copy and every edit of the file. A video gets it from mpv, by `add brightness` and `add
contrast`, so what the user's `mpv.conf` sets stays under it.

**How long:** until the next picture. In compare it is on all panes and stays while candidates go by, as the zoom does.
Not in the grid and not in a collage.

**HDR:** an HDR picture is shown as on a screen without HDR while either number is set, for HDR has another scale.

**Done when** (T-554): each value above is read off the screen in the look suite, and the panel and a copy are the same
with it and without.

## 51. Packages: rpm, deb, Nix (T-549, T-550, T-551; D-449, D-457) - DESIGNED 2026-12-23
Arch has `dist/PKGBUILD`; these are the others that 0.7.0 supports. One line builds each from a tag and tries it:

| for | command | recipe |
|---|---|---|
| Fedora, openSUSE Tumbleweed | `just rpm v0.7.0` | `pkg/rpm/blik.spec`, one for both, `build.sh` from skill_rpm |
| Debian 13 with Ubuntu 26.04, Debian testing | `just deb v0.7.0` | `pkg/deb/debian/`, one for all, `pkg/deb/build.sh` |
| Nix, on any distribution | `just nix-check v0.7.0` | `flake.nix`, `flake.lock`, `pkg/nix/package.nix` |

**What each leaves out**, because its library is older than blik needs, or is not there (measured 2026-12-23):

| | JPEG XL (libjxl 0.12) | lossless JPEG turns (libjpeg-turbo 3) | plugins (Rust for wasm32) |
|---|---|---|---|
| Fedora 45 | no, 0.11 | yes | yes |
| Tumbleweed | yes | yes | no |
| Debian 13, Ubuntu 26.04 | no, 0.11 | no, 2.1 | yes |
| Debian testing, Nix | yes | yes | yes |

The deb's rules ask pkg-config for the versions, so a Debian that gets a newer library gets the feature by itself. The
spec names the features per distribution, for its `BuildRequires` have to be known before anything is installed.

**HEVC:** neither Fedora nor openSUSE ships a decoder for it. iPhone photos and H.265 videos need the packages of RPM Fusion or
Packman there; blik names the missing decoder.

**What blik opens while it runs** (libmpv, libarchive, Wayland, OpenGL) no packaging tool sees, so each recipe names it.
Nix has no common library folder: its `blik` is a wrapper that names them. On a distribution other than NixOS the
wrapper also brings Mesa's OpenGL, for the system's own cannot be loaded into a Nix program; with Nvidia's driver that
means drawing by the processor.

**The tests** of blik and blik-core run in each build. Left out by name: two that want the mount table of a whole
system, two that want libarchive 3.8.11 where it is older, three that decode HEVC on Fedora and openSUSE, and three that
make a setuid file on Nix, whose build may not.

**Time** (T-593, D-491). A recipe's tests are compiled in cargo's test profile with the libraries unoptimised, as in
`dist/PKGBUILD`: with the release's flags each of 19 test programs is linked with link-time optimisation. The rpms are
built without debug information, which went into a second package that is not released.

**The trial** (`pkg/smoke.sh`): in a fresh container with only the package and what it pulls in, blik starts on a
headless sway, a red picture fills the middle pixel, then a clip that is blue and turns green has to be seen as both.
Then the same on an X11 screen (Xvfb and i3). It draws with the processor, as a virtual machine does.

**Without a graphics card** (T-562, D-461): Mesa's llvmpipe on Debian 13 and Ubuntu 26.04 leaves a video black when
mpv scales it with its quality scaler. Where OpenGL is drawn by the processor blik starts mpv with the scaling of its
`fast` profile. With testpc's graphics card every clip played on Ubuntu before that, too.

**Ubuntu** (T-559, D-460): its Rust is too old to build blik, but Debian 13's package installs on 26.04 and runs.
24.04 has libheif 1.17 and mpv 0.37, too old for it.

**X11** (T-559, D-460): blik gives libmpv no display there, as on Windows, so mpv decodes with the processor. Left
out: HDR, wide colours. Copying needs `xclip` in `[clipboard]`; a file can be dragged in, which Wayland lacks.

**The menu entry** (T-558): `pkg/blik.desktop`, in every package: blik in the application menu and under "Open with"
for each kind of file it lists (a test compares the two).

**The icon** (T-540, D-486): `pkg/icons/` holds the three SVGs, and every package puts them into the `hicolor` theme.
A desktop on Wayland finds the one for blik's window through the menu entry. Windows and X11 get it from the program:
the 128 pixel pictures in `crates/blik/assets` on the windows (59.5 says which), and in blik.exe the three as `.ico`.
`scripts/icons.sh` makes those files from the SVGs. Shapes stand on whole pixels at 16, and the dark rim is part of
the tile, so it reads on dark and on light.

**How people get them** (T-560, D-459): GitHub runs `scripts/release-file.sh KIND TAG` for each on a release's tag,
with the trial, and puts the package and its checksum into a draft release, which is out only when the owner publishes
it.

**Done when** (T-549, T-550, T-551): each command above ends in PASS, and the deb was looked at once under GNOME.

## 52. What a stranger's file may do (T-563 to T-576; D-462 on) - DESIGNED 2026-12-24
auditer read all of blik before the first public release and found 14 kinds of fault. Nearly all need a file somebody
else made: a downloaded folder, comic, list or picture. The rules that end each kind:

| | rule | where |
|---|---|---|
| names | A word of the command line that begins with `-` and stands in the folder is refused; `--` ends the options; a program gets absolute paths | `words.rs`, `open_with.rs` |
| lists and addresses | libmpv and ffmpeg get a file only through `playable`; a list only as blik's own copy | `playable.rs`, `edl.rs` |
| memory and time | what a decoder keeps is counted before it starts, and all decodes together stay under the ceiling; what a file claims (entries, frames, characters) has a limit | `decode.rs` `check_need`, `share.rs`, `turbo.rs` |
| SVG | drawn in a helper process with limits from the system on memory and time | `svg_helper.rs` |
| files | opened as regular files only, never waited for, up to a size | `os.rs`, `tests/one_door.rs` |
| links | followed when the user named them, not when blik found them | `os::link_below`, `watch::there`, `scan.rs` |
| rights | a new file is no more open than what it is made of; blik's own files are the user's alone; temporary ones stand in blik's folder of the session | `os.rs` `like`, `give_rights`, `replace_private`, `run_dir` |
| logins | header fields go to the server of the first address and into no log, message or command line; an address is shown without its login | `source.rs` `ServerFields`, `shown`, `host`; `calls.rs` `loadfile` |
| printing | what blik prints is one line that only says something; an id of a button or a menu holds no such character | `say.rs`, `tests/one_door.rs` |
| numbers | a time to wait comes from `units::wait`; a reader that crashes costs its file, not its thread | `units.rs`, `decode.rs` `guarded` |
| names | a name from outside is one plain part of a path, looked at after the pattern is filled in | `save.rs` `default_name`, `organize.rs` `stays_below` |
| half files | what blik makes has another name until it is whole; a quit waits for what writes | `videotools.rs` `run`, `app/quit.rs` |
| modules | `libblik_jxl.so` is loaded from the package, or from beside the binary when nobody else can put one there | `jxl.rs` `ours_beside` |

**Lists for libmpv** (T-564, D-463). `edl.rs` reads a list by mpv's grammar (demux_edl.c of 0.42.0) and takes only what both
read in one way: a counted name with plain digits, each part once, times from 0 to 10^9 seconds, the words `new_stream`,
`no_clip` and `no_chapters`. Every file it names must begin as a video or a sound does. Then it writes the list again: whole
paths, counted, plain numbers. The copy lies in `$XDG_RUNTIME_DIR/blik/edl-HASH/` under the list's own name, which mpv shows as
the title; `as_given` turns the path back in every answer of libmpv, so the socket and blik see the list that was opened.
Should a named file change afterwards, libmpv still follows no list there and fetches nothing: ffmpeg's readers for lists
are off for this file (`format_whitelist`), and so are mpv's own http (`curl-enabled=no`) and ffmpeg's.

**Files for ffmpeg** (T-565) go out as `file:/whole/path` with the same list of readers and only the protocol `file`; ffprobe
has 20 s for the languages of a video and 5 minutes for a cut. **On Windows** a list may not name another computer or a
device (`os::elsewhere`): Windows logs in there as soon as anything asks about the file. The list's own server is allowed.

**Memory and time** (T-566, D-464). `check_need` is the one question before a decoder starts; it refuses, or counts the picture
in and waits its turn. What counts beside the RGBA: for a JPEG in passes or with its colours in scans of their own the whole
picture in coefficients (two bytes a sample), for a lossless turn both pictures so, for a HEIF libheif's planes and its RGBA,
for `optimize` of a PNG one copy a filter. libjpeg-turbo gets that number plus 32 MB (`TJPARAM_MAXMEMORY`) and at most 100
passes, libjxl the ceiling once more through its memory manager, and 60 s for one file.
| What | Limit |
|---|---|
| a comic page | 256 MB (it was 1 GB) |
| a comic book | 100,000 files, 16 MB of names, 16 GB unpacked; listed on a thread, the window waits 150 ms |
| a text from a file (camera, lens, label, chapter) | 200 characters, cut where it is read; any other line 1,000 where it is laid out |
| a contact sheet with `--every` | 200 frames, asked before the list is made |
| folders a count goes through | 1,000,000 |

**SVG** (T-567, D-465). `svg_helper::draw` asks an idle helper or starts one. A request is three numbers (length, ceiling,
memory for this one) and the text; an answer is width, height, length and the pixels, or no width and the reason. A helper
that ends without an answer ran out of memory or stack: the drawing is tried once more with the whole ceiling, then it is
that picture's error. On Linux the limits are `RLIMIT_AS` over what the program itself takes, an alarm in case blik is gone,
and no core dump; on Windows a job object that the helper puts itself in. The thread that asks counts the memory in
`share.rs` as for any decode.

**The old picture inside a picture** (T-568, D-466). `previews::drop_from_jpeg` follows every lossless transform,
`drop_from_segments` every splice of carried segments, `drop_from_tiff` and `blank_in_xmp` every EXIF and XMP that goes into
PNG, WebP or AVIF. A maker note that hides a picture otherwise than as a JPEG is not found.

**Opening files** (T-569, D-467). `tests/one_door.rs` reads the sources and fails on `fs::read`, `File::open` and their like
outside the few files that read what the command line or the config names. A folder watch asks `watch::there` before a file
joins the list; on Windows a name the server of a network folder tells is dropped when it is no plain name below the folder.
**Rights** (T-570, D-468). On Unix `like` takes the rights that all sources share, without setuid and the execute bits, and the
umask takes its part as for any new file; a program that writes for blik (ffmpeg) gets a umask that does the same. On Windows
a new file has the rights of its folder, as every program's. `strip` refuses a PNG with an unknown chunk that the picture
needs (its name begins with a capital letter), since leaving it out would change the picture.
**Logins** (T-571, D-469). Measured with libmpv 0.42.0 and two servers: an option set before `mpv_initialize` is not in the
log at any level; `change-list`, a property and an option of `loadfile` all are. On a redirect mpv's own http (curl) keeps
back `Authorization` and `Cookie` and sends every other field on, ffmpeg's http sends all of them. So a file of the
fields' server gets `access-references=no,curl-max-redirects=0,stream-lavf-o-append=max_redirects=0,ytdl=no`, and one of
another server `http-header-fields=`. When a socket sets fields on a tile that writes a log, the log goes on in a new file of
the same name and its first part is kept as `PATH.1`. blik's own command line is overwritten with `*` once it is read (Linux);
until then, some milliseconds, `ps` shows it, so a program that starts blik does better with the socket.
A password in an address (`user:password@`) is not overwritten there; README and MANUAL chapter 12 say so (the owner,
2026-12-24). `max_redirects` is in ffmpeg from 8.1 and `curl-max-redirects` in mpv from 0.42: Debian 13 (7.1) and Ubuntu
26.04 (8.0.1, mpv 0.41) have neither, so a redirect there can still carry the fields on.

**Printing** (T-572, D-470). Both crates see blik's macros instead of the standard ones, since `lib.rs` and `main.rs` name them
first; a test reads the sources for a way around them. A name that would clear the terminal is still readable, and still
tells two files apart: `a\u{1b}[2J.jpg`. In the JSON of `dupes` the same characters are JSON's own escapes, so the name is
whole.
**Numbers** (T-573, D-470). `Duration::from_secs_f64` ends the thread on a NaN, on a number below 0 and on a huge one, and
`clamp` hands a NaN on. An offset in a list of clips is at most a day; `speed` keeps its value when a socket sends no number.

**The single ones** (T-575, D-471). `renameat2` with `RENAME_NOREPLACE` closes the gap on FAT and exFAT cards, which know no
hard link; where the file system does not know it, the ways of before follow. A video that is being made is waited for when
blik is closed, and a second quit stops ffmpeg and removes its folder; when blik is killed, `.blik-PID-N` stays beside the
video. The JSON of `dupes` marks a name that is no UTF-8 (`not_utf8`). A folder watch shows one RAW of a picture, as a scan
does, and the first by name. The end of the window waits 5 s for a plugin at most.

**The scripts** (T-576, D-472) are not in any package; a stranger meets them only by building blik. The test PC may give
back clips it made: a plain file with a name as `cached_clip` makes them, never a link, and one that was sent must come back
unchanged. Taking only names that were sent, as auditer proposed, would take nothing, since those are here already.

## 53. What the fixes left open (T-577 to T-584; D-473 on) - DESIGNED 2026-12-24
auditer read the fixes of section 52: 203 of 207 answers hold, 45 findings were open. Most stood beside a fix, where the
first letter had named one place and the same thing happened in the next one.

**Lossless JPEG** (T-577, D-473). libjpeg-turbo's `jpeg_calc_output_dimensions` puts the scale back to 1 for one, and
`tj3SetScalingFactor` says nothing. From 3.2.0 on `tj3Decompress8` refuses rows shorter than the picture's, which stops
most such files but not one a pixel wide, whose rows are as short at an eighth. The turbojpeg crate knows it
(`CannotScaleLossless`); blik lost the check when it began to call the library itself for the memory limit (T-566).

**Logins over the socket** (T-578, D-474). auditer asked for the login as an option of the one file. libmpv writes each
such option into its log, twice, which section 52 rules out. So the player holds one value, and blik changes it while the
player waits: `before_opening` runs in libmpv's `on_load` hook, after the scripts' own hooks, and compares what the player
holds with what the address in `stream-open-filename` was queued with. In a queue of one server nothing changes and the
log goes on; a change to another login stops the log for that moment, as D-469 has it. An address that blik did not queue,
one that a list from a server names, is asked without a login. `may_pass` (`calls.rs`) and `for_core` (`ipc.rs`) are the
one gate for words from outside; a program that may send commands to a player can still make it run a script of its own,
so the socket stays a thing for programs of the same user.

**Memory and time, the rest** (T-579, D-475, D-476). `share::grow` counts more memory in for a picture that has some, or
says that it does not fit; `share::hold` gives back what an earlier try took and waits for the whole. An archive's entry
without a size (a zip whose end is missing) is read to its end by blik, because libarchive unpacks it anyway to find the
next one: what came out is counted. A RAR5 that lies about its sizes is refused by libarchive itself. The search for old
pictures in an EXIF block has one count for all values of the block, wipes each byte once and walks each byte of a chain
once; the search for positions has one count for all it reads, moves and clears, 16 times the block. A file's EXIF is read
by `exif::of_file` alone, up to the ceiling.

**Rights, names and links, the rest** (T-580, T-581, D-477, D-478). `os::create_like` makes the new file itself: the group
it will get (the folder's where its setgid bit says so, else the user's) decides what the group may do, and the empty file
is looked at once more. A disk without rights of its own refuses the change; its mount decides then, and blik says so. An
access list is not read: a file that has one shows the most that any of its entries gives as the group's rights, and a
copy takes that for the group, as `cp` does. `Source::made_of` is the file whose rights count, for a page its book.
`os::put_private` writes under a random name with `create_new`. `batch::Item::put` and `organize::Move` carry the folder
no link may lie below, and ask before the folder is made and before the file is. Windows' `\??\` prefix counts as the
other ways to a server or a device, and a watched folder's news of such a name is dropped before any file call.

**Old pictures, other programs and single ones, the rest** (T-582, T-583, T-584, D-479). `previews::blank_in_xmp` tells an
element from an attribute: of an element everything up to its closing tag goes, whatever stands in it, and any value over
200 bytes in its tag. `stats::facts` runs in `decode::guarded` for every caller, and the open dialog takes a thread that
ended as an answer. `os::is_mount` is `statx` with `STATX_ATTR_MOUNT_ROOT`, from what the kernel holds in memory. `cjxl`
gets whole paths. The SVG helper's reason is at most 64 KB on both sides and is read whole, or the helper ends.
`scripts/names_check.py` reads bytes, and a hit it cannot read ends it.

## 54. The third read (T-585 on; D-480 on) - DESIGNED 2026-12-25
auditer read the fixes of section 53: all 44 hold, nine findings were open, seven of them beside a fix. Each is fixed
together with what a search for its kind found in all the code that ships.

**Logins** (T-585, D-480). `Mirror::held` is what the player has; `before_opening` alone changes it. `with_login`
(`calls.rs`) runs a request, or says why not: it locks `held` when a word names an address (`source::names_address`:
backslashes out, every `http://` and `https://` in it) and the queue's logins when a word names `prefetch-playlist`.
`ServerFields::kept_from` is the comparison: another server than theirs, or any while no address has chosen theirs. The
window thread sends such requests to the calls thread (`Ask::minds_logins`), a key's in a tile too. A track with mpv's
words after the file goes through `playable` like one without them. `Logins::mixed` counts a file of this computer as one
that is asked with something else. `for_core` refuses the prefix `expand-properties`, and in the commands of `keybind` and
`define-section` a web address and every `${...}` but in the text of `show-text` and `print-text`; elsewhere libmpv reads
no `${...}`, so `osd-msg1` may have it. A track for a file of this computer is asked without a login, also from the server
the login is for.

**Comic books** (T-586, D-482). `Reader::open` gives libarchive callbacks over a file that blik opened, so the time is
asked at every read, at every entry and at every block. libarchive has two readers for zip: the one that follows the list
at the end of the file is tried first, with the other formats beside it, and the one that goes from front to back only
when none of them knows the file. In that second way (`streamed`) the size in an entry's own header is a claim: `pass`
reads each entry that is stepped over and counts what came out.

**Memory** (T-587, D-483). `decode_image_crate` holds the decoder's own buffer and the RGBA copy together: 16 bits a
colour are 8 bytes a pixel beside blik's 4. The TIFF reader keeps the picture twice. A CMYK JPEG, a WebP with transparency
and a lossless one take more than their pixels in the library. Crop and turn (`open_image`) had no count at all and are
counted now, and so are the RAW preview and a thumbnail from the cache. For libheif `bytes_a_pixel` says 7, 12 or 24
beside blik's copy, by depth, planes and transparency; the same number is the budget libheif is held to and what a grid's
tiles count with. Before, 7 was the number for all: a 10-bit picture with full colour planes took two and a half times
what was counted, and from about 30 megapixels on the budget refused it.

**Links on the way back, and https** (T-588, D-484, D-485). `os::real_place` is a folder with the links followed and what
is missing of it as written; `os::still_at` compares it with what was noted. An organize log has it as `real` for each
move and each folder that the run made; a log without it lets no link lie below the folder that both paths share. `cull`
keeps it in the record of each picture. `os::make_below` is the one way to make a folder whose name came with the
pictures: the look for a link, the folder, the look again. Convert, export, `pack` and `sheet` use it. `source::next_hop`
decides where a redirect may lead. libmpv follows the redirects of videos by itself, and blik does not see them.

## 55. The fourth read (T-591; D-487 on) - DESIGNED 2026-12-25
auditer read the fixes of section 54: all eight hold, and eight smaller things lie beside them. Three stay (D-487), five
are repaired.

**Addresses and keys** (D-488). `source::servers_in` finds every `scheme://` in a word. `file` and `memory` ask nobody;
`lavf` and `ffmpeg` only hand on an `http://` right behind them, and count as a server of their own before anything else,
since ffmpeg takes `http:host` too. `ipc::for_core` refuses `\x`, `\u` and `\U` in the command of a key, which mpv turns
into letters when the key is pressed, and looks at `load-input-conf` as at a key's command.

**The socket's folder.** `[ipc] server = "auto"` takes it from `os::run_dir`, like everything else that lives for a
session: a folder there that is a link, or somebody else's, is an error.

**The way back.** `os::noting` asks where a folder really is and then lets the file go, in this order, for `cull` and for
the log of `organize`. A record without a place is not undone.

**HEIC and AVIF.** `whole_budget` and `in_flight_fits` give the number that libheif is held to, and it is the number that
is counted in. The count was smaller than the budget before: by 256 MB for a whole picture, and for the tiles of a grid by
all that the ceiling left. A whole picture gets the usual room first; when libheif answers that this is too little,
`decode_whole` frees what it took, waits for the large room and decodes again.

**What a log cannot say** (T-594, D-492). auditer read the five repairs, and all of them hold. Beside them stood one more:
a folder without a known place got no `real` line in the log of `organize`, and undo took the entry for one of an older
log, which asks less. The line says `false` now. `os::still_at` takes the place as an `Option` and refuses when there is
none, for the log and for `cull` alike. The file `edit-undo.toml` had a kin of it: an edit of a file whose name is not
UTF-8 cannot be kept there, and the edit before it stayed, so `u` undid that one after a restart. A record that cannot be
written removes the one in the file. And `targets.toml` got such a folder's name with a replacement character in it, so
its number stood for another folder after the next start: `save_targets_to` is an error now and names the number.

## 56. Tiles by zoom, a double click, keys that answer, a slideshow that reads (T-600 to T-605; D-496 on) - DESIGNED 2026-12-26
The media library organizer's letter of 2026-12-26 has four wishes of the owner's. They are built on the branch `next`
(D-496), and what is new to look at is drawn first (D-401). Closest tools: mpv has one window a file; a video wall (vlc's
mosaic, Gridplayer) has equal cells; justified galleries (Flickr) pack rows of pictures without cutting them, by the same
sum of shapes that is used here. Searches: none new.

**56.1 Tiles by zoom, and `mosaic`** (D-497). The tiles have an order, `tiles_reorder` changes it, and zoom cuts it: the
first k are laid out, the rest hold still. The stops are 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64 below the number that is
open, and then all. A tile that opens or closes keeps the stop; a window that never zoomed shows all. The plate says "6 of
12 tiles". A focus on a tile that goes out of sight moves to the last one shown. On the tiles' sockets nothing changes: a
hidden tile answers, and says `pause` as it is.
- **`mosaic`:** a tile's shape is its width by its height. Two blocks side by side at one height have the sum of their
  shapes, two blocks on top of each other the sum of the inverses. So a tree of cuts over the ordered tiles has one shape,
  known without a size, and it fits the window at one size. Each tile wishes for a share of the window that falls with its
  number (1, 0.62, 0.46 ...), and of all trees over runs of the order the one is taken whose areas come nearest to the
  wishes and cover the most. So the first tiles are the large ones, but a wide one can come out larger than an upright one
  before it; of two tiles of one shape the lower number always has the larger place. Up to 16 tiles may also change seats,
  at most four apart. Only a few trees per run are kept, by shape, so the time grows with the tiles and not with the trees:
  9 ms for 12, 17 ms for 99, once each time a shape changes. As a rule, "no tile is larger than one before it" left two
  thirds of the window black with mixed shapes.
- **A view tile's shape** is what it shows: its video's, its picture's; the grid and the collage are 16:9. It keeps the
  last one between two files (D-268), so nothing moves while the next picture is read. Only `mosaic` asks for it: in the
  other layouts a view tile fills its cell and fits its picture into it. A picture longer than 2 : 5 counts as 2 : 5.
- **Built 2026-12-27.** `Tiles::settle` runs in every frame and is the one place that says who is held: a tile the zoom
  keeps out of sight, and under a fill all but one. A core that has just started says how it is some frames later, so a
  tile that opens out of sight is held then. A fill is one step further in: "more" leads out of it, back to the zoom. In
  the reorder mode every tile shows, since the order says who the first ones are.

**56.2 The double click** (D-498). The tiles window looks at the presses before any tile does (`pointer.rs` `Pairs`): two on
one tile within 0.35 s and 6 points are a pair, and the second goes to nobody. egui tells a double click at the release,
which is too late for mpv: it toggles its fullscreen at the second press, within 0.3 s. A press on the row, a strip, a list
or the bar is no part of a pair. A long picture comes back at the row it was at, and keeps that row at the top edge
whenever its tile or the window changes size.

**56.3 Keys that answer** (D-499). `Command::answer` in blik-core is an exhaustive match: `Shown` (what is on screen
changes; its words when it did not), `Panel` (something opens or closes), `Words` (always the plate), `File` (the plate,
whatever the setting). `App::execute` notes what is on screen before a command and compares after it (`app/answers.rs`), so
no command has to tell that it did nothing, and the same words said again start their time anew. `--verbose` prints for each
`blik: answer NAME words | shown | unchanged | silent`; `scripts/answer-test.py` sends all of them in nine places and
allows no `silent`. A key that goes to mpv is mpv's to answer.

**56.4 The slideshow that reads** (D-500). `strip_limit` is the one question whether a page is read down, for the keys and
for the slideshow. The clock of a page has two times: what is below the window's edge asks for the step's, the last screen
for the page's. Smooth is the same way in even motion: the top stays one step's time, then 75 % of the window goes by in
each, drawn at the screen's rate only while it moves; the line at the bottom shows how far down the page it is. A scroll by
hand starts the step's time anew. A socket's `image-display-duration` is the page's time, `inf` holds both. In a comic the
chosen scale holds for the book (D-501); without that no page but the first was ever at the width.

**56.5 The bar** (T-603). D-412's bar, on tall pictures and double pages too, where a tall page had nothing and a comic
nothing but its line. Drawn first, and approved on 2026-12-27. With the pointer away a comic's slideshow keeps two thin
lines (D-502): white the time to the next step, amber the place in the book. The band's fill and the amber line are one
number, `read_share`: the pages before this one and, of this one, what lies above the window's bottom edge. The seconds
count down in whole ones; under the pointer they show what is set, since that is what the wheel changes. Built 2026-12-27.

## 57. The bar's edge and place, and a line on videos (T-606 to T-608; D-503 on) - DESIGNED 2026-12-27
Two faults the owner met in the tiles window, and a wish. Closest tools: mpv's own controls open at the bottom and top
edges only; uosc's timeline rests as a line. Searches: none new.

**57.1 What opens the bar, and what holds it** (D-503). Two questions that D-398 had made one. Open: the pointer in the
bar's strip at the edge, its list, the close-all question. Hold, when it is open: the pointer on the row, the strip or the
slider of a tile. The time counts from the last frame that did either.

**57.2 The line on a video** (D-504). `progress_line` draws it over the video's bottom edge, where the strip will stand. A
video's frames wake the window already, so it costs no repaint of its own; on pause it stands.

**57.3 The bar's place** (D-505). `bar_split` always could cut the strip from any edge. A row's buttons stand 8 to 36 points
below a tile's top, and the slider and the row's end at its right: inside the strip of a bar at the top or at the right.
There the pointer on a tile's own controls opens nothing.

## 58. What a tile tells the program that drives it (T-609, T-610; D-506 on) - DESIGNED 2026-12-27
Two gaps the media library organizer met with 0.8.0. Closest tools: mpv has one window a file and no word for "covered";
its `window-minimized` is the nearest. Searches: none new.

**58.1 Out of sight** (D-506). `Tiles::out_of_sight` is the one answer: what is drawn (`shown`) and what the socket says come
from it. A bare tile's line is answered by the window; a view tile is told in `views_frame`, once a frame, as it is told its
focus. Its socket is served in the `logic` of a frame, before that, so the event goes out with the next frame. The change asks
for that frame itself. Today the zoom and the fill bring one anyway (measured: `tilezoom` passes without the line), so it is a
guard for a way that does not.

**58.2 The repeat** (D-507). A read goes the way of `pause`: from the video's core, asked on its own thread (T-264), an
observer's from the core's events (T-192). Without a video, or before the core has a value, it is blik's own.

## 59. Everything by mouse: the views, a details list, a readable help (T-611 to T-615; D-509 to D-512) - APPROVED 2026-12-27
The owner asked for a selector in the place of the grid's switch, a details list, a button for the names, and whether
every action that has a key can be found with the mouse. The drawings are `bench/local/drawings-0.8.2/views.html`,
taken by the owner the same day: the selector with words in a wide window, one button with a list in a narrow one, the
rest as drawn. Closest tools: the file managers Dolphin and Nautilus and the Windows Explorer have the views side by
side in their toolbar and a list whose heading sorts, a second click turning it round; curl has a short help and
`--help all`. Searches: none new, all of them known and used here.

**59.1 The menus** (D-511, T-611) - BUILT 2026-12-27. A sixth menu, Tools, has compare, the collage, the video tiles,
the slideshow and the copies; View gets the four views and the submenus Order, Filter, Theme, Folder tree and Icon. No
row: what moves a cursor or scrolls, what is held down (a button on compare's bar), what the folder's own menu has. A
test walks the table of commands and fails for one that has neither a row nor a named reason. Greying asks
`palette::refusal`, which has the words already; the pointer on a grey row shows them, and a click there leaves the
menu open. A row shows the key that works now (`Keys::shown`), or, for a mode that is not open, the key it has there;
over a video a key that goes to mpv is not shown. A window lower than a menu scrolls it.

**59.2 The selector** (D-509, T-612) - BUILT 2026-12-27. `crates/blik/src/views.rs`. Four buttons that belong
together: picture, grid, rows, details, at the same place over the picture and over the grid. The words need a width
that depends on the font and on what else is on the bar, so the bar is measured: what stood behind the selector in the
last frame decides whether the four fit, else it is one button with a list. A bar that is still too wide breaks
between two groups and takes a second row: until now its last buttons, undo, trash and help, were outside a narrow
window. The view picked last is `view` in `session.toml`; `[grid] shape` in the config wins; a window with a
controller keeps the shape of the config and writes nothing. Beside it all / pictures / videos, only in a folder that
has both (the ones a filter hides count), which changes the `kind:` word of D-420's one filter and leaves its other
words. So "all" is a command of its own, `filter_any_kind`, "Pictures and videos" in the menu; `filter_all` empties
the line.

**59.3 The details** (D-510, T-613) - BUILT 2026-12-27. `Layout::lines`, one column, so keys, clicks, marks, the menu
and the drag onto the tree are the grid's own; `crates/blik/src/details.rs` draws the headings and the lines, both
from `blik_core::details::places`, so a heading stands over its column. A narrow window loses columns, the type first.
Lines have five heights, 28 to 100 points, + and - as for the cells. The names under the pictures and the bursts have
no place here: their buttons are grey and say so. What a line tells comes from `file_facts.rs`, which the names
(`grid_names.rs`) use too: read on four threads, for the lines on screen, kept while the list is. A video's pixels are
ffprobe's, one start a video. An order by pixels or by size reads the files nobody read yet, with the count in the
bottom line, and sorts what is there twice a second meanwhile; by date and by rating it uses what the order by time
and the filter read. All orders are one list now (`input::OrderPick`), each from its usual end or turned round
(`order_reverse`); a file that does not tell what is sorted by stands at the end both ways.

**59.4 The bars of the modes** (T-614) - BUILT 2026-12-27. `TOOLBAR_COMPARE` and `TOOLBAR_COLLAGE` beside
`TOOLBAR_GRID` (D-422), in the place of the picture's buttons, with words (`Command::bar_word`), since these are not
known by heart. The words go when the window is too narrow, then the bar takes a second row as in 59.2. The blink is
no click: its button is asked each frame whether the pointer holds it down, beside the key that does the same. "8 a
page" and "page 1 of 3" stand between the buttons that change them. What marks, moves and deletes is not on the
collage's bar, since the collage refuses it.

**59.5 The icon** (T-589, D-513) - BUILT 2026-12-27. The first start asks a second question on the same card, 5 to 7
or a click, and the first cat winks at a click. View, Icon picks one later. `blik_core::icon` writes the user's own
menu entry on Linux and nothing for the icon that is there anyway; `cats.rs` draws the question and puts the picture
on the window. In a window lower than the card the two questions scroll and the button stays.

**59.6 The help** (D-512, T-615) - BUILT 2026-12-27. `crates/blik/src/usage.rs` has one table of the flags (group,
form, words, more words, everyday or not) and one of the commands. `blik --help` prints the everyday ones on 34 lines,
`blik --help all` every one with its longer words, and a test writes `pkg/blik.1` from both, the commands' own helps
and the keys of MANUAL chapter 16. A test reads the arms of `app/flags.rs`: a flag that is read and not told fails,
and one that is told and not read. A refusal is two lines, the error and where the help is, for the commands too.

## 60. What blik leaves to other programs, on Windows (T-619; D-514) - BUILT 2026-12-27
Found by reading the code for the wider Windows test (T-616): ctrl+c and ctrl+shift+c start `wl-copy`, open with looks for
the menu entries of Linux and for `xdg-open`, and a missing ffmpeg was answered with `pacman -S`. None of it can work
there. Closest tools: IrfanView, whose ctrl+c copies the pixels; the Explorer, whose "Open
with" is the question that `OpenAs_RunDLL` asks. Searches: none new; the calls are in Microsoft's documentation.

- **The clipboard.** `[clipboard]`'s two programs are empty by default on Windows, and empty means the system's own there.
  `clipboard::pixels` decodes the file upright, at full size, off the window's thread; `exports.rs` gives it to `arboard`.
- **Open with.** `open_with::default_apps` has two entries there. Their "programs" are the words `<open>` and `<ask>`,
  which no file on Windows can be named; `spawn` hands them to `os::open_by_kind` and `os::ask_for_program`. Tried on
  Windows 11 (build 26300): the verb `openas` comes back with error 31, `SHOpenWithDialog` waits until it is answered,
  `rundll32 shell32.dll,OpenAs_RunDLL` asks at once and takes a name with blanks. Where no program belongs to a kind of
  file, the default app asks too, as a double click does. blik does not hear when such a program ends,
  so an edited copy of a picture stays the PNG it was made as.
- **No black windows.** blik on Windows has no console, so each `ffprobe` it asks for a video's length would open one.
  `os::tool` starts them all without.
- **The test** (T-616). `scripts/windows-test.py` has 21 parts, each with fresh copies of its pictures; `windows-drive.ps1`
  plays them on the PC with keys and the mouse and looks at the disk, the screen, the clipboard and blik's own lines.
  `--break` puts one step of a part wrong, and the part must fail.
- **The Recycle Bin** (T-630, D-522). The shell deletes for good where there is no bin, and says "done". So
  `recycled::File::of` asks before: the kind of drive, its bin's size, whether it is on. `fileops::trash_all` gives the
  shell up to a hundred files in one call, together at most half of the bin, and finds each again by the note that Windows
  writes for it. Undo renames it back.

## 61. blik on macOS (T-618; D-515) - MERGED 2026-12-29
A version to try, by a friend of the owner, built by hand (README, MANUAL 21). His journals 0578 to 0581 say how each part
works and what he did not try. Nobody else here has a Mac: GitHub's builds it and runs the tests (T-628), what it looks like
is his word. Closest tools: mpv, whose own macOS output he read for the HDR layer; qView and nomacs, which have a macOS build.
Searches: his, in the journals.

- **One place for what differs:** `os.rs`, as for Windows. `cfg(unix)` means Linux and macOS together; what is Linux's alone
  (`/proc`, inotify, the XDG trash) says so. A line that names `/proc`, `wl-copy` or `xdg-open` needs its arm for macOS.
- **The folder watch** is FSEvents (`watch/fsevents.rs`), decided by the same `news.rs` as on Windows. A disk taken out ends
  it.
- **The trash** is macOS' own call, which says where the file went; the id has the file's number too, so undo takes back that
  very file.
- **Quit:** Cmd+Q, the Dock and a logout close the window the way its button does (`mac.rs`), so a file being written is
  finished.
- **Colour:** the window is Display P3 while such a photo shows (`wide_colour_mac.rs`), an HDR video lies in a layer beneath
  the window (`video/layer_mac.rs`), an HDR photo is squeezed.
- **The SVG helper** is held to its memory by `taskpolicy -m` (macOS 26), before that by looking at itself every 5 ms.
- **Left out:** no package and no download, for macOS stops what has no paid signature. The wasm plugins, an Intel Mac and
  other screens were not tried.

## 62. A link in a web page shows a file (T-620; D-516, D-520) - BUILT 2026-12-29
Asked for by the media library organizer, whose page lists files of this computer and can start no program. Closest tools:
Zotero answers `zotero://select/...`, the same idea: show this thing in the program I know. For the second half there are the
Rust crate `showfile` and the Python package `show-in-file-manager`, which knows the flags of single file managers; neither
answers a link. Searches (2026-12-29): "custom URI scheme link in web page reveal in file manager", "zotero://select link URI
scheme". The call is in freedesktop.org's "File Manager DBus Interface".

- **The link:** `blik://show?path=PATH`. PATH is whole and UTF-8; all but `A-Z a-z 0-9 - . _ ~ /` is written as `%XX`. A letter
  beyond ASCII may also stand as it is, since some desktops hand a link on that way. One parameter. Anything else is no link.
- **The order** (`link::follow`): the text; the folders, by text; the disk, in a thread, ten seconds at most; what the folder
  of the file and the named one really are; that the file is there; once a second at most, the file manager. On Windows the
  second step is what keeps blik from logging in at a stranger's `\\server`.
- **Inside** means below a named folder, name by name; on Windows without regard to case, with both slashes, and never by a
  name that ends in a dot or a blank, names a device or a stream of a file. A folder that is a link counts as what it leads
  to; a file that is a link is shown as it is.
- **The notice** goes to the desktop's notification service, on Windows into a small window. No link, an unknown command: only
  a line on stderr.
- **The setting `program`** has `{path}` or `{folder}` as a word of its own; inside another word, as in a text for a shell, it
  is refused with a warning.
- **macOS:** not asked for. `blik link` says so.
- **The test:** `IPC=links` clicks the link in Chromium and in Firefox; the part `links` of the Windows test in Edge.

## 63. The settings window (T-627; D-518, D-521, D-523) - BUILT 2026-12-29
What it has to have and do stands in `../standard_desktop/settings-window.md`; here is what blik adds. Drawn first, and built
as the owner approved it (H-211). Closest tool: the window of ds, whose writer was the model for this one.

- **One truth:** the text of the file. A change makes a new text, the reader of every start reads it, and what comes out is
  laid over the running program. So a value the window lets through is a value the next start takes.
- **The writer** (`config/edit.rs`): `change` returns the text with one setting set or taken out; `write` puts it in place.
  In blik's template the heads of the tables are comments too (`# [view]`): the first setting of a table wakes its head, and
  when the last one goes the head is a comment again, so the file is what it was, byte for byte.
- **What it does not touch:** in a table written in one line, or where the table stands before a point (`view.sort = ...`), it
  changes a value but adds and takes out none; a file closed against writing stays. It says so, and nothing is written.
- **The table** (`config/pages.rs`): page, group, name, sentence, control, one row a setting. The window draws it and knows no
  setting of its own. A test compares it with what the reader takes: every word of a list, both ends of every number and one
  step beyond.
- **The draft** (`config/draft.rs`): the changes, each a row and a value or "no line". A change is refused when the reader says
  something it did not say before; what was wrong in the file already refuses nothing. Counts of what is behind a door come
  from the same text.
- **Lists** are typed as they are read: names with a comma between them, a program and its words with a blank; one in double
  quotes may hold either.
- **Defaults** are read from the template's comments (`default_of`); a test sets each one by hand and compares what the
  reader makes of it with an empty file. `[grid] shape` has an example there, no default: without a line blik starts with
  the view used last. `clipboard` has each system's own command.
- **The running program** (`app/settings_live.rs`): one arm a setting puts its value where it is used. A test compares the
  result with a program built anew from the same config. `Cancel` goes back to what ran when the window opened, not to the
  file. What only a start reads says "next start": `[view] hdr` is one of them, `[plugins] wasm` is not.
- **The window** (`crates/blik/src/settings.rs`, its drawing in `settings/paint.rs`): `Ctrl+,`, Edit > Settings, the palette.
  It has the keys itself: `At` says where they are, a key or a click becomes an `Act`, one place carries it out. egui's own
  focus is given to a text field alone, while something is typed there. A frame draws first and takes the keys after it:
  a field takes its letters while it is drawn, and an Enter behind them has to find them.
- **Keys of the frame that opens it:** those behind `Ctrl+,` are for the window, those before it never were.
- **Not the default** means: other than blik's default and other than what blik wrote into the first file. `[perf]
  decode_max_mb` gets a value for the machine there; without this rule everybody would have "changed" it.
- **Closing blik** with changes that are not saved says so and waits, once.
- **Words are never cut.** Under 960 px the control stands under its words. A test draws each row of each page in four widths.
- **Doors:** the icon opens the three cats; keys, colours, target folders and programs each an editor of the window (section
  64). From there config.toml opens in the user's own editor too, only when nothing is unsaved. An editor cannot be told a
  line in one way for all, so the message names the table to look for.
- **What a screen reader hears: nothing yet.** Every control has its name, its state and its marks as words, but blik's egui is
  built without the part that hands them on (`accesskit`), in this window as in all others.

## 64. What is behind the four doors (T-632; D-524) - BUILT 2026-12-30
Single colours, the folders of the keys 1 to 9, the keys and the user's programs, each in an editor of its own inside the
settings window. Drawn first (twelve boards), built as drawn.

- **A change is what is wanted,** not a text (`config/draft/own.rs`): it is made again in the file as it is when it is saved.
  The window counts one for each colour, folder and key, and for each program that is new, other or gone; another order of
  the same programs is one more.
- **Colours:** `[colors]` has the user's own, everything else is the theme's. A colour that is picked stays the user's,
  also when the theme has the same: another theme shall not change it.
- **Folders:** the state file (`targets.toml`, written from the tree) wins over config.toml, so the draft starts with what the
  running window has. A folder saved here goes out of the state file, after config.toml is written; a state file that
  cannot be read stops the save before anything is written. A folder is a whole path or begins with `~`.
- **Keys:** the keymap that comes out of the new text is the truth. A default is taken away by `none`; what a key does at
  first needs no line. Of several spellings of one key one line is left at most. In compare and in the collage a key without
  a line of its own is the picture's, so `none` there gives the picture's back. The logo key and signs no key is named by are
  refused. A key profile (`--keys=NAME`) stays over all of it.
- **Programs** (`config/programs.rs`): the first is what `e` starts, so the order of the lines is a setting. A record is one
  line, a list over several, or `[open_with.NAME]`; it moves whole, with the user's comment above it, into the place of the
  other. A line cannot stand behind such a table; there blik says that it has to be changed by hand. A record that is
  touched gets its `{path}` written down, which blik adds at the end anyway.
- **The window** (`crates/blik/src/settings/editor.rs`, one file each below it): an editor stands where the page's rows were,
  with the way back, "Open the file" and what puts all of it back at first. A place in it is a `Spot`, what a key or a click
  asks for a `Do`; an editor gives its spots line by line, and all keys move in these lines. `Esc` ends one thing at a time: a
  text, a question, what is open, the search, the editor. Letters search the settings, in the keys editor the commands of all
  places.
- **A colour** has three sliders (colour, strength, light), a field, and a word when the user's own is hard to read on the
  bars (WCAG 2.2: 4.5 to 1 for words, 3 to 1 for the frame). It is the user's choice all the same.
- **A folder** is asked for on a thread of its own: one on a sleeping disk holds no frame. While the list of folders is up the
  settings step back; egui would let nothing under them have the keys.
- **A new key is the next one that is pressed.** egui keeps some keys for itself: `ctrl+q` closes the window and `ctrl` with
  plus, minus and 0 makes everything larger. Both rest while a key is awaited and for as long as the user has given that key a
  command (`App::free_keys`). `ctrl+x` came to blik as "cut" only; it is a key everywhere now. `ctrl+v` never comes: the
  window says so. A key in use is asked about, with what the other command keeps; a key of mpv's as well.
- **A program written by hand** is in the window alone until it has a name and something to start. Those the system has for
  pictures are read on a thread when the editor opens; Windows has no such list.

## 65. The names (T-633, T-635, T-636; D-526) - BUILT 2026-12-30

**A thing is called what the programs people come from call it** (D-526; the rule for every program is `names.md` in
standard_desktop). `docs/names.md` is the table: a line for each command, setting, heading, choice, button, colour and
submenu, with its name, a shorter one where a submenu says the rest, the name it had, and the programs that call it so.
"-" there means that no program has the thing; the owner reads those names before a release.

**One thing has one name.** The menus, the palette, the help, the settings window, `--help`, MANUAL.md and the messages
take it from one place each: `input/command.rs` (`phrase`, and `short` in `chrome.rs`), `config/pages.rs`,
`settings/words.rs`. Sentence case for names; a message in the status line stays in small letters. "Current" is the
picture under the cursor, "selected" is one that `m` took; the key `m` stays.

**No id on screen.** A refusal is written with the command's id ("compare_swap: compare is closed"), and so the log has it;
`names::said` puts the name in its place before the plate shows it. A menu leaves both out, its row says the name.

**What does not change:** the ids of commands, the words of `config.toml` and the lines of `--verbose`, but for those
that repeat a message. A file or a script of a user goes on working. The one word users type that changed, the filter's
`marked:yes`, is `selected:yes`; blik reads the old one too.

**The old names are still found.** `blik-core/src/before.txt` holds them (`names::before_command`, `before_setting`); the
palette and the search of the settings look there after the names. It is made from the same data as the table.

**What keeps it so:** the tests of `names.rs` and `settings/words.rs` read `docs/names.md` and the program against each
other, in both directions. A new command without a line fails, a line without a command too, and so does a name that
differs. The table is therefore needed to build the tests, wherever the code goes without its documents.

## 66. What blik holds on to (T-638; D-528) - BUILT 2026-12-31
**A file, not its name** (`edit_undo::Opened`). An edit opens the file its name leads to and keeps four things: the name, the
place, what the system said of the open file, and its bytes. The new picture is written beside it as `<name>.blik-tmp`, with the
original's rights and, where it is kept, its time. Then `still_there` asks the place without following a link: the same
file, of the same size and time, or nothing is written. Between this question and the rename a moment stays, for no system
takes a file's number in place of a name there. With undo by the trash the original goes there first, and the new picture
takes its place only when nobody else did.

**What a record knows.** The name the edit was made by, and the file it led to (`real` in `edit-undo.toml`; one that an older
blik wrote has none). An undo or redo goes ahead only when the name leads to that file still and it is as the edit left it.

**On Unix the file stays open until it is replaced,** so that its number is not given to another one. On Windows it is closed
before, for an open file cannot be replaced there; the time it was made stands in for the number.

**A library** (`module::system`) is found by the system's loader on Linux. macOS has none that knows Homebrew and MacPorts, so
blik looks in their three folders itself and stops there.

**The default app** (`open_with::spawn`) gets a file whose name is that of a picture or a video; on macOS the name behind a
link as well. Who chooses it: Windows and macOS by the name, on Linux section 69. `[open_with]` is the user's own choice and
has no such rule. blik's own config file goes to the desktop's text editor by a way of its own (`edit_text`).

**An address** has three forms (`source.rs`): `label` and `entry_name`, its last part or its server, for titles, tiles and
messages; `location`, for the info panel and the log, without its login and with `...` for what stands behind a `?`;
`address`, all of it, for a program that asks and for the clipboard.

## 67. Links, and what changed since (T-639; D-529) - BUILT 2026-12-31
**Which links are asked about** (`edit_undo::leads_out`): the name is a link, and the file it leads to lies neither in the
picture's own folder nor below it, both taken as they really are. A folder that is itself a link asks nothing: who opened it is
in it already.

**How it is asked.** Every edit opens its file through `Sink::open`. A file that is not in `EditOptions::agreed` comes back as
`WriteOutcome::LeadsOut` with its place, and nothing was written. The window keeps the question in `App::asked` with the
picture and the edit; the same edit again puts the file on the list. Another command, another picture or another key ends it.
The question about a JPEG that cannot be turned without loss goes the same way, so both can come one after the other. For many
pictures the places are gathered while the headers are read (`BulkPrompt::outside`), and Enter agrees to all of them. An undo
asks nothing: it changes the file its edit changed (section 66).

**What a move remembers:** the size and the time of each file right after it went (`cull::Mark`). Another size or time at the
undo and the file stays, with a line; it is not tried again. A saved copy remembers where its folder really was, as a moved
and a trashed file do.

**A copy and links.** What a picture shows is what is copied, through a link too. A companion that is a link is left out and
counted: nobody sees where it leads.

## 68. What has a bound (T-639; D-530) - BUILT 2026-12-31
**Programs:** `open_with::text_fault` says whether a shell or another interpreter would read the place of the picture as its
own text; how it reads the words: section 70. The config's reader, the settings window, `[links] program` and the `Exec` lines
of other programs ask it.

**Texts named on the command line:** `os::read_text_given` is `read_text` (a regular file, 64 MB at most), and for `/dev/stdin`
and `/dev/fd/N` a read to the end, up to the same size.

**Passes** (`pass.rs`): all passes of one name share a `Lane` with four times as many places as one pass has threads. A thread
takes a place for each file and gives it back; a dropped pass wakes those that wait, and they end. The pass by sharpness has no
lane: its files end in the time of a decode, and its threads each hold a plugin runtime.

**What was tried is noted,** also when there was nothing to read: a file that is gone has a place without a stamp in
`sharpness::Results`, as it has in the times taken. A file that appears under that name takes it out again.

## 69. What a name says, and who reads it (T-642; D-531, D-532) - BUILT 2026-12-31
**The default app on Linux** (`open_with::settle`). Three questions, and none of them opens the picture:
1. Is the name that of a picture or a video (section 66)?
2. Which kind of file is that ending? `mime/globs2` in the desktop's data folders says it, the highest weight first; only
   pictures and videos count, so `.ts` is a video here and no text.
3. Which program is set for that kind? `xdg-mime query default KIND` gives the name of a `.desktop` file, which is looked for in
   the same folders as the list of `o`. It may be one that no menu shows, and it may be blik.
A worker asks (`PngCopyRun`, as for a copy), the window goes on, and the message names the program. An entry of the user's own
with `xdg-open` goes the same way. `spawn` refuses `xdg-open` for a picture, so a new caller that forgets `settle` finds out.
Two things keep `xdg-open`: blik's own config file (`edit_text`) and a folder (`link.rs`). Neither comes from a stranger.

**Who reads the words of an entry:** section 70.

**A file and its name in a copy** (`os::open_no_link`). A companion is opened without following a link, and so is a file that a
move takes to another disk. What was looked at by name before only decides the numbers in the new names. On Windows a file that
a cloud keeps has the same mark as a link: it is opened the usual way, and both have to be the same file.

## 70. What is known to be harmless (T-643; D-533) - BUILT 2027-01-01
**Who reads the words of an entry** (`open_with::text_fault`, `open_with/words.rs`). The words are gone through once, from
left to right. What is not known to be harmless is refused, so an option that the table lacks costs an entry and lets nothing
through.
1. **Beside the picture in a longer word** may stand letters, digits and `- _ . , : / = # @ % + ~ ? &`, and the backslash: an
   option's name (`--file={path}`) or the beginning of an address. A blank, a quote or a bracket makes it a text.
2. **Behind an option that often has a text of commands** (`-e`, `--eval`, `--run`, `--command` and their like) the picture is
   refused as a word of its own too, whatever the program. Behind `-c` only when the program is a known reader.
3. **A reader** is a shell or an interpreter, known by its whole name, with a version behind it or not. `READERS` has for each
   the options that stand alone, those with a value and those with a text. The picture may come once the script or the text
   has come. An option that is in no list leaves it open what the next word is, and the entry is refused. So is one where a
   word that the reader would take has the name of a program of these tables: section 71.
4. **`env`** has a table of its own. What it starts is read like the first word; `-S` is taken apart.
   **A reader that an option names** (`flatpak run --command=sh APP -c ...`, `podman run --entrypoint sh IMAGE -c ...`) has its
   words behind something that is not its own: the picture may come once an option brought a text. In one word every option
   counts, in two words those of `GIVES`, for with any other it is open whether the next word is its value. Right behind the
   name stands the app or the image; an option there is refused, for nobody knows whose it is, and the message says to write
   `--command` or `--entrypoint` last (T-647). `env` and PowerShell are refused there. The price: `alacritty --command sh
   script.sh {path}` is refused and does no harm; `-e` does the same.
5. **Programs that make one text of all their words** (`ssh`, `watch`, `swaymsg`, `tmux`, `cmd` and others, `ALL_ONE`) get no
   picture, nor do those with so many ways to run what they are given that none is gone into (`deno`, `bun`, `npm`, `nu` and
   others, `MANY_WAYS`). PowerShell gets one behind `-File SCRIPT`, with nothing but known switches before it.

`{path}` right behind a shell or an interpreter is refused: the picture would be the script. `--print {path}` is fine for a
program that is no reader, for with many it prints the picture on paper. What the script or the text of the user's own does with
the word it gets is the user's: `sh -c 'sh "$1"' x {path}` runs the picture, and blik does not read the text.

**Programs of one name are not one program.** `awk` is gawk on Arch, mawk on Debian and the original one on macOS, and the two
pass over an option they do not know and go on. Where programs share a row, the row has only what all of them have.

**How the table was tried.** A test in the code gives each option of each reader the picture. Beside that a script, not part of
the repo, took every option from the help and the manual of the readers on the PC blik is made on, in pairs, in several orders
and with words that are a good value for some, asked the check, and ran what it let through in a sandbox with names that leave a
mark when they are read as commands. The same was done in a container with the shells and awks which that PC lacks.

**Nothing is deleted by its name alone** (`os::unchanged`). A move to another disk copies the file it opened; the original is
deleted only when the name still leads to that file, with the size and the times it had when it was opened. The PNG of an
edit that went back to the original's format is held to the same. Else both files stay, and the message names them. Between the
look and the deletion a moment is left that no system call closes.
The PNG of a program that was closed without a save (`open_with::after_close`) is looked at before the program starts and once
more before it goes. Another time means it was saved. The same time with another size or, on Unix, another time of its last
change of any kind means that somebody set the time again, or touched only its rights: it stays, and the message says so. Its
number is not asked for there (`written.rs`): a program is open for minutes, and a folder that is mounted over ssh
gets its numbers from the mount, which may give a file another one later.
The time of a copy is set on the open file, never by its name (`copy_opened`, T-644).

**The default app behind a path or another program** (`Entry::has_opener`): `/usr/bin/xdg-open` and `env A=1 xdg-open` go the
way of section 69, as the bare name does. In a text for a shell it is the user's own.

**The Windows test** has two shells there. The one with all rights makes a folder that only administrators write in, with its
access list from the first moment and a name nobody can guess, sends the files there, and deletes that folder; anywhere else it
only reads. The desktop's, without rights, copies the files into the test's folder, runs them, puts things back and deletes it.
That folder has a name that is always the same, so that a run that was broken off is found. It is made closed to other accounts;
one that is a link, belongs to somebody else or has the rights of the folder above is left alone, and nothing in it is believed.
What is put back are the values that the parts change, each by its whole name (T-644).

## 71. No word is passed over unasked (T-645, T-647; D-533, D-538) - BUILT 2027-01-01
**A program behind a window title called `sh`.** `foot --title sh ssh host tool {path}` starts `ssh`, and the check of section
70 took `ssh` for the script of a shell. A program's name can be the value of an option, so what stands behind a name of the
tables may be that program's script, text or file, or the program that is really started. Each place that passed over a word
had its own list of names to beware of, and some had none.
- **One function knows all tables** (`known`), and the loop that reads the words asks it too.
- **The words are a type of their own** (`Words`). Outside of that loop a word is taken only by one of its functions, and each
  asks whether the word may be a program (`program`): as a script, as an option's value or text, as a file, as the value in
  `--option=ssh`. A new place cannot forget to ask.
- **Three names are no doubt** (`Free`): that of a shell behind a text with a `$` in it (`sh -c 'tool "$1"' sh {path}`), since
  such a text uses the words behind it; that of an interpreter right behind `--command=sh` and its like, since there are
  images called `python`; and a script of the user's called `script` outside of a `bin` folder. A text with a `$` is a text
  and no program.
- **What it costs:** an entry whose script is called `watch` or `make`, a window title `sh` in front of `python tool.py`, and
  a shell's text without a `$` with the shell's name behind it are refused and would have done no harm.

The test puts each name of `ALL_ONE` and `MANY_WAYS` at each place among up to two other words and wants all of it refused.
Beside the repo the same was done with up to three words out of 34, for four spellings, and every line went through the check
of 0.8.11 too: none passes that was refused there.

**What an undo asks before it takes something away.** Size and time of writing tell a saved file from an untouched one, except
when a program saves as many bytes and sets the old time again.
- **A copy and an export are deleted** only when `Written::now` (`written.rs`) says so: size, time of writing and the time of
  the last change of any kind are as blik left them. A camera's card (exFAT), a folder mounted over ssh and Windows keep one
  time, or show one; there the bytes decide (D-544, 0.8.13). A copy is compared with its original, whoever wrote the copy
  last: as long as both are the same, nothing is lost with it. An export has a checksum. When its original is gone or was
  changed, a copy stays.
- **An edit in memory mode** writes the original over the file, and nothing keeps what lies there. Its record has a checksum
  of what the edit wrote, and the undo compares the content, which it reads anyway. The time of the last change would not do:
  an undo of a later edit writes the file and changes that time.
- **Right before an edit writes,** `os::unchanged` asks for the same file with the same times.
- **Trash mode, moves and renames** lose nothing: the file goes to the trash or back to its folder, whatever is in it.
