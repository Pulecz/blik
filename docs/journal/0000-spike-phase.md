# 0000 - spike-phase recap

- Date: 2026-08-27 (written as the first app code landed)
- Commits / spikes: S1 GUI hot-path, S2 decode/lazy-load (both PASS); S3/S4/S5 deferred
  (below)
- DESIGN refs: sections 4, 5, 6; decisions D-005, D-006

## What + why
The bridge from the design-program phase to application code. Per the charter, entry 0000 is
written once the BLOCKING spikes pass. Revisiting the gate honestly: S1 (toolkit) and S2
(fast decode + prefetch) were the real blockers and both PASSED; S3/S4/S5 were originally
listed blocking but are NOT v0.1-blocking (below), so app code (journal 0009) starts on the
S1/S2 foundation.

## Per-spike verdict + the idioms app code reuses
(Rewritten fresh - spike code is throwaway.)

- S1 GUI hot-path - PASS, D-005 resolved: egui primary, softbuffer `--no-gpu` fallback.
  Three paths measured RELEASE on the owner's Ryzen 9: egui zoom ~0.1ms/frame (a texture
  transform), softbuffer 9-19ms re-scale, both 0% idle/occluded (the vendored PR #8398
  eframe fixes the Wayland occluded busy-spin). Idioms into app code: eframe `ui()` reactive
  draw; upload the decoded image to a GPU texture ONCE and draw a transformed quad for
  zoom/pan (never re-tessellate); EXIF `apply_orientation` (all 8 cases). See
  spikes/gui_hotpath/.
- S1 Phase 2 (thumbnail grid) - PASS (2026-08-28, spikes/grid/). Virtualized egui
  `ScrollArea::show_viewport` + a std::thread thumbnail worker-pool + visible-window
  GPU-texture load/unload. Measured RELEASE, 40k folder, fullscreen 3440x1440: idle 0.0%,
  occluded 0.0% (both reactive, no repaints), grid-scroll 0.66ms/frame build,
  open-to-first-thumbs 36ms, RSS 267MB (bounded by VISIBLE textures, not folder size).
  Idioms into app code: bound the read-ahead by a FIXED ROW count, never raw egui geometry
  (an unclamped window ballooned the request set); EVICT the in-memory thumb cache by
  byte-budget (the spike left it unbounded); a visible-window texture map with RAII unload.
  Gotcha: the owner's 153k-NAS run showed cold directory enumerate ~85s - a blocking
  scan_dir freezes startup, so S5 async/streamed scan is needed BEFORE the grid app code.
  See spikes/grid/RESULTS.md.
- S2 decode + lazy-load - PASS, <100ms open-to-pixels for the typical camera JPEG. 16MP G80
  JPEG 73ms cold; a single background read-ahead thread ~18 images/s keeps ahead of
  browsing; folder scan trivial. Idioms: walkdir same-filesystem scan; the mpsc
  worker-thread read-ahead, generalized in blik-core/prefetch.rs from a one-shot batch to a
  moving window + in-flight handoff. Follow-up O-8 (scaled / embedded-thumb decode) noted
  for 4K/8K + fast scrubbing. See spikes/decode_lazyload/.
- S3 format coverage - DEFERRED, not v0.1-blocking. v0.1 ships what the `image` crate
  decodes (JPEG/PNG/GIF/ WebP/BMP/TIFF), already exercised by S2. HEIF/AVIF/SVG/animated-GIF
  are "as they land" (D-004); S3-lite runs with those decoder backends in v0.1.x.
- S4 TUI feasibility - DEFERRED, post-v1 (D-006 stays open). GUI-first (the unda model); no
  bearing on v0.1.
- S5 scan + watch - scan is PROVEN (S2); the inotify WATCH + large-dir grid population is a
  v0.3 (grid) concern, deferred. (S1 Phase 2's 153k-NAS run showed cold enumerate ~85s, so
  S5 must make the scan async/streamed before the grid app code - see the S1 Phase 2
  bullet.)
- CULL shape (v0.2 de-risk, 2026-08-28, spikes/cull/) - PASS. Not one of the original S1-S5
  blockers; the owner asked to de-risk cull because it forces a data-model change (the v0.1
  Prefetcher is a frozen Arc<[Source]> + an index-keyed cache, which a removal/move would
  stale). Proved: a MUTABLE playlist with STABLE IDs + an id-keyed prefetch; trash +
  single-level undo (XDG trash via `trash::os_limited` restore); move with
  rename-on-collision + cross-fs EXDEV copy+delete; marks/batch (marked-else-current,
  auto-unmark-on-delete). 12/12 headless `--selftest` checks. CAUGHT A REAL BUG: the first
  id-keyed prefetch BUSY-SPUN at 99.9% idle (it re-scanned the `want` set with no block once
  cached); fixed with a GENERATION gate (set_want skips an unchanged window; the worker
  blocks until gen changes) -> idle 0.0%. (A first idle reading of "0.0%" was a dead
  process - rss=n/a; always confirm the process is live before trusting it.) Idioms into app
  code: gen-gated id-keyed cache + a live id->path map (`forget` on trash, `repath` on
  move); undo keeps the trash handle (list() is O(trash size)); a `.blik-cull-sandbox`
  sentinel guards destructive runs. Added DESIGN R-8 (destructive-op data loss). See
  spikes/cull/RESULTS.md.
- S6 TREE PANEL (2026-08-28, spikes/tree_panel/) - PASS. Gates v0.5 (the owner's
  XnViewMP-style folder tree + runtime targets). Proved inside the fork's single-`ui()`
  model: `egui::Panel::left` + `CentralPanel` (no `SidePanel` in 0.36), a row context menu,
  drag-and-drop from the grid onto folder rows with spring-load, `Modal` prompts, a
  window-close intercept - at idle 0.0% / occluded 0.0% / 0.0% with any of those open; 10.5k
  expanded rows flatten in 2 ms (on change only) and paint in 0.1 ms; a 10k-subdir readdir +
  natural sort is 5 ms; 115k folder-counts/s in the background. Idioms into app code: a lazy
  children cache keyed by PATH + an expand SET of paths + the cursor as a path key (never a
  row index); flatten only on change; `Nav` as a pure function over (rows, tree) with unit
  tests; the condvar-gated counts pool (the thumbs gate again); mount points from one
  /proc/self/mountinfo read, never a stat per entry; app keys from RAW events with rows /
  cells non-focusable (egui's Tab traversal contests Tab); the four zero-idle style knobs
  (animation_time 0, cursor blink off, scroll animation none, no tooltips). Rig lesson:
  guard every scripted key with a focus assertion, and use `wlrctl` for pointer drags. See
  spikes/tree_panel/RESULTS.md + journal 0022.

## Slow-CPU caveat (R-7)
All spike numbers are from the owner's Ryzen 9950X3D. The "fast open" bet must still be
confirmed on a slow box; that validation is folded into v0.1 (owner-run), not a separate
spike.

## Bridge
App code begins in journal 0009 (the v0.1 walking skeleton): blik-core promotes the S1/S2
idioms into toolkit-agnostic modules, and the `blik` egui binary wires the integrated riffle
loop the spikes never ran together.
