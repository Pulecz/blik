# 0365 - A video core stuck inside libmpv no longer holds blik's quit (T-323)

- **Date:** 2026-11-15
- **Commits:** (this commit)
- **Tier:** 2 (T-323's done-when, ruled with D-328)
- **Decisions:** D-328 (a core's close bounded at 2 s, a stuck core left behind with a line); D-326 (the
  trigger T-318 found, avoided)
- **Done when:** a core whose close does not return in a bounded time is left behind, and blik exits with a
  line that names it, checked by a test that holds a core inside libmpv

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
In T-318's misses one tile's core hung inside libmpv's pipewire audio start. q closed the other tiles; then
blik itself hung in the stuck core's close until the hunt killed it. D-326 removed that trigger, but any core
stuck inside libmpv would hold the exit the same way, because a close called libmpv functions that wait for
the core's own loop:
- `mpv_render_context_free` stops the video through the core's loop when the core has a vo, configured or
  not (mpv creates the vo when the video chain starts, before the audio chain whose start hung);
- `mpv_command(quit)` waits until the core has run it;
- `mpv_terminate_destroy` waits until the core has ended.

A close now runs in two parts:
1. On the window thread, which must free the renderer (OpenGL): the close sends `set vid no` with a reply
   id and waits up to 2 s, taking the vo's frames as before (T-267), for the core's reply and for its vo to
   go. A healthy core answers within milliseconds. A core that never answers is stuck: nothing more is
   called on it, blik's own textures go, and the line `blik: video core tile 2 stuck in libmpv, left behind
   after 2000 ms` is printed.
2. The rest (the calls thread, `quit`, the event thread, the destroy) moves to a closer thread. At the end
   of `main`, blik waits for the open closes up to each one's 2 s and names any still running.

A window closing several cores (the exit, a view tile's end, the collage's or the tiles' close of all)
first sends every core its `vid no`, so the 2 s run side by side: two stuck tiles cost the exit 2 s, not 4.

The grid's thumbnail cores are not changed: each is dropped on its own worker thread, which the exit does
not wait for, and they take `ao=null`, so the pipewire start never runs in them.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A reply id on an async command:** `mpv_command_async(h, 12, ...)` queues a command and returns at once;
  when the core has run it, an event `MPV_EVENT_COMMAND_REPLY` with that id 12 comes out of the core's
  event queue. blik's event thread sees it and marks the core as answering. Only a core running its loop can
  send it.
- **A channel as a "done" flag with a timeout:** the closer thread sends one `()` on an `mpsc` channel when
  its last libmpv call returned; the exit calls `recv_timeout` with the time left, so it waits no longer
  than the deadline. A thread still blocked inside libmpv is simply never waited for: when `main` returns,
  the process ends and the kernel stops every thread.
- **Leaving a core behind:** its handle and render context are never freed. That costs memory only until
  the exit, and it is the only safe choice: freeing them would wait on the stuck core.

## Key files walked
- `crates/blik/src/video.rs`:
  - `begin_close`, `vo_first` and `close`: the two parts;
  - `close_detached`, `reap`, `wait_closes` and `wait_list`: the closer threads and the exit's wait;
  - `leave_behind`, `CLOSE_WAIT`, `CLOSE_ACK_ID`, and `Mirror::close_ack`.
- `crates/blik/src/main.rs` - `begin_video_closes`, `on_exit`, `view_close`, and `wait_closes` after
  `run_native`.
- `crates/blik/src/video_tiles.rs`, `crates/blik/src/collage_video.rs` - each close names its core, and
  `begin_closes`.
- `scripts/stuck-pw.c`, `scripts/video-test.py` `stuckcore_part` - the hold and the check.

## Measured
- `PARTS=stuckcore just video-test` (bench_kit's headless rig, this PC), two tiles held in pipewire's
  connect: SIGTERM to exit 0 in 2.01 s, with `blik: video core tile 2 stuck in libmpv, left behind after
  2000 ms` and the same for tile 1. The two tiles' waits ran side by side (2 s, not 4). The same blik with
  no hold: exit 0 in 0.04 s, no core left. The process's end did not hang on the stuck threads.
- The same part on 0.6.110's package: held, blik never exited (15 s, then the suite's kill), the FAIL this
  part was written to catch; no hold, 0.07 s.
- The 0.6.111 package (0e3257b, binary sha256 78199857...): installed-test on testpc, chrome 51/51, dialog 32/32,
  ipc 266/266, video 423/424; the one FAIL was the suite's help_modes reading T-321's `blik: help frame` lines
  (fixed in f06345c, the hint part 5/5 on the package). h154's two routes replayed on testpc: 3 tiles drew and
  closed in each, slowest 20 / 26 ms, 0 stuck.
- The owner's h154 on 0.6.111 (2026-11-15): CHECK ok, 3 tiles drew and closed, the slowest let its video go in
  14 ms, 0 cores stuck, both answers y; /usr/bin/blik's sha256 matches the package's binary. v0.6.111 TAGGED.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a core that answers `vid no` also lets the render context's free return. **Would break
  if:** a core hangs between its answer and the free's stop of its video. The free then waits on the window
  thread as before; the 2 s bound does not cover that gap. **DESIGN bet:** D-328.
- **Assumed:** a healthy core answers and drops its vo within 2 s, even on a loaded box. **Would break if:**
  a box so loaded that a close takes longer: that core is left behind and named, with no harm but its
  memory until the exit.
- **Assumed:** nothing at the process's end waits on a thread a stuck core holds. **Would break if:** an
  `atexit` handler of libmpv or PipeWire takes a lock the stuck thread holds; `stuckcore` would show it as
  an exit past 5 s.

## How to verify
- `cargo test -p blik --features heif,libwebp,wasm -- video::tests` - the bounded wait and the reap.
- `PARTS=stuckcore just video-test` - two tiles held inside libmpv; blik exits within 5 s and names both.
