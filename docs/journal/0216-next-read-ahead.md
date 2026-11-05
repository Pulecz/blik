# 0216 - When the next picture is decoded (T-153), and the read-ahead that waited for a key (T-165)

- **Date:** 2026-11-05
- **Commits:** (this commit)
- **Tier:** 2 (bench.py's stamps and the measurement, with T-165's fix: two wakes in the prefetch worker)
- **Decisions:** D-010 (repaint reactively: a frame only when something asks), D-162 (the
  decode-to-fit first paint)
- **Done when (T-153):** on desktop, headless, blik's own read-ahead stamps (decode start / end
  of picture 2) against the key time on public-sizes and public-camera, 10 runs; the cause
  named; if the read-ahead misses a 1.5 s dwell, a fix row with its expected next time.
- **Done when (T-165, opened during the measurement):** every fit publish wakes the app (a
  unit test that fails without it); headless public-camera, 10 runs: picture 3's decode starts
  before the first key in every run.

> Plain English for an owner who does not read Rust fluently.

## What + why
B-30 found blik's next picture fast on laptop (35 ms) and slower on testpc and z20 (103-118
ms, with 185-240 ms of CPU). The guess was that the next picture was decoded before the key on
one box and after it on the others. This entry measures it from blik's own stamps.

## What was measured (B-42)
- **bench.py** now notes the key in wall-clock milliseconds and reads blik's `landed` lines
  (one per finished decode, since T-156). It finds picture 2 and picture 3 by their ids, which
  blik hands out in list order. It reads them after its 1 s settle: the first try read them
  right after the next picture showed, before picture 3 had finished, so that run's picture 3
  column is empty.
- **Picture 2 is never late on desktop.** In all 50 warm runs (both sets) it was read ahead.
  Its decode finished about 1.55 s before the key, that is, within about 45 ms of picture 1
  showing. The next took 23 ms (sizes) and 27 ms (camera). A 1.5 s dwell is never missed
  here, so T-153 opens no fix row for picture 2.
- **The cause of the extra CPU.** On the camera set the next cost 50-60 ms of CPU in 27 ms of
  wall time, so a second thread was working after the key. blik's log named it: pictures 3 to
  10 were all decoded after the first key, eight decodes in a row. That is T-165.

## T-165: the read-ahead that waited for a key
How blik opens a photo (D-162): it decodes it at the size of the window, shows it, and reads
the next pictures ahead. How many it reads ahead (the radius, 1 to 8) depends on how big the
shown picture's decoded copy is: one copy of 70 MB leaves room for 1 neighbour each side, one
of 10 MB for 8.

What went wrong, step by step (blik's log, a temporary print, then the code):
1. blik's first frame comes at a small window (1067 x 800 here). The photo is decoded to fit
   it, and the radius goes to 8.
2. The window then grows to the screen. The photo is decoded again, full size first (70 MB),
   so it can be shown without waiting for the scaling; blik sees 70 MB and sets the radius to 1.
3. The worker then puts the fitted copy (10 MB) in the cache, but without a wake (D-010: blik
   draws a frame only when something asks). No frame means nobody looked at the new size, so
   the radius stayed at 1 for the whole dwell. Only picture 2 was read ahead.
4. The first key draws a frame: the radius goes back to 8, and pictures 3 to 10 are decoded
   then, while the next picture goes to the screen.

The fix wakes the app after both places where the worker puts a fitted copy in the cache. One
extra frame per decode; an idle window still draws nothing. After the fix (`t165-after`):
picture 3's decode starts 1.42 s before the first key in all 10 runs, and only one decode runs
after the key (picture 10, which joins the window as it moves). On a 4-core box where a
camera decode takes 150-250 ms, those eight decodes after the first key fell on the next
picture's upload; whether that is all of testpc's and z20's 103-118 ms is UNVERIFIED (the kit's
next fleet run carries the new stamps).

**A wrong first theory, written down.** I first read the log as a refocus that found no
picture at all and took the 16 MP estimate, and added a radius comparison to the refocus in
main.rs. The re-run showed no change: the check runs on a frame, and there was no frame. The
temporary print then showed the 70 MB full frame, and the missing wake in prefetch.rs. The
main.rs change was taken out again; only the wakes ship.

**The CPU clause.** T-165's first draft also expected the next's CPU to drop from 50-60 ms. It
did not (50 -> 60 ms, in 10 ms steps): the 27 ms between the key and the picture on screen
holds the start of one read-ahead decode either way, picture 3's before the fix, picture 10's
after it. The clause was taken out before the row closed. What dropped is the work after the
first key, from eight decodes to one.

## Concepts explained
- **A wake.** blik's window sleeps until something asks for a frame: a key, the mouse, or the
  decode worker saying a picture is ready. Anything blik works out on a frame (here, the
  radius) only changes when a frame comes.
- **The radius.** How many pictures each side of the shown one are decoded ahead. It comes
  from `[perf] cache_mb` (256 MB) divided by one picture's decoded size.

## Key files walked
- `crates/blik-core/src/prefetch.rs` - `worker_loop`: the two `publish` calls of a fitted copy
  now each have a `wake()`; the test `the_centres_fit_copy_wakes_the_app` (a 32 x 24 PNG under
  an 8 x 6 bound: two wakes, the second after the fitted copy).
- `bench/bench.py` - `run_next` notes `key_unix_ms`; `picture_landed(n)`; the rows
  `next_p2_start_ms`, `next_p2_end_ms`, `next_p2_ahead`, `next_p3_start_ms`.
- `BENCHMARKS.md` - B-42 and its section.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** ids follow the list order (`Playlist::new`, `replace`), so picture n is picture 1's
  id + n - 1. **Would break if:** the bench opened a picture whose list was reordered after the
  scan (a sort change): the stamps would be another picture's.
- **Assumed:** the headless rig's small first window is what a real start does too. **Would break
  if:** sway gives blik its full size in the first configure: then step 2 never happens, and
  the bug never showed there. The fix is harmless either way.
- **Assumed:** one more frame per finished decode costs nothing visible. **Would break if:** a
  folder of tiny pictures lands hundreds of fitted copies a second; the frames are still capped
  by the decodes themselves.
- **Not done:** the first paint decodes the shown photo three times when the window grows
  (41.7, then 53.6 ms full size and its fitted copy), and picture 2 twice. That is D-162's
  design meeting a window that changes size; a row only if the owner wants it.

## How to verify
- `cargo test -p blik-core prefetch` - the new test among the prefetch tests.
- `python -I bench/bench.py --rig headless --viewers blik --set public-camera --next --runs 10`
  - `next_p3_start_ms` negative in every warm run.
