# RESEARCH: swayimg

FROZEN raw inventory. Do not edit after its commit (methodology rule). Verdicts are DRAFT input; the
owner decides, and the accepted verdicts live in DESIGN.md section 5 (feature catalog), not here.

- Source read: `reference/swayimg/` at HEAD (shallow clone, 2026-08-26), docs (README/USAGE/CONFIG/TIPS)
  + full `src/` tree.
- License: MIT. GUARD: everything below is DESCRIBED BEHAVIOR and feature IDEAS only. No code was copied
  and none may be. Architecture notes describe mechanism for learning, not for transcription.
- Upstream: github.com/artemsen/swayimg. Language: modern C++ (C++20/23), Meson build.

## What swayimg is
A lightweight Wayland/DRM-native image viewer, no GUI toolkit, with viewer + slideshow + gallery modes
and a large Lua scripting surface. It is the closest existing tool to blik's viewer half, and the one
the owner already likes. Key architectural fact: it is a PURE-CPU software renderer (wl_shm ARGB8888
buffers, no EGL/GPU anywhere) and is still fast - an important data point for blik's S1 GUI spike.

## Verdict legend
`blik: HAVE / PARTIAL / MISSING. PROPOSED: ADD | REJECT+why | DEFER`  (maps to DESIGN section 5)

---

## 1. Modes
- Viewer / Slideshow / Gallery, switchable at runtime (Enter toggles viewer<->gallery, `s` slideshow),
  forced via `-v/-g/-s`. Single-image is the default when given a file.
  blik: PARTIAL (viewer + grid planned). PROPOSED: ADD the three-mode model with a one-key
  viewer<->grid toggle; slideshow stays PLANNED/low-priority.

## 2. Image list + navigation
- Sort orders: none / alpha / numeric (natural, digit-aware) / mtime / size / random, plus reverse.
  blik: MISSING. PROPOSED: ADD - numeric/natural + mtime + reverse are table stakes for a folder viewer.
- Recursive directory reading; "adjacent" (auto-add sibling files from the opened file's dir).
  blik: MISSING. PROPOSED: ADD - "open one file, riffle its whole folder" IS blik's north-star; adjacent
  is exactly principle 2.
- Directions: first/last/next/prev/next_dir/prev_dir/random, plus distance jumps.
  blik: PARTIAL (next/prev). PROPOSED: ADD next_dir/prev_dir (directory jumps) + random.
- Inputs: files, dirs, stdin (`-`), `exec://<cmd>` (decode a command's stdout), `-f FILE` (list file).
  blik: MISSING. PROPOSED: DEFER - stdin `-` and `-f` are cheap and worth a later ADD; `exec://` is niche,
  DEFER/REJECT.

## 3. Viewer: scale / position / zoom / pan
- Fixed scale modes: optimal (100% or fit-down) / width / height / fit / fill / real (100%) / keep
  (same scale as previous image). Plus absolute scale, autocenter, loop, default scale+position, 9 fixed
  positions.
  blik: MISSING. PROPOSED: ADD the full fixed-scale set; "keep" (hold scale across images) is a strong
  idea for comparing shots while riffling.
- Zoom/pan are just `double scale` + `Point position` state in viewer.cpp, fed to the renderer; not in
  the render core. Pinch-gesture zoom supported.
  blik: HAVE (planned, GPU). PROPOSED: keep zoom/pan as view state; DEFER pinch.
- Antialiasing toggle (`a`): separable Magic Kernel Sharp 2013 resampler, fixed-point int16 kernels.
  blik: MISSING. PROPOSED: DEFER - a GPU sampler covers this; keep MKS in mind IF a CPU path is chosen (S1).

## 4. Viewer: transforms + export
- Rotate 90/180/270 and flip h/v are VIEW transforms that physically rotate the frame pixmaps in memory;
  they are NOT written back to the file.
  blik: PARTIAL. PROPOSED: ADD but go further - blik's edits (crop/rotate/resize/flip/convert) WRITE BACK
  to disk (D-3). This is a deliberate divergence: swayimg only transforms the view.
- `export()` writes the currently displayed frame to a PNG.
  blik: PARTIAL. PROPOSED: ADD a broader save/convert (blik's structural-edit + format-convert covers this).
- Backgrounds: solid, extend (zoom-fill + blur), mirror (tiled + blur); chessboard for transparency.
  blik: MISSING. PROPOSED: ADD chessboard (standard for transparency); REJECT extend/mirror-blur as
  overkill for a lightweight tool.

## 5. Marking + culling (THE key gap)
- Insert = mark/unmark: toggles an in-memory `bool mark` on the image entry, draws a mark icon. In-memory
  only.
- Delete = skip: removes the entry from the in-memory image list and advances to the neighbor. The FILE
  IS NOT TOUCHED on disk.
- Actual file operations (delete/move/copy on marked files) are NOT built in - they are left to the user's
  Lua config (the docs' example binds Delete to `os.remove(image.path)`).
  blik: MISSING. PROPOSED: ADD as a FIRST-CLASS built-in - mark + move/copy/trash to configured target
  folders by keypress, no scripting required. This is blik's core differentiator over swayimg (DESIGN
  principle 3 + the culling feature). Steal swayimg's separation of "mark = tag" from "act on marks", but
  make the act built-in and file-op-oriented.

## 6. Gallery / thumbnails
- Grid IS virtualized: only visible thumbnails (plus a cache margin) are laid out and decoded; scrolling
  recenters the selected row. Thumb size +/- at runtime; aspect fit/fill/keep; selection border/scale-up;
  mark icon; placeholder for not-yet-loaded.
  blik: MISSING (grid = S1). PROPOSED: ADD - virtualization is mandatory for big folders; adopt the
  visible-scheme + cache-margin approach.
- Thumbnails generated on a worker pool, visible-first (bidirectional fan-out from selection); memory
  cache of N invisible thumbs; optional PRELOAD of invisible thumbs.
  blik: MISSING. PROPOSED: ADD - worker-pool + visible-first ordering + bounded memory cache.
- Persistent thumbnail cache (`pstore`): thumbs saved as PNGs mirroring source paths, invalidated via
  stored inode+size metadata.
  blik: MISSING (O-4). PROPOSED: ADD - the inode+size invalidation key is the good idea; decide freedesktop
  spec vs own store during the thumbnail-cache design (O-4).
- `embedded_thumb`: use embedded thumbnails (currently RAW only).
  blik: MISSING. PROPOSED: DEFER - this is exactly the "RAW embedded preview" idea; deferred with RAW (D-4).

## 7. Metadata + info overlay
- EXIF/XMP/IPTC read via exiv2; auto EXIF-orientation; templated text overlay with fields ({name},{path},
  {size},{sizehr},{time},{format},{scale},{list.index/total},{frame.*},{meta.* = any EXIF/XMP/IPTC tag}),
  4 corner blocks, tab-aligned key/value.
  blik: PARTIAL (EXIF orientation via kamadak-exif). PROPOSED: ADD EXIF-orientation (already planned);
  DEFER the full XMP/IPTC + templated overlay (nice info layer, MAYBE later; blik is file-ops not metadata).

## 8. Config + keybinding model
- Config is a Lua script (`init.lua`, XDG search path). Per-mode binding maps of Input -> callback;
  `on_key`/`on_mouse`/`on_signal` bind Lua functions; `bind_reset` clears; keys parse as "Ctrl+Shift+x".
  Callbacks also for on_image_change / on_redrawn / on_window_resize; `defer(secs, fn)` via timerfd; SIGUSR1/2
  bound to actions.
  blik: MISSING (O-1). PROPOSED: DEFER Lua as the whole config engine (heavy: embeds LuaBridge, ~2000 lines
  of binding, deprecated-alias churn). ADD a simple declarative keymap (TOML) mapping keys -> named actions,
  with the per-mode Input->action map and the "Ctrl+Shift+x" parse borrowed. Revisit scripting later if
  users need it. swayimg proves a scriptable model works and is powerful; blik trades power for a smaller core.

## 9. Extras (mostly out of scope)
- Overlay mode: floating window matching the focused window (simulate image in a terminal), via Sway/
  Hyprland IPC (JSON over their UNIX socket). blik: PROPOSED REJECT - niche, compositor-specific.
- DRM/KMS backend (TTY/console viewing, dumb buffers, page-flip). blik: PROPOSED REJECT - Wayland-first.
- Drag-and-drop image to external apps (wl_data_device). blik: PROPOSED DEFER.
- Formats: 21 built-in decoders (jpeg/jxl/jp2/png/gif/svg/webp/heif/avif/tiff/sixel/raw/exr/dicom/ttf/bmp/
  pnm/tga/xbm/qoi/farbfeld) each via a C lib. blik: D-4 is narrower. PROPOSED: REJECT exotic (dicom/exr/
  jp2/ttf/sixel), DEFER raw; adopt the REGISTRY PATTERN (below), not the breadth.

---

## Architecture notes (mechanism only - for blik's own implementation, written fresh)

- Event loop: a single `poll()` over a vector of pollfds; every source is an fd (Wayland, inotify, timers,
  signals, a cross-thread eventfd notifier). Events are a variant/enum dispatched by visit/match; the queue
  COALESCES redraws (never two pending). -> blik: a Rust `calloop`/`mio` loop + `enum Event`; steal redraw
  coalescing (cheap, high value).
- Backend seam: an abstract `Ui` with `lock_surface() -> Pixmap*` + `commit_surface()`; modes render into a
  `Pixmap` and never know the backend. Wayland path is wl_shm (mmap ARGB8888, single buffer, correctness via
  an atomic `drawn` flag + `wl_surface_frame` throttle) - NO EGL/GPU. -> blik: this proves a CPU present path
  is enough for the viewer; makes the S1 GPU-vs-CPU question real (see below).
- `Pixmap`: one surface type (format + owned/attached bytes + stride, zero-copy submap, CPU fill/blend/copy/
  rotate/flip) shared by decoders, renderer, and both UIs.
- Renderer: multithreaded CPU rasterizer; splits the visible dst rect into horizontal strips, one pool task
  per strip (>= ~90k px/thread). NN or Magic Kernel Sharp AA. Zoom/pan/rotate are caller state, not renderer.
- Decoder registry: each format subclasses `ImageFormat` and self-registers (static global) into a factory
  sorted by Priority; decode is a PROBE CHAIN - iterate by priority, each self-rejects via magic-byte
  `check_signature()`, first non-null wins. Input is mmap-backed (also stdin/exec sources). EXIF orientation
  fixed centrally post-decode. -> blik: matches the planned `Decoder` trait; use `infer` for magic-byte probe
  + a priority order.
- Image model: `Image = Vec<Frame{Pixmap, duration_ms}>` (animation = multiframe) + meta; `ImageEntry` =
  light node {index, path, mtime, size, bool mark, bool removed}, shared_ptr so it survives list mutation.
  `ImageList` = ordered `Vec<entry>` + `HashMap<path,entry>` for O(1) find; add() recurses dirs, dedupes,
  sorts, reindexes.
- Prefetch: a DEDICATED read-ahead std::thread (separate from the render pool). After each image change it
  decodes up to N forward neighbors into a bounded `preload` deque; a bounded `history` deque holds recently
  viewed. set_current checks preload then history before decoding. Decode failure -> auto-remove the entry
  (skip unreadable files). -> blik: THIS is the S2 model, near-verbatim in spirit.
- Gallery: `Layout` computes only the visible `scheme` of thumbnails; thumbs generated on a 4-thread pool,
  visible-first; memory map of entry->thumb evicted outside [visible +/- cache]; optional on-disk PNG cache
  keyed by inode+size. -> blik: the S1 grid + O-4 cache design.
- FS monitor: inotify on the PARENT directory (not per-file), one fd in the poll loop; masks CLOSE_WRITE/
  CREATE/DELETE/MOVE; translates to app events that mutate the ImageList. -> blik: the S5 model.
- Input: per-mode `map<Input, callback>` for keyboard/mouse/signal; Input parses "Ctrl+Shift+x"/"MouseLeft".

## Top 5 mechanisms to steal (mechanism, not code)
1. fd-centric poll loop + enum event queue with redraw coalescing.
2. Backend seam `Ui: lock_surface()->Pixmap / commit_surface()`; wl_shm software present (no EGL) as a
   viable baseline.
3. Priority self-probing decoder registry (magic bytes, first match wins).
4. Dedicated read-ahead thread + bounded preload/history caches keyed by entry + decode-fail auto-remove.
5. Virtualized gallery (visible-scheme layout) + worker-pool thumbs + on-disk cache keyed by inode+size.

## Reject / overkill for blik
DRM backend; compositor-IPC overlay; the full Lua/LuaBridge config engine; 21 exotic format decoders
(DICOM/EXR/JP2/TTF/SIXEL/RAW breadth); CPU-only mirror/extend blurred backgrounds.

## Headline verdicts to fold into DESIGN section 5
- ADD: three-mode + one-key viewer<->grid toggle; sort orders (numeric/mtime/size/random+reverse);
  recursive + adjacent folder loading; next_dir/prev_dir/random nav; full fixed-scale set incl "keep";
  virtualized thumbnail grid + worker-pool thumbs + on-disk cache keyed by inode+size; dedicated read-ahead
  thread with preload/history caches; chessboard transparency; FIRST-CLASS mark + move/copy/trash-to-target
  culling (the swayimg gap).
- DEFER: stdin/`-f` inputs; embedded/RAW thumbnails; full XMP/IPTC + templated info overlay; scripting;
  drag-and-drop; pinch.
- REJECT: DRM backend; compositor overlay; extend/mirror blurred backgrounds; exotic format breadth.
- OPEN for the owner: S1 should measure a CPU baseline (softbuffer + fast_image_resize), not only egui vs
  winit+wgpu - swayimg shows CPU present is fast enough for the single-image viewer; GPU's real win is the
  thumbnail grid and continuous-zoom smoothness. (Raised to DESIGN risk R-1 / open question.)
