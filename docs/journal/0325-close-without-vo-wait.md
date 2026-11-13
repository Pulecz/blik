# 0325 - a video's close no longer waits out vo_libmpv's 200 ms (T-267)

- **Date:** 2026-11-13
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** none new (D-243: the window thread is libmpv's render thread)
- **Done when:** the mechanism named with evidence (libmpv's log, the window thread's timer
  around the free); then 0 waits from the socket's `quit` to the process exit in 10 of 10
  `firstframe` quits and in a tile closed while five others play, and quit's time from the
  socket's `quit` to the exit within mpv's + 50 ms by the median of 10. (The row named
  `tilechurn`'s logs for the tile; that part closes no tile. The `tiles` part's `q` closes tile 6
  while five play, so its check is there.)

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
When blik closes a video (a quit, a closed tile, a core replaced), it frees libmpv's render
context: the link between mpv's video output ("the vo") and blik's drawing. The free stops the
video and waits for the vo to go (mpv 0.41.0 `video/out/vo_libmpv.c:252-297`). But the vo may be
in the middle of handing over a frame: in `flip_page` (`vo_libmpv.c:504-521`) it waits up to
200 ms for blik to render that frame, and blik renders only on the window thread, which is the
thread now sitting in the free. So whenever a frame was queued at the moment of the close, the
close waited the whole 200 ms, mpv logged `mpv_render_context_render() not being called or stuck`,
and only then went on. mpv's own player has no such wait: it renders on its own vo thread.

The evidence, on the installed 0.6.95 with the `firstframe` part (10 starts of one clip, each quit
through the socket, timed from the `quit` line to the process exit): 6 of 10 quits logged the stuck
line after the start's mark, and those took 259-260 ms against 45-46 ms for the other four; the
median was 259 ms against mpv's 31.

The fix lets the vo go first, while the window thread still takes its frames:
1. blik tells the core, without waiting for an answer (`mpv_command_async`), `force-window=no`
   and `vid=no`. With no video track and no forced window, mpv drops its vo at once
   (`player/playloop.c`, `handle_force_window`).
2. Meanwhile the window thread takes every frame the vo queues without drawing it (libmpv's
   `SKIP_RENDERING`, the same call T-256 uses for a tile with no texture yet), so the vo never sits
   in its 200 ms wait.
3. It stops when mpv's `vo-configured` property, which the event thread now observes, says the vo
   is gone, or after 500 ms at most. Between two checks it sleeps on a condition that libmpv's
   update callback and the `vo-configured` change both wake: it waits for an event, not a clock.
4. Then the free finds no vo to wait for and returns at once.

After: `firstframe` on the dev build, 0 of 10 quits with a stuck line, quit to exit 40-59 ms,
median 55 against mpv's 32; the starts unchanged (blik 103 ms to `time-pos` moving, mpv 143). In
the `tiles` part, tile 6's close while five others play: `vo gone in 16 ms, 0 frame(s) taken
undrawn`, then `render context freed in 0 ms`.

The quit's time is read from a pidfd (Linux tells the test the moment the process ends): the first
run of the new check used Python's `Popen.wait` with a timeout, which polls in doubling sleeps and
gave exactly 31 or 63 ms for every quit, the poll's steps and not the exit.

## Concepts explained
- **Make the other side finish before you block on it.** The free is a blocking call that waits
  for something only the calling thread can unblock. Instead of blocking first, blik asks for the
  same outcome without blocking (an async command), does the unblocking work itself in a loop, and
  blocks only once nothing is left to wait for.
- **A counter and a condition variable.** `Mirror::nudge` adds one to a counter and wakes waiters;
  the close reads the counter before it checks its conditions and waits only while the counter
  has not moved. A nudge that comes between the check and the wait has moved the counter, so the
  wait returns at once: no wake-up is lost.

## Key files walked
- `crates/blik/src/video.rs` - `Video::vo_first`, `take_undrawn` (from `take_hidden_frame`),
  `close`, `Mirror::{nudge, nudge_count, wait_nudge}`, `VO_ID`, `command_async`,
  `ffi::mpv_command_async`.
- `scripts/video-test.py` - `firstframe_part` (the quit's stuck lines and time), `tiles_part`
  (tile 6's close lines).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** `vid=no` with `force-window=no` drops the vo during playback (mpv 0.41.0's
  `handle_force_window`, read). **Would break if:** a script sets `force-window` back or keeps a
  video track: the loop stops after 500 ms and the free waits as before (at most 200 ms more);
  the `still up` close line under `--verbose` says so.
- **Assumed:** a frame taken undrawn at a close shows nowhere (the window is closing, or the tile
  is gone). **Would break if:** a close is ever used for a core whose last frame must stay on
  screen; none is today.
- **Known limit:** the close now waits on the window thread for the core to drop its vo, measured
  at 16 ms for a tile among five playing; a core that is stuck itself holds it up to 500 ms (the
  old wait was up to 200 ms, but every time a frame was queued).

## The owner's package test (H-138, 0.6.96, 2026-11-13)
The batch's three changes in one a media library organizer play (two tiles), read from the tile logs through
`scripts/tile-log-digest.py` and line counts only:
- Pointer focus (T-271): the outline followed the pointer without a click; a click on a picture
  tile did what it did before (the owner's yes to both).
- The list's start (T-270): no render gap at either tile's start (lists of 1337 and 172 files).
- The close (T-267): no stuck line at tile 2's close or at tile 1's quit.
- The 228 stuck lines and 4 render gaps of the script's count are two windows of 15.2 s and
  8.3 s, the same to the millisecond in both tiles, with no pointer or key command in either
  (1279 outside them): the tiles window out of sight, where sway sends no frame callbacks and
  vo_libmpv logs its 200 ms waits (T-224, closed as expected). `codecswitch` plays the same case
  on purpose (1 s on another workspace): 4 stuck lines and a 1000 ms gap there.
- Slip: h138.sh went to the owner before its two routes were replayed on the package (CLAUDE.md's
  owner-test rule); replayed after, both print CHECK ok (5 of 5 and 7 of 7 prompts met).

## How to verify
- `just test` (`a_close_wait_ends_at_a_nudge_or_its_deadline`).
- `PARTS=firstframe just video-test`: 4 of 4; `BLIK=/usr/bin/blik` on 0.6.95 fails the two quit
  checks (6 of 10 waits, median 259 ms).
- `PARTS=tiles just video-test`: 36 of 36.
