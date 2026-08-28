# blik - HANDOFF

Onboarding for a fresh session. Do the self-test at the bottom first; if any item fails, stop and fix
your understanding before touching anything.

## What blik is
A fast, keyboard-driven image VIEWER + light file-operations ORGANIZER for Linux/Wayland. Views,
riffles, culls. NOT a raster editor, NOT a DAM. Full scope: DESIGN.md sections 1-2.

## Current status (2026-08-28)
v0.3 SHIPPED (released as 0.3.0, tagged). Built: v0.1 viewer (riffle + background prefetch, reactive GPU
render at 0% idle), v0.2 CULL (keystroke trash/move/copy into config `[targets]` bins, first-class marks +
batch, single-level undo), v0.3 GRID overview (virtualized thumbnail grid backed by a blik-core
`Thumbnailer` worker-pool - byte-budget cache, anti-spin gate, visible-window GPU textures; Enter toggles
viewer<->grid, keyboard cursor nav, cull-from-grid; pool width `[perf] thumb_workers` default 6 bounds peak
RSS - the `--selftest-thumbs` bench on the real 153k folder measured cache bounded 255MB but peak RSS
1.9GB@6 / 3.9GB@14, the transient full-size-decode buffers), and v0.4 VIEWER POLISH (BUILT, unreleased,
journal 0020): cursor-anchored zoom, a cull ARM-LOCK (`c`, locked by default via `[cull] arm_on_start`),
folder SORT (`[view] sort` name/mtime/size), a SLIDESHOW (`s`, `[view] slideshow_secs`), mpv-style gif
FRAME-STEP (`,`/`.` with a counter), and a field-configurable INFO overlay (`[info] fields`). blik-core is a
real toolkit-agnostic library (decode + EXIF, scan, prefetch, playlist, fileops, config, input, thumbs); the
egui/eframe bin (crates/blik) is the front-end. Spikes done: S1 grid PASS, S2 decode PASS, cull PASS; S5
async-scan SUPERSEDED. NEXT: v0.4 release (bump + PKGBUILD); a TREE-PANEL spike (new SidePanel/context-menu
UI + subdir scan + LocationSource) then the v0.5 tree + runtime "set target"; O-4 on-disk thumb cache +
reduced-scale decode (the real fix for the transient-decode peak RSS).

## Read order
1. CLAUDE.md - rules + commands.
2. This file - status + self-test.
3. DESIGN.md - source of truth (principles, decisions D-1..D-8, feature catalog, spikes, research, risks,
   open questions).
Then SURVEY.md for the competitive landscape, and docs/journal/ for the area you touch.

## Knowledge carried in-head, not obvious from the repo
- Origin: the owner is dissatisfied with existing viewers. mpv *.png is fast but dumb; xnviewmp is
  powerful but slow/closed; GIMP/Krita are editors. swayimg (C, Wayland, no toolkit) is the closest
  usable tool and the main thing to learn from. IrfanView is the reference feel.
- The dominant real-world action is riffling next/next/next through a folder - hence the lazy-load +
  prefetch obsession (principle 2).
- The organizer is FILE OPERATIONS, not metadata. Culling = move files to target folders by keypress.
- GUI toolkit was chosen by spike S1 = egui/eframe on wgpu (a vendored 0.36 fork with the PR #8398 Wayland
  occluded-CPU fix). blik-core stays toolkit-agnostic (R-1) so a future TUI/softbuffer front-end can reuse it.
- The reusable decode crates (image, fast_image_resize, kamadak-exif, libheif-rs, resvg, thumbhash,
  notify, sqlx) were chosen on their own merit, not copied from any other project.
- Spike code is throwaway reference. Lift patterns and numbers into DESIGN + journal 0000; never copy a
  spike file into app code as v0.1.

## Build / commands
`make` lists targets. `make check` / `make test` / `make fmt` / `make ascii-check`. Heavy runs on real
image folders are the owner's - the agent writes code + exact commands, the owner runs and reports.

## Self-test (answer before working)
1. Is blik allowed to do brightness/contrast in v0? (Answer: no - D-3, structural only; maybe later.)
2. Where does a per-tool competitive finding get recorded, and where does the resulting verdict go?
   (Answer: finding -> frozen RESEARCH_<tool>.md; verdict -> DESIGN feature catalog. Never edit the
   RESEARCH file after commit.)
3. Which GUI toolkit does blik use? (Answer: undecided; spike S1 decides. If you assumed one, re-read D-5.)
4. Can you run a 50k-image scan benchmark yourself and paste the numbers? (Answer: no - that is a heavy
   run on the owner's real data; write the code + command, the owner runs it.)
5. What does blik store per image on disk for tags/ratings? (Answer: nothing by default; opt-in CENTRAL
   SQLite only. No per-file sidecars - D-2.)
