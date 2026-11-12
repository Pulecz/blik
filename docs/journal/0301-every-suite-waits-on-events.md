# 0301 - Every suite waits on events; the video suite on four rigs at once

- **Date:** 2026-11-11
- **Commits:** c92e10a test: every suite waits on events, the video suite on 4 rigs (T-237,
  T-236); (this) the runs filed, `tiles` alone, the fullscreen anchor
- **Tier:** 2
- **Decisions:** D-290 (a check waits on the event it reads; parts on several rigs at once)
- **Done when:** T-237: T-235's rule holds in plugin, collage, ipc, compare, dialog, strip, chrome,
  idle and url; each suite PASSes twice in a row on the package; each suite's seconds before and
  after here. T-236: `VIDEO=all` runs independent parts on N headless rigs at once (N printed),
  340/340 twice in a row on the package, under 150 s on this PC.
- **Status:** T-236 met; T-237 met. strip-test, which needs its own `just bench-build-knobs`
  build, waited on T-242 (a fleet box while the owner's encodes held this PC) and ran here on
  2026-11-12 with the box idle (below the table).

## Results (2026-11-11 03:54-04:15, /usr/bin/blik 0.6.85, the owner's encoders paused)
One batch, 31 runs. The video suite, `RIGS=4 VIDEO=all`, before the two fixes below: 111 and
104 s, 338/340 and 339/340; after them: **340/340 twice, 117 s and 118 s** (journal 0300's one
rig: 362 s). The split printed by the runner:

```
rigs: 4, then 1 part(s) alone: tiles
  rig 1: ~85 s: fullscreen riffle loadlist slideshow slideshow_video edl tilesock collagevideo
  rig 2: ~85 s: quiet mpvkeys uosc rotated thumbnames arustiles tilechurn mute signal
  rig 3: ~85 s: keys grid containers tilehttp viewtile logfile tileorder tileinfo
  rig 4: ~84 s: off profile end hint gridshow vulkan tools redraw info tilesize
```

The two fixes, both in scripts/video-test.py:
- **`tiles` runs alone** (`SOLO_PARTS`, 23-24 s after the four rigs). Its bar "no tile dropped a
  frame over 10 s" FAILed twice beside three other rigs (63-169 drops, then 16-22, in 10 s) and
  holds alone; the bar is not loosened, no other bar moved.
- **The fullscreen check's anchor.** After sway fullscreens the window, the check waited for two
  window frames counted from before the `swaymsg` command; a playing video draws all along, so
  those two frames could come before blik had the configure, and `f` reached libmpv before blik
  told it the window's state (libmpv then cycled to on, the window stayed fullscreen). The frames
  are now counted from sway's reported state. A wait bug, not a timeout: FAILed once in four
  runs before, passed both after.

The other suites, seconds, once on HEAD^'s copies (before) and twice on the new ones (after):

| suite | checks | before | after 1 | after 2 |
|---|---|---|---|---|
| plugin | 147 | 82.0 | 64.4 | 64.4 |
| idle | 13 | 59.6 | 53.6 | 53.6 |
| ipc | 266 | 37.0 | 30.6 | 30.2 |
| dialog | 31 | 35.7 | 31.5 | 30.8 |
| collage | 59 | 33.4 | 31.2 | 31.2 |
| chrome | 33 | 15.2 | 14.6 | 14.6 |
| compare | 60 | 13.0 | 10.1 | 10.1 |
| url | 32 | 6.4 | 6.4 | 6.4 |
| **sum** | 641 | **282.3** | **242.4** | **241.4** |

strip-test (T-242), 2026-11-12 on desktop with the box idle, `/usr/bin/blik` 0.6.88 and the
bench-knobs build of HEAD (75 s to build): c92e10a^'s copy 32 s, the new one 26 s and 25 s, each
34/34 PASS. The sum of the other suites above is unchanged by it (strip is not in installed-test).

Every run PASSed. The sleeps were only 14 % of these suites. What is left is each check's own
blik launch in a headless sway; those suites merged, one launch per area, is T-241 (POSTMORTEM
2026-11-11, "Measured after the waits"). One full pass of the suites now: video 118 s + the
others 242 s = 6 min (0.6.85: 541 + 282 s = 13.7 min).

> Plain English for an owner who does not read Rust fluently.

## What + why
T-235 (journal 0300) took the fixed sleeps out of the video suite. The other nine suites held 88
more, the same kind: a pause after a key or a socket call standing in for "blik has done it".
They now wait the same way, through one shared file, `scripts/suite_waits.py`, which every suite
imports: a wait on a state (`wait_for`), on the window frame that took a key (`key_taken`,
`keys_done`, `key_done`), on frames drawn (`frames_after`), on a window that stopped drawing
(`drawing_stopped`, for the idle checks), on a screen grab that meets the check's own threshold
(`grab_until`, `settled`), and `hold(secs, "measured: ...")` for a duration a check measures. A
suite has no sleep of its own: each one refuses to start on a bare sleep, and its `SELFTEST=1`
shows the guard failing on a planted one.

The video suite also runs on several headless rigs at once (T-236): `RIGS=N` (default 4) splits
the picked parts by their measured seconds, longest first onto the least loaded rig, brings the
rigs up in turn, runs one child of the script per rig with its own scratch folder, and prints each
part's lines whole when it ends, then the merged count. A part whose timing bar misses under the
shared load goes to `SOLO_PARTS` and runs alone afterwards; no bar is loosened.

## Concepts explained
- **A negative check.** "Nothing happens" has no event to wait for. Where blik acts in the key's
  own frame, `key_done` waits for the frame after it; where the effect would come from a worker
  thread (the trash, D-107) the check keeps a measured `hold` after that frame.
- **A fence.** After a key that must not move the list, the suite asks the socket a question; the
  reply comes after any event blik queued before it, so a stray event is in hand by then.
- **Child processes.** The parallel runner starts the same script again per rig with
  `RIG_SLOT=k` and `PARTS=...`; each child is a normal one-rig run that leaves its rig up for the
  parent to take down.

## Key files walked
- `scripts/suite_waits.py` - the waits, `hold`, `sleep_guard`, `guard_or_exit`, `guard_selftest`.
- `scripts/video-test.py` - `PART_SECONDS`, `split_parts`, `run_parallel`, `RIG_SLOT` in `main`.
- each `scripts/*-test.py` - its sleeps rewritten, the guard at its `main`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** four headless rigs share this PC without moving a timing bar. **Would break if:** a
  frame-gap or CPU bar misses under the shared load; that part then runs alone (`SOLO_PARTS`).
- **Assumed:** egui-file-dialog keeps drawing while it reads a folder, so "stopped drawing for
  0.15 s" means the listing is in. **Would break if:** it reads without asking for frames; the
  arrows after it would then act on an empty list and the check FAIL.
- **Risk:** the edits are committed before any rig ran them; a wrong wait shows as a FAIL in the
  next run, never as a pass. (Held: one wrong wait found, the fullscreen anchor, as a FAIL.)
- **Assumed:** a part alone after the rigs (`SOLO_PARTS`) meets its bar as on one rig. **Would
  break if:** the other rigs' idle compositors (still up until the end) load the box; `tiles`
  starts on rig 1 once every other part is done, and met its bar there in both runs.

## How to verify
```
for f in video plugin ipc compare collage chrome dialog strip idle url; do SELFTEST=1 python -I scripts/$f-test.py; done
grep -n 'time.sleep(' scripts/*-test.py
RIGS=4 BLIK=/usr/bin/blik VIDEO=all python -I ../bench_kit/tools/busy.py -- python -I scripts/video-test.py
```
