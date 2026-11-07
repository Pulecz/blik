# S28 - collage_video_cells: RESULTS

**Verdict: PASS (2026-11-07, bar 2)** for the collage's cells over one list beside D-226's
tiles: after one unrecorded warm-up run per mode, six 1080p cells with sound dropped and
delayed no frame in 3 judged runs of 30 s, at 1.02x the tiles' CPU (13.4 against 13.1 % of a
core, medians), 1.01x their RSS (375 against 372 MB) and 1.02x their VRAM (921 against 901
MB), vaapi on every core; a cell reached its next clip's first frame in the same time as a
tile (median 59 ms both ways, max 75 / 74 ms, 18 switches each). Walking blik's one list
from the host costs nothing measurable beside mpv's own playlist. Whether the cells become a
feature is the owner's ruling (T-171).

Bar 1 (the first series, the same day) FAILed: its first cells run, on a box at load1 21.8,
dropped 4-5 frames in all six cells; the rest of that series dropped none. Bar 2 (RUN.md,
written before it ran) added the warm-ups and a time on every drop; its two cold warm-ups
(cells at load1 6.1, tiles at 4.6) and every judged run came in at load1 3.1 to 7.1. Bar 1's
sections follow bar 2's.

## Bar 2 (the rerun, 2026-11-07 18:21-18:27)
- Same rig, clips, list, modes and measures as bar 1 (below); `python -I
  ../bench_kit/tools/busy.py -- python -I spikes/collage_video_cells/run.py --runs 3 --secs
  30 --warmup --tag s28-bar2 --gate-secs 1800`, a plan mark held. A first try at 18:11
  stopped at its own gate after the warm-ups and one judged run (all 0 drops): another
  session's import held about 15 cores and the rig preflight refused for 300 s; nothing of
  it is counted. Raw rows (the warm-ups as run -1): `results/2026-11-07-s28-bar2.csv`.

| run | mode | CPU | RSS | VRAM | GTT | all six playing | dropped | delayed | switch gap per cell (ms) | load1 |
|---|---|---|---|---|---|---|---|---|---|---|
| warm-up | cells | 11.9 | 380 | 921 | 111 | 775 ms | 0 | 0 | 35 / 59 / 59 / 42 / 58 / 58 | 6.1 |
| warm-up | tiles | 13.9 | 381 | 901 | 113 | 699 ms | 1 (cell 0) | 0 | 37 / 39 / 41 / 63 / 80 / 84 | 4.6 |
| 0 | cells | 13.4 | 375 | 901 | 111 | 722 ms | 0 | 0 | 35 / 59 / 59 / 75 / 59 / 66 | 3.7 |
| 0 | tiles | 11.0 | 373 | 901 | 111 | 760 ms | 0 | 0 | 40 / 56 / 60 / 74 / 58 / 58 | 5.6 |
| 1 | tiles | 13.1 | 368 | 905 | 113 | 699 ms | 0 | 0 | 35 / 59 / 59 / 50 / 59 / 61 | 4.3 |
| 1 | cells | 11.3 | 376 | 921 | 113 | 710 ms | 0 | 0 | 35 / 59 / 59 / 75 / 58 / 64 | 3.1 |
| 2 | cells | 14.8 | 375 | 921 | 113 | 709 ms | 0 | 0 | 35 / 59 / 59 / 75 / 59 / 67 | 6.0 |
| 2 | tiles | 13.5 | 372 | 901 | 111 | 707 ms | 0 | 0 | 35 / 58 / 59 / 42 / 59 / 59 | 7.1 |

- The bar's lines over the judged runs: 0 dropped frames in every cell PASS (max 0; delayed
  0); CPU at most 1.2x PASS (1.02x); RSS at most 1.2x PASS (1.01x); VRAM at most 1.2x PASS
  (1.02x); hardware decode on every core PASS (vaapi). Reported beside: the tiles' own drops
  0; where the cells' drops fell: none to place.
- The warm-ups, never judged: the cold cells start dropped none; the tiles' warm-up dropped
  1 frame in cell 0, 340 ms after that cell's switch (mpv's own playlist advance), the only
  drop of the series.
- What this says of bar 1's run 0 (UNVERIFIED, no time per sample there): two more cold
  starts at load1 4-6 dropped nothing in the cells, so the cold start alone does not explain
  it; the box's load (load1 21.8, the series' highest) is the remaining lead.

# Bar 1 (the first series)

## Where and how
- 2026-11-07 12:15-12:19, desktop (32 threads, RX 9070), mpv 0.41.0-7 / libmpv, bench_kit's
  private headless sway at DP-1's mode (3440x1440) with its own PipeWire, never the owner's
  screen or sound. A plan mark held over the runs (`marker.py plan --start "blik S28
  collage_video_cells runs"`). The box was NOT idle: load1 18.4 to 21.8 at the runs' starts
  (llama-server near 100 % of a core, two browsers, other sessions); each run started only
  after `scripts/rig-preflight.py` passed three times in a row (foreign busy cores under 1.5
  on the contenders' L3), never forced. S27 ran at load1 0.86 to 1.3.
- `python -I ../bench_kit/tools/busy.py -- python -I spikes/collage_video_cells/run.py
  --runs 3 --secs 30`, the order alternating (cells, tiles, tiles, cells, cells, tiles). The
  spike: `cargo build --release --offline`, zero warnings.
- The list: S27's six CC0 1080p clips with sound (public-videos-1: granvia-snow and
  supertree-night, each H.264, HEVC 10-bit, AV1; 59.94 fps, 20 s), then the same six moved
  on by three, so each cell's second clip is another scene and codec. `--mode tiles`: cell
  i's core gets entries i and i + 6 as its playlist (D-226). `--mode cells`: cell i's core
  loads entry i; its event thread loads entry i + 6 at END_FILE with reason eof (T-171).
  `keep-open=no`, `idle=yes`; options, render contexts and sockets as S27.
- Measured over each core's mpv socket, from one second after all six played (time-pos past
  0.5 s), for 30 s, sampled every 0.25 s: `frame-drop-count`, `decoder-frame-drop-count`,
  `vo-delayed-frame-count`, summed across the switch (a value below the last sample is a new
  file's counter, counted from 0); `hwdec-current`, `current-ao`, `mute` at the end. CPU of
  the process from /proc over the 30 s; RSS from /proc and VRAM / GTT from fdinfo
  (bench_kit's gpumem probe) at mid-run. The switch gap from the spike's own event lines.
  Raw rows: `results/2026-11-07-s28.csv`.

## Numbers (per run; CPU in % of one core, memory in MB)
| run | mode | CPU | RSS | VRAM | GTT | all six playing | dropped | delayed | switch gap per cell (ms) | load1 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0 | cells | 15.2 | 365 | 1474 | 38 | 967 ms | 26 (4, 4, 5, 5, 4, 4) | 0 | 36 / 59 / 59 / 42 / 59 / 59 | 21.8 |
| 0 | tiles | 13.9 | 372 | 901 | 111 | 722 ms | 0 | 0 | 35 / 58 / 59 / 41 / 58 / 59 | 20.1 |
| 1 | tiles | 13.7 | 373 | 901 | 111 | 698 ms | 0 | 0 | 35 / 59 / 59 / 42 / 59 / 59 | 19.5 |
| 1 | cells | 13.2 | 370 | 921 | 109 | 732 ms | 0 | 0 | 35 / 59 / 59 / 41 / 59 / 59 | 19.4 |
| 2 | cells | 15.1 | 375 | 901 | 109 | 723 ms | 0 | 0 | 35 / 57 / 59 / 43 / 58 / 59 | 19.4 |
| 2 | tiles | 12.6 | 372 | 905 | 111 | 720 ms | 0 | 0 | 35 / 59 / 59 / 75 / 58 / 59 | 18.4 |

- `decoder-frame-drop-count` 0 everywhere: the drops are the vo's (late frames dropped at
  display), not the decoders'.
- The bar's lines: 0 dropped frames in every cell FAIL (max 5, run 0); CPU at most 1.2x PASS
  (1.10x); RSS at most 1.2x PASS (1.00x); VRAM at most 1.2x PASS (1.02x); hardware decode on
  every core PASS (vaapi). Reported beside: the tiles' own drops 0; sound on every core,
  none muted (pipewire); the switch gap median 59 ms in both modes, max 59 (cells) and 75 ms
  (tiles).
- The switch costs nothing extra: a host's `loadfile` at END_FILE and mpv's own playlist
  advance reach the next first frame in the same time, per cell to the millisecond (the
  H.264 cells 0 and 3 at 35-43 ms, the HEVC / AV1 cells at 57-59 ms), in run 0 too.

## Run 0 of the cells (what is known, what is not)
- Known: it was the series' first run, the first start of the spike on a fresh rig. All six
  cells dropped 4-5 frames each, an even spread across six cores and three codecs; one stall
  of the one window thread that renders every cell drops a frame in each cell at once, a
  per-cell switch would not drop evenly in all six. It took 967 ms to have all six playing
  (720-732 ms in every other run) and held 1474 MB of VRAM at mid-run (901-943 MB in every
  other run). Its switch gaps match every other run's.
- Not known (UNVERIFIED): when in the 30 s the frames dropped (run.py summed the counters
  without a time per sample), so "at start, not at the switch" is the lead, not a finding;
  and whether the box's load (load1 21.8 at its start, the highest of the six) or the cold
  start (shader compiles, the GPU's clocks) caused it. S27's run 0, at load1 under 1.3,
  dropped none.
- The bar has no warm-up run; B-55 (video-bench.py) runs one unrecorded warm-up pair for the
  same reason. Adding one now would be a new bar after the result, so the verdict stays
  FAIL.

## Limits
- The counters were read every 0.25 s; a file whose counter passed the last sample's value
  within 0.25 s of the switch is undercounted by that value (never overcounted).
- Six 1080p cells, two clips each, one switch per cell; not measured: 4K cells, more cells,
  cells switching at once against the window's draws, a host walking a list in blik's own
  loop (the spike's event thread stands in for it), seeking.

# Both bars

## What T-171 takes from here (patterns, never the code)
- A host walks one list with `loadfile <next>` on END_FILE reason eof (`keep-open=no`,
  `idle=yes`, so a core stays alive between clips); the gap equals mpv's own playlist
  advance.
- mpv resets `frame-drop-count` / `vo-delayed-frame-count` at each new file: any per-cell
  count across a switch sums segments (as here), or a cell's drops before the switch vanish.
