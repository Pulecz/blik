# blik - ROADMAP

Ordered plan, NOT commitments - a wish-list with an order. The source of truth for scope is DESIGN.md;
this file is only about ORDER + milestone grouping. Scope discipline lives in DESIGN sections 2 (IS/IS NOT)
and 8 (risks) - resist drift toward an editor or a DAM.

## Status (2026-08-27)
- Scaffold: DONE (doc set, Makefile, blik-core stub).
- Research sweep: viewers DONE (swayimg, imv, nsxiv, feh, vimiv-qt, qView, pqiv, nomacs, shufti);
  organizers DONE (nomacs, gThumb, Geeqie); market-gap synthesis DONE (SURVEY). REMAINING: processing +
  compression sweeps (inform O-2), color pickers (maybe).
- Spikes: S1 (GUI -> egui primary + softbuffer fallback) DONE; S2 (decode/lazy-load, 73ms/16MP) DONE.
  PENDING: S3 formats (v0.1.x), S4 TUI (post-v1), S5 watch (v0.3); slow-CPU validation (R-7, owner-run).
- v0.1 walking skeleton: BUILT (crates/blik-core + crates/blik egui bin). `blik --selftest` validates the
  scan + prefetch + in-flight-handoff riffle loop: browse ~0ms after the first, scrub ~one-decode worst case,
  race = newest wins. Remaining v0.1.x: animated GIF/WebP playback (static S3-lite formats - SVG default +
  HEIF/AVIF via --features heif - DONE journal 0013; rotate + scale modes 0012; input arch 0011).
- v0.1 GUI validated on the dev box: idle/occluded 0.0% measured, and render + arrow-nav + EXIF-orientation
  verified by screenshot (journal 0010). Owner-side pending: subjective feel + slow-CPU box (R-7).

## Product milestones (curated from DESIGN section 5)
Each milestone is a shippable slice; earlier ones validate the core bets before the rest is built.

### v0.1 - minimal viewer (the mpv-replacement bet)  [walking skeleton DONE; v0.1.x = breadth]
Open one image FAST; riffle (next/prev with lazy prefetch + in-flight handoff); zoom / pan / rotate (view);
fixed-scale + fit modes; EXIF orientation; common formats (JPEG/PNG/GIF/WebP; HEIF/AVIF/SVG as they land);
reactive GPU render (egui); arrows + hjkl. `blik pic.png` and `blik` in a folder. VALIDATE on the owner's
real folders + a slow CPU (R-7). This is the "does the core bet hold" milestone.

### v0.2 - cull (the differentiator)
Marks/flags + flag-buckets; set-target-folder (runtime) + move/copy/trash-to-target + AUTO-ADVANCE + UNDO;
Delete = trash, Shift+Delete = permanent; native file ops (argv, no shell); marked-if-any-else-current.

### v0.3 - grid + light organizer
Virtualized thumbnail grid (`blik .`) + freedesktop thumbnail cache (toggleable); live filter box;
collections (central opt-in DB, cross-folder, become the nav set); the LocationSource abstraction; sort
orders (name/natural/mtime/EXIF-date); recent-dirs.

### v0.4 - structural edit + CLI batch
Crop / rotate / flip / resize / format-convert WRITE-BACK (lossless JPEG where possible); scaled-decode-to-
fit (O-8) + embedded-thumbnail-first; CLI batch convert/resize/compress (engine per O-2, after the
processing/compression sweep).

### v0.5+ - polish + extend
Ratings (0-5, separate from marks); resume-last-session (O-5 per-image state); info-overlay `{token}`
templates; the ':' + Ctrl+P command palette; Tier-1 external-process hooks + the bidirectional IPC
remote-control protocol; the a media library organizer image-backend integration (IPC + the non-file Source abstraction - Source
is designed into blik-core from day 0, the integration ships here); follow-mode (vimium thumb labels);
archive/cbz viewing; config presets (vim/mc); slideshow.

### post-v1 - the big/aspirational
WASM plugins (Tier-2 runtime, DESIGN section 12) + the web build; perceptual near-duplicate grouping
(burst culling); TUI front-end (if S4 passes); RAW decoder backend (LibRaw behind the trait); light color
adjustments (D-3 "maybe", only if it stays disciplined).

## Environment notes
- Target: Linux/Wayland (developed on Arch, foot terminal, sway/wlroots; owner's box is a Ryzen 9950X3D -
  validate on a slow CPU too, R-7).
- Rust 1.98 (Arch package).
- Heavy measurements + windowed runs on the owner's real folders are the owner's; Claude runs bounded,
  self-exiting benchmarks itself when a display is available (see the memory + CLAUDE.md execution model).
