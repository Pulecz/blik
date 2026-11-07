# S28 - collage_video_cells: RESULTS

**Verdict: FAIL (2026-11-07)** by the bar written before the run: "0 dropped frames in every
cell in cells mode" failed in run 0, where all six cells dropped 4-5 frames (26 in all);
runs 1 and 2 of the cells dropped none, and the tiles none in any run. Every other line
passed: the cells' CPU 1.10x the tiles' (15.1 against 13.7 % of a core, medians), RSS 1.00x
(370 against 372 MB), VRAM 1.02x (921 against 901 MB), vaapi on every core. The switch to a
cell's next clip took the same time in both modes (median 59 ms, end-file to the next first
frame, 18 switches each). What the cells cost beside the tiles is within the bar; the one
FAIL is a single cold run on a loaded box, its cause not measured (below). The ruling is the
owner's.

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

## What T-171 takes from here (patterns, never the code)
- A host walks one list with `loadfile <next>` on END_FILE reason eof (`keep-open=no`,
  `idle=yes`, so a core stays alive between clips); the gap equals mpv's own playlist
  advance.
- mpv resets `frame-drop-count` / `vo-delayed-frame-count` at each new file: any per-cell
  count across a switch sums segments (as here), or a cell's drops before the switch vanish.
