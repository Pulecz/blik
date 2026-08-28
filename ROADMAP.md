# blik - ROADMAP

Ordered plan, NOT commitments - a wish-list with an order. The source of truth for scope is DESIGN.md;
this file is only about ORDER + milestone grouping. Scope discipline lives in DESIGN sections 2 (IS/IS NOT)
and 8 (risks) - resist drift toward an editor or a DAM.

## Status (2026-08-28)
- Scaffold + research sweep: DONE (viewers, organizers, market-gap synthesis in SURVEY). REMAINING sweeps:
  processing + compression (inform O-2 before v0.7), color pickers (maybe).
- Spikes: S1 (GUI -> egui primary + softbuffer fallback) DONE; S2 (decode/lazy-load) DONE; cull spike DONE;
  S5 watch SUPERSEDED (the scan is fast off-thread; inotify is a later feature, not a blocker). PENDING: the
  TREE-PANEL spike (gates v0.5), S3 formats (as needed), S4 TUI (post-v1), slow-CPU validation (R-7,
  owner-run).
- v0.1 viewer, v0.2 cull, v0.3 grid, v0.4 viewer polish, v0.4.1 mouse + hardening: DONE (journals 0009-0021;
  HANDOFF.md has the one-paragraph summary). Every release is packaged via `make build` (dist/PKGBUILD).
- Owner-side pending: subjective feel on real folders + a slow-CPU box (R-7).

## Product milestones (curated from DESIGN section 5)
Each milestone is a shippable slice; earlier ones validate the core bets before the rest is built. The
numbering was re-cut on 2026-08-28: what shipped as v0.3/v0.4 was narrower than first planned (grid only;
viewer polish instead of structural edit), so the unshipped contents moved forward.

### v0.1 - minimal viewer (the mpv-replacement bet)  [DONE, v0.1 + v0.1.x]
Open one image FAST; riffle (next/prev with lazy prefetch + in-flight handoff); zoom / pan / rotate; fixed-
scale + fit modes; EXIF orientation; JPEG/PNG/GIF/WebP/SVG (+ optional HEIF/AVIF); reactive GPU render
(egui); arrows + hjkl; the O-1 command keymap + TOML config; animated GIF/WebP.

### v0.2 - cull (the differentiator)  [DONE]
Marks + batch (marked-if-any-else-current); config `[targets]` bins; move/copy/trash + AUTO-ADVANCE +
single-level UNDO; Delete = trash, Shift+Delete = permanent; native file ops (argv, no shell).

### v0.3 - grid overview  [DONE]
Virtualized thumbnail grid (`blik .`) on a blik-core worker-pool with a byte-budget cache; Enter toggles
viewer<->grid; keyboard cursor nav; cull from the grid; `[perf] thumb_workers`.

### v0.4 - viewer polish + cull safety  [DONE]
Zoom-to-cursor; cull arm-lock (`c`, locked by default); folder sort (name/mtime/size); slideshow; gif
frame-step; field-configurable info overlay.

### v0.4.1 - mouse + review hardening  [DONE]
Grid click / double-click / right-click, viewer click nav + middle-click fit (`[mouse]`), key auto-repeat
for movement; cull undo never overwrites / never desyncs; config typo warnings + file-order keymap; CLI
usage errors + `--help`; overlay correctness (journal 0021).

### v0.5 - folder tree + runtime targets
The XnViewMP/nomacs-style folder-tree side panel (SPIKE first: a SidePanel + context menu inside the fork's
single-`ui()` model, lazy same-filesystem subdir enumeration, idle CPU still ~0), "set this folder as target
N" from the tree at runtime, the LocationSource abstraction, recent-dirs. Owner's call: the spike + build go
to Opus 4.8.

### v0.6 - structural edit
Crop / rotate / flip / resize / format-convert WRITE-BACK (lossless JPEG where possible, O-6);
scaled-decode-to-fit (O-8) + embedded-thumbnail-first; the on-disk freedesktop thumbnail cache (O-4) - the
real fix for the transient full-size-decode peak RSS.

### v0.7 - CLI batch
CLI batch convert/resize/compress (engine per O-2, after the processing/compression sweep) as a thin
front-end over blik-core's native structural ops + encoders (the same code as the GUI edits).

### v0.8+ - polish + extend
Live filter box; collections (central opt-in DB, cross-folder, become the nav set; O-5 SQLite); flag-buckets;
mark range/invert; ratings (0-5, separate from marks); resume-last-session (O-5 per-image state);
info-overlay `{token}` templates; the ':' + Ctrl+P command palette; Tier-1 external-process hooks + the
bidirectional IPC remote-control protocol (O-3; also the home of the "second instance inheriting memory"
idea); the a media library organizer image-backend integration; follow-mode (vimium thumb labels); archive/cbz viewing; config
presets (vim/mc); sort by natural order / EXIF date; recursive + adjacent folder loads.

### post-v1 - the big/aspirational
WASM plugins (Tier-2 runtime, DESIGN section 12) + the web build; perceptual near-duplicate grouping
(burst culling); TUI front-end (if S4 passes); RAW decoder backend (LibRaw behind the trait); light color
adjustments (D-3 "maybe", only if it stays disciplined).

## Environment notes
- Target: Linux/Wayland (developed on Arch, foot terminal, sway/wlroots; owner's box is a Ryzen 9950X3D -
  validate on a slow CPU too, R-7).
- Rust 1.98 (Arch package).
- Heavy measurements + windowed runs on the owner's real folders are the owner's; Claude runs bounded,
  self-exiting benchmarks and fullscreen GUI captures on sandboxes itself when a display is available (see
  the memory + CLAUDE.md execution model).
