# 0272 - Spike S29 FAIL both ways: clips in lockstep for ffmpegger's CRF compare (T-215)

- **Date:** 2026-11-10
- **Commits:** (this commit); the spike as written before the run b190e4f
- **Tier:** 3 (spike S29)
- **Decisions:** D-265 (now, research first, tier 3, both ways)
- **Done when (TASKS T-215, agreed with the plan 2026-11-10):** spikes/clip_lockstep/ holds
  RUN.md with the criterion written before the run and RESULTS.md with `Verdict: PASS|FAIL` per
  way, on generated clips at 2, 4 and 6 tiles: frames apart after every op, the share within 1
  frame while playing, drops, CPU, RSS, hwdec, and the source shown twice. Met: both ways FAIL.

> Plain English for an owner who does not read Rust fluently.

## What + why
ffmpegger wants blik to show encodes of one 10 s scene side by side and play them together,
so the owner can pick a CRF by eye in motion (DESIGN 27). The hard part is "together": every
tile has to show the same frame number at the same moment, after a pause, a seek, a frame step,
in a loop and at quarter speed. S29 measured two ways of doing that before any app code:
- (a) **tiles:** one libmpv player per clip, as blik's video tiles already are (DESIGN 25),
  with the spike sending every command to every player and correcting them;
- (b) **stack:** one libmpv player that opens all clips and glues them into one picture with
  ffmpeg's `xstack` filter, so there is only one clock.

Both FAIL the bar written before the run, on opposite sides:
- the tiles carry the load: 6 x 4K HEVC 10-bit with 0 dropped frames at 11 % of a core, and
  1x and 0.25x playback stays within 1 frame; but a pause or a step leaves them 1-5 frames
  apart, the A-B loop drifts more each time round, and one 4K HDR tile's colours differ;
- the stack is in step by construction (0 frames apart everywhere), but it drops 46 frames at
  4 tiles of 4K and costs 36-54 % CPU: the composing happens in software.

At 4K both lose frame steps backward: mpv's `frame-back-step` takes about 1.8 s there (it
decodes forward from the last keyframe), and a second step sent meanwhile is dropped.

RESULTS.md holds every number. What it means: the tiles' weak points are all control, which
blik can own (its own loop, a pause that lines the players up, steps queued), so a follow-up
spike on the tiles is the cheap next measure; the stack's weak point is the decode path, which
blik does not own.

## Concepts explained
- **Reading the frame off the screen:** each clip carries its own frame number as a barcode
  of 14 blocks in a band on top. Every window frame the spike copies one pixel row of that
  band back from the GPU (`glReadPixels`) and decodes it. So the numbers are what the window
  shows, not what the players report; the players' own position is logged beside them as a
  check. A read whose end markers are wrong, or a block neither dark nor light, is "invalid":
  there were none in the judged runs.
- **libmpv's update flag:** libmpv tells the app "a new frame is ready to draw". blik draws a
  video only when told. With several players in one window, a paused seek's new frame was
  never flagged, so a tile stayed on its old picture for the whole hold. Drawing every player
  on every window frame fixed it; the cost is GPU time, and a compare screen is short-lived.
- **Async calls:** asking a busy player a question blocks until it answers. A 4K back-step
  keeps a player busy for 1.8 s, so the window froze (13-16 frames in 0.9 s). The spike then
  sent every command without waiting (`mpv_command_async`) and let the players push their
  position (`mpv_observe_property` of `time-pos`), blik's own rule since D-243.
- **Dither follows the screen:** turning a 10-bit picture into the 8 bits a screen shows adds
  a fine noise pattern (dither) that hides banding. mpv places that pattern by screen position.
  So the same picture in two places on the screen differs a little in every pixel; the bar
  "no byte more than 1 apart" could not tell that apart from a real colour difference.

## Key files walked
- `spikes/clip_lockstep/src/main.rs` - `App` (the timeline of ops, the reads, the summary),
  `Core` (one player, its observed position), `render` (draw always or on the flag), `decode`
  (the barcode), `same_diff` (the source shown twice).
- `spikes/clip_lockstep/src/ffi.rs` - libmpv by hand, S27's set plus the async calls and the
  property events.
- `spikes/clip_lockstep/run.py` - makes the clips, runs the matrix on bench_kit's headless rig,
  judges each run, `--report` judges again from the raw lines.
- `spikes/clip_lockstep/RESULTS.md` - the verdict and the numbers, criterion by criterion.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** generated `testsrc2` clips with noise and a pan stand in for a film's scene for
  timing and load. **Would break if:** real film encodes decode much slower (grain, B-frame
  depth, a longer keyframe distance makes back-steps slower still). **DESIGN bet:** D-265.
- **Assumed:** the headless rig's numbers hold on DP-1. **Would break if:** the real display's
  refresh or a compositor's pacing moves the tiles apart while playing. UNVERIFIED: S27 ran
  headless only, at DP-1's mode. **DESIGN bet:** D-225.
- **Assumed:** the tiles' remaining faults are control problems that blik can fix (its own
  loop, a step-based pause snap, queued steps). **Would break if:** libmpv cannot present a
  paused frame on request at all, or cores restarted together still start apart. Unmeasured:
  that is the follow-up spike. **DESIGN bet:** none yet.
- **Assumed:** the stack's drops come from software composition and copies back from the GPU.
  **Would break if:** a log shows vaapi in use and the cost elsewhere. UNVERIFIED (no log of
  its decode path was taken).
- **Assumed:** the 4K HDR colour difference sits in one vaapi core (software decoding gives
  identical tiles). **Would break if:** it moves between cores from run to run. UNVERIFIED
  (one run per variant).

## How to verify
```
python -I ../bench_kit/tools/marker.py
python -I scripts/rig-preflight.py
python -I ../bench_kit/tools/busy.py -- cargo build --release --offline --manifest-path spikes/clip_lockstep/Cargo.toml
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_lockstep/run.py --clips
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_lockstep/run.py
```
About 50 minutes for the matrix; headless, nothing on the owner's display. `results/` gets the
judged runs; `run.py --report results/<file>.json` re-judges from bench/scratch/s29/runs.

## Standard feedback
- Helped: rule 31 (read the closest tool from its own repository): ezcomp's exact-seek step was
  read, tried, and found not to show the new frame while paused, so the native step is judged
  and ezcomp's pattern is not lifted.
- Hurt: none.
