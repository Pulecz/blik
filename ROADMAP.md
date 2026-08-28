# blik - ROADMAP

Ordered plan, NOT commitments - a wish-list with an order. The source of truth for scope is DESIGN.md;
this file is only about ORDER + milestone grouping. Scope discipline lives in DESIGN sections 2 (IS/IS NOT)
and 8 (risks) - resist drift toward an editor or a DAM.

## Status (2026-08-28, evening)
- Scaffold + research sweep: DONE (viewers, organizers, market-gap synthesis in SURVEY). REMAINING sweeps:
  processing + compression (inform O-2 before v0.7), color pickers (maybe), and the RESEARCH-GAP re-check
  the 2026-08-28 audit filed (DESIGN sec 7: no culling-native tool studied, the anchor tools XnViewMP /
  IrfanView never studied, the Rust/GPU peers oculante / Loupe / Emulsion / swiv absent, zero competitor
  timings) - a v1.0 gate item, timing = owner's call.
- Spikes: S1 (GUI -> egui primary + softbuffer fallback) DONE; S2 (decode/lazy-load) DONE; cull spike DONE;
  S5 watch SUPERSEDED; **S6 tree panel PASS (spikes/tree_panel, 2026-08-28)**. PENDING: S3 formats (as
  needed), S4 TUI (post-v1), slow-CPU validation (R-7, owner-run).
- v0.1 viewer, v0.2 cull, v0.3 grid, v0.4 viewer polish, v0.4.1 mouse + hardening: DONE (journals
  0009-0021; HANDOFF.md has the one-paragraph summary). Every release is packaged via `make build`
  (dist/PKGBUILD). After v0.4.1: the two 0021 ledger guards (68f3585) + S6 + the audit (journal 0022).
- Owner-side pending: `v0.4.1` tag + `pacman -U`; subjective feel on real folders; a slow-CPU box (R-7);
  WHO builds v0.5 (Opus 4.8 was the plan for the spike; Fable 5 ran it - the build assignment is open).

## v1.0 definition (owner, 2026-08-28)
v1.0 = v0.5 + v0.6 + v0.7 + v0.8 below: the three feature milestones, the viewer TABLE STAKES, the three
open items O-4 / O-8 / O-7, and the R-7 slow-CPU validation. EVERYTHING ELSE (collections, flags /
buckets, ratings, the palette, IPC / hooks, `--no-gpu`, follow-mode, live filter, archives, presets, ...)
is post-1.0. Also a v1.0 gate: the research re-check above (so "faster + open + cull" is a measured claim,
not an asserted one).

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

### v0.5 - folder tree + runtime targets  [SPIKED: S6 PASS 2026-08-28]
The XnViewMP-style folder-tree side panel, exactly as the owner chose it (DESIGN sec 5 "Folder TREE"):
lazy whole-filesystem tree revealed to the opened folder, a toggle in both viewer and grid, own
`[keys.tree]` table, click / Enter loads a folder into grid + viewer, digits / context menu SET TARGET N at
runtime (state file `$XDG_STATE_HOME/blik/targets.toml` over config, save-or-forget prompt on exit),
"New folder..." from the tree, drag-and-drop of marked / current images onto a folder (shift = copy) with
spring-load, lazy per-folder image counts (`[tree] counts`), natural sort of folder names. Build shape:
spikes/tree_panel/RESULTS.md "Decision" (blik-core `tree` module + counts pool; bin `tree.rs`; `Playlist::
replace` + cache resets; `[tree]` config; targets state-file writer). Also here: recent-dirs, the
LocationSource seam if it falls out naturally. Assignment: owner's call.

### v0.6 - structural edit
Crop / rotate / flip / resize / format-convert WRITE-BACK (lossless JPEG where possible, O-6);
scaled-decode-to-fit (O-8) + embedded-thumbnail-first; the on-disk freedesktop thumbnail cache (O-4) - the
real fix for the transient full-size-decode peak RSS.

### v0.7 - CLI batch
CLI batch convert/resize/compress (engine per O-2, after the processing/compression sweep) as a thin
front-end over blik-core's native structural ops + encoders (the same code as the GUI edits).

### v0.8 - table stakes + the fork  [the last pre-1.0 slice]
What every daily-driver viewer has and blik still lacks (2026-08-28 audit): fullscreen toggle; chessboard
background for transparency; NATURAL sort (numeric-aware; `img2` before `img10` - the owner's folders are
numbered) as the default name order; JPEG XL decode; copy image / path to the clipboard; drag-and-drop a
file INTO the window to open it; recent dirs; resume last session (folder + cursor, O-5-lite without the
DB); nearest/linear filter toggle when pixel-peeping. Plus O-7 (drop the vendored eframe once a release
carries PR #8398; rewrite `ui()` to upstream `update()`; re-measure occluded CPU) and R-7 (open-to-pixels +
grid on a slow CPU, owner-run).

### v1.0
= the above shipped + packaged, and the research re-check done. Tag on the owner's confirm.

### post-1.0 - polish + extend
Live filter box; collections (central opt-in DB, cross-folder, become the nav set; O-5 SQLite); flag-
buckets; mark range/invert; ratings (0-5, separate from marks); per-image view state (O-5); info-overlay
`{token}` templates; the ':' + Ctrl+P command palette; Tier-1 external-process hooks + the bidirectional IPC
remote-control protocol (O-3; also the home of the "second instance inheriting memory" idea); the a media library organizer
image-backend integration; follow-mode (vimium thumb labels); archive/cbz viewing; config presets (vim/mc);
sort by EXIF date; recursive + adjacent folder loads; the `--no-gpu` softbuffer fallback D-5 promised;
inotify watch; compare / side-by-side view (the one culling staple the audit found missing from the
catalog - Lightroom survey / XnView compare / Geeqie split).

### post-v1 - the big/aspirational
WASM plugins (Tier-2 runtime, DESIGN section 12) + the web build; perceptual near-duplicate grouping
(burst culling); TUI front-end (if S4 passes); RAW decoder backend (LibRaw behind the trait); light color
adjustments (D-3 "maybe", only if it stays disciplined); color management (ICC / wide-gamut displays).

## Environment notes
- Target: Linux/Wayland (developed on Arch, foot terminal, sway/wlroots; owner's box is a Ryzen 9950X3D -
  validate on a slow CPU too, R-7).
- Rust 1.98 (Arch package).
- Heavy measurements + windowed runs on the owner's real folders are the owner's; Claude runs bounded,
  self-exiting benchmarks and fullscreen GUI captures on sandboxes itself when a display is available (see
  the memory + CLAUDE.md execution model; spikes/tree_panel/RUN.md "Rig gotchas" for the focus guard).
