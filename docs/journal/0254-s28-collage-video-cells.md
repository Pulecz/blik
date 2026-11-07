# 0254 - Spike S28: the collage's cells as playing tiles over one list (T-171), bar 1 FAIL, bar 2 PASS

- **Date:** 2026-11-07
- **Commits:** `bef0e97` (the spike written), `7f22370` (its run gate), `f3d06b1` (bar 1's
  runs and FAIL), `4a2c359` (bar 2 written), `3d6379a` and `7218e67` (run.py for bar 2),
  `4bb74cd` (bar 2's runs and PASS), (this commit) (the ruling, D-248)
- **Tier:** 3 (spike S28)
- **Decisions:** D-248 (the cells not built; D-226's tiles alone);
  bar 2 is the owner's "Rerun with warm-up" (2026-11-07)
- **Done when (TASKS T-171, agreed 2026-11-07):** spike S28 in spikes/collage_video_cells/
  (its own crate, RUN.md + RESULTS.md, `Verdict:`), six cells over S27's six 1080p clips on
  one list (each cell its own core, at its end the entry six on), headless, against S27's
  tiles with the same clips: CPU, memory, start time, dropped frames; PASS within 1.2x the
  tiles' CPU and memory with 0 drops; then the owner rules whether it becomes a feature; no
  app code.

> Plain English for an owner who does not read Rust fluently. The numbers are in
> spikes/collage_video_cells/RESULTS.md; this entry says what they mean.

## What + why
The owner asked on 2026-11-06 for a later try of "Cells of one list": the picture collage
(`w`) lays blik's one list into cells; could a video cell play its clip and, at its end,
take the item six further on in the same list? The tiles built in 0.6.58-0.6.61 (D-226) do
it the other way: each tile is an mpv with its own playlist, and mpv moves on by itself. S27
already showed six cores in one window cost nothing worrying (D-225); S28 measured only what
the cells add, the host walking the list.

The answer in numbers: almost nothing. Two of three cell runs dropped no frame, used 1.10x
the tiles' CPU (15.1 against 13.7 % of one core), the same RSS (370 against 372 MB) and VRAM
(921 against 901 MB), and a cell reached its next clip's first frame in the same 35-59 ms as
a tile (median 59 ms both ways, the H.264 cells faster). The first cell run, though, dropped
4 or 5 frames in every one of the six cells, and the bar said 0 drops in every cell, so the
verdict is FAIL as written. The bar is not moved after the result.

## Bar 2: the rerun with a warm-up (PASS)
The owner picked a rerun with a warm-up. Bar 2 went into RUN.md before it ran: one
unrecorded warm-up run per mode, then the same 3 judged runs, and a time on every drop so a
drop is placed at the start or at a cell's switch. The first try stopped at its own gate
(another session's import held about 15 cores for more than 300 s, so the rig preflight
refused; nothing of it is counted); the wait is an option now (`--gate-secs`), the gate
unchanged.

The full series, at load1 3 to 7: no cell dropped or delayed a frame in any judged run; CPU
1.02x the tiles' (13.4 against 13.1 %), RSS 1.01x, VRAM 1.02x; the switch 59 ms median in
both modes. Verdict PASS. The only drop of the series was in the tiles' own warm-up, one
frame 340 ms after a tile's switch, never judged. Both cold warm-ups ran clean, so bar 1's
dropping run is better explained by the box's load then (load1 21.8) than by a cold start;
that stays a lead, since bar 1 kept no time per drop.

What it means: walking blik's one list from the host costs nothing measurable beside mpv's
own playlist. The tiles (D-226) are built; whether the cells are built too is the owner's
ruling, with the cost of a second way to play videos in one window.

## Concepts explained
- **Walking a list from the host:** with `keep-open=no` and `idle=yes`, an mpv core that
  finishes its file sends an END_FILE event with reason eof and then waits, alive and empty.
  The spike's event thread answers that event with `loadfile <next file>`; in blik it would
  be blik's own list deciding which file comes next. mpv's own playlist advance does the
  same thing inside mpv, which is why both modes switch in the same time.
- **Why one stall drops a frame in every cell:** all six cells are drawn by one window
  thread (one glow context, six render contexts). A frame that comes late for the screen is
  dropped by mpv's video output, cell by cell. When that one thread stalls, every cell is
  late at once, so every cell drops: run 0's even 4-5 in all six, across three codecs, reads
  as that, not as the switch, which happens per cell at different moments.
- **Counters that start over:** mpv sets `frame-drop-count` back to 0 at each new file
  (S27's finding); run.py adds up the parts before and after each cell's switch, or a cell's
  early drops would vanish at its switch.

## Key files walked
- `spikes/collage_video_cells/src/main.rs` - `--mode tiles|cells`; the event thread's
  `loadfile` at END_FILE eof (cells) against a two-entry playlist per core (tiles).
- `spikes/collage_video_cells/run.py` - one run per mode and order, the counters summed
  across the switch, CPU / RSS / VRAM, the switch gap from the spike's event lines, the
  bar's lines.
- `spikes/collage_video_cells/RESULTS.md` - the numbers per run, what is known and not known
  of run 0, the limits.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** run 0's drops were one window-wide stall at the cold start or under the box's
  load (load1 21.8, the series' highest), not the switch. **Would break if:** a run with a
  time per sample puts the drops at the switch, or a warm, idle box drops in cells mode
  again. UNVERIFIED: run.py kept no time per sample. **DESIGN bet:** D-226 (tiles built as
  mpv's own lists).
- **Assumed:** the spike's event thread stands in for blik's list walk. **Would break if:**
  blik's walk runs on the window thread and delays a draw, or the next file is decided late
  (a list of mixed pictures and videos, a slow mount). **DESIGN bet:** none yet; T-171's
  ruling.
- **Assumed:** the box's load (llama-server, browsers, other sessions) hit both modes alike,
  since the order alternated and each run waited for three passing rig preflights. **Would
  break if:** the load came in bursts that hit only run 0.

## How to verify
```
python -I ../bench_kit/tools/marker.py
python -I ../bench_kit/tools/busy.py -- cargo build --release --offline --manifest-path spikes/collage_video_cells/Cargo.toml
python -I ../bench_kit/tools/busy.py -- python -I spikes/collage_video_cells/run.py --runs 3 --secs 30 \
    --warmup --tag s28-bar2 --gate-secs 1800
```
Look for the bar's lines and `Verdict:` at the end; the raw rows go to results/. Nothing of
it takes the owner's screen or sound (bench_kit's headless rig).

## Open questions
None. The rulings of 2026-11-07: after bar 1, "Rerun with warm-up" (done above); after bar 2,
"Keep tiles alone": the cells are not built (D-248), T-171 is done.
