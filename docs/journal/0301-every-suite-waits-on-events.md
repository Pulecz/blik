# 0301 - Every suite waits on events; the video suite on four rigs at once

- **Date:** 2026-11-11
- **Commits:** (this) test: every suite waits on events, the video suite on 4 rigs (T-237, T-236)
- **Tier:** 2
- **Decisions:** D-290 (a check waits on the event it reads; parts on several rigs at once)
- **Done when:** T-237: T-235's rule holds in plugin, collage, ipc, compare, dialog, strip, chrome,
  idle and url; each suite PASSes twice in a row on the package; each suite's seconds before and
  after here. T-236: `VIDEO=all` runs independent parts on N headless rigs at once (N printed),
  340/340 twice in a row on the package, under 150 s on this PC.
- **Status:** the code is in; NOT YET RUN ON A RIG (the box was busy with the owner's encodes when
  the edits were done; the owner: "Finish and commit"). The runs and their numbers follow below in
  the next commit.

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
  next run, never as a pass.

## How to verify
```
for f in video plugin ipc compare collage chrome dialog strip idle url; do SELFTEST=1 python -I scripts/$f-test.py; done
grep -n 'time.sleep(' scripts/*-test.py
RIGS=4 BLIK=/usr/bin/blik VIDEO=all python -I ../bench_kit/tools/busy.py -- python -I scripts/video-test.py
```
