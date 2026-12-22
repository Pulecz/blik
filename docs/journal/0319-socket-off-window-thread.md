# 0319 - a socket's requests to a video's core off the window thread (T-264)

- **Date:** 2026-11-13
- **Commits:** (this) the placing lines, the fix, the `firstframe` part, B-76 and its raw files
- **Tier:** 2
- **Decisions:** D-310 (supersedes D-243's written limit for a socket's requests); D-243 (the
  window thread never waits on libmpv's core), D-307 (mpv's protocol on every video path)
- **Done when:** where blik's window thread is during the first frame's waits, named with
  evidence (blik's timers, `--frame-lines`, libmpv's log); then blik's first frame at most mpv's
  + 50 ms by the median on B-74's command, with 0 stuck lines before `first video frame after
  restart shown` in B-75's form.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
B-74 measured blik's first video frame at 503 ms against mpv's 137, in steps of about 200 ms, and
libmpv's log showed its video output waiting out 200 ms for blik's render one to three times a
start (B-75). This entry finds where blik's window thread was, and removes the wait.

**Where it was.** New `--verbose` lines give the time of each libmpv update (`blik: vupdate`)
and of each of the first window passes after a load (`blik: vpass`), on the clock of blik's
other lines. On 12 clips: libmpv's update came 17 ms after the load, and the next window pass
came 200 ms later, the moment libmpv's log said "not being called or stuck". The same run's
`blik: mpv wait get_json time-pos ms=202.6` line ended at that moment: the window thread had been
inside a synchronous `get_property time-pos` for the whole wait. In all 12 runs the waits of
that kind add up to the stuck lines times 200 ms.

The `get_property` came from the bench's own socket client, which asks `time-pos` every 5 ms
until the video moves, as the media library organizer does. blik answered a socket's request on
the window thread by asking libmpv and waiting for the answer (D-243 kept it so, "a written
limit"). mpv's source says why the wait is long: a synchronous get takes the core's dispatch
lock (client.c:1059-1062, 1487), which waits until the core thread is idle
(misc/dispatch.c:364-376). At a start the core is not idle: it waits for its first frame to be
shown (`vo_wait_frame`), and the frame is shown only when the window thread renders it. So each
side waited for the other until the video output's 200 ms timeout broke the circle, and the next
poll started it again.

**The fix (D-310).** What the core answers (`get_property`, `get_property_string`,
`set_property`, `cycle pause`, any command passed to libmpv) now goes to the core's
`blik-mpv-calls` thread together with the way back to the client: that thread asks libmpv and
writes the reply itself. The window thread goes on drawing. Because mpv answers a client's lines
one after the other, that client's next lines (and its close) wait in a small queue until the
reply is written; other clients go on. If a core is closed with requests still queued, each one
is answered "unavailable" or mpv's "uninitialized" rather than left without a reply.

**The check.** `PARTS=firstframe just video-test` starts blik and `mpv --vo=gpu` ten times each
on a 1080p60 clip, polls `time-pos` every 5 ms, and marks the moment it moves with a
`print-text` on the socket. Each start is judged in libmpv's own log, in the log's own clock: no
"not being called or stuck" before the mark, and the median launch-to-moving time at most mpv's
+ 50 ms. On 0.6.92 both checks FAIL (13 waits in 10 starts; 308 ms against mpv's 131); on the fix
both PASS (0 waits; 112 ms against mpv's 147). The part takes 5 s. B-76 repeats B-74's command
(24 clips) on the fix: the first frame 118 ms against mpv's 142 (B-74: 503 / 137), 0 waits
before the first frame shown in 24 of 24 starts, seeks 141 / 135 ms. 6 of its 24 runs still wait
once after a seek, on AV1 and HEVC 10-bit only; the old reply path did that too (2 of 12), so it
is T-268's, not this change's.

**What it found next (T-267).** 2 of 10 quits of the fixed build still logged one wait, 1 ms
before mpv's own `quit`: blik's close frees the render context while the video output waits for
a render, and the free waits for the output to go (vo_libmpv.c:268-285). The part's mark keeps
that out of the start's count; the close is its own row.

## Concepts explained
- **A lock that waits for the other thread to be idle.** libmpv lets a client call it from any
  thread by borrowing the core's own state, and it can only borrow it while the core is idle. A
  core that is busy waiting for the client keeps the client waiting: neither moves until a timer
  gives up. Nothing errors and nothing hangs, which is why it read as "blik starts slowly".
- **A reply written from another thread.** Each socket client has a writer thread fed by a
  channel (a queue one side sends into and the other reads). The window thread hands the core's
  thread a copy of that channel's sending end, so the reply can go out the moment libmpv answers,
  without waiting for a window frame.
- **Keeping one client's order (`Turns`).** While a client's request waits, its later lines are
  set aside in arrival order; when the reply is written the window thread hears the client's
  number on another channel and runs the set-aside lines first. The reply is sent before the
  number, so a later line's reply can never overtake it.
- **An answer that cannot be lost (`Answering`).** The way back to the client is wrapped in a
  value that answers "unavailable" when it is dropped unused (Rust's `Drop`), so a request queued
  on a core that closes still gets a reply.

## Key files walked
- `crates/blik/src/ipc.rs` - `Turns`, `Reply`, `Later`, `IpcState::next` / `reply`, `prop_ask`,
  `mpv_line`: which requests go to the core, and the order per client.
- `crates/blik/src/video.rs` - `Ask`, `Answer`, `Answering`, `Asker`, `Call::Ask`: the core's
  calls thread answers; the `vupdate` / `vpass` lines and `create_ms` on `video core up`.
- `scripts/video-test.py` - `firstframe_part`.
- `bench/video-bench.py` - `blik.out` beside `mpv.log` with `--mpv-log`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** every socket request that reaches a video's core goes through `mpv_line`,
  `video_ipc`'s pause arms or `prop_ask`. **Would break if:** a later request kind calls `Video::get_json`,
  `get`, `set` or `command` from the drain: it waits on the window thread again; `--verbose`'s `mpv
  wait` line shows it. **DESIGN bet:** D-310.
- **Assumed:** a client that pipelines requests expects their replies in order, as mpv's IPC
  answers them. **Would break if:** a client relies on a later blik-own reply arriving before a
  core's slow one (mpv never does that either).
- **Assumed:** the waits left after a seek (B-76, T-268) are not the socket's: no `mpv wait`
  line in those runs. **Would break if:** a request kind the change missed waits under 5 ms often
  enough to delay the pass that would render.
- **Assumed:** the `firstframe` clip shows the circle as the CC0 clips do. **Would break if:**
  the synthetic clip's start is too quick to catch: 0.6.92 still FAILed 10 of 10 starts here.

## How to verify
- `PARTS=firstframe just video-test` (on a package: `BLIK=/usr/bin/blik PARTS=firstframe python -I
  scripts/video-test.py`): two PASS lines; 0.6.92 FAILs both.
- B-76: `BLIK=target/release/blik python -I bench/video-bench.py --rig headless --players blik,mpv
  --pairs 1 --conditions fullscreen --no-grid --mpv-log --tag t264-fix`, then count `not being
  called or stuck` in each `bench/scratch/video-bench/blik-*/mpv.log`.

