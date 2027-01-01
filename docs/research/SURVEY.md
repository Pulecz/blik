# blik - SURVEY

The competitive landscape and the steal/avoid sweep. Source: Arch Wiki
List_of_applications/Multimedia (local snapshot dated 2025-07-02). This file starts as the
raw enumerated inventory (the research backlog); each tool gets Steal/Avoid/relevance notes
filled during the Phase 1 sweep, and a per-tool living, dated RESEARCH_<tool>.md when
studied in depth. Verdicts land in DESIGN.md, not here.

Tags: [V] viewer, [O] organizer, [P] processor, [C] compressor, picker/palette. rel =
expected relevance to blik (high/med/low), filled during the sweep.

## Image viewers (43)
Framebuffer/console: fbi, fbv, fim, jfbview; terminal: timg, chafa, viu, kitty icat,
ueberzugpp (+ the yazi / ranger previewers) - STUDIED -> RESEARCH_terminal-viewers.md (kitty
graphics protocol is the target, sixel only on foot; blik's S4 re-scoped to a cull strip +
one `--print` verb).
Graphical (priority to study in bold intent):
- imv - lightweight, Wayland + X11, animated GIF, CLI. rel: HIGH. STUDIED ->
  RESEARCH_imv.md. Steal: two-level decoder abstraction (tri-state probe + async), trie bind
  engine + <Mod+Key> grammar, one state surface for title/overlay. Avoid: link-time
  two-binary backend swap, exec=system()+env-vars, wordexp.
- swayimg - Wayland/DRM, no toolkit, C++/MIT. rel: HIGH. STUDIED -> RESEARCH_swayimg.md.
  Steal: read-ahead thread + preload/history caches, self-probing decoder registry,
  virtualized gallery + inode+size thumb cache, fd poll loop. Avoid: DRM backend, compositor
  overlay, heavy Lua engine. Gap it leaves: no built-in file-op culling (blik's
  differentiator).
- nsxiv / sxiv - imlib2, X11, tiling-WM friendly, thumbnail mode. rel: HIGH. STUDIED ->
  RESEARCH_nsxiv.md. Steal: the cull INTERACTION model (keystroke -> action over
  marked-if-any-else-current) built NATIVE, marks + vim number-prefix, lazy EXIF-fast-path
  gallery. Avoid: compile-time config, spawn+stat-diff cull.
- feh - imlib2, X11, CLI, scriptable. rel: HIGH. STUDIED -> RESEARCH_feh.md. Steal:
  cull-loop semantics (file leaves folder -> drop+advance), format-specifier vocabulary
  (resolve to argv, no shell), FREEDESKTOP thumbnail cache (resolves O-4), `;`-hold
  in-place-mutate flag. Avoid: system() actions, hard unlink no-trash, X11 keysyms,
  wallpaper.
- qView - Qt, minimalist. rel: HIGH. STUDIED -> RESEARCH_qView.md. Steal: async
  neighbor-preload + cost-bounded cache + IN-FLIGHT HANDOFF (instant next/prev),
  cursor-anchored zoom + nearest/linear toggle, minimal-but-discoverable UX (no chrome,
  keyboard-live, info in title, errors on canvas); BEAT its gap with resume-last-session.
  Avoid: GUI options dialog, CPU-resample tier, auto-resize-to-image.
- nomacs - Qt, fast start, configurable panels, some editing. rel: HIGH. Also a strong
  ORGANIZER candidate (owner). STUDIED -> RESEARCH_nomacs.md. Steal: rate-to-cull (0-5 on
  number keys -> opt-in DB), grid as a file manager (range multi-select + drag-drop
  move/copy + trash-confirm + live filter), pattern-rename, fast-preview-first RAW. Avoid:
  XMP/EXIF write-back, DAM batch engine, TCP sync mesh, C++ plugin marketplace.
- PhotoQt - Qt, highly configurable. rel: MED.
- pqiv - GTK3, CLI, images inside archives. rel: HIGH. STUDIED -> RESEARCH_pqiv.md. Steal:
  two-phase backend (enumerate/decode) + archive-as-virtual-nodes (cbz), action-enum keymap
  (key->[actions] + contexts + chords), follow-mode (vimium thumb labels) + Unix glue
  (stdin/filelist/output-selection). Avoid: whole-archive-in-RAM + O(N^2) rescan, dlopen
  plugins, custom INI grammar, image-filter-pipe.
- qimgv - Qt, webm/mp4 via mpv. rel: MED (video-in-viewer idea).
- Ristretto - GTK/Xfce, lightweight. rel: MED.
- Viewnior - GTK, flip/rotate/animations, configurable mouse. rel: MED.
- Vimiv (GTK3/Python) and Vimiv Qt port - vim-like keybindings. rel: HIGH. STUDIED (Qt port)
  -> RESEARCH_vimiv-qt.md. Steal: key->named-command indirection + per-mode registry (the
  O-1 anchor), trie + count + which-key, marks-as-multiselect + %m + flat-text tags. Avoid:
  INI %% escaping, manipulate/editor mode, full miller-column library.
- shufti - saves/restores per-image zoom/rotation/window/pan in SQLite. rel: HIGH. STUDIED
  -> RESEARCH_shufti.md. Steal: central SQLite for opt-in per-image view state
  (zoom/rotation/pan) - but key by realpath + optional content-hash, versioned, orphan-GC,
  in XDG_STATE_HOME (O-5). Avoid: window-geometry persistence (Wayland), path-only keying,
  SQL string interpolation.
- Others: ImageViewer, CoreImage (Qt), Deepin Image Viewer, Ephoto (EFL), Eye of GNOME, Eye
  of MATE, GNOME Image Viewer, GPicView, Gwenview (Qt/KDE), ida (Motif), ImageFan Reloaded,
  image-roll (GTK/Rust), Koko (Kirigami), KuickShow, LaternaMagica (GNUstep), LxImage-Qt,
  meh (XLib), Mirage (PyGTK), mpv-gallery-view, Quick Image Viewer, Xloadimage, XnView MP
  (proprietary; viewer+browser+converter - the tool blik most wants to replace), Xviewer.

- oculante - Rust, notan/wgpu, edit stack + RAW/JXL/HEIF via crates; maintenance mode on
  winit 0.28 (aborts on native Wayland here, runs under Xwayland). rel: HIGH. STUDIED ->
  RESEARCH_oculante.md. Steal: turbojpeg lossless rotate, format breadth per crate. Avoid:
  the edit stack, the winit pin. Measured: 153 ms open, 87 ms next, 337 MB (BENCHMARKS.md).
- Loupe (GNOME) - Rust/GTK4 + glycin sandboxed decoders, moxcms color management, JXL/HEIF,
  no cull. rel: HIGH (the v0.9 recipe). STUDIED -> RESEARCH_Loupe.md. Steal: ICC -> sRGB on
  decode, magic-byte sniff, sealed-memfd zero-copy idea. Avoid: sandbox processes, no scaled
  decode. Measured: 248 ms open, 37 ms next, 271 MB.
- Emulsion - Rust, custom GL UI (gelatin), minimal viewer, DISCONTINUED. rel: LOW. STUDIED
  -> RESEARCH_Emulsion.md.
- swiv - sxiv fork on Wayland, dormant; marks + thumbnail mode. rel: MED. STUDIED ->
  RESEARCH_swiv.md.
- XnViewMP - proprietary (freeware) browser + viewer + batch + SQLite catalog, bundled Qt
  5.15, native Wayland since 1.5.2; the owner's prior tool. rel: HIGH (anchor). STUDIED ->
  RESEARCH_XnViewMP.md (manuals, installed files, forums). Steal: recent-target list in the
  move dialog, two named name-sorts, fullscreen's own fit, compare = one shared transform
  over <= 4 tiles. Avoid: the catalog DB, Thumb.db without limits, XMP write-back,
  dialog-only move. Gap it leaves: NO key-to-folder cull. Measured: 200 ms open (with
  splash), 99 ms next, 404 MB.
- IrfanView - proprietary Windows viewer, the "lightness" reference; F7/F8 preset-folder
  copy/move with no dialog + auto-advance; no ratings / compare / file-op undo. rel: HIGH
  (anchor). STUDIED -> RESEARCH_IrfanView.md (help + hotkeys). Steal: the no-dialog move.
  Avoid: nothing to port (Wine only).
- mcomix / YACReader - comic/archive viewers (cbz/cbr/cb7/pdf), double-page with the
  "portrait pair / landscape or cover alone" rule, extraction in viewing order. rel: LOW-MED
  (archive nodes post-1.0). STUDIED -> RESEARCH_mcomix.md, RESEARCH_YACReader.md.
- Whole-market overview 2026 (open + closed: FastStone, ACDSee, Honeyview, ImageGlass,
  JPEGView, Bridge, the cullers) with one matrix on blik's criteria:
  RESEARCH_landscape-2026.md.

## Image organizers / photo managers (17)
- nomacs - Qt, fast start; ORGANIZER surface: instance sync, EXIF/metadata panels, thumbnail
  preview, plugins, RAW/PSD loaders. rel: HIGH (owner-flagged for the browse/manage half;
  also under viewers).
- gThumb - GTK/GNOME, viewer+browser, some editing. rel: HIGH. STUDIED ->
  RESEARCH_gThumb.md. Steal: SELECTIONS (keyboard flag-buckets, Alt+n toss -> flush to
  target), CATALOGS (collections-without-a-DAM = ordered path-refs as a virtual folder), the
  FileSource one-trait-per-location abstraction. Avoid: sidecars
  + embedded write-back (the sidecar-sync tax in every copy/move/delete), import subsystem,
    editing batch tools.
- Geeqie - GTK, browser+viewer, RAW, fork of GQview. rel: HIGH (closest open tool to blik's
  culler). STUDIED -> RESEARCH_Geeqie.md. Steal: COLLECTIONS-as-nav-set (cross-folder path
  list), numbered MARKS + filter + set algebra, the SORT-BAR cull engine (target
  move/copy/trash + AUTO-ADVANCE + reversible UNDO), deferred write queue. Avoid:
  sidecar/XMP metadata, empty default keys, DAM sidebar panes.
- Phototonic - Qt, fast viewer+browser. rel: MED.
- PIC "Personal Image Catalogue" (froggy744/PIC, MIT, Rust + GTK4 0.10 / libadwaita 0.8;
  v1.0.3 2026-11-13, repo from 2026-09-03, 55 stars; the owner's pointer 2026-11-13) - READ
  2026-11-13 (README, Cargo.toml, AGENTS.md, docs/THEMES.md, docs/GALLERY_V2.md,
  docs/honeycomb-render-performance-2026-11-12.md): a Picasa / iPhoto style DAM, a SQLite
  library (rusqlite), albums, favourites, star ratings, search and filters, non-destructive
  edits kept as recipes, collages (grid, mosaic, "Smart AI"), SMB / NFS shares, import from
  cameras; Grid, Photo Wall, Masonry, Honeycomb, Bookshelf and Cover Flow layouts; AppImage
  + Flatpak; agent-built like blik (its AGENTS.md). Decoding: turbojpeg, image, heif-oxide
  0.1.0 (a pure-Rust HEIF / HEIC decoder over rust_h265, its crates.io line; blik uses
  libheif), rawler (RAW, as blik's T-053 read), lcms2, fast_image_resize, rayon. rel: MED
  for the UI side, LOW otherwise (a DAM: D-003 says blik is never one). Steal: its
  appearance themes (GTK CSS files with a metadata header, the theme id = the folder name, a
  community template; themes style widgets only, layout and behaviour stay in the app) and
  its gallery layouts as references for blik's UI/UX work (T-272); its measured render log
  (a hex-masked wall from 60 to 120 fps by pre-masking tiles on the CPU, idle CPU 354 % ->
  ~0 %: a layout knob in the generation key churned every cache, cf. blik's T-222). Avoid:
  the library database and import, edit recipes, albums (D-003). (R) for the themes' and
  layouts' look, read with T-272's audit.
- KPhotoAlbum - Qt/KDE, cataloging/annotation/search. rel: MED (culling/marks ideas).
- Shotwell - GTK/GNOME (Vala), photo organizer. rel: MED.
- digiKam - Qt/KDE, heavy DAM + editing plugins, RAW. rel: LOW-MED (skim only; blik is not a
  DAM).
- Others: Fotema, Frogr (Flickr), GNOME Photos, Hydrus (tag/search), Memories (elementary),
  Pantheon Photos, PhotoPrism (Go/TensorFlow server), Pix (two entries), Rapid Photo
  Downloader (importer).

## Image processing (12)
Console: CairoSVG, dcraw (RAW ref), G'MIC, GraphicsMagick, ImageMagick, waifu2x. Graphical:
Converseen (Qt batch convert/resize), CropGUI (GTK lossless JPEG crop/rotate), ImPPG,
PosteRazor, Switcheroo (GTK convert+resize), XL Converter (modern formats). rel: HIGH for
the batch convert/resize/crop tools (Converseen, CropGUI, Switcheroo, XL Converter,
ImageMagick as a reference for operations); informs O-2.

## Image compression / optimizers (12)
Console: Guetzli, jpegoptim, optipng, oxipng (Rust, multithreaded), pngcrush, pngquant
(lossy), zopflipng. Graphical: Curtail (GTK), Halftone (dithered lossy), Image Optimizer
(Vala/GTK), OptiImage, Trimage (Qt). rel: HIGH for the batch compress path; oxipng is a
candidate crate/backend (O-2).

## Color pickers and palettes (20) - last / maybe
ColorGrab, Color Palette, colorpicker, Color Picker (Pantheon), Contrast, Coulr, Deepin
Picker, delicolour, Eyedropper, Gcolor3, GPick, hyprpicker (Wayland/wlroots), KColorChooser,
Kontrast, MATE Color Selection, Pick, Pigment (palette extractor), PrestoPalette, sxcs,
xcolor (Rust). rel: LOW for blik core; Pigment (extract palette from an image) is the only
one adjacent to a viewer.

## Video file tools (searched 2026-10-24, T-118 .. T-122)
Searches in DESIGN 1. (R) = named, not read yet.
- LosslessCut (mifi/lossless-cut, GPL-2.0 per GitHub) - READ 2026-10-24
  (src/renderer/src/hooks/useFfmpegOperations.ts). A keyframe cut is `-ss A -i FILE -t D`
  with `-avoid_negative_ts`, the seek before the input; rotation is
  `-display_rotation:v:0 (360 - degrees)` before the input, on a stream copy; "smart cut"
  re-encodes only the head up to the first keyframe and joins it by concat. Taken: the
  copy-cut and rotation forms (no code). Not taken: smart cut (blik's exact cut re-encodes
  the whole range).
- mpv-webm (ekisu/mpv-webm, MIT) - READ 2026-10-24 (src/formats/gif.moon, webp.moon). Encodes
  through mpv itself; GIF = `split`, `palettegen`, `paletteuse=diff_mode=rectangle`; WebP =
  libwebp, `compression_level=6`, `loop=0`. Taken: the palette chain and the WebP options.
- mpv-cut (b1scoito/mpv-cut) (R); giffer (defaultxr/giffer, archived, `l` `l` then `g`) (R);
  mpv-gif-generator (DanSM-5) (R); Avidemux (the Arch package, filter / re-encode / split)
  (R).

## Video previews in a grid (searched 2026-10-25, T-125 S23)
Searches in DESIGN 1. (R) = named, not read yet.
- thumbfast (po5/thumbfast, MPL-2.0) - READ 2026-10-25 (thumbfast.lua). The closest in method:
  one headless mpv per file, spawned once and driven over IPC; on files of 30 s or more
  `--hr-seek=no` and `seek T absolute+keyframes` first, an exact seek about 0.1 s later;
  `--vd-lavc-skiploopfilter=all`, `--vd-lavc-fast`, `--vd-lavc-threads=2`,
  `--demuxer-readahead-secs=0`, `--demuxer-max-bytes=128KiB`, `--hwdec=no`,
  `--sws-scaler=fast-bilinear`; raw BGRA to a file (`--ovc=rawvideo --of=image2 --ofopts=update=1`).
  Taken for S23's libmpv approach: the kept core, the keyframe seek, the skipped loop filter,
  `vd-lavc-fast`, the small demuxer buffers.
- Jellyfin trickplay (jellyfin/jellyfin) - issue #11336 READ 2026-10-25 (not the code):
  `-skip_frame nokey` before `-i` with the `fps` filter and `-vsync passthrough` ran 110x faster
  (2.2 -> 244 frames a second, a Ryzen 7950X3D); closed by PR #11511 (R); QSV and CUVID ignore
  `skip_frame`. Taken for S23's libav approach: decode keyframes only.
- ffpreview (irrwahn/ffpreview, BSD-3-Clause) - READ 2026-10-25 (ffpreview.py): its `iframe`
  method is `select=eq(pict_type\,I)` after the decoder, so every frame is decoded. Not taken.
- Lxna (omnius-labs/lxna; a file manager whose "Dynamic Thumbnail Preview" cycles several frames
  of a video, the closest in feature): the repository is gone (404, 2026-10-25); the surviving
  copy gitter-badger/lxna (MIT, C#, 2019) holds only a list of video extensions
  (ThumbnailCacheStorage.cs), no video code. READ; nothing to take.
- ffmpegthumbnailer (Arch extra 2.3.1, one frame per file) (R); kdegraphics-thumbnailers /
  ffmpegthumbs (KDE, one frame) (R); gst-thumbnailers (R). Thunar's request for frames on hover
  (Xfce bug 15148) was closed WONTFIX: "a separate thumbnailing service" (READ, the bug page).

## Big pictures on limited RAM (searched 2026-10-25, T-142 S24)
Searches in DESIGN 1. (R) = named, not read yet. Findings in RESEARCH_big-pictures.md.
- vipsdisp (libvips/vipsdisp, MIT) - READ 2026-10-25 (src/tilesource.c). The closest in method:
  libvips's viewer; a PNG opened for random access goes to a temporary uncompressed file, zoom
  levels by subsampling, visible tiles drawn in the background (`vips_sink_screen`).
- libvips (libvips/libvips, LGPL-2.1-or-later) - READ 2026-10-25 (foreign/spngload.c,
  foreign/foreign.c): non-interlaced PNG streams row by row; random access to a source over
  100 MB goes through a temporary file.
- glycin / Loupe (GNOME/glycin, MPL-2.0 OR LGPL-2.1-or-later) - READ 2026-10-25: PNG decoded
  whole with no image-crate limits, inside a sandbox limited to 80 % of available memory;
  `FrameRequest` clip / scale honoured by SVG only.
- nomacs - READ 2026-10-25: `maxImageAlloc` 2048 MiB, at most half the RAM, configurable.
- qView - READ 2026-10-25: Qt 6's allocation limit raised to 8 GiB; whole decode.
- swayimg - READ 2026-10-25: whole decode (`png_read_image`), no limit.
- pngtile (qmsk/pngtile: PNG decoded once to a memory-mapped uncompressed file) (R);
  Subsampling Scale Image View (davemorrissey, Android: a low-resolution base plus region-decoded
  tiles) (R); Tessera (bentleypark, Compose Multiplatform) (R).

## Video players for the bench (searched 2026-11-05, T-147)
Searches in DESIGN 1. D-183 names the three to measure beside mpv; the rest are rows only.
- Celluloid 0.30 (celluloid-player/celluloid, GTK, libmpv) - READ 2026-11-05 (man page; a
  headless run): `--mpv-input-ipc-server=` gives mpv's JSON IPC. RESEARCH_video-players.md.
- Haruna 1.9.0 (invent.kde.org multimedia/haruna, Qt / KDE, libmpv) - READ 2026-11-05
  (src/mpv/mpvitem.cpp, src/utilities/pathutils.cpp; a headless run): startup custom commands
  set `input-ipc-server`. KDE bug 513689: slower than mpv at held-key seeks on 8K (R).
- VLC 3.0.24 (videolan/vlc) - READ 2026-11-05 (`vlc -H`, the rc help, a headless run): the
  rc socket's `stats` (displayed / lost frames), no A/V sync number.
- Clapper, Dragon Player, Showtime, Totem, Parole, SMPlayer, MPlayer, Kodi (the Arch
  packages) (R); OpenBenchmarking's mpv test profile (unsynchronized 1080p decode fps) (R).

## libmpv embedders (searched 2026-11-13, T-257, D-306)
Searches in DESIGN 1. (R) = named, not read yet. How each draws: RESEARCH_libmpv.md section 10.
- Celluloid (celluloid-player/celluloid, GTK 4) - READ 2026-11-13 at b40b26a (celluloid-model.c,
  celluloid-controller.c): GtkGLArea's framebuffer on the main thread, no wait for the shape.
- mpvqt (invent.kde.org libraries/mpvqt, Haruna's libmpv item) - READ 2026-11-13 at 8a4d1ae
  (src/mpvrenderer.cpp): Qt Quick's render thread, a new framebuffer object per size.
- qimgv (easymodo/qimgv, Qt 6 image viewer, video through libmpv; the owner's repo has it as
  `custom/qimgv`) - READ 2026-11-13 at 3127a2d (plugins/player_mpv/src/mpvwidget.cpp): the
  closest to blik in kind; renders by hand while minimized against vo_libmpv's timeout.
- ImPlay (tsl0922/ImPlay, ImGui + GLFW) - READ 2026-11-13 at 3f00139 (source/window.cpp,
  player.cpp, mpv.cpp): its own video thread, one context under a mutex, storage respecified
  in place before every render, `report_swap` after the UI's swap.
- media-kit (media-kit/media-kit, Flutter; Harmonoid's player) - READ 2026-11-13 at c533e44
  (media_kit_video/linux/video_output.cc, texture_gl.cc): an isolated EGL context per player, an
  EGLImage to Flutter, a new framebuffer and texture per size.
- mpv-examples (mpv-player/mpv-examples) - READ 2026-11-13 at e0d1a84 (libmpv/sdl/main.c).
- mpv.net (Windows, mpv's own window), mpv-android, REX-Player (Android), KikoPlay, harmonoid
  (on media-kit), betterplayer (Flutter), baka-mplayer (Arch extra), stax76/awesome-mpv (a list)
  (R).

## Libraries for an own video path (searched 2026-11-13, T-260, DESIGN 32)
Searches in DESIGN 1. (R) = named, not read yet; read when S32 / S33 start (after the public
release, D-306).
- libplacebo (Arch 7.360.1, mpv's renderer for gpu-next) - headers READ 2026-11-13 (opengl.h,
  utils/libav.h, utils/libav_internal.h): an OpenGL backend on a given EGL context, vaapi frames
  mapped as dmabufs by `pl_map_avframe`. The renderer of DESIGN 32.
- ffmpeg-next (crates.io 9.1.0, Rust bindings to libav*) (R).
- rsmpeg (crates.io 0.18.0+ffmpeg.8.0, Rust bindings to libav*) (R).
- libplacebo-sys (crates.io 0.1.0, FFI to libplacebo) (R).
- ffcine-libplacebo-sys (crates.io 0.4.0, FFI to libplacebo, its description: Vulkan backend) (R).

## Several videos in one window (searched 2026-11-06, T-160 S27)
Searches in DESIGN 1. (R) = named, not read yet. None found plays several libmpv render
contexts in one window; S27 measures that path itself.
- GridPlayer (vzhd1701/gridplayer, GPL-3.0, Python / Qt, libVLC) - READ 2026-11-06
  (vlc_player/instance.py, multiprocess/process_manager.py, vlc_player/rgb_buffer.py,
  params/static.py, settings.py). The closest in feature: any number of videos in one grid
  window. Its method: libVLC instances in worker processes, 4 players per process by default
  (`player/video_driver_players`); `VLC_HW` (the default: VLC draws into each cell's own
  native window) or `VLC_SW` (RGB32 frames through shared memory, painted by Qt), each with a
  single-process variant (`_SP`, the default in one build); every player its own audio output
  (`--aout=pulse,any`). Taken for S27: the comparison is one process against several, and
  every tile's sound is its own stream (the owner's "all with sound").
- coomplexer (PyPI, MIT): one mpv process per tile, the screen split into a grid of windows,
  commands to all over mpv's IPC (R; read from its PyPI page only).
- grid-player (info-beamer/grid-player): video walls over several screens (R).
- raspi_watch (chessleensingh/raspi_watch): a 2 x 2 wall of mpv windows (R).
- MultiViewer for F1 (f1multiviewer-bin, Arch custom repository, closed source): several
  streams, each in its own window; its player not checked (R).
- mpv's own `--lavfi-complex` with `xstack`: several inputs composed by ffmpeg filters into
  one output, one mixed audio; no tile can seek or pause on its own (R).

## The tiles by mouse (searched 2026-11-24, T-364 .. T-367)
Searches in DESIGN 1. (R) = named, not read yet. The ask: every tile action by mouse, a bar
for the window, buttons in each tile, a way to reorder the tiles (DESIGN 40).
- Madamiru (mtkennerly/madamiru, MIT, Rust / iced 0.6.0) - READ 2026-11-24 at 6f1f269
  (src/gui/player.rs `overlay` and the players' views, src/gui/grid.rs, src/gui/app.rs). The
  closest: pictures, animations and videos in one grid of players. Each player's buttons show
  while the pointer is over it (no timeout), over a dimmed cell: at the top the media's kind
  (opens its folder, the path as tooltip), shuffle to another file, close; in the middle mute,
  a big play / pause, loop or shuffle; at the bottom the seek bar and times. Groups drop out
  below set sizes (top under 100 px wide, middle under 150 x 100, the times under 150 x 60).
  Each group of players has its own bar (add a player, split across or down, pause / mute the
  group, shuffle, settings, close); the window's bar pauses / mutes / shuffles all, jumps every
  player's position, opens and saves a playlist (the layout with its sources) and links the
  players' controls.
- GridPlayer (vzhd1701/gridplayer, GPL-3.0, Python / Qt, libVLC and now libmpv) - READ again
  2026-11-24 at 6a21be4 (widgets/video_overlay.py, settings.py, tile_editor.py) for its
  controls: a title bar on each tile (its place in its list "3/12" opening the list, cell
  bigger / smaller, fill the space, fit the video, lock the tile, close) and a bottom bar (play /
  pause, the time, the seek bar, next, volume), a volume bar down the right; hidden after 3 s
  (`playlist/overlay_timeout`); Single Mode shows one big and pauses the others
  (`playlist/pause_background_videos`, on by default); tiles are swapped by dragging one onto
  another with a modifier key held, in its grid editor. No menu bar: the rest is a right-click
  menu.
- uosc 5.13.0 (tomasklaen/uosc, LGPL-2.1; mpvtender's copy) - READ 2026-11-24
  (elements/Volume.lua, elements/TopBar.lua, main.lua's options): in a tile the top bar is off
  (blik's cores are not fullscreen and keep their border, `top_bar = 'no-border'`); the volume
  is a 40 px column 20 px in from the right edge, centred between the top and the controls, at
  most 8 x 40 px tall or 80 % of that height, so a top-right button row clears it only in a
  tall tile or when it ends left of that column.
- Stash Multi-View (ordureconnoisseur/stash-multiview, a Stash plugin): up to 16 scenes, click
  to pause, middle click to mute, scroll to seek, a seek bar and volume per cell (R).
- FlexPlayer (ricmsd/flexplayer, Electron): a grid of videos, play / stop, mute and loop per
  video (R).
- Interactive Video Grid (quan-1.gitbook.io, HTML / JavaScript): several videos viewed and
  "recomposed" with the mouse (R).
- ZVideoGridPlayer (GitHub topic multi-video, Windows, Python / OpenCV / Tkinter): a masonry
  layout resized from 8 edges (R).
- multiMPV (goodfella47/multiMPV): up to 9 videos in one window over mpv (R).
- Cinema (marm00/cinema): a command-line multiviewer for mpv with saved layouts, typed commands,
  no buttons (R).

## Compare encodes of one clip (searched 2026-11-10, T-215)
Searches in DESIGN 1. (R) = named, not read yet. The ask: ffmpegger's CRF trial (DESIGN 27),
several encodes of one scene in step, the owner picks.
- pixop/video-compare (GPL-2.0, C++14, FFmpeg libraries + SDL2; AUR `video-compare`) - READ
  2026-11-10 (README.md, src/playback_timing.h, src/video_compare.cpp); cloned into reference/
  and read again 2026-11-11 at cc23e74 (src/playback_navigation.h, playback_seek.h,
  video_filterer.cpp, video_compare.cpp's main loop): a 50-frame buffer per side carries every
  back-step and the buffer loop, the sides pop together only on a pass none had to catch up
  (DESIGN 27). The closest in
  feature: a reference on the left against one or more renditions on the right
  (`video-compare ref.mp4 r1.mp4 r2.mp4`, the active right switched in the UI, so two shown at
  once), a slider split or `-m hstack|vstack`, play in step, playback speed, an in-buffer loop
  (forward or ping-pong), frame step forward, back only within its frame buffer, zoom to the
  pixel under the mouse, a subtraction mode, HDR tone-mapped to sRGB the same way for both
  (500-nit peak by default), a VMAF calculator; no sound, a seek resyncs at the nearest
  keyframe. Its method: its own demux / decode / filter / convert threads and queues per
  side, one main loop that shows a pair only when their timestamps agree within 0.8 of the
  smaller frame duration (`is_in_sync`). Take: the in-step test by timestamps, one tone-map
  for all sides. Avoid for blik: its own decoders (blik plays through libmpv, D-164, D-179);
  no several renditions on screen at once, no labels beyond names, no controller, no pick.
- RadCod3/ezcomp (no licence file, Python / PySide6, python-mpv, macOS first) - READ
  2026-11-10 (src/ezcomp/edr_render.py). The closest in method: two libmpv cores
  (`vo=libmpv`, `hwdec=auto-copy`, `keep-open`, the same `tone-mapping=bt.2390` on both)
  rendered into offscreen framebuffers and composed by one shader (A/B toggle, split wipe,
  difference). Its sync: on pause, read the master's `estimated-frame-number`, then `seek
  ((index + 0.5) / fps) absolute exact` on both; a frame step and a seek are exact seeks to an
  index; while playing the two run unchecked (its README plans "master/follower realtime
  sync"). Take: the paused lockstep by an exact seek to a frame index, one tone-map by the
  same options. Avoid: unchecked playback.
- GNOME Identity (YaLTeR/identity on gitlab.gnome.org, GPL-3.0, Rust / GTK 4, GStreamer;
  Arch extra `identity`) - READ 2026-11-10 (src/player.rs, src/window.rs). Compares several
  versions of an image or video, one shown at a time or in a grid. Its method: every file's
  playbin is added as a source to ONE parent pipeline, so one clock drives all and one seek or
  frame step acts on all; a new source is seeked to the pipeline's position. Take: one clock
  for all, a newly added clip seeked to the current position. Avoid for blik: GStreamer (blik's
  videos are libmpv's).
- vivictorg/vivictpp (Vivict++, GPL-2.0, C++, libav + SDL + ImGui; from SVT's vivict) - READ
  2026-11-10 (README.md, src/ list): subjective comparison of encodings of one source, a split
  screen under the mouse, its own decoders kept in step (`AVSync.cc`), VMAF and frame-size
  plots. Take nothing new beyond video-compare's; its own decoders, as video-compare.
- HMS97/VideoComparisonTool (Python): zoom, a top-down and a vertical flash (R).
- ugai/narabemi (C# / WPF, MIT, FFmpeg 4.4, Windows) - READ 2026-11-13 (its README): "Video
  playback synchronization is not frame-accurate, not perfect".
- vork/Framewise (macOS, Swift / Metal / AVFoundation), SuTanTank/VideoCompare,
  jfleezy23/frame-player (WPF / Avalonia), jayriddle warpdiff (a web page), kacperkan's
  video-comparison demo (Hugging Face, cached frame navigation), Supra Player and GrayMeta Compar
  Pro (commercial) (R), named by the 2026-11-13 search (T-257).
- simpajj/comp-r, happyh/video-comparison-tool (JavaScript, a browser): two videos with a width
  slider (R).
- vMyth/video-compare (Tauri, React, FFmpeg): synchronized playback, trim, side-by-side export
  (R).
- dechamps/HDRCompare: libavfilter chains for SDR against HDR, run in mpv (R).
- TetzkatLipHoka/VideoCompareGUI (Pascal): a GUI over pixop's video-compare (R).
- Kinovea (C#, Windows): two videos synchronized for sport analysis (R).
- SKV89's Video Compare Tool (Windows, bundles mpv), EncCompare (paid, a 2 x 2 grid with
  PSNR / SSIM / VMAF), Beamr VCT (commercial): licence unchecked or closed (R).
- 4KVCD/VideoMetricsLab (C++): metrics only (VMAF, SSIMULACRA2, Butteraugli), no viewer (R).

## Colour management in viewers (searched 2026-11-10, T-052)
Searches in DESIGN 1. (R) = named, not read yet.
- glycin / Loupe (GNOME/glycin, MPL-2.0 OR LGPL-2.1-or-later) - READ 2026-11-10
  (glycin-core/src/icc.rs): the closest; moxcms with its default options, every embedded profile
  converted (no sRGB skip), grey to a gamma 2.2 grey, CMYK to sRGB, no CICP path; the rows split
  across the available threads.
- Geeqie (R; colour-managed through lcms2, the search's claim); eog (R; a 2010 bug: no embedded
  profile read); Cyan (prepress viewer, GPL) (R); jpgicc (lcms2's utilities: convert a JPEG by its
  profile) (R); GIMP and darktable (editors, convert on open) - out of scope.

## BRISQUE (searched 2026-11-10, T-199)
Searches in DESIGN 1. (R) = named, not read yet.
- OpenCV contrib's quality module (opencv/opencv_contrib, Apache-2.0; installed as opencv
  5.0.0-13 with the LIVE model files) - READ 2026-11-10 (modules/quality/src/qualitybrisque.cpp):
  grey to 0-1, two scales (bicubic half), MSCN with a 7 x 7 Gaussian of sigma 7/6, AGGD fits by
  a 0.001 grid over gamma, 36 features, range-scaled to -1..1, an RBF SVR, clamped to 0..100.
  The reference T-199 compares against (`cv2.quality.QualityBRISQUE`).
- bukalapak/pybrisque (GPL-3.0, Python, LibSVM; MATLAB-like nearest resize) (R);
  rehanguha/brisque (Python, OpenCV) (R); krshrimali/No-Reference-Image-Quality-Assessment-
  using-BRISQUE-Model (C++ / Python, LibSVM) (R); chaofengc/IQA-PyTorch (R); EadCat/NIQA (R);
  utlive/BRISQUE (the authors' MATLAB) (R); libsvm 3.37 (Arch extra) (R).

## Strip pages (searched 2026-11-11, T-113, spike S30)
Searches in DESIGN 1. (R) = named, not read yet.
- MechTechnology/SmartStitch (MIT, Python) - READ 2026-11-11 (core/detectors/pixel_comparison.py
  at 8a80e75): stitches webtoon raws and cuts them again at rows whose neighbouring pixels differ
  by at most a threshold, scanning up from a target height, then down; any safe row, not a page
  edge. S30's gutter finder is the same flat-row test and fails alone on flat page content.
- njean42/kumiko (licence "other", Python + OpenCV) - READ 2026-11-11 (lib/page.py at 9d587ae):
  panels on one page from a Sobel edge map, contours and the gutters between panels; a panel
  question, not a strip's pages.
- lvl1scans/SmartStitchLite (R); beshralghalil/stitchtoon-gui (MIT) (R); charlespfan/webtoon-tailor
  (splits on pure white / black bands) (R); RedJam01/ManhwaStitch (R); jsneij/paneldet (MIT,
  gutter cutting) (R); YOLO panel detectors (mosesab/YOLOV12-Comic-Panel-Detection,
  farahzadieng/Comico) - ML, out of scope.

## RAW previews (searched 2026-11-10, T-053)
Searches in DESIGN 1. (R) = named, not read yet. Spike S7 measures the three readers D-286 names.
- rawler (dnglab/dnglab, LGPL-2.1, Rust, 0.8.0; HEAD e98ce45 2026-11-10) - READ 2026-11-10
  (rawler/src/decoders/mod.rs, cr3.rs): a decoder per format with `thumbnail_image`,
  `preview_image` and `full_image`, each returning a decoded `DynamicImage` (the image crate's
  JPEG decoder, not libjpeg-turbo); CR3's preview is the `PreviewBig` track's sample. Avoid:
  about 30 direct dependencies (rayon, serde, toml, chrono, libflate, memmap2, ...).
- libopenraw (gitlab.freedesktop.org/libopenraw, LGPL-3.0-or-later, Rust since 0.4.0, still
  alpha-14; HEAD f18f7c8 2026-10-04; Arch extra has the C 0.3.7) - READ 2026-11-10
  (src/rawfile.rs): `thumbnail_sizes()` lists each embedded preview by its long side,
  `thumbnail(size)` picks the smallest at least that big, else the biggest smaller one. Avoid:
  an alpha; nalgebra, rayon, jxl, jpeg-decoder pulled in.
- LibRaw (Arch extra 0.22.3, installed; libraw.org; LGPL-2.1 or CDDL-1.0) (R):
  `libraw_unpack_thumb` / `simple_dcraw -e`, the library Geeqie, nomacs, swayimg and libvips
  link for RAW.
- exiftool (`-b -PreviewImage` / `-JpgFromRaw`) (R); dcraw (`-e`, Arch extra 9.28) (R); exiv2
  (`-ep`, installed 0.28.9) (R); raw_preview_rs (LibRaw linked statically) (R); rsraw (LibRaw
  bindings) (R); rawloader (pedrocr, decodes the sensor data, no previews) (R); nom-exif (EXIF
  only) (R); raw-preview-extractor (PHP, a TIFF / ISO-BMFF walk without decoding) (R); LibRaw's
  RawPreviewExtractor (R).

## Comic readers (searched 2026-11-06, T-086)
Searches in DESIGN 1. (R) = named, not read yet. mcomix, YACReader and pqiv are rows above
(STUDIED).
- zathura-cb (pwmt/zathura-cb, Zlib, C, the zathura plugin; Arch extra) - READ 2026-11-06
  (zathura-cb/document.c, render.c, utils.c). The closest in method: system libarchive with
  `archive_read_support_filter_all` + `archive_read_support_format_all`; the page list is the
  archive's regular files whose extension a picture loader knows, sorted by a case-folded
  file-name collation (numbers in order); each page read by opening the archive again and
  reading forward to that name. Avoid: it decodes every page's header at open to learn its
  size (a long book opens slowly); no encrypted-archive check (a failing read shows nothing).
- Komikku (GNOME, Python / GTK; Arch extra): a manga reader for online sources plus local
  cbz / cbr (R).
- Evince (GNOME document viewer; Arch extra): opens cbr / cbz as documents (R).
- Comical (C++ / wxWidgets, GPL-2.0): cbr / cbz, password-protected archives; old (R).
- ACBR, binarynonsense's Comic Book Reader (Electron, Flathub): cbz / cbr / cb7 / pdf / epub,
  ComicInfo.xml editing (R).
- CDisplayEx (Windows, discontinued per AlternativeTo) (R).
- pynocchio (mstuttgart/pynocchio, Python / Qt): a minimalist comic reader (R).
- Kaori (riyaniii/Kaori, Python): a desktop comic reader (R).
- Sequential (chuchusoft/Sequential, Objective-C, macOS) and OpenComicOSX (SwiftUI, macOS):
  macOS only (R).
- fbpdf (aligrudi/fbpdf, C): a framebuffer viewer for pdf / djvu / epub / cbz (R).
- Web readers: jangrewe/cbreader, afzafri/Web-Comic-Reader (JavaScript, cbr / cbz / cbt in a
  browser) (R).

## UI / UX of viewers (searched 2026-11-14, T-272)
Searches in DESIGN 1. (R) = named, not read yet. PIC, Loupe, gThumb, Gwenview, qView, nomacs,
qimgv and vimiv are rows above; their look is read in T-272.
- GNOME HIG "overlaid controls" and Loupe's control visibility (GNOME Teams/Design/app-mockups
  issue 85, per the search's summary: the header bar stays, only the on-screen controls hide;
  good for touch, less for a pointer) (R).
- KDE HIG (develop.kde.org/hig): principles, no viewer pattern; Gwenview's thumbnail bar is in
  its handbook and bug tracker (bugs 445203, 479216, 508393) (R).
- Koko (KDE "Image gallery application", Arch extra 26.08.3, GPL-2.0-or-later): the gallery a
  2026-09 KDE forum thread proposes as Gwenview's replacement ("Photos: a proposed replacement
  for Gwenview") (R).
- COSMIC Viewer (pop-os/cosmic-viewer, GPL-3.0-only, Arch extra 1.11.0: "Image viewer for the
  COSMIC desktop environment") (R).
- ImageGlass (d2phap/ImageGlass, C#, Windows; the most starred viewer in `gh search repos "image
  viewer"`, 14960) (R), for its themes.
- Photo cullers on GitHub: ShotSieve (cfelicio), teststrip (prime-radiant-inc, Apache-2.0),
  fyf-photo-culler (MIT), PickShot (igz0, MIT), keepers (skykery, AGPL-3.0), swift-cull-mac
  (RXNova); 2 to 15 stars each (R), for their cull screens.
- Viewnior, immagine (mfnch/immagine) and ojo (peterlevi/ojo): older minimal-chrome and
  browse-first viewers the web search named (R).
- "Image viewers 1" (slides dated 2026-03-26, mirror.vpsfree.cz/videohrach): viewers' input and
  rendering compared (R).

## Command palettes (searched 2026-11-15, T-332)
Searches in DESIGN 1. (R) = named, not read yet. No Linux image viewer with a fuzzy palette
was found; vimiv-qt's `:` command line is a row above (RESEARCH_vimiv-qt.md: `<colon>` enters
COMMAND, tab completion, a history per mode).
- Rerun's `re_ui` CommandPalette (rerun-io/rerun, crates/ui_tools/re_ui/src/command_palette.rs
  660 lines and fuzzy.rs 280 lines, commit b2cc69cb2f): READ, the closest (egui, a palette
  over a command enum). A modal box; the query split at spaces, every word must match, any
  order, smart case, scored by `nucleo_matcher`; groups ordered by their best score, each cut
  with "+ N more"; the shortcut right-aligned in its row; a command that cannot run is shown
  unselectable with a tooltip; Up / Down / Enter, Esc closes, the state reset when it opens.
  Patterns only, no code taken (spike rule).
- nucleo-matcher 0.3.1 (helix-editor/nucleo, MPL-2.0, which blik's deny.toml allows): the
  matcher Rerun uses (R).
- fuzzy-matcher 0.3.7 (skim's matcher) and sublime_fuzzy 0.7.0 (crates.io) (R).
- iced_palette 0.1.1 and gpui-command-palette 0.1.0 (crates.io): palettes for other Rust
  toolkits (R).
- OmaCraft/omacraft-ui (Apache-2.0, 0 stars): shared chrome with a command palette on egui (R).
- egui-command, egui-command-binding, egui-shadcn, oxiui and facett-menu: egui crates the web
  search named for commands, bindings and menus (R).
- Textual's command palette (Textualize/textual; ctrl+p, fuzzy, in a terminal UI) (R).
- pal, fsel and rnk: palette and launcher tools the web search named (R).
- VS Code's command palette UX guidelines (code.visualstudio.com/api/ux-guidelines), SAP's and
  SaaSFrame's pattern pages: how rows are named, ordered and shown with their keys (R).
- A r/suckless thread wishing for nsxiv driven through fzf: the only viewer wish found (R).
- mpv 0.41.0 (installed /usr/share/doc/mpv/input.conf, read): its own menu on ctrl+p and MENU
  (`script-binding select/menu`), its console on the backtick, `:` unbound.
- fzf, skim, rofi, wofi, fuzzel and bemenu (Arch extra): launchers outside an application, not
  a palette inside one; named for their matching only (R).

## Libraries loaded at first use (searched 2026-11-20, T-347)
Searches in DESIGN 1. (R) = named, not read yet.
- gdk-pixbuf's loader modules (GNOME/gdk-pixbuf, gdk-pixbuf/gdk-pixbuf-io.c, master): READ,
  the closest. One module per format, listed in loaders.cache, opened with `g_module_open`
  (lazy, local) at that format's first use. One entry symbol, `fill_vtable`, fills the
  format's vtable. A module that cannot load fails that format alone, with "Unable to load
  image-loading module: PATH: <dlerror>", and the program runs on. DESIGN 37's shape.
- Qt image format plugins / kimageformats (KDE frameworks/kimageformats CMakeLists.txt,
  master; qtbase qlibrary.cpp, 6.8): READ. `kimg_jxl` is a plugin .so linked to libjxl,
  built only when libjxl is found. A plugin whose library is missing does not load; Qt says
  so only under `QT_DEBUG_PLUGINS`, and the format is absent. That silence is what blik
  avoids with a named paused line.
- glycin (GNOME, Loupe's loaders; docs.rs glycin 3.x / 4.0 README): (R). Sandboxed loader
  processes per loader, configured by MIME type, the texture back through a memfd. Not
  taken: a process boundary per picture (DESIGN 37.3).
- Implib.so (yugr/Implib.so README): (R). Generated stubs that dlopen the real library at
  the first call. Not taken: trampolines over every symbol (DESIGN 37.3).

## Event logs of desktop apps (searched 2026-11-26, T-394)
Searches in DESIGN 1. (R) = named, not read yet.
- mpv `--dump-stats` (man mpv 0.42; common/stats.c, TOOLS/stats-conv.py): READ, the closest. Raw
  timestamped samples of mpv's own timers, the file truncated each run, "useful for debugging
  only". Not taken: blik keeps days of daily use, appended and capped (DESIGN 43.5).
- mpv's stats overlay (stats.lua): (R). On-screen pages, frame timings on page 2; no file.
- sysprof 51.0, heaptrack 1.5.0 (Arch packages): (R). Profilers for a run a developer starts.
- Chromium about:tracing / Perfetto (chromium.org trace-event docs): (R). Startup traces to a file
  on a flag; uploads behind privacy filters.
- AVFoundation playback metrics (Apple WWDC 2024 session 10113): (R). Per-stall events and a
  session summary (stall count); the shape of the digest's summary.
- Adobe media analytics, Emby's stall guide: (R). A stall as playback progress stopping when
  it should go on, apart from a pause.

## Out of scope - raster editors (for reference only)
GIMP, Krita, Pinta, MyPaint, Drawing, KolourPaint, AzPainter, mtPaint, Pixelitor,
PhotoFlare, and the annotation tools (Satty, Swappy, Gradia). blik defers all pixel/color
editing to these.

## Licences and code reuse (D-159, T-089)
Read from each clone in reference/, not from a package description. Under D-159, "copy"
means the code may be copied with its notices; "per case" means only with the owner's yes,
because it would make blik GPL-3.0-only. T-089 slice 1 (2026-10-13) and slice 2
(2026-11-14): every viewer of T-089's round 2 has its row; a program read later adds one.

| program | licence, from its source | evidence | reuse |
|---|---|---|---|
| swayimg | MIT | LICENSE; `SPDX-License-Identifier: MIT` in 167 files | copy |
| pqiv | GPL-3.0-or-later | pqiv.c:7-9 ("either version 3 ... or (at your option) any later version") | copy |
| nomacs | GPL-3.0-or-later (3rdparty/libqpsd LGPL-2.1-or-later) | ImageLounge/src/DkCore/DkActionManager.cpp:14-16 | copy |
| qView | GPL-3.0, no "or later" grant | LICENSE; no header in src/, nothing in the README | per case |
| Loupe | GPL-3.0-or-later | Cargo.toml; SPDX in 49 files | copy |
| glycin | MPL-2.0 OR LGPL-2.1-or-later | Cargo.toml; LICENSE-MPL-2.0, LICENSE-LGPL-2.1 | copy |
| Geeqie | GPL-2.0-or-later | SPDX in 60 files of src/ (284c855) | copy |
| gThumb | GPL-2.0-or-later | meson.build:4 `'GPL2+'`; src/lib/jpeg/jmemorydest.c:10-11 | copy |
| nsxiv | GPL-2.0-or-later | main.c:6-9 | copy |
| swiv | GPL-2.0-or-later | main.c:8-10 | copy |
| vimiv-qt | GPL-3.0-or-later | vimiv/version.py:95-98 | copy |
| mcomix | GPL-2.0-or-later | mcomix/__main__.py:4-8 | copy |
| YACReader | GPL-3.0, no "or later" grant | README.md:14-16; COPYING.txt the GPL-3.0 text | per case |
| emulsion, oculante, oxipng | MIT | Cargo.toml | copy |
| feh | MIT-style | COPYING:4 | copy |
| imv | MIT-style | LICENSE:3 | copy |
| shufti | BSD-2-Clause | LICENSE:1 | copy |
| Qt image plugins (qView's WebP / JPEG) | GPL-3.0-only / LGPL-3.0-only | `pacman -Qi qt6-imageformats` | LGPL parts copy |
| IrfanView | proprietary (Irfan Skiljan) | irfanview.com, "Freeware for non-commercial use" | behaviour only |
| XnView MP | proprietary (XnSoft) | xnview.com/en/xnviewmp/#license | behaviour only |

D-159's own list stays the rule for programs without a clone here: proprietary viewers are
behaviour only, AGPL is per case, unrar never.

## Positioning / market gap

### Why are there SO MANY image viewers?
The Linux image-viewer space fragments the way the terminal-file-manager space does
(ranger/nnn/lf/yazi/ vifm) - and for parallel reasons (analogy drawn from the ds project's
analysis of that space). Forces:
1. LOW BARRIER. "Put an image on screen" is a weekend project (decode + a textured quad), so
   anyone mildly dissatisfied writes their own. (A file manager's hard parts - live shells,
   safe recursive ops - deter casual rewrites, part of why mc endured.)
2. INDEPENDENT AXES (a matrix, not chaos): LAYOUT/job - single-image viewer
   (mpv/feh/swayimg) vs grid browser (gThumb/Geeqie) vs tag-organizer/DAM
   (digiKam/Shotwell/nomacs); INTERACTION CULTURE - keyboard/ vim/CLI (feh/nsxiv/vimiv/imv)
   vs GUI/mouse/DE (Gwenview/gThumb/nomacs/XnViewMP). Orthogonal -> every cell is occupied.
3. TOOLKIT / DE LOCK-IN (image-specific, no FM equivalent): GTK vs Qt vs EFL vs no-toolkit,
   each bound to a desktop; and the X11 -> WAYLAND transition orphaned most of them (the
   vast majority are X11-era; almost none are Wayland-native - swayimg, imv). Toolkit +
   display-server churn alone spawns a fresh generation.
4. FORMAT PULL (RAW/HEIF/comic/SVG/video) drags tools in different directions.
5. SCOPE OVERREACH ("natural home" test, from ds): a viewer's home =
   view/riffle/cull/light-edit/batch, DELEGATING content-work. Tools fragment by bolting on
   editing (nomacs) or DAM (digiKam/Shotwell) - or by staying too thin (feh: no cull, no
   GPU). Everyone draws the boundary differently -> more tools.

### Is there an "mc of image viewers"? No - that is blik's opening.
mc dominates the orthodox-dual-pane FM niche so thoroughly it needs no alternative; the FM
fragmentation is everyone else serving other niches. The image space has NO such single
"good one" for the fast-viewer- culler niche - and the feature-set blik wants is SPLIT
across tools, none combining them:
- mpv *.png - fastest riffle, but no zoom/rotate/cull/edit; not an image tool.
- swayimg - fast, Wayland-native, no-toolkit - but VIEWER-ONLY; cull is left to Lua scripts.
- feh / nsxiv - fast, keyboard, scriptable cull - but X11, imlib2/CPU, no GPU, dated
  formats, cull = shell-out.
- XnViewMP - the closest FEATURE shape (view+browse+convert+light-organize) - but
  PROPRIETARY, heavy, slow, X11/cross-platform-generic, no Wayland-native path.
- nomacs / gThumb / Gwenview - open, capable browsers - but Qt/GTK-DE-bound, mouse-leaning,
  editor/DAM- drifting, no fast keyboard cull loop.
- Geeqie - the CLOSEST open tool to blik's culler (collections + numbered marks + a sort-bar
  move/copy/ trash-to-target engine with auto-advance + undo) - but GTK/X11, heavier,
  marks/ratings ship with NO default keys for set/clear/filter only (bare digits DO toggle
  marks - RESEARCH_Geeqie.md, corrected 2026-08-29), central gq.xmp metadata dir by default,
  sidecars optional. SUPERSEDED 2026-08-29 (RESEARCH_landscape-2026.md + BENCHMARKS.md):
  that intersection is NOT empty - swayimg is fast + light + Wayland-native + GPU + open and
  leaves only the built-in cull to Lua. blik's one unique leg is the numbered-target cull
  loop with undo in the same binary as a virtualized grid and a folder tree. And measured,
  blik 0.4.1 is neither the fastest to open (slowest of seven) nor light (heaviest); it ties
  for fastest next-image. The "mc of image viewers" opening is real; the speed claim is a
  debt.

### Most-similar programs (and how blik differs)
- XnViewMP - closest by FEATURE shape (the owner's prior tool). blik differs: open, native
  keyboard cull loop (XnViewMP has none - Alt+M opens a dialog), no closed unknown stack.
  NOT "faster" as of 0.4.1: XnViewMP opens in 200 ms with its splash, blik in 269
  (BENCHMARKS.md); RSS 404 vs 498. ("Open XnViewMP-lite for Wayland, minus the DAM/editor
  bloat.")
- Geeqie - closest by CULL WORKFLOW. blik differs: Wayland/GPU + egui (not GTK), central-DB
  (not sidecars), sensible default cull keys, lighter.
- swayimg - closest by SPEED + Wayland-nativeness, and the bar blik has to meet: 139 ms open
  / 40 ms next / 179 MB vs blik's 269 / 40 / 498 (BENCHMARKS.md). blik differs: built-in
  cull/grid/tree/light-edit vs viewer-only + Lua (its gallery since 2.5 is a real thumbnail
  mode, though).
- Photo Mechanic / FastRawViewer / Narrative / AfterShoot - closest by PURPOSE
  (culling-native). blik differs: moves files instead of flagging into XMP, no RAW decode
  (embedded preview in v0.9), no compare yet (v0.9), open source, Linux.
  RESEARCH_culling-tools.md.
- nomacs - closest by ORGANIZER surface. blik differs: keyboard-first cull loop, no
  editor/DAM drift, GPU/Wayland.

### blik's honest position
blik is a PERSONAL tool that composes one workflow the owner already wants but no single
tool provides: mpv's riffle SPEED (measured: yes, 40 ms next-image ties the best) +
XnViewMP's CULLING + IrfanView's LIGHTNESS (measured 2026-08-29: NOT yet - 498 MB and the
slowest open; ROADMAP v0.8) + swayimg's WAYLAND-nativeness, GPU-accelerated, with a BUILT-IN
keyboard cull loop (marks / flag-buckets / collections -> move/copy/trash to targets,
auto-advance, undo), TOML config + language-agnostic scripting, opt-in central-DB state (no
sidecars). NOT a DAM, NOT an editor - that discipline is the point. The differentiator is
narrow and concrete (native cull loop + Wayland-GPU + open), like ds's (live per-pane
shells + NAS-awareness) - not "prettier." What every existing viewer SIDESTEPS rather than
solves: swayimg sidesteps cull (punts to Lua), XnViewMP sidesteps open + key-to-folder cull
(it is native Wayland and, measured, not slow), feh/nsxiv sidestep
GPU/modern-formats/Wayland, nomacs sidesteps the fast keyboard cull loop, the pro cullers
sidestep moving files at all. blik solves that one intersection - and owes the speed it
promised.

Success bar is modest and honest: ~5 users who share the owner's preferences and accept the
vibe-designed / LLM-coded origin. Credibility path: the vibe-coded prototype is a spike; a
clean human rewrite from the source (the planned final step) is what makes it trustworthy.
blik need not be a market disruptor - filling one empty intersection for a handful of
kindred keyboard-driven Wayland users is the whole goal, and that is enough.

And success is broader still: even if blik ITSELF gains no users, if the code is FORKED,
REUSED, or clean-room REIMPLEMENTED into a better fast+lite viewer (by a human, from
scratch, learning from the scanned landscape), that is a win too. blik can be a throwaway
2026-vibe-coded spike whose lasting value is a distilled REFERENCE DESIGN - "every
open-source viewer scanned; this is the best-of-2026 we can do" - value independent of
blik's own adoption. The planned clean human rewrite from the source is itself the first
such reimplementation.

### Audit note (2026-08-28) - SUPERSEDED 2026-08-29
Superseded by DESIGN sec 2 + BENCHMARKS.md (kept as the record).
A second-model review of this section against the corpus (DESIGN sec 7 "Research gaps"): (1)
"almost none are Wayland-native - swayimg, imv" holds only for no-toolkit clients; every
GTK4 (Loupe, gThumb) and Qt6 (Gwenview, qView, nomacs, vimiv-qt) app is a native Wayland
client and GPU-rendered, so the "Wayland-GPU" leg of the intersection is weaker than
written. (2) "faster" (vs XnViewMP, mpv) is asserted, never timed; XnViewMP and IrfanView,
the anchors of this section, have no RESEARCH file. (3) The culling-native tools (Photo
Mechanic, FastRawViewer, Narrative Select, the darktable / digiKam light tables) and the
Rust / GPU peers (oculante, Emulsion, Loupe, swiv) were not studied; "the intersection is
EMPTY" has not been checked against them. The honest position above (a personal tool, ~5
users, a reference design) stands; the stronger claim is downgraded to a hypothesis until
the v1.0 research re-check (ROADMAP).
