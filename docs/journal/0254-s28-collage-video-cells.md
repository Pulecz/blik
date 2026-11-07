# 0254 - Spike S28: the collage's cells as playing tiles over one list (T-171), FAIL

- **Date:** 2026-11-07
- **Commits:** `bef0e97` (the spike written), `7f22370` (its run gate), (this commit) (the runs
  and the verdict)
- **Tier:** 3 (spike S28)
- **Decisions:** none new; D-226 (the tiles as built) stands until the owner rules on T-171
- **Done when (TASKS T-171, agreed 2026-11-07):** spike S28 in spikes/collage_video_cells/ (its
  own crate, RUN.md + RESULTS.md, `Verdict:`), six cells over S27's six 1080p clips on one list
  (each cell its own core, at its end the entry six on), headless, against S27's tiles with the
  same clips: CPU, memory, start time, dropped frames; PASS within 1.2x the tiles' CPU and memory
  with 0 drops; then the owner rules whether it becomes a feature; no app code.

> Plain English for an owner who does not read Rust fluently. The numbers are in
> spikes/collage_video_cells/RESULTS.md; this entry says what they mean.

## What + why
The owner asked on 2026-11-06 for a later try of "Cells of one list": the picture collage
(`w`) lays blik's one list into cells; could a video cell play its clip and, at its end, take
the item six further on in the same list? The tiles built in 0.6.58-0.6.61 (D-226) do it the
other way: each tile is an mpv with its own playlist, and mpv moves on by itself. S27 already
showed six cores in one window cost nothing worrying (D-225); S28 measured only what the
cells add, the host walking the list.

The answer in numbers: almost nothing. Two of three cell runs dropped no frame, used 1.10x the
tiles' CPU (15.1 against 13.7 % of one core), the same RSS (370 against 372 MB) and VRAM (921
against 901 MB), and a cell reached its next clip's first frame in the same 35-59 ms as a tile
(median 59 ms both ways, the H.264 cells faster). The first cell run, though, dropped 4 or 5
frames in every one of the six cells, and the bar said 0 drops in every cell, so the verdict
is FAIL as written. The bar is not moved after the result.

## Concepts explained
- **Walking a list from the host:** with `keep-open=no` and `idle=yes`, an mpv core that
  finishes its file sends an END_FILE event with reason eof and then waits, alive and empty.
  The spike's event thread answers that event with `loadfile <next file>`; in blik it would
  be blik's own list deciding which file comes next. mpv's own playlist advance does the same
  thing inside mpv, which is why both modes switch in the same time.
- **Why one stall drops a frame in every cell:** all six cells are drawn by one window thread
  (one glow context, six render contexts). A frame that comes late for the screen is dropped
  by mpv's video output, cell by cell. When that one thread stalls, every cell is late at
  once, so every cell drops: run 0's even 4-5 in all six, across three codecs, reads as that,
  not as the switch, which happens per cell at different moments.
- **Counters that start over:** mpv sets `frame-drop-count` back to 0 at each new file (S27's
  finding); run.py adds up the parts before and after each cell's switch, or a cell's early
  drops would vanish at its switch.

## Key files walked
- `spikes/collage_video_cells/src/main.rs` - `--mode tiles|cells`; the event thread's
  `loadfile` at END_FILE eof (cells) against a two-entry playlist per core (tiles).
- `spikes/collage_video_cells/run.py` - one run per mode and order, the counters summed across
  the switch, CPU / RSS / VRAM, the switch gap from the spike's event lines, the bar's lines.
- `spikes/collage_video_cells/RESULTS.md` - the numbers per run, what is known and not known of
  run 0, the limits.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** run 0's drops were one window-wide stall at the cold start or under the box's
  load (load1 21.8, the series' highest), not the switch. **Would break if:** a run with a time
  per sample puts the drops at the switch, or a warm, idle box drops in cells mode again.
  UNVERIFIED: run.py kept no time per sample. **DESIGN bet:** D-226 (tiles built as mpv's own
  lists).
- **Assumed:** the spike's event thread stands in for blik's list walk. **Would break if:**
  blik's walk runs on the window thread and delays a draw, or the next file is decided late
  (a list of mixed pictures and videos, a slow mount). **DESIGN bet:** none yet; T-171's ruling.
- **Assumed:** the box's load (llama-server, browsers, other sessions) hit both modes alike,
  since the order alternated and each run waited for three passing rig preflights. **Would
  break if:** the load came in bursts that hit only run 0.

## How to verify
```
python -I ../bench_kit/tools/marker.py
python -I ../bench_kit/tools/busy.py -- cargo build --release --offline --manifest-path spikes/collage_video_cells/Cargo.toml
python -I ../bench_kit/tools/busy.py -- python -I spikes/collage_video_cells/run.py --runs 3 --secs 30
```
Look for the bar's lines and `Verdict:` at the end; the raw rows go to results/. Nothing of it
takes the owner's screen or sound (bench_kit's headless rig).

## Open questions
- T-171's ruling is the owner's: accept the FAIL and keep D-226's tiles alone; rerun S28 with
  an unrecorded warm-up and a time per sample (a new bar, written before the run); or build the
  cells beside the tiles on these numbers.
