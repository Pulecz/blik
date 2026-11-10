# 0279 - SIGTERM, SIGINT and SIGHUP end blik as q does

- **Date:** 2026-11-10
- **Commits:** (this) the handler, `PARTS=signal`
- **Tier:** 2
- **Decisions:** D-273 (the video batch)
- **Done when:** SIGTERM (and SIGINT, SIGHUP) close the window as q / `quit` do; a `just video-test`
  case: SIGTERM to a 2-tile blik with a scratch script that writes at `shutdown`: both cores wrote,
  exit 0 (T-204).

> Plain English for an owner who does not read Rust fluently.

## What + why
A program that gets SIGTERM (a `kill`, a logout, a media library organizer closing its helpers) and has no handler for
it ends at once: no cleanup runs. For blik that meant libmpv's cores never shut down, so no mpv
script got its `shutdown` event. thumbfast starts helper mpv processes and removes them at
`shutdown`, and after a SIGTERM to a 2-tile blik six helpers and their /tmp files stayed behind
(journal 0261). mpv itself treats SIGTERM, SIGINT (Ctrl+C) and SIGHUP (the terminal closed) as
quit. blik now does the same: each of the three signals quits the way q does, every core shuts
down, and the process exits 0.

Two differences from q: a signal skips the "targets changed: Save / Forget / Stay" prompt (nobody
is there to answer it, and mpv quits on a signal without asking), and after SIGHUP blik's output
goes to /dev/null, because the terminal it printed to is gone. A copy or move that is running still
finishes first, as with q.

## Concepts explained
- **A signal handler may do almost nothing.** The handler runs in the middle of whatever code the
  thread was running, so it may only call "async-signal-safe" functions. blik's handler writes one
  byte (the signal's number) into a pipe and returns. A thread of blik's own waits on the pipe's
  other end; when a byte arrives it keeps the signal for the window and asks the window for a
  frame. The window's next frame quits (`App::signal_quit`). It works while the window is hidden
  too: that code runs in `logic`, which eframe calls for a hidden window.
- **No signal mask.** The other common way, blocking the signals and waiting for them on a thread,
  leaves the mask in every process blik starts, and they could not be stopped with SIGTERM either.
  The pipe needs no mask.

## Key files walked
- `crates/blik/src/signals.rs` (new) - `install` (the pipe, the reader thread, the three handlers),
  `take`, `name`; its unit test raises SIGTERM in the test process and puts the default actions back.
- `crates/blik/src/main.rs` - `install` after `App::new`; `logic` takes the signal; `signal_quit`;
  `request_quit` skips the targets prompt when `signalled`.
- `scripts/video-test.py` - `signal_part` (`PARTS=signal`): each of the three signals to a 2-tile blik
  whose cores run a scratch Lua script that writes a file at `shutdown`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** quitting through eframe's close (on_exit closes the cores) is quick enough for
  whoever sent the signal. **Would break if:** a controller sends SIGTERM and SIGKILL 1 s later
  while a core takes longer to shut down; then the scripts' cleanup is cut short as before.
- **Assumed:** a running copy or move should finish before blik quits on a signal. **Would break
  if:** a logout waits on a long copy over a slow mount; systemd then kills blik after its timeout.
- **Assumed:** nothing else in blik installs handlers for these signals. **Would break if:** a
  library added later does; the last one installed wins.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test --release -p blik --features heif,libwebp,wasm signals
PARTS=signal just video-test                                          # the fix
BLIK=/usr/bin/blik PARTS=signal python -I scripts/video-test.py       # 0.6.81: FAILs
```
Results: the unit test PASSes. The rig runs wait for a quiet box (ffmpeg on about 20 cores held
the load at 48 on 2026-11-10, and the rig refuses then); their results go here.
