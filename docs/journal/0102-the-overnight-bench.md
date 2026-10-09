# 0102 - The overnight bench of 2026-10-09: the repeat check FAILED, and the CPU placement lead (T-054)

- **Date:** 2026-10-09
- **Commits:** this commit (the night's CSVs, manifests, verdicts and log)
- **Tier:** 2
- **Decisions:** D-113, D-115 (no new D-row: nothing the night measured is clean enough to rule;
  the pinning choice waits on the owner, H-37). Later: D-116 (pinning ruled; the placement
  lead below is SUPERSEDED, neither rig was pinned)
- **Done when:** (T-054's) reliability PASS recorded, every baseline chunk done, BENCHMARKS.md
  gets a 0.6.24 baseline section. **Not met:** the repeat check FAILED, so the numbers below
  are recorded, marked, and are not a baseline.

> Plain English for an owner who does not read Rust fluently.

## What ran
- The owner's go: "it's night, DP-1 is yours, let's do this big ass behnchmark" (00:30).
  Before it, the DP-1 calibrate (journal 0100). Then `python -I bench/chunks.py --run overnight
  --keep-going --max-wait-min 30`, 01:06 to 03:40:
  - all 21 measured chunks are done; none was skipped by the preflight;
  - the 25 owner canaries (foot 23, claude 2) were alive after every batch;
  - it took 154 minutes, not the 273 estimated: the estimates were generous.
- The first start, at 01:01, crashed after rel-A. The kit's chunk runner could not handle
  blik's relative results path; fixed in bench_kit 0.1.2 (584c032, with a test). The
  restart ran rel-A again. The first attempt's files stay in
  `bench/results/overnight-attempt1/`, which git ignores.
- The DP-1 manifests record 24 open windows: foot 23, another program 1.
- In the repo: every chunk's CSV, `.manifest.json` and `.packages.txt`;
  `overnight.verdict.md` (every compare in full), `overnight.state.json` and `overnight.log`.
  The proof screenshots stay local (git ignores `bench/results/*/`).

## The repeat check: FAIL, and what it found
The same 3-viewer run three times on DP-1: A, B right after, C after a 10 minute pause.
- **A vs B, 3 flags, all on the control viewers:**
  - swayimg next: 44.1 -> 38.0 ms;
  - qView open: 123.0 -> 115.8 ms;
  - qView map: 48.5 -> 44.4 ms.

  Each shift is smaller than that metric's own spread (IQR 6-14 ms). The compare flags a
  median move over max(5 %, 3 ms) and ignores the spread, so with n = 15 such flags come by
  chance. That is a compare weakness (the kit's T-006), not a moving rig.
- **A vs C, 7 flags, all on blik; the controls held within 2.6 %:**
  - blik open: 221.6 -> 273.8 ms (+24 %);
  - blik's toolkit start (`t_app_new`: main() to App::new, which is eframe + wgpu init):
    110 -> 156 ms (+42 %);
  - decode: 72 ms in every run, unchanged.
- **The per-run values show why.** On DP-1 blik's toolkit start falls into one of two modes,
  about 55 ms apart: fast ~95-120 ms or slow ~150-195 ms.
  ```
  blik_t_app_new, ms, in run order
  rel-A (DP-1)     147 139 162 100 99 101 107 157 109 119 151 106 164 164 104 110
  rel-B (DP-1)     161 92 95 156 99 168 152 157 168 168 169 99 105 103 104 112
  rel-C (DP-1)     195 153 82 163 156 117 160 170 104 127 162 178 164 160 92 115
  hl-rel-A (head.) 176 112 116 112 108 116 110 109 115 110 101 116 111 66 117 108
  g80-warm (DP-1)  148 163 154 155 112 162 166 166 94 100 102 91 99 158 95 105 99 122 103 162 155
  ```
  - The median follows the mix: rel-A had 6 slow runs of 16, rel-C 11 of 16.
  - The order is not the cause: both modes follow the same viewer (qView in the rel chunks,
    nsxiv in g80-warm).
  - The modes come in stretches of minutes (g80-warm: runs 0-7 slow, 8-16 fast, 19-20
    slow).
  - swayimg and qView have no modes. On the headless rig, blik ran in the fast mode in all
    15 runs.
- **The lead (UNVERIFIED): where the CPU runs blik.** SUPERSEDED 2026-10-09 (D-116): wrong.
  Neither rig was pinned: bench.py's `Bench.launch` starts every contender, on both rigs, with
  a plain Popen and never calls the kit's `spawn_contender`. The first two bullets below were
  read off the kit's docstring, not off blik's launch path. The headless rig was fast in 15 of
  15 runs unpinned, so placement does not separate the rigs. The test is now timers inside the
  eframe start plus a placement run (T-057).
  - (wrong) The headless rig pins every contender to CPUs 0-7 and 16-23 (bench_kit
    `rig.spawn_contender` -> `bench_cpus`, "the CCD with the larger L3"), and its probe to the
    other CCD.
  - blik's own DP-1 path (bench.py; T-055 has not moved it onto the kit yet) pins nothing.
  - This Ryzen 9 9950X3D has one CCD with a 96 MB L3 (CPUs 0-7, 16-23) and one with 32 MB
    (8-15, 24-31). Its `amd_x3d_mode` is `frequency`, which steers new tasks to the 32 MB
    one.
  - The eframe + wgpu + Mesa start reads a lot of code and data; a small viewer's start does
    not.
  - The manifests do not record the pinning, so the compare's "rig differences" never named
    it (the kit's T-006).
  - The test: rel-A on DP-1 pinned to each CCD, and unpinned (H-37, the owner's go).

## Headless parity (bench_kit O-1): not measured cleanly
- parity-rel: 9 flags; parity-g80: 28 flags; parity-gallery: PASS. None of it is a verdict:
  - **CPU placement:** pinned on one rig only (above). SUPERSEDED (D-116): neither rig was
    pinned, so placement is not a confound of this compare.
  - **The twins differ:**
    - hl-g80-warm ran 5 runs with idle, against g80-warm's 20 without;
    - hl-gallery ran 3 gallery runs, against 5.

    The matrix was wrong (this session's error).
  - **The gallery PASS is empty:** the compare never flags with fewer than 5 runs on a side,
    so 3 vs 5 cannot fail. Underneath it, blik's gallery open is 341 ms on DP-1 vs 178 ms
    headless; swayimg's is 686 vs 692.
  - **Two flagged metrics are tied to the rig by nature:**
    - `open_ncc_fit` (how well the probed square matches the reference): 0.9 -> 1.0 for every
      viewer, since the headless capture is cleaner;
    - `idle_vram_dev_delta`: device VRAM, which on DP-1 includes the real display's own
      buffers.

    Neither belongs in a parity compare.
- What matched where both sides had 15 runs (rel), open-to-pixels: blik +0.9 %, swayimg +0.4 %,
  qView -3.3 %.
- O-1 stays open. The next parity run pins both rigs alike (D-116: both were unpinned this
  night) and gives the twins identical arguments.

## The 0.6.24 numbers (recorded and marked: not a baseline)
From `python -I bench/plot.py <csv> --out <scratch> --table <scratch>/t.md` (verbatim), g80-jpeg,
DP-1, 20 runs. blik's line carries its two modes.
```
### open-to-pixels (ms)
| qview | qview 7.1-2 | 118 / 129 (20) | 115 / 115 (1) |
| imv | imv 5.0.1-2 | 127 / 135 (20) | 138 / 138 (1) |
| feh | feh 3.13.1-1 | 127 / 130 (14) | - |
| nsxiv | nsxiv 34-1 | 129 / 138 (16) | 127 / 127 (1) |
| oculante | oculante 0.9.6-1 | 147 / 152 (20) | 138 / 138 (1) |
| swayimg | swayimg 5.6-2 | 157 / 168 (20) | 164 / 164 (1) |
| xnviewmp | xnviewmp 1.11.5-1 | 200 / 209 (20) | 204 / 204 (1) |
| nomacs | nomacs 1:3.23.3-1 | 219 / 228 (20) | 225 / 225 (1) |
| loupe | loupe 51.0-1 | 246 / 258 (20) | 248 / 248 (1) |
| blik | blik 0.6.24 | 255 / 294 (20) | 259 / 259 (1) |
| pqiv | pqiv 2.13.3-4 | 263 / 331 (14) | 306 / 306 (1) |
| geeqie | geeqie 3.2-2 | 652 / 696 (20) | 648 / 648 (1) |
### next-image (ms)
| pqiv | pqiv 2.13.3-4 | 28 / 33 (13, x1) | 24 / 24 (1) |
| blik | blik 0.6.24 | 29 / 34 (20) | 31 / 31 (1) |
| qview | qview 7.1-2 | 31 / 37 (20) | 26 / 26 (1) |
| loupe | loupe 51.0-1 | 33 / 39 (20) | 31 / 31 (1) |
| nomacs | nomacs 1:3.23.3-1 | 39 / 46 (20) | 43 / 43 (1) |
| swayimg | swayimg 5.6-2 | 44 / 52 (20) | 48 / 48 (1) |
| imv | imv 5.0.1-2 | 75 / 79 (20) | 71 / 71 (1) |
| oculante | oculante 0.9.6-1 | 91 / 101 (20) | 101 / 101 (1) |
| xnviewmp | xnviewmp 1.11.5-1 | 98 / 104 (20) | 100 / 100 (1) |
| nsxiv | nsxiv 34-1 | 104 / 115 (16) | 104 / 104 (1) |
| feh | feh 3.13.1-1 | 146 / 149 (14) | - |
| geeqie | geeqie 3.2-2 | 159 / 180 (20) | 151 / 151 (1) |
### resident memory (MB), g80-cold-idle, 3 runs
| nsxiv 78 | feh 79 | swayimg 190 | blik 214 | loupe 223 | imv 257 | nomacs 275 |
| geeqie 302 | oculante 302 | xnviewmp 306 | qview 357 | pqiv 413 |
```
- **Against 2026-09-01 (blik 0.4.1, BENCHMARKS.md):**
  - open 241 -> 255 ms (a mix of both modes);
  - next 42 -> 29 ms;
  - resident memory 469 -> 214 MB, from the heaviest of twelve to 4th (after 3 idle
    runs).
- **Other g80-cold-idle readings:** file-cold open: blik 265 ms; idle and occluded CPU: 0 %
  for all twelve.
- **jpeg-sizes, open / next medians, ms (blik next comes from its prefetch):**
  - 12 -> 22 MP: blik 210 / 28, swayimg 157 / 48;
  - 50 -> 60 MP: blik 515 / 26, swayimg 394 / 87, imv 288 / 389;
  - 75 -> 162 MP panoramas: blik 530 / 31, swayimg 571 / 176, imv 387 / 469.
- formats, open median in ms (5 runs each; `-` = never opened), from the per-chunk CSVs:
  ```
  viewer          jpeg      png8 webp-loss      avif      heic       jxl       gif       svg     png96
  blik             202       251       308       265       605       400       252       292       770
  feh              153       185       207       204       562       144        38      2033      1162
  geeqie           654       753       815       834      1442       892       595      5551      1890
  imv              102       193       214       153       512       212        80       426      1077
  loupe            234       270       358       285       617       287       292       492       846
  nomacs           168       254       283         -         -         -       131       387      1189
  nsxiv            108       186       202       153       508       111       110      1903      1159
  oculante         108       158       257       245       536       212       103      1086       689
  pqiv             391       250       353       402       704       300       133      2577      1044
  qview             96       180       199         -         -         -        66       161      1076
  swayimg          130       232       237       187       549       136       139       562      1356
  xnviewmp         172       251       290       250       530       201       195       405      1222
  ```
  blik's JXL (400 ms vs 111-300) and HEIC (605 vs 508-704) are slow, but that is one
  night, with the modes, at n = 5.

## The failed runs and their causes
- **nomacs and qView open no AVIF, HEIC or JXL:** every run ends in "no image content". The
  viewer lacks the format; the harness is not at fault.
- **oculante, "no image content within 20s":**
  - pics2: 10 runs of 10;
  - formats-jpeg: 3 of 5.

  Likely the probe square: oculante draws off-centre (journal 0100). UNVERIFIED for pics2.
- **feh, nsxiv and pqiv, "no window within 20s":** 1 to 6 runs per chunk, on both rigs
  (feh: 6 of 20 in g80-warm). Cause UNVERIFIED.
- **"Next" not seen:**
  - imv, qView and feh on pics2, every run;
  - XnViewMP on 50 -> 60 MP (4 of 4) and on the SVG pair (6 of 6);
  - pqiv headless, 5 of 6 (its known `space` problem, journal 0099).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** blik's two modes come from CPU placement. **Would break if:** pinned DP-1 runs
  still show both modes. Then the next suspects are the real output's surface feedback
  (scanout tranches that the headless output never sends) and Mesa's swapchain setup;
  stamps inside the vendored eframe start (O-7) would split them. **Check:** H-37.
  BROKEN 2026-10-09 before any run (D-116): the premise "the headless rig pins" was false, and
  the unpinned headless rig never showed the slow mode. The timers go in first (T-057).
- **Assumed:** the controls' A vs B flags are chance (each shift is inside its IQR). **Would
  break if:** a spread-aware compare (the kit's T-006) still flags them.
- **Assumed:** the night's numbers for the other eleven viewers are usable as a rough map.
  **Would break if:** pinning moves them too; then every number of the night is rig-bound.
  BENCHMARKS.md keeps the 2026-09-01 verdict until a PASS.

## How to verify
- `python -I bench/chunks.py --status overnight`: 21 done, 5 compares, 2 marks.
- `bench/results/overnight.verdict.md`: every compare with its rows.
- `python -I bench/compare.py bench/results/2026-10-09-desktop-overnight-rel-A.csv --
  bench/results/2026-10-09-desktop-overnight-rel-C.csv --controls swayimg,qview`: 7 flags.
