# S27 - video_tiles: RESULTS

**Verdict: PASS (2026-11-06)** for six libmpv players in one eframe glow window: six 1080p
clips with sound (H.264, HEVC 10-bit, AV1; 59.94 fps), each its own core and render context,
drawn as a 3 x 2 grid on 3440x1440, dropped and delayed no frame in 3 runs of 30 s, at 0.74x
the CPU (13.8 % against 18.6 % of a core, medians) and 0.86x the VRAM (921 against 1077 MB)
of the same clips in six blik windows placed as a media library organizer places them; every core decoded on vaapi
and played its sound through PipeWire. The tiles (T-161) may be built.

## Where and how
- 2026-11-06 04:07, desktop (32 threads, RX 9070), mpv 0.41 / libmpv, bench_kit's private
  headless sway at DP-1's mode (3440x1440) with its own PipeWire, never the owner's screen or
  sound; the box free (`marker.py`: free; a plan mark held over the runs), load1 0.86 to 1.3
  at the runs' starts. `python -I ../bench_kit/tools/busy.py -- python -I
  spikes/video_tiles/run.py --runs 3 --secs 30 --players tiles,bliks`; the order alternates
  each run.
- The spike: `cargo build --release --offline` (zero warnings; its Cargo.lock seeded from
  blik's, as the offline index lacks a Windows-only crate eframe's resolve names).
- The baseline: /usr/bin/blik 0.6.57 (the installed package), six processes started as a media library organizer
  starts them (`--input-ipc-server`, `--mpv-config` with `loop-file=inf`, `hwdec=auto-safe`,
  `mute=no`; `--single`, minimal chrome), each window floated without a border into its cell
  by pid through swaymsg (a media library organizer's swayTiler, a media library organizer internal/mpv/tile.go).
- Measured over each core's mpv socket after all six played (position past 0.5 s) plus 2 s:
  `frame-drop-count`, `decoder-frame-drop-count`, `vo-delayed-frame-count` before and after
  30 s; `hwdec-current`, `current-ao`, `mute`; CPU of the processes from /proc; VRAM and GTT
  from fdinfo (bench_kit's gpumem probe) at mid-run. Raw rows:
  `results/2026-11-06-s27.csv`.

## Numbers (per run; CPU in % of one core, memory in MB)
| run | player | CPU | VRAM | GTT | all six playing | dropped | delayed |
|---|---|---|---|---|---|---|---|
| 0 | tiles (one window) | 14.6 | 921 | 109 | 742 ms | 0 | 0 |
| 0 | six bliks | 17.3 | 1142 | 124 | 1112 ms | 0 | 0 |
| 1 | six bliks | 21.5 | 1077 | 124 | 999 ms | 0 | 0 |
| 1 | tiles (one window) | 13.8 | 901 | 113 | 735 ms | 0 | 0 |
| 2 | tiles (one window) | 12.1 | 921 | 111 | 712 ms | 0 | 0 |
| 2 | six bliks | 18.6 | 1069 | 124 | 1051 ms | 0 | 0 |

- The spike drew 1957-1960 frames per tile per run (59.7 a second over the process's life,
  start included): one render per video frame. Its longest single render was 34-39 ms on tile
  0 (the first render: libmpv's shaders) and at most 14 ms on the others.
- The bar's lines (D-225): 0 dropped frames in every tile PASS (max 0; delayed 0); CPU at most
  1.5x or 2 points over six bliks PASS (0.74x); VRAM at most 1.5x PASS (0.86x); hardware
  decode on every core PASS (vaapi); six live audio outputs, none muted PASS (pipewire).

## A first judged run that did not count
The first run (04:03, `results/2026-11-06-s27-looped-invalid.csv`) played the 20 s clips
looped inside the 30 s window. mpv resets its drop counters when a file loops, so "after minus
before" came out negative (-1 to -37) and hid whatever dropped before the loop. run.py now
plays 60 s stream copies (`ffmpeg -stream_loop 2 -c copy`, no encode, in bench/scratch/s27)
and refuses a run where a counter goes back. The verdict above is the second run's.

## What T-161 takes from here (patterns, never the code)
- One core and one render context per tile, each rendering into its own framebuffer at its
  tile's size on the window thread, `BLOCK_FOR_TARGET_TIME` 0, one `request_repaint_after(1
  ms)` per update callback.
- `gpu-hwdec-interop=vaapi` (blik's D-195 choice) and the Wayland display passed to each
  render context: vaapi on all six.
- Sound per tile is each core's own `mute`; six unmuted cores mix in PipeWire.
- Not measured: 4K tiles, more than six, focus / close / swap of tiles, seeking six at once.
