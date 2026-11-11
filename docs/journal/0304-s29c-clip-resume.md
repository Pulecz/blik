# 0304 - Spike S29c: the clip tiles' resume, FAIL; T-217 built with framedrop=no

- **Date:** 2026-11-11
- **Commits:** 0ad783f (the spike, RUN.md); (this) the results
- **Tier:** 3 (spike S29c, T-240)
- **Decisions:** D-296 (T-217 built anyway: the shown-frame barrier, `framedrop=no`, drops
  reported); D-291, D-292 (the configs measured)
- **Done when:** spikes/clip_resume/ holds RUN.md (the criterion before the run) and RESULTS.md
  with `Verdict: PASS|FAIL`, on the configs T-217 ships (4K HDR on `hwdec=no`, 4K SDR and 1080p
  on vaapi), the drops summed per op at the start and three loop wraps.

> Plain English for an owner who does not read Rust fluently.

## What + why
ffmpegger's clip compare needs every tile of a screen to play, pause and step together (T-217).
S29b showed blik can hold the tiles on one frame through every op, but each tile skipped 1-2
frames when they all started again after a seek. S29c tried three cures on the formats T-217 will
really play (after D-292, HDR decodes in software): let each player decode ahead while paused (mpv's
decoder queue), unpause the players a fraction of a frame apart, and tell mpv never to skip a frame
(`framedrop=no`). None reached 0 skipped frames on every tile, so the spike FAILs as written. The
owner ruled to build T-217 anyway and measure in blik itself (D-296).

## Concepts explained
- **A barrier.** After an op (pause, seek, step), blik waits until every tile is at the same frame
  before it lets them go on. "At the frame" can mean two things: the player *says* it is there (its
  position), or the frame is *on screen*. The spike measured both. The first is cheap but lets
  the players restart before the picture is ready, and they then skip frames to catch up. The second
  waits for the picture, and that is what T-217 builds: blik knows when it has drawn a new frame of
  a tile, because it draws it.
- **framedrop.** By default mpv skips a frame that would show late (`framedrop=vo`), to stay in time
  with the clock. For a compare by eye a late frame is better than a missing one, so clip screens
  run `framedrop=no`.
- **Counting drops.** mpv's counter restarts at some seeks, so a single read at the end
  undercounts. The spike reads it at every op and adds up each rise (S29b's lesson).

## Key files walked
- `spikes/clip_resume/src/main.rs` - `drive` (the barrier: a core is done when its position equals
  the target and, with `--read bars`, its frame-number band shows it), `mark_drops` (three counters
  per core at every op), the staggered `resume_all`.
- `spikes/clip_resume/run.py` - the 18-run matrix, `judge` (the per-rise sums), `--report` (the
  verdict).
- `spikes/clip_resume/RESULTS.md` - the tables.

## Results (2026-11-11, desktop, the headless rig, the owner's encodes paused)
865 s for 18 runs. The numbers are in RESULTS.md; in short:
- With the barrier that waits for the picture (`--read bars`, 6 tiles): 4K HDR in software and 1080p
  skip 1 frame a tile at the start only, while the players load and before the first op, then 0
  through the pause, the seek, ten steps, three loop wraps and 0.25x. 4K SDR on the GPU decoder adds
  1-2 a tile at the loop wraps' restarts. Every paused op ends with every tile on one frame.
- With the position-only barrier (`--read none`) the 4K SDR runs skip hundreds of frames, most of
  them while playing (727 over 6 tiles), and `framedrop=no` cuts that to 21. Why they skip while
  playing is UNVERIFIED: the spike's window loop runs unthrottled on the headless rig (80-190
  window frames a second, no vsync), which feeds mpv's timing an uneven rate.
- The decoder queue made it far worse (hundreds a tile, the loop out of step), as mpv's manual
  warns for hardware decoding. The stagger helped at 4 tiles and hurt at 6.
- RUN.md's criterion read the drops from the `none` runs, to keep the band read-backs' GPU load out
  of the count. The read-backs lowered the drops instead, so the criterion measured a barrier T-217
  will not build. The verdict stays FAIL as written: the `bars` runs do not reach 0 either.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** blik's own drawing loop behaves like the `bars` runs, not the `none` runs, once it
  waits for each tile's frame. **Would break if:** blik's tiles skip frames while playing at 6 x 4K
  SDR; T-217's part `clipsync` reads the drops per op, with and without `framedrop=no`, so it shows.
  **DESIGN bet:** D-296.
- **Assumed:** a frame skipped while the players load, before any key, is not a compare frame.
  **Would break if:** ffmpegger's owner starts judging at the first frame; the start pauses on
  frame 0 anyway.
- **Risk:** the cause of the `none` runs' play drops is open; if it is not the rig, 6 x 4K SDR tiles
  already skip frames in plain `--tiles` today.

## How to verify
```
python -I spikes/clip_resume/run.py --report spikes/clip_resume/results/2026-11-11-s29c.json
```
prints each run's scores and `Verdict: FAIL`.
