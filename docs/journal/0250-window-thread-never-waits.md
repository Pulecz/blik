# 0250 - The window thread never waits on libmpv's core (T-192, B-64)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-243 (the window thread never waits on libmpv's core); DESIGN 21
- **Done when (TASKS T-192, agreed 2026-11-07):** the cause named with `--verbose` times; on the
  headless rig B-63's command shows no vo wait in any of blik's seeks and blik's seek 10 s / 2 s
  medians within mpv's + 30 ms; `--judge` 3 PASS with 0 drops; `just video-test` and `PARTS=load
  just video-test` pass; T-126's one render per video frame holds.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Journal 0249 found that every one of blik's video seeks waited out a 200 ms timer inside libmpv:
after a seek, libmpv's video output hands blik the new frame and waits for blik to draw it, and the
draw did not come until the timer ran out. This entry names why and removes it.

blik draws videos through libmpv's render API: blik's window thread (the one that runs egui and
draws the window) is libmpv's "render thread". libmpv's header for that API has a Threading
section with a hard rule: the render thread may call the render functions and nothing else that
can wait for the player core, because the core itself sometimes waits for the render thread; if
both wait on each other, "deadlocks can happen, which are made non-fatal with timeouts". The
timeout is the 200 ms.

blik broke that rule every frame. It asked the core, synchronously, for `playlist-pos` (did uosc
move to another file?), `eof-reached` (is the video at its end?), the slideshow's `pause`, the
socket observers' properties (the media library organizer's `time-pos`, the bench's `seeking`), and
Left asked for `time-pos`; every key and pointer move was a synchronous command. Most frames the
core answers at once. During a seek it does not: the core is busy resetting the video output, the
output is waiting for blik's draw, and blik's window thread is waiting for the core's answer.
Nobody moves until the output gives up after 200 ms.

The fix keeps the window thread out of every wait on the core:
- **Values from events.** libmpv can push a property's new value as an event whenever it changes
  (`mpv_observe_property`). blik's event thread (`blik-mpv-events`, which already listened for the
  seek and the video's shape) now also listens for `playlist-pos`, `eof-reached`, `pause` and
  `time-pos` and writes each into a small shared record (`Mirror`, plain atomic numbers). The
  window thread reads the record: no call into libmpv at all.
- **A socket's observed properties the same way.** When the media library organizer or the bench
  observes a property, the first read registers it with libmpv and returns "not heard yet"; from
  then on the event thread keeps its last value, and the window sends a property-change only once
  libmpv has said something (never an invented null).
- **Commands on their own thread.** Keys, pointer moves, the neighbours blik inserts into libmpv's
  playlist, the tiles' mute switches and the slideshow's pause go to a new thread
  (`blik-mpv-calls`) through a queue; that thread may wait on the core, the window thread never
  does. One queue keeps them in the order they were made.
- **What still waits, written down (D-243):** a socket's own requests (get_property, set_property,
  a command passed to libmpv) stay synchronous, because their reply carries libmpv's answer; one
  that lands inside a seek can still wait. So do opening a file (`loadfile`, whose result decides
  "cannot open"), stop, and closing the core. B-64 shows none of them in its seeks.

## Concepts explained (Rust / libmpv)
- **Atomics as a mailbox.** `AtomicI64`, `AtomicBool` and friends are numbers two threads can read
  and write without a lock. The event thread writes with `Release`, the window reads with
  `Acquire`: a reader that sees a value also sees everything the writer did before writing it. A
  float (`time-pos`) is kept as its 64 bits in an `AtomicU64`, with NaN for "unknown".
- **Two observes of one property can disagree for a moment.** The first B-64 run showed it:
  libmpv sends one event per observe, so T-188's seek counter (fed by one observe of `seeking`)
  and the socket's `seeking` value (fed by a second observe) changed at two different moments. A
  frame in between saw "a seek started" with `seeking` still false and reported a whole seek that
  never ended: 5 of 9 seeks "done" in 4 ms. Now the socket's `seeking` comes from the counter's own
  event, written before the count goes up, and the window reads the count first; with
  Release / Acquire a count that went up means the value read is that seek's true or a later one.
- **A stale position is not a move.** blik inserts the previous and next files into libmpv's
  playlist once a video plays, which shifts the current file's index from 0 to 1. Read from events,
  the old index can arrive after the insert was queued; `moved_dir` ignores every value until the
  core has reported blik's own index once, so a late 0 is never read as "uosc went back".

## Key files walked
- `crates/blik/src/video.rs` - `Mirror` (the event thread's record) and its `store`, `Observed`
  (a socket's properties by name), `moved_dir`, `Call` and the `blik-mpv-calls` thread, `Wake2`
  (the event thread wakes the window twice, once, or not at all for `time-pos`, which changes every
  frame anyway), `Video::paused` / `time_pos` / `seeking` / `observed` / `set_soon`; `timed` prints
  `blik: mpv wait <call> <name> ms=<n> unix_ms=<end>` under `--verbose` for a client call over 5 ms.
- `crates/blik/src/ipc.rs` - `prop_read` with `Reading::Now` (a socket request) or
  `Reading::Events` (an observer), `video_value`, `video_read`; `ipc_sync` reads the seek count
  before the values.
- `crates/blik/src/main.rs` - the slideshow's pause and Left's start check read the mirror.
- `bench/video-bench.py` - `MPVWAIT_RE`; each seek record lists blik's waits (`blik_waits`).
- `scripts/video-test.py` - the keys part checks that nothing but the socket's own requests waits
  during its 14 seeks.

## Measured
- The cause with times (step 1, blik alone, 1 pair, `--tag b64-cause`): all 6 seeks waited out the
  vo (205-314 ms), and each had a window-thread call of 200-216 ms ending with the vo's timeout: 4
  `get_json seeking` (the bench's own observer, polled each frame), 1 `get eof-reached`, 1 `get
  playlist-pos`.
- The first B-64 run (kept as `b64-first.csv`; its seek records were overwritten by the rerun): no
  vo wait in any seek, but 5 of 9 blik seek-10 s rows read 4 ms, a fake end (above), and their seek
  2 s then landed on the running seek (205-221 ms, two with a 211 ms `command seek`, the socket's
  own synchronous request).
- B-64 (BENCHMARKS, section "B-64, desktop headless: the seek without the wait"), the rerun on the
  fix: 0 vo waits and 0 blik waits in 18 of 18 seeks; seek 10 s median blik 107 / mpv 104 ms, seek
  2 s 105 / 104 ms (B-63: 314 / 114, 303 / 113); `--judge` 3 PASS, 0 drops; blik draws 601-724 video
  frames in a 12 s window for 601-724 clip frames (ratio 0.999-1.001) in 613-784 egui passes, as
  before the fix (T-126 holds). The first frame after opening is unchanged (293 / 126 ms; B-63 300 /
  138).
- `just test` 534 passed (the new `moved_dir_waits_for_the_core`, `observed_pending_then_value`),
  `just test-minimal` 451; clippy zero warnings with the package features and with
  `--no-default-features`; `just fmt-check`.
- `just video-test` 226/226 in 281 s (with the new T-192 check), `PARTS=load just video-test` 6/6
  (0 drops, CPU 1.02-1.67x mpv's), `just ipc-test` 266/266; after the `seeking` fix `PARTS=keys just
  video-test` 44/44 (T-188's 10 true / false pairs) and `just ipc-test` 266/266 again.
- The release 0.6.69 (D-228): `just test-package` 1068 passed; namcap prints only the PKGBUILD's
  answered "Missing url" and the known dlopen warnings; on the packaged binary (sha256
  fd3f8334...) `just installed-test` chrome 33/33, dialog 31/31, video 226/226 in 278 s (D-231's
  limit 300 s), and `just ipc-test` 266/266.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** libmpv sends a property's change as an event soon after it happens (it collects
  them when its event queue is read). **Would break if:** a value the window needs at once lags
  a frame: the slideshow's pause and the end of a video are read one event later than before,
  well under a frame on B-64's clips. **DESIGN bet:** D-243.
- **Assumed:** the socket's synchronous requests are rare inside a seek. **Would break if:** a
  client sends `seek` while a seek runs (the first B-64 run shows it costs 200 ms). The media
  library organizer seeks on a key press; a row only if a measure shows it (D-243's written
  limit).
- **Assumed:** a key handed to the calls thread acts as soon as one sent synchronously. **Would
  break if:** the queue backs up behind a slow command; every command in it was already waiting
  on the same core before.
- **Risk:** a property a socket observes is registered on its first read and sends nothing until
  libmpv's first event; mpv's own IPC behaves the same way (its first property-change comes from
  the core), and `just ipc-test`'s observers pass.

## How to verify
- `cargo test -p blik video::tests` (the two new tests among them).
- `PARTS=keys just video-test` (the T-192 check and T-188's pairs).
- `python -I bench/video-bench.py --rig headless --players blik,mpv --clips 'vhd-*-h264*'
  --conditions fullscreen --pairs 3 --no-grid --frame-lines --mpv-log --tag b64`, then
  `vo_waits_ms` and `blik_waits` in `bench/results/<date>-<host>-videos-b64.seeks.jsonl`.

## The owner's package test (H-106, 2026-11-07)
- The installed package 0.6.69-1: `blik --version` CHECK ok; /usr/bin/blik sha256 fd3f8334... is
  the binary the installed-test ran on (D-228).
- On screen, a CC0 1080p clip (vhd-granvia-snow-h264): Right, Right, Left, Left, one second apart:
  each jump landed at once: yes; it played on smoothly with sound: yes; as quick as `mpv
  --no-config`: "seemed yes".
- The owner's note: "when there is e.g. 4s to end of the video mpv skips to the end and quits, blik
  pauses instead": the last item's video holds its last frame (D-184's Next stops at the list's
  end); ruled to quit as mpv does, T-193. Tagged v0.6.69.

## GUI KB feedback
- A lesson filed in gui_lessons_learned (its own commit): a program that embeds a player or
  renderer through a render API calls only that API on its render thread; every other call into
  the library goes to another thread, and the values it needs each frame come from the library's
  events.
