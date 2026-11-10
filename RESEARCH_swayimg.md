# RESEARCH: swayimg

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-10-13 (round 2 section only). Changelog: 2026-11-11 RAW previews flipped to
HAVE (0.6.84, T-053, journal 0294); 2026-10-13 round 2 (T-089): the JPEG XL, WebP and JPEG
loaders read, licence MIT confirmed per file; 2026-10-08 on-disk thumbs flipped to HAVE
(T-015, journal 0095); 2026-09-01 recursive flipped to HAVE (v0.5.1);
2026-09-01 natural sort flipped to HAVE (v0.5 default); 2026-08-26 written; 2026-08-29
unfrozen (rule change); 2026-08-29 refreshed (blik status vs v0.4.1 + rulings, citations
re-checked, measured section added, gallery section corrected). 2026-09-01 blik
memory-budget / decode-to-fit lines superseded (v0.4.2, journal 0024).
- Source read: `reference/swayimg/` (full clone, HEAD aafed37 2026-08-23 = tag v5.5 + 18),
  docs (README/USAGE/CONFIG/TIPS) + full `src/` tree; installed 5.5-1 (Arch): `man swayimg`,
  /usr/share/doc/swayimg/{CONFIG,USAGE,README}.md, /usr/share/swayimg/swayimg.lua. All
  file:line below are relative to the clone and were re-read 2026-08-29. The binary was NOT
  launched for this pass.
- License: MIT. GUARD: everything below is DESCRIBED BEHAVIOR and feature IDEAS only. No
  code was copied and none may be. Architecture notes describe mechanism for learning, not
  for transcription.
- Upstream: github.com/artemsen/swayimg. Language: C++ (C++20/23) since the single "Total
  overhaul of project" commit b5ec101 (2026-03-04) that also introduced Lua config, released
  as v5.0 (2026-03-15, "configuration format has changed, it is now a Lua script"); before
  that C. Meson build. Maintenance state (GitHub API, 2026-08-29): ACTIVE - v5.0 2026-03-15,
  v5.1 03-25, v5.2 04-09, v5.3 06-18 (JP2/XBM, IPTC/XMP, RAW thumbs, drag-and-drop), v5.4
  06-21, v5.5 2026-07-26 (imagelist order / loop / thumbnail-reload / broken-image crash
  fixes); last push 2026-08-29; 9 open issues, 0 open PRs, 708 stars. Gallery mode: first
  commit c883372 "Add initial gallery mode support" 2024-07-21, shipped in v2.5 2024-07-24.

## What swayimg is
A lightweight Wayland/DRM-native image viewer, no GUI toolkit, with viewer + slideshow +
gallery modes and a large Lua scripting surface. It is the closest existing tool to blik's
viewer half, the one the owner already likes, and now the fastest native-Wayland opener on
the bench rig (sec Measured). Key architectural fact: it is a PURE-CPU software renderer
(wl_shm ARGB8888 buffers, no EGL/GPU anywhere) and is still fast.

## Verdict legend
`blik: HAVE / PARTIAL / MISSING (evidence). PROPOSED: ADD <slice> | REJECT why | POST-1.0 |
KEEP.` Slices = the 2026-08-28/29 rulings (v0.5 ... v1.0, post-1.0).

---

## 1. Modes
- Viewer / Slideshow / Gallery [src/appmode.hpp:20-24], switchable at runtime: Enter toggles
  viewer<->gallery, `s` slideshow [src/defaults.cpp:44-56,292-303; man swayimg KEYS]; forced
  via `-v/--viewer`, `-g/--gallery`, `-s/--slideshow` [src/main.cpp:178,183,188]. NOTE: `-v`
  is VIEWER MODE, not version; version is `-V/--version` [src/main.cpp:178-181,264-271;
  USAGE.md:28-32]. Single-image is the default when given a file. blik: HAVE (viewer + grid
  with Enter toggle since v0.3, slideshow `s` with `[view] slideshow_secs`/`slideshow_loop`,
  `--grid` start flag). PROPOSED: KEEP.

## 2. Image list + navigation
- Sort orders: None / Alpha / Numeric (natural, the default) / Mtime / Size / Random, plus
  reverse [src/imagelist.hpp:18-25,98,213; src/defaults.hpp:34-35]. blik: HAVE (`[view]
  sort` = natural (the default since v0.5, as swayimg's) | name | mtime | size +
  `sort_reverse`). PROPOSED: KEEP; ADD random as ruled (PLANNED navigation).
- Recursive directory reading and "adjacent" (auto-add siblings of the opened file) are two
  booleans, BOTH default OFF [src/imagelist.hpp:216-217; src/imagelist.cpp:475,506;
  src/defaults.hpp:36-37; CONFIG.md:471,481]. Consequence measured on the bench: `swayimg
  FILE` yields a ONE-image list with no next image unless `-e
  "swayimg.imagelist.adjacent=true"` is passed. blik: HAVE adjacent behaviour by default
  (`blik FILE` lists the folder - principle 2); recursive HAVE (v0.5.1: `-r` / `[view]
  recursive`, off by default; adjacent-folder loads post-1.0). PROPOSED: KEEP; blik's
  default is the right one for a folder viewer.
- Directions: First / Last / Next / Prev / NextParent / PrevParent (the file's
  "next_dir/prev_dir") / Random, plus a signed-distance overload [src/imagelist.hpp:28-36;
  src/imagelist.cpp:380]. blik: PARTIAL (next/prev/first/last with auto-repeat;
  next_dir/prev_dir/random PLANNED). PROPOSED: KEEP the ruling.
- Inputs: files, dirs, stdin (`-` rewritten to a pseudo-path), `exec://<cmd>` (decode a
  command's stdout through a pipe reader), `-f FILE` newline list
  [src/application.cpp:246-247; src/image.hpp:26-28; src/imageformat.cpp:139;
  src/main.cpp:193]. blik: MISSING (all three; not ruled). PROPOSED: POST-1.0 for `-f` and
  stdin (cheap, but the TUI/`--print` post-1.0 CLI work is where they belong); REJECT
  `exec://`.

## 3. Viewer: scale / position / zoom / pan
- Scale modes: Optimal (100% or fit-down) / FitWindow / FitWidth / FitHeight / FillWindow /
  RealSize / Keep (hold the scale across images); nine anchor positions; autocenter and
  list-loop both default true [src/viewer.hpp:20-27,31-41; src/defaults.hpp:73-74]. blik:
  HAVE fit/fill/actual/width/height (`0` / shift+0 cycle), zoom + pan, zoom to cursor;
  MISSING Optimal and Keep. PROPOSED: ADD `keep` (hold scale + position across next/prev) as
  a v0.9 compare-view sibling - it is the poor man's compare while riffling and is a few
  lines once view state is a struct; Optimal = a real gap: blik's fit DOES upscale small
  images (blik-core view.rs:44-57 `base_scale` has no 1.0 clamp), so "fit but never enlarge"
  is MISSING - ADD as the `[view]` fit default question for v0.8 (one `min(1.0)`; swayimg,
  feh --scale-down and XnViewMP fitLarge all default to no-upscale).
- Zoom/pan are `double scale` + position state in the viewer, fed to the renderer, not
  inside it. Pinch gesture supported (`pinch_factor` per mode). blik: HAVE. PROPOSED: KEEP;
  pinch = POST-1.0 (no touch hardware on the owner's rig).
- Antialiasing toggle `a`: separable Magic Kernel Sharp 2013 resampler with int16
  fixed-point kernels [src/defaults.cpp:73-78; src/render.cpp:126,140-141,192]. blik: N/A
  (GPU sampler). PROPOSED: KEEP; the ruled v0.8 nearest/linear-by-zoom toggle is blik's
  equivalent; MKS only matters for the post-1.0 `--no-gpu` softbuffer path.

## 4. Viewer: transforms + export
- Rotate 90/180/270 and flip h/v physically transform the decoded frame pixmaps in memory,
  never the file [src/image.cpp:24-43; src/viewer.cpp:134-139]; export() writes the current
  frame through the PNG encoder [src/imageformat.cpp:421-432]. blik: PARTIAL (view rotate +
  EXIF orientation HAVE; view flip MISSING; write-back MISSING = v0.6 structural edit ruled:
  crop, rotate/flip write-back lossless JPEG where possible, resize, single convert).
  PROPOSED: KEEP; add a view-only flip alongside the v0.6 flip write-back (same key,
  `[cull]`-style arm decides whether it touches disk - DESIGN to decide).
- Backgrounds: window = solid colour or Mirror / Extend / Auto (Auto = mirror for landscape,
  extend for portrait; the slideshow default), both blurred; a chessboard behind image
  transparency [src/viewer.hpp:44-48; src/viewer.cpp:495-514; src/render.hpp:40-51;
  src/defaults.hpp:78-81,111]. blik: MISSING chessboard (v0.8 ruled). PROPOSED: KEEP; REJECT
  extend/mirror/auto blur (CPU-only eye candy).

## 5. Marking + culling (THE key gap)
- Insert = mark toggle: `bool mark` on the image entry, in-memory only, drawn as an icon
  [src/image.hpp:22; src/defaults.cpp:57-59; src/appmode.hpp:133]. Delete = SKIP: removes
  the entry from the list, file untouched [src/defaults.cpp:60-67]. Real file operations are
  left to the user's Lua: TIPS.md binds Delete to `os.remove(image.path)` [TIPS.md:35-47].
  v5.0's release note calls this "marking mode". Nothing moves or copies files; nothing
  undoes. blik: HAVE - the differentiator, shipped v0.2: marks `m`/shift+m, bare 1-9 MOVE
  current-or-marked to `[targets]` slot N + advance, shift+1-9 COPY, Delete = XDG trash,
  Shift+Delete permanent, `u` single-level batch undo with exact positions, ARM-LOCK `c`,
  collisions + EXDEV handled, async with the list updated directly, HUD. PROPOSED: KEEP;
  runtime targets = v0.5 (tree "set target N", targets.toml). The one swayimg detail still
  worth having: list-SKIP (hide an entry without touching disk) as a PLANNED marks-slice
  verb, since "drop this from my riffle" is not "trash it".

## 6. Gallery / thumbnails (corrected 2026-08-29)
- Gallery mode since v2.5 (2024-07-24; commit c883372). Enter toggles viewer<->gallery,
  Insert marks the selected thumbnail, `+`/`-` (and Ctrl+wheel) resize thumbs at runtime,
  `f` fullscreen, `t` text layer [man swayimg KEYS "Gallery"; USAGE.md:111;
  src/defaults.cpp:328-356].
- Virtualized: the layout `scheme` holds only visible tiles [src/layout.cpp:50-102;
  src/layout.hpp:35,109-110]. CORRECTED: there is NO extra "cache margin" in the layout (the
  2026-08-26 text claimed one); the invisible-thumb MEMORY cache is a separate count. Aspect
  fit/fill/keep, selection border colour/size, selected scale, mark icon colour, a file-icon
  placeholder [src/gallery.hpp:19-23; src/gallery.cpp:382-410].
- Thumbnails on a ThreadPool, queued alternately forward from the selection and backward
  from its predecessor (bidirectional fan-out), bounded by the visible range unless
  `preload` is on; invisible thumbs kept up to `cache` [src/gallery.hpp:224,249-251;
  src/gallery.cpp:421-468]. Fragile detail: with preload off the counter underflows to
  SIZE_MAX and only the visible-range check stops the fan-out [src/gallery.cpp:435-456].
- Persistent thumbnail cache `pstore`: PNGs under `$XDG_CACHE_HOME/swayimg` (else
  `~/.cache/swayimg`) at `<root>/<absolute source path>`, i.e. the cache tree mirrors the
  filesystem; each PNG carries inode + size metadata compared on load; OFF by default
  [src/gallery.cpp:32,534-597; src/defaults.cpp:481-509; src/defaults.hpp:134]. NOT the
  freedesktop thumbnail spec.
- Lua config namespace is `swayimg.gallery.*` in 5.5, fields: aspect, thumb_size,
  padding_size, border_size, selected_scale, window_color, unselected_color, selected_color,
  border_color, hover, pstore, pstore_path, preload, cache, embedded_thumb, mark_color,
  pinch_factor [src/luaengine.cpp:1549-1765; /usr/share/doc/swayimg/CONFIG.md:157-187
  (installed 5.5); /usr/share/swayimg/swayimg.lua:606-683]. `embedded_thumb` is honoured
  only by the libraw decoder [src/formats/raw.cpp:94; src/imageformat.hpp:201]. blik: HAVE
  virtualized grid (v0.3), Thumbnailer worker pool (`[perf] thumb_workers` 6), in-memory 256
  MiB thumb cache, click/double-click/right-click mark, cull from the grid; on-disk thumbs
  HAVE since 0.6.24 (T-015, D-112 = freedesktop cache, NOT swayimg's path-mirror PNG store,
  off by default); RAW
  embedded thumbs HAVE (0.6.84, T-053, journal 0294). PROPOSED: KEEP; the inode+size (blik:
  mtime+size, per the freedesktop spec) invalidation key is the part to carry into O-4;
  blik's Thumbnailer already takes its window in priority order nearest-the-viewport-first
  with the center never evicted (blik-core thumbs.rs:10-19, 42-44, 104-107) - HAVE, nothing
  to add.

## 7. Metadata + info overlay
- EXIF/XMP/IPTC read via exiv2 [src/imageformat.cpp:23,312-338]; orientation fixed centrally
  after decode [src/imageformat.cpp:225-226,470-485]; templated text overlay with tokens
  {name} {dir} {path} {size} {sizehr} {time} {format} {scale} {list.index} {list.total}
  {frame.*} {meta.* = any exiv2 tag}, four corner blocks [src/text.hpp:20-26,31-46;
  CONFIG.md:889-903]. blik: PARTIAL (`i` overlay with `[info] fields` =
  name/index/path/dims/format/size/mtime/zoom/rotation/frame; EXIF orientation via
  kamadak-exif; no XMP/IPTC, no `{meta.*}`). PROPOSED: KEEP; `{meta.*}` = POST-1.0 with
  EXIF-date sort (the same exif read serves both); free-position corner blocks REJECT (one
  overlay, one place).

## 8. Config + keybinding model
- Config is Lua `init.lua` resolved over XDG_CONFIG_HOME / XDG_CONFIG_DIRS / HOME / etc-xdg
  [src/luaengine.cpp:178-210]; per-mode `on_key` / `on_mouse` / `on_signal` /
  `on_image_change`, global `on_window_resize` / `on_initialized` / `on_redrawn`,
  `bind_reset`, `defer(secs, fn)` on a timerfd, SIGUSR1/2 through eventfds
  [src/luaengine.cpp:577-650,1920-1997; src/fdevent.cpp:45;
  src/application.cpp:86-87,568-576]; key strings parse as "Ctrl+Shift+x" but the parser
  splits on `+`, `-` AND space, so the minus key must be spelled `minus`
  [src/input.cpp:67-125, esp. 94]; LuaBridge is vendored under src/external
  [src/external/luabridge/LuaBridge.h; src/luaengine.cpp:321]. `-e/--execute LUA` runs a
  chunk AFTER init.lua, so it overrides config (the bench relies on this)
  [src/main.cpp:247-250; src/application.cpp:64-65; USAGE.md:57-58]; `--appid` has an
  undocumented `-a` short form [src/main.cpp:251]. blik: HAVE TOML config with `[keys]`
  tables per surface (`[keys.tree]` v0.5), `blik init` template, typo warnings; scripting
  MISSING (post-1.0 IPC/hooks O-3; owner ruling: config = TOML, Lua = scripting only,
  later). PROPOSED: KEEP; REJECT Lua-as-the-config-engine (v5.0 shows the cost: a 2000-line
  binding layer, deprecated aliases like `switch_image` -> `select` inside one minor series
  [swayimg.lua:688-698]); ADD an `--execute`-style CLI override for config keys ONLY if
  benchmarking needs it (blik's private config dir already serves the harness - so REJECT
  for now).

## 9. Extras (mostly out of scope)
- Overlay mode: floating window matched to the focused window via Sway (SWAYSOCK) or
  Hyprland IPC [src/compositor.cpp:182-186,211,343]. blik: REJECT (compositor-specific).
- DRM/KMS backend for the TTY [src/ui_drm.hpp:11-13; meson.build:131]. blik: REJECT
  (Wayland-first).
- Drag-and-drop OUT to other apps via wl_data_source (text/plain + uri-list) on right-drag
  [src/ui_wayland.cpp:162-172]. blik: MISSING; drag-IN v0.8 ruled, drag-OUT not ruled ->
  POST-1.0.
- Formats: 21 decoders in src/formats/ - avif(libavif) bmp dicom exr(OpenEXR) farbfeld
  gif(giflib) heif(libheif) jp2(openjp2) jpeg(libjpeg) jxl(libjxl) png(libpng) pnm qoi
  raw(libraw) sixel(libsixel) svg(librsvg) tga tiff(libtiff) ttf(freetype) webp(libwebp)
  xbm; eight are dependency-free and always built [meson.build:85-119,299-306,320-356].
  blik: narrower by design (JPEG/PNG/GIF/WebP/AVIF/HEIF/SVG; JXL v0.9; RAW v0.9
  embedded-first; TIFF/EXR/PSD/DICOM NOT). PROPOSED: KEEP.

---

## Architecture notes (mechanism only - for blik's own implementation, written fresh)
- Event loop: one `poll()` over a pollfd vector [src/application.cpp:363-382]; events are
  std::variant structs [src/appevent.hpp:12,16-60]; the queue COALESCES redraws - a pending
  WindowRedraw at the tail swallows the next and is kept last [src/application.cpp:210-221].
  -> blik: egui's reactive repaint (0 % idle, 0 % occluded measured) already gives this;
  nothing to add.
- Backend seam: abstract `Ui` with exactly `lock_surface() -> Pixmap*` and
  `commit_surface()` [src/ui.hpp:89,94]; the Wayland UI is ONE ARGB8888 wl_shm buffer,
  `wl_surface_frame` throttled, an atomic `drawn` flag with wait/notify; no EGL symbol
  anywhere in src [src/ui_wayland.cpp:753-787,826; src/ui_wayland.hpp:143,216]. -> blik:
  this is the post-1.0 `--no-gpu` softbuffer path in one paragraph. The bench makes the
  trade-off concrete: swayimg maps its window at 107 ms, blik at 191 ms (wgpu/winit init) -
  the v0.8 startup perf debt.
- Renderer: multithreaded CPU rasterizer, visible height split into row bands at
  MIN_PIXELS_PER_THREAD = 300*300 [src/render.cpp:15,67-98]; NN or MKS; zoom/pan/rotate are
  caller state.
- Decoder registry: formats self-register into a priority-sorted list; decode() walks it in
  order and takes the first non-null [src/imageformat.cpp:204-211,359-366,470-485]; input is
  mmap-backed [src/imageformat.cpp:119]. CORRECTED: `check_signature()` is NOT a universal
  probe - about ten of 21 decoders use it, the rest let their library try and fail, so this
  is a try-everything loop in priority order, not signature dispatch. -> blik: v0.8
  magic-byte sniff should be a real sniff (`infer`-style header table), then ONE decoder -
  not swayimg's loop.
- Image model: `Image = frames(Pixmap + duration)` + meta; `ImageEntry` = {index, path,
  mtime, size, bool mark, bool removed} as shared_ptr [src/image.hpp:21-23]; `ImageList` =
  vector + path map, add() dedupes/sorts/reindexes [src/imagelist.hpp:207-208;
  src/imagelist.cpp:159-172,506,545-566]; a decode failure while switching drops the entry
  [src/viewer.cpp:102-105].
- Prefetch: a DEDICATED std::thread separate from the render pool; bounded `preload`
  (forward, default 1) and `history` (default 1) deques; lookup order preload -> history ->
  decode [src/viewer.hpp:261-274,299,332-335; src/viewer.cpp:429-455;
  src/defaults.hpp:84-85]. -> blik: HAVE the same shape with radius 3 both ways (hence 498
  MB RSS vs swayimg's 179 MB - the v0.8 [2026-09-01 v0.4.2 SUPERSEDES the radius-3 / 512 MiB
  mechanism: `[perf] cache_mb` (default 256) caps the cache, the radius is derived 1..8 from
  it and the current entry's size, neighbours are cached at FIT size (fast_image_resize),
  full-res re-decoded on demand when zoomed past fit; headless --selftest RSS on the 16 MP
  folder 506 -> 150 MB, windowed numbers pending the next bench - journal 0024] `[perf]
  cache_mb` debt; swayimg's 1+1 default is the low end of the same dial).
- Gallery: see sec 6. FS monitor: inotify on the PARENT directory, masks CLOSE_WRITE /
  CREATE / DELETE / MOVE + DELETE_SELF / MOVE_SELF, one fd in the poll loop
  [src/fsmonitor.cpp:50,85-95,120-147]. -> blik: post-1.0 inotify watch, this is the model.
- Input: per-mode `map<Input, callback>`; Input parses keyboard/mouse/signal names
  [src/input.cpp:67-125].

## Measured on this rig (2026-08-29)
Published row (bench/results/2026-08-29-desktop.md, harness 4315d80; Ryzen 9 9950X3D, sway
1.12, 3440x1440, 16 MP JPEG; warm N=20, cold N=10; ms): swayimg 5.5 window mapped 107,
open-to-pixels warm 139 / file-cold 147 = the FASTEST NATIVE-WAYLAND opener of 7 viewers
(only feh, an X11 client under Xwayland, is quicker at 118), next-image 40, idle CPU 0 %,
RSS 179 MB (second lowest after feh's 81). Command line used: `swayimg -e
'swayimg.viewer.default_scale="fit"; swayimg.text.visible=false; swayimg.decoration=false;
swayimg.overlay=false; swayimg.imagelist.order="alpha"; swayimg.imagelist.adjacent=true'
FILE` (adjacent=true because the 5.5 default gives a one-image list); grid runs used `-g -e
'... swayimg.gallery.pstore=false ...' DIR`. `swayimg -v` (= `--viewer` with no file; `-V`
prints the version, verified) SEGFAULTED (rc 139) on this box: in 5.5 `-v` is `--viewer`
(force viewer mode), NOT version - so the crash is "viewer mode with no file argument", the
version flag is `-V`. UNSETTLED: whether `-V` prints cleanly here and whether `-v FILE` also
crashes were not tested (the binary was not launched for this pass). blik 0.4.1 on the same
rig: mapped 191 / open 269 / cold 300 / next 40 / idle 0 / RSS
498. Reading: no-toolkit CPU present wins the first 130 ms of startup outright; once open,
next-image is a tie.

## Top 5 mechanisms to steal (mechanism, not code)
1. `keep` scale mode (hold scale + position across images) - the riffle-compare trick blik
   lacks (sec 3).
2. List-SKIP as a verb distinct from trash (sec 5) for the PLANNED marks slice.
3. Prefetch = dedicated thread + bounded preload/history deques (sec Architecture) - blik
   has it; swayimg's 1+1 default is the memory-discipline end of the `[perf] cache_mb` dial.
4. Inode(mtime)+size invalidation key for the on-disk thumb cache (sec 6) -> O-4, on the
   freedesktop layout not swayimg's path mirror.
5. inotify on the parent directory, one fd, four masks (sec Architecture) -> post-1.0 watch.

## Reject / overkill for blik
DRM backend; compositor-IPC overlay; Lua as the config engine (LuaBridge + alias churn); 21
exotic decoders (DICOM/EXR/JP2/TTF/SIXEL breadth); CPU-only mirror/extend/auto blurred
backgrounds; `exec://` inputs; try-every-decoder probing; the path-mirror pstore instead of
the freedesktop cache.

## Round 2 (2026-10-13, T-089): the JPEG XL, WebP and JPEG loaders
Source: reference/swayimg/ (HEAD aafed37). Licence MIT: LICENSE, and an
`SPDX-License-Identifier: MIT` line in 167 source files. Under D-159 the code may be copied
with its notice.
- **JPEG XL through libjxl** [src/formats/jxl.cpp]:
  - one decoder with libjxl's resizable parallel runner [:38-45];
  - the thread count is sized per picture, from `JxlResizableParallelRunnerSuggestThreads`
    on the picture's size once the basic info is known [:107-110];
  - output RGBA8 in native endianness [:51-54];
  - events: basic info, frame and full image only [:41-43]. It never asks for the colour
    encoding, so no ICC or colour management happens in the loader.
  - For T-082: libjxl through jpegxl-rs should get the same runner sizing; that is part of
    what swayimg's 142 ms against blik's 289 ms (12 MP, journal 0149) measures.
- **WebP through libwebp's animation decoder, static pictures too** [src/formats/webp.cpp]:
  - `WebPGetFeatures` first [:33];
  - then `WebPAnimDecoder` with `use_threads = true` and `MODE_BGRA` for every WebP
    [:39-50], so one path for still and animated pictures.
  - For T-083: libwebp's `use_threads` (a second thread for lossy filtering) is the knob to
    copy; a still picture can take the plain `WebPDecode` path with the same option.
- **JPEG through libjpeg, full size, one scanline at a time** [src/formats/jpeg.cpp:41, 57,
  67]. No scaled decode, so nothing like blik's scaled first paint (D-162).

