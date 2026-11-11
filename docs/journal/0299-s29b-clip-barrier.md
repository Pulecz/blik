# 0299 - S29b: blik holds the clip tiles on one frame; one or two drops at a resume remain

- **Date:** 2026-11-11
- **Commits:** (this) spike S29b, spikes/clip_barrier/
- **Tier:** 3 (spike S29b)
- **Decisions:** D-266 (the tiles go on to S29b); none new (the drops are the owner's ruling)
- **Done when:** spikes/clip_barrier/ holds RUN.md with the criterion written before the run and
  RESULTS.md with `Verdict: PASS|FAIL`, on S29's clips at 2, 4 and 6 tiles, 1080p H.264 and 4K HDR
  HEVC: blik's own loop, a pause snap by native steps, steps queued until shown; the paused spread,
  the loop's share within 1 frame over two wraps, each step's time to show, drops / CPU / RSS, the
  source twice with dither off; a GPU arm of the stack or the reason mpv refuses it (T-220).

> Plain English for an owner who does not read Rust fluently.

## What + why
S29 (journal 0272) put one video player core per clip side by side, and they played together but
came apart at every pause, step and loop, because each core did those on its own. ffmpegger's clip
compare (DESIGN 27) needs the tiles on one frame, so S29b gives blik the control: an op names a
frame, each core is walked to it by single frame steps, and nothing goes on until every tile shows
that frame (a barrier). blik runs the loop itself: when the first clip passes the loop's end, every
core pauses, jumps to the start, waits at the barrier, and all start again in the same window frame.

It works for what S29 failed: after every pause, seek and step the tiles show the same frame;
five steps back move every tile exactly five frames; the loop over three wraps keeps them within
one frame and resumes each wrap from the same frame. It FAILs the load bar: at 4 and 6 tiles of 4K,
each core dropped one or two frames, at the start and when all cores resume after a loop's jump
(the matrix run, with a busier box, dropped more). Software decoding drops none, at 6 to 8 CPU
cores' worth of work. mpv cannot run the other way (one core composing the clips) on the GPU: it
gives its filter graph no hardware device, so `xstack_vaapi` never gets a frame.

## Concepts explained
- **A barrier.** A point every participant must reach before any goes on. Here the participants
  are the cores and the point is "my tile shows frame N"; the time until the last core arrives is
  the op's time to show.
- **A counter that restarts.** mpv's dropped-frame count fell to 0 at one seek and kept counting
  across others, so a single read at the end is not a total. The spike now reads it at every op
  and adds up the rises; S29's "0 drops" came from one read at the end and is not proven a total.

## Key files walked
- `spikes/clip_barrier/src/main.rs` - the timeline, `drive` (one native step in flight per core,
  the next once the last shows), `seek_all` / `resume_all` (blik's loop), `mark_drops`.
- `spikes/clip_barrier/run.py` - the matrix, `judge` (the drops summed from the marks), `score`
  against RUN.md's six items, `--report`.
- `spikes/clip_barrier/RUN.md`, `RESULTS.md`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** S29's generated clips stand for the owner's film scenes. **Would break if:** a
  real film's long keyframe interval makes the back-steps much slower than the 2.3 s seen here.
  **DESIGN bet:** D-266.
- **Assumed:** the drops come from resuming every core at once after an exact seek. **Would
  break if:** a resume staggered by a frame drops as many (not tried).
- **Risk:** vaapi still shows the 4K HDR source differently on two cores (up to 47 levels in a
  byte); a compare on vaapi could read a decoder difference as an encoding one. `hwdec=no` is
  byte-identical at 5-8 cores of CPU.

## How to verify
```
python -I ../bench_kit/tools/marker.py
python -I scripts/rig-preflight.py
python -I ../bench_kit/tools/busy.py -- cargo build --release --offline --manifest-path spikes/clip_barrier/Cargo.toml
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_barrier/run.py
python -I spikes/clip_barrier/run.py --report spikes/clip_barrier/results/2026-11-11-s29b.json
```
Results (2026-11-11): RESULTS.md; 16 runs in the matrix, 2 in the drops rerun.

## Open questions
The owner's: accept one or two drops per core at a loop's seam for a compare by eye (and vaapi's
HDR difference, or `hwdec=no` at its CPU), or a follow-up spike on the resume (DESIGN 27,
T-216 / T-217).
