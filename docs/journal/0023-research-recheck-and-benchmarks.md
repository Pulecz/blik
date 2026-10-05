# 0023 - research re-check done properly + the first measured BENCHMARKS + the v1.0 re-slice

- Date: 2026-08-29
- Commits / spikes: 24da4a5 (blik `--grid` + `--verbose` first-paint stamp), a1cc89c /
  ff13089 / 6426ab6 / 648bcd4 (11 new RESEARCH files), 4315d80 + 0b37f3c (bench/ harness),
  0b8bb9f (results), f3fa203 (RESEARCH files unfrozen), the `research(<tool>)` verification
  commits, b2636a8 (BENCHMARKS.md), (this)
- DESIGN refs: 2 (positioning rewritten), 5 (new catalog lines), 6 (S7), 7 (gaps
  superseded), 10, O-13, O-14

## What + why
The 2026-08-28 audit (journal 0022) said the research corpus had the same blind spots the
code had, and that "fast" was the owner's feeling, not a number. The owner made both
critical before any more code: research the whole landscape properly (open and closed
source, the culling-native tools, the anchor tools XnViewMP + IrfanView, the Rust peers,
archive and terminal viewers) and MEASURE blik against the other "fast" viewers in a
document the repo can show - graphs, proofs, no sugar. This entry covers: what culling
actually is, how the benchmark measures pixels from outside a process, what the numbers say
about blik 0.4.1 (not flattering), why the research files were unfrozen, and the v1.0
re-slice the owner ruled.

## Concepts explained (Rust / Wayland / GPU / terminal)
- CULLING is a pipeline, not "picking the good ones": ingest -> a FIRST PASS at speed, where
  the tools show the RAW's embedded JPEG and never decode the RAW (Photo Mechanic's whole
  reason to exist) -> reject / flag / rate with single keys, written to XMP sidecars or a
  catalog -> group bursts and COMPARE (2-up with linked zoom so you judge focus at 100% on
  both) -> a second pass on the keepers -> output (move / copy / hand off to the editor).
  blik does the first pass and the output step natively (the digit keys MOVE files - the
  most aggressive default in the whole landscape, everyone else flags first), lacks compare
  (v0.9) and never writes sidecars by design. RESEARCH_culling-tools.md has the sources.
- MEASURING FROM OUTSIDE: a viewer cannot be trusted to time itself, and most of them cannot
  be asked. So bench/bench.py spawns each viewer the same way and watches the SCREEN: `grim`
  grabs a 96x96 patch of the output every ~14 ms; the moment the patch stops being the flat
  empty workspace and shows texture (a standard deviation above 8, twice in a row, confirmed
  by a second patch far away) is "open-to-pixels". The window's appearance in sway's tree is
  "window-mapped"; the difference is decode + upload. The probe's own delay was measured,
  not guessed: blik prints a timestamp when it uploads the texture, and the screen probe
  fired 24 ms after it (median). Everyone pays the same 24 ms, so it stays in the numbers.
- Why standard deviation and not a picture match: a normalized cross-correlation against the
  expected image IS computed and logged, but nomacs keeps a menu bar, feh an X title bar,
  XnViewMP a toolbar, so the image sits a few pixels off and the match drops; the texture
  test does not care where the image sits, only that it is there. The NCC is in the CSV for
  anyone who wants to argue.
- Why keys go through /dev/uinput: `wtype` creates a virtual keyboard with its own keymap;
  swayimg and winit-0.28 apps (oculante) read the keymap once and then misread every key
  from it. A uinput device is a real keyboard to the kernel, so every viewer sees the same
  event. The user is in group `input`.
- Why 498 MB: `PREFETCH_RADIUS = 3` (crates/blik/src/main.rs) decodes 3 neighbours on each
  side into full-resolution RGBA (4592 x 3448 x 4 bytes = 63 MB each) under a 512 MiB cap
  (blik-core prefetch.rs), so 7 frames sit in RAM, and the current frame's CPU copy stays
  after the GPU upload. That is exactly why next-image is 40 ms (already decoded) - and why
  the footprint is the worst of seven. `[perf] thumb_workers` only sizes the GRID pool; in
  viewer mode its six threads sit idle. There is no knob today.
- LIVING RESEARCH FILES: "frozen after commit" sounded rigorous but meant a wrong fact or a
  stale `blik: MISSING` lived forever, and 48 claims were labelled UNVERIFIED with no path
  to fix them. The files now carry `Last verified:` + `Changelog:` and are re-verified;
  verdicts still live only in DESIGN.

## Key files walked
- bench/bench.py: `Probe` (the grim loop), `Keys` (uinput), `Bench.run_open` (spawn -> map
  -> pixels -> proof screenshot), `run_next`, `run_idle`, `preflight`, `prepare_images`
  (read-only copies + sentinel), `pick_regions` (probe patches inside the fitted image,
  off-centre, highest contrast). bench/plot.py: medians + p95 charts and the markdown tables
  BENCHMARKS.md pastes. bench/viewers.toml: each viewer's flags, next key, seed config,
  note. crates/blik/src/main.rs: `note_first_paint`, `--grid`.
- DESIGN.md sec 2 (positioning from numbers), sec 5 (the new lines), sec 11 O-13 / O-14;
  ROADMAP.md (v0.8 / v0.9 / v1.0); BENCHMARKS.md; the 23 RESEARCH files.

## Assumptions + risks (the postmortem ledger)
- Assumed: the probe's +24 ms is the same for every viewer. Would break if: a viewer paints
  the image progressively (a blurry first pass crosses the texture threshold early). DESIGN
  bet: none; the proof screenshots show full images for all seven, but a progressive viewer
  would need the NCC gate turned on.
- Assumed: one 16 MP JPEG on one 9950X3D with the `powersave` governor represents "open".
  Would break if: the second image set (tall PNG, WebP) or a slow CPU (R-7) reorders the
  field. DESIGN bet: R-7 stays open; the pics2 set is prepared, not run.
- Assumed: N=3 is enough for idle CPU and RSS. Would break if: a viewer's RSS depends on
  timing (a prefetch that had not finished). DESIGN bet: blik's 498 is deterministic (7
  frames fit the cap); others may be under-reported.
- Assumed: feh's 4 + 1 invalid runs ("window never mapped") are an Xwayland race, not feh.
  Would break if: it recurs under a native X server. DESIGN bet: none; N=16 is stated.
- Assumed: XnViewMP's splash and Loupe's fade-in belong in their numbers because the user
  waits for them. Would break if: a reviewer wants "engine" time. DESIGN bet: both stated in
  Caveats.
- Assumed: the owner's rulings (v0.8 perf debts, v0.9 compare + color + JXL + RAW preview)
  are the right size for one person. Would break if: v0.9 turns into a color-science rabbit
  hole. DESIGN bet: "ICC -> sRGB via moxcms, untagged = sRGB, monitor profiles later" is the
  whole v0.9 scope.
- Assumed: unfreezing the research files does not turn them into opinion. Would break if: a
  `blik:` line is edited without a code change behind it. DESIGN bet: DOC-SYNC ties `blik:`
  lines to commits.

## How to verify
- `make bench` prints the batch; `python3 bench/plot.py bench/results/2026-08-29-desktop.csv
  --table /tmp/t.md` reproduces bench/results/2026-08-29-desktop.md byte for byte; the charts
  regenerate identically (stable ordering was a bug found and fixed in 0b37f3c).
- `grep -c UNVERIFIED RESEARCH_*.md` is 0 everywhere except the two `LIVE-CHECK PENDING`
  items in RESEARCH_XnViewMP.md; every RESEARCH header has `Last verified: 2026-08-29`.
- `make ascii-check` clean.

## Open questions (optional)
- The five calibrate-only viewers (imv, qView, Geeqie, pqiv, nsxiv) need a pane-aware
  detector and per-key proof before they are published; imv and nsxiv would sit next to feh
  at the top.
- Full-cold (drop_caches) is owner-assisted and not yet run; file-cold shows +10-30 ms for
  everyone.
