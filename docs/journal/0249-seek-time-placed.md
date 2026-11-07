# 0249 - Where blik's seek time goes (T-191, B-63)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-190 (blik's video bench against mpv)
- **Done when (TASKS T-191):** the 200 ms placed (blik's frame loop, the render call, libmpv's
  seek itself) with `--verbose` times on the headless rig, and a fix row only if the cause is
  blik's.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Every bench since the first video one (B-28, 0.6.45) had blik's seeks 200-310 ms behind mpv's,
and B-62 showed them in steps near 210, 300 and 507 ms. Steps of about 200 ms point at a timer, not
at slow work. libmpv's source has one: when blik draws a video through libmpv's render API,
libmpv's video output hands blik each new frame and then waits for blik to draw it, at most 200 ms,
before it gives up and goes on.

The bench script gained `--mpv-log`: each blik and mpv run gets its own libmpv log, and for every
seek the script writes down, in ms from the moment it sent the seek, what libmpv did (the first
frame after the seek, the restart of playback, every wait that ran out) and, for blik, every frame
it drew and every egui pass it ran. B-63 ran it on the headless rig. The answer is clear:

- every one of blik's 18 seeks waited out that 200 ms once or twice; mpv's own player never did;
- libmpv's seek inside blik is as fast as in mpv (the new frame is decoded 1-4 ms after the seek);
- the render call is not slow (0.14 ms median);
- blik's window thread ran no egui pass at all from 0-22 ms after the seek until the wait ran out.

So the 200 ms is blik's frame loop: libmpv asks blik for a repaint after the seek and the repaint
does not come until libmpv stops waiting. That makes a fix row, T-192 (its done when is the
owner's). Why the repaint request goes unanswered is T-192's first finding.

## Concepts explained (libmpv / egui)
- **libmpv's render API:** blik owns the window and the GPU context; libmpv decodes and asks blik
  to draw. libmpv's video thread puts the next frame aside and calls blik's update callback ("a
  frame is ready"); blik's window thread then calls `mpv_render_context_render`, which draws it into
  blik's texture. libmpv's `flip_page` waits for that call, up to 200 ms, then logs
  "mpv_render_context_render() not being called or stuck." and moves on.
- **egui's repaint request:** egui draws a pass only when something asks for one. blik's update
  callback runs on libmpv's thread and asks egui for a pass in 1 ms (`request_repaint_after`, the
  T-126 way of asking for one pass, not two). If that request is lost, egui sleeps until the next
  one, and the next one only comes when libmpv gives up waiting.
- **libmpv's log-file:** an mpv option (`log-file=PATH`, here in the run's own mpv.conf) that
  writes every message of the player core at debug level with its time since the core started; the
  script lines those times up with its own clock on the seek command's line.

## Key files walked
- `bench/video-bench.py` - `mpv_log_dir` (the run's own mpv.conf with `log-file=`),
  `seek_record` (per seek: libmpv's restart, the waits that ran out, blik's video frames and egui
  passes, all in ms from the send), `first_line`, `selftest_seek_trace` (in `just bench-test`),
  `--mpv-log` writing `<csv>.seeks.jsonl`.
- `crates/blik/src/video.rs` - `on_update` (the update callback that asks for the repaint) and
  `Video::frame` (draws only when the callback was seen and libmpv says a frame is ready); read,
  unchanged here.

## Measured
- B-63 (BENCHMARKS, section "B-63, desktop headless: where blik's seek time goes"): blik 0.6.68's
  bench build vs mpv 0.41.0, three 1080p H.264 clips, fullscreen, 3 pairs, then 1 pair of blik
  alone with its egui passes. mpv's seeks 13-128 ms, no wait; blik's 209-506 ms, 18 of 18 with a
  wait (13 once, 5 twice), playback restarting 0-2 ms after the last wait. blik = mpv + 200 ms a
  wait.
- The passes run: blik's passes stop 0-22 ms after the send (one draws a frame at 0-6 ms) and come
  back at the end of the wait (216 / 219 / 298 / 300 + 500 / 310 / 301 + 501 ms); the first pass
  after it draws at once.
- Not T-126's 1 ms delay (journal 0226): B-28 on 0.6.45, before T-126, had the same gap.
- `just bench-test` (with `--selftest-seek-trace`, 9 checks) PASS; ruff on video-bench.py shows
  only its two older findings.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the log's "Run command: seek" line and the bench's send are the same moment (a
  local socket write, well under a ms). **Would break if:** libmpv queued the command; then every
  libmpv time would be early by the queue's delay, not the 200 ms found. **DESIGN bet:** D-190.
- **Assumed:** a missing `blik: frame` line means no egui pass ran (the line prints in every pass
  under `--verbose`, T-187). One video frame at 113 ms in the first passes-run seek has no pass
  line beside it (UNVERIFIED why). **Would break if:** a pass can draw without printing; T-192
  checks it before building on it.
- **Assumed:** the headless rig shows the same wait as a real screen. **Would break if:** the
  fleet's seek times (B-28, B-29, B-51, B-59) had another cause; their steps (z20 365 against 55
  ms, testpc 409 against 172) fit the same 200 ms.
- **Risk:** `--mpv-log` writes a debug log each run; its runs are not compared with runs without
  it (the script's docstring says so).

## How to verify
- `just bench-test` (the seek trace self-test).
- `python -I bench/video-bench.py --rig headless --players blik,mpv --clips 'vhd-*-h264*'
  --conditions fullscreen --pairs 3 --no-grid --frame-lines --mpv-log --tag b63`, then read
  `bench/results/<date>-<host>-videos-b63.seeks.jsonl`: `vo_waits_ms` per seek, `passes_ms` for blik.
