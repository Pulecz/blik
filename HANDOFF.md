# blik - HANDOFF

Onboarding for a fresh session. Do the self-test at the bottom first; if any item fails,
stop and fix your understanding before touching anything.

## What blik is
A fast, keyboard-driven image VIEWER + light file-operations ORGANIZER for Linux/Wayland.
Views, riffles, culls. NOT a raster editor, NOT a DAM. Full scope: DESIGN.md sections 1-2.

## Current status (2026-09-01)
v0.4.1 SHIPPED (packaged; v0.4.0 tagged, v0.4.1 tagged on the owner's confirm). Built: v0.1
viewer (riffle
+ background prefetch, reactive GPU render at 0% idle), v0.2 CULL (keystroke trash/move/copy
into config `[targets]` bins, first-class marks + batch, single-level undo), v0.3 GRID
overview (virtualized thumbnail grid backed by a blik-core `Thumbnailer` worker-pool -
byte-budget cache, anti-spin gate, visible-window GPU textures; Enter toggles viewer<->grid,
keyboard cursor nav, cull-from-grid; pool width `[perf] thumb_workers` default 6 bounds peak
RSS - the `--selftest-thumbs` bench on the real 153k folder measured cache bounded 255MB but
peak RSS 1.9GB@6 / 3.9GB@14, the transient full-size-decode buffers), v0.4 VIEWER POLISH
(journal 0020: cursor-anchored zoom, a cull ARM-LOCK `c` locked by default via `[cull]
arm_on_start`, folder SORT `[view] sort`, a SLIDESHOW `s`, mpv-style gif FRAME-STEP `,`/`.`,
a field-configurable INFO overlay `[info] fields`), and v0.4.1 (journal 0021): MOUSE (grid
click / double-click / right-click, viewer click nav + middle-click fit, `[mouse]
click_navigates`), key auto-repeat for movement only, `[view] slideshow_loop`, and a
review-driven HARDENING sweep - cull undo can no longer overwrite files or desync the list
(cull.rs moved into blik-core and unit-tested), config warns on typos and applies keys in
file order, CLI usage errors + `--help`, the overlay reads the current image. blik-core is a
real toolkit-agnostic library (decode + EXIF, scan, prefetch, playlist, fileops, cull,
config, input, thumbs); the egui/eframe bin (crates/blik) is the front-end. After v0.4.1
(same day, journal 0022): the two 0021 ledger guards (68f3585), the TREE-PANEL spike S6 -
PASS (spikes/tree_panel: a lazy whole-filesystem tree as `egui::Panel::left` +
`CentralPanel` inside the fork's `ui()`, context menu, drag-and-drop, modal prompts, 0.0%
idle throughout; RESULTS.md "Decision" is the v0.5 build shape), a research-gap audit
(DESIGN sec 7) and the owner's v1.0 definition (ROADMAP). Spikes done: S1 grid, S2 decode,
cull, S6 tree - all PASS; S5 SUPERSEDED. 2026-08-29 (journal 0023): the RESEARCH RE-CHECK is
done and the corpus is unfrozen (living, dated RESEARCH files, re-verified), and
BENCHMARKS.md MEASURED blik 0.4.1 against six viewers - slowest to open (269 ms, wgpu/winit
maps the window last), heaviest (498 MB, prefetch radius 3 x 63 MB frames), ties fastest
next-image (40 ms), idle 0% like everyone (2026-09-01, eleven viewers: 9th of twelve to open
at 241 ms, heaviest at 469 MB, fast group on next at 42 ms - same shape). The owner
re-sliced v1.0: v0.8 = table stakes + those two perf debts (O-13, O-14) + O-8 / O-4; v0.9 =
compare view + color management + JXL + RAW as embedded preview (spike S7); v1.0 = O-7 +
R-7 + a BENCHMARKS re-run. NEXT: the v0.5 tree BUILD (who builds it - Opus 4.8 or Fable 5 -
is the owner's call: ask); then v0.6 edit, v0.7 CLI, v0.8 perf debts. BENCHMARKS.md is the
honesty gate: re-run `make bench` at every release. 2026-09-01: the second benchmark set
(pics2, tall PNG) ran - blik still slowest (397 ms), its window maps 184 ms later than on
the JPEG (O-13 data point); the whole bench now lives in the repo (`bench/images/<set>/`
gitignored sets, `bench/scratch/` sandbox, no chmod, drift check - the owner runs `python3
bench/bench.py --calibrate` from the repo root); v0.4.1 TAGGED. The owner's first calibrate
runs stalled (imv/pqiv/nsxiv had one-image lists so the next key was a no-op, geeqie opened
in panes, qView needed a resize to paint, and a viewer that exited early cost two silent
minutes): fixed the same day - process-group kill, abort-on-exit with one relaunch,
stray-window guard, 15 s / 8 s calibrate limits, per-viewer start modes (`imv -n`, `pqiv
--browse`, `nsxiv -n INDEX`, `geeqie -f`, qView seed); 12 viewers calibrate in 49 s
hands-off. Then the full twelve-viewer batch ran (2026-09-01, N=20 warm / N=10 cold, + pics2
N=10): blik 9th of 12 on open-to-pixels (241 ms; qView 122, feh 129, nsxiv 131, imv 131
lead; Geeqie 461 last), window map 161 ms (10th), fast group on next-image (42 ms; pqiv 32),
heaviest RSS (469 MB); BENCHMARKS.md rewritten from the new tables. Bench round still open:
a decode-isolating metric (blik `--verbose decode_ms=`, or a jump-to-uncached End-key
metric) and a many-thousand-file folder set (the owner expects blik to win there;
`--gallery` hardlinks exist, the real folder is an owner-run); XnViewMP live checks done
(lazy tree, compare model). Order: ROADMAP.md. 2026-09-01, later: the owner asked when to
optimize and ruled "v0.4.2 perf core NOW, before v0.5" (journal 0024): O-13 stamps (DONE -
`--verbose` prints `t_app_new` / `t_first_frame` / `decode_ms` / `scale_ms` / `upload_ms`,
`--selftest` prints decode + RSS, bench.py records `blik_*` rows), then `[perf] cache_mb` +
derived radius, decode-to-fit with full-res on demand, a `bench.py --quick` three-minute
preset, a headless decode-crate spike. The stamps' first fact: the tall PNG decodes in 23
ms - the 375 ms open was the UI-thread max_tex downscale, so BENCHMARKS.md's "PNG decode
1.5x libpng" reading was wrong and is corrected. RULE (owner, same day): NO display-taking
benchmark starts without the owner's explicit go for that run, `--quick` included; a plan
approval approves code + docs + headless work only. All v0.4.2 code landed the same day
(journal 0024 has the commit list): `[perf] cache_mb`, derived radius, decode-to-fit with
`want_full`, fast_image_resize scaler (also for thumbnails + the max-dim clamp), `--quick`,
the decode_crates spike (turbojpeg = the v0.8 JPEG backend candidate). Headless: RSS 506 ->
150 MB on the 16 MP folder. Quick run (blik only, owner's go, same day): next 43 PASS, idle
PASS, open 246 vs 241 inconclusive at N=10, RSS 469 -> 290 MB against the 179 gate. The
smaps diagnostic (owner's go) split the 290 into a 155 MB toolkit floor (107 = RADV's
libLLVM + libgallium), 2 x 60 MB full frames from the first window going out before the
first frame's fit bound, and 50-60 MB glibc slack; the last two are FIXED (`shrink_to_fit`
on a fit bound appearing; `mallopt(M_MMAP_THRESHOLD, 1 MiB)`): 178 MB at open, 251 MB flat
after navigation (256 default), 188 at `cache_mb = 32`; headless 150 -> 107. Gate restated
as floor + budget, zero slack (BENCHMARKS.md "Regression preset"); second `--quick` on
48dd5ec under the harness: RSS 253 flat, next 32 ms, open 245, idle 0.0. Owner ruled: the
256 default stays, low-RAM users lower `[perf] cache_mb` (caveats in default-config.toml +
README). v0.4.2 TAGGED 2026-09-01 on the quick numbers - the owner ruled the full `make
bench` batch SKIPPED for 0.4.2 (the other viewers' rows are known; BENCHMARKS.md's
twelve-viewer tables stay 0.4.1 until a later release re-measures). Then the v0.5 TREE BUILD
landed the same day (Fable 5; journals 0025 / 0026; eight commits 4003f3e..4239960):
blik-core `tree` + `counts` + `recent`, `Playlist::replace` with fresh ids + cache `clear`s,
`App::load_dir`, the panel (`crates/blik/src/tree.rs`: `egui::Panel::left` + `CentralPanel`
inside the fork's `ui()`, `Mode::Tree` keymap table, `[tree]` config), runtime targets +
`targets.toml`
+ the Save / Forget / Stay exit prompt, "New folder...", drag-and-drop from the grid with
spring-load, recent folders picker, natural sort as the default, companion files on every
cull op. v0.5.0 was packaged, tested and TAGGED by the owner's procedure. v0.5.1 (journal
0027, 5877229 + the colors commit): `-r` / `[view] recursive` + directory arguments expand
in place + tree shift+Enter; `[colors]` palette; packaged, tested and TAGGED v0.5.1 the same
day. Proof: 113 core + 8 bin tests, `--selftest` unchanged (RSS 106 MB); a fullscreen GUI
run of the installed 0.5.1 on a scratch nested folder showed the tinted canvas / panel /
accent, the tree open on start, `-r` order (own images, then `photos/`, `photos/sub2`,
`photos/sub10`, `.hidden` pruned) and cyan marks in the grid. v0.6 slice A rotate/flip
write-back BUILT 2026-09-16 (spike S8 PASSED the same day - journals 0028 / 0029): alt+r /
alt+shift+r / alt+h / alt+v write what is on screen (EXIF orientation + view rotation
composed, tag reset to 1), JPEG lossless via the system libjpeg-turbo (default-on `turbo`
feature), PNG re-encoded, lossy + non-MCU-aligned JPEGs refused with a message, atomic
tmp+rename, `[edit] rotate_keeps_mtime = true`. Proof: 124 core + 8 bin tests (64-case
orientation composition, JPEG/PNG roundtrips, refusals, mtime), clippy 0, `--selftest`
unchanged (RSS 108 MB). Fullscreen GUI proof PASSED 2026-09-22 (owner's go; scratch
bench/scratch/edit-proof): a 4592x3448 camera JPEG rotated on disk to 3448x4592 with
Orientation 1 and its mtime preserved; an orientation-6 file baked to tag 1 and shown
landscape live; the 4001x3001 JPEG and a .webp refused with their exact messages and
byte-identical afterwards; a PNG flipped; the grid re-decoded every written file; no
.blik-tmp leftovers. Satty studied the same day (RESEARCH_satty.md; DESIGN sec 5
"Annotation": delegate via hook, steal clipboard copy-command / crop modifier grammar /
unbound-key feedback). Later the same day the owner SUPERSEDED the REFUSE-only policy
(journal 0030): a non-MCU-aligned JPEG now WARNS in the status line and RE-ENCODES on a
confirming second press of the same key (`[edit] jpeg_lossy_fallback = true`,
`jpeg_fallback_quality = 95`; `false` = the old refusal; trim stays rejected;
`rotate_keeps_mtime` applies to the lossy path too). The satty unbound-key trick was built
with it: an unbound chord shows its config spelling ("unbound: alt+k") in the status line.
128 core + 8 bin tests, clippy 0, second GUI proof of the confirm flow passed the same day.
CROP BUILT 2026-10-01 (owner picked it; spike S9 PASS first - spikes/crop_transform, journal
0031: turbojpeg's crop region is DESTINATION space, the crate doc says the opposite; only
the origin needs MCU alignment, grid swaps under 90-degree nets). alt+c opens a rubber-band
with 8 handles (satty modifiers: Alt centered, Shift aspect-snap builtin list, Ctrl square),
Enter writes ONE lossless transform (origin visibly snapped), Esc cancels; PNG exact; mtime
always updates (journal 0032). Fullscreen GUI proof PASSED 2026-10-01: the rotated camera
JPEG cropped to 2728x3616 exactly as the overlay's label said (status "cropped to 2728x3616
on disk (lossless)", grid 8x16 shown - the swapped-MCU case live), the PNG cropped
pixel-exact to its label, mtimes moved, .webp refused byte-identical, Esc cancel survived,
no tmp files. The proof CAUGHT one bug, fixed on the spot: the applying Enter fell through
to the normal key loop in the same frame and toggled the grid (journal 0032 ledger). Bulk
rotate over the marked set: owner ruled 2026-10-01 "not needed right now" - recorded in
DESIGN sec 5 as a possible future feature, research first. NEXT: the v0.6.0 release bump is
prepared - the owner runs the package test (make build -> install -> test) and confirms,
then the agent tags v0.6.0. The llm_vibecoding_standard v1.3.0 ADOPTION PASS (TASKS.md,
TODO_human.md, standard.mk + make check, D-nnn ledger, width rewrap) is the next dedicated
session, owner-ruled 2026-10-01. Still unmeasured: one `--quick` with the panel closed + one
idle sample with it open (each needs the owner's own go).

## Read order
1. CLAUDE.md - rules + commands.
2. This file - status + self-test.
3. DESIGN.md - source of truth (principles, decisions D-001..D-008, feature catalog, spikes,
   research, risks, open questions). Then SURVEY.md for the competitive landscape, and
   docs/journal/ for the area you touch.

## Knowledge carried in-head, not obvious from the repo
- Origin: the owner is dissatisfied with existing viewers. mpv *.png is fast but dumb;
  xnviewmp is powerful but slow/closed; GIMP/Krita are editors. swayimg (C, Wayland, no
  toolkit) is the closest usable tool and the main thing to learn from. IrfanView is the
  reference feel.
- The dominant real-world action is riffling next/next/next through a folder - hence the
  lazy-load + prefetch obsession (principle 2).
- The organizer is FILE OPERATIONS, not metadata. Culling = move files to target folders by
  keypress.
- GUI toolkit was chosen by spike S1 = egui/eframe on wgpu (a vendored 0.36 fork with the
  PR #8398 Wayland occluded-CPU fix). blik-core stays toolkit-agnostic (R-1) so a future
  TUI/softbuffer front-end can reuse it.
- The reusable decode crates (image, fast_image_resize, kamadak-exif, libheif-rs, resvg,
  thumbhash, notify, sqlx) were chosen on their own merit, not copied from any other
  project.
- Spike code is throwaway reference. Lift patterns and numbers into DESIGN + journal 0000;
  never copy a spike file into app code as v0.1.

## Build / commands
`make` lists targets. `make check` (docs, the standard) / `make cargo-check` /
`make test` / `make fmt` / `make ascii-check`. Heavy
runs on real image folders are the owner's - the agent writes code + exact commands, the
owner runs and reports.

## Self-test (answer before working)
1. Is blik allowed to do brightness/contrast in v0? (Answer: no - D-003, structural only;
   maybe later.)
2. Where does a per-tool competitive finding get recorded, and where does the resulting
   verdict go? (Answer: finding -> RESEARCH_<tool>.md, a LIVING inventory with a `Last
   verified:` header (unfrozen 2026-08-29); verdict -> DESIGN feature catalog. A code change
   that flips a `blik:` status line in a RESEARCH file updates it in the same commit.)
3. Which GUI toolkit does blik use? (Answer: egui/eframe on wgpu - the vendored 0.36 fork
   carrying the PR #8398 Wayland occluded-CPU fix - decided by spike S1 (D-005). blik-core
   stays toolkit-agnostic so a TUI/softbuffer front-end can follow; the app paints one
   full-rect canvas via the fork's `ui()`. S6 proved `egui::Panel::left(..).show(ui, ..)` +
   `CentralPanel` work inside that root `Ui` - there is no `SidePanel` in egui 0.36 - which
   is how v0.5 added the tree panel: `crates/blik/src/tree.rs` paints the panel,
   `App::content` in main.rs paints the viewer / grid into the `CentralPanel`.)
4. Can you run a 50k-image scan benchmark yourself and paste the numbers? (Answer: not on
   the owner's REAL folders - write the code + exact command, the owner runs it and reports.
   Bounded, self-exiting checks on a sandbox - unit tests, `--selftest*` on generated
   images, a fullscreen GUI capture driven by swaymsg + wtype + grim - you run yourself.)
5. What does blik store per image on disk for tags/ratings? (Answer: nothing by default;
   opt-in CENTRAL SQLite only. No per-file sidecars - D-002.)
