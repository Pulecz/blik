# 0338 - q closes the collage's video cores before blik exits (T-283)

- **Date:** 2026-11-14
- **Commits:** (this) the fix and collagevideo's new check
- **Tier:** 2
- **Decisions:** none new (a fix to D-262's collage cores)
- **Done when:** T-283's row: the quit path's order at q with the collage open is read, the crash
  is reproduced headless in a loop, and fixed if blik's

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
One run of the video suite on 0.6.97 (rig 4, the collage's cores on `hwdec=vaapi-copy`) ended with
blik dying on SIGSEGV at q. The crashing thread was a libmpv decode thread inside `vaGetImage`, the
call that copies a decoded frame back from the GPU.

The quit path explains it. When the window closes, eframe calls blik's `on_exit`. That closed the
viewer's video core and the tiles' cores, but not the collage's. The collage's cores were closed
only when the collage itself closed (Esc) or a view tile ended. So with the collage still open at q,
up to six libmpv cores kept decoding while the process tore itself down. A decode thread that was in
the middle of a copy-back then touched a VA-API driver that was being unloaded.

The fix closes the collage's cores in `on_exit`, right after the viewer's core. That happens while
eframe's OpenGL context is still current, as each core's render context must be freed on it.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Why a race, not every time:** the process ends in a few milliseconds. A decode thread crashes
  only if it is inside a copy-back at that moment, and only on vaapi-copy. On blik's default (the
  GL interop) frames never go back to system memory, and on `hwdec=no` there is no VA-API at all.
- **A check that does not wait for the crash:** blik prints `blik: collage cell stop N` as each
  cell's core closes. collagevideo now counts those lines after q: six of them, before the exit.
  That count is the same in every run, unlike the crash, so one run tells the fix from 0.6.99.

## Key files walked
- `crates/blik/src/main.rs` - `on_exit`: the viewer's core, then the collage's, then the tiles'.
- `crates/blik/src/collage_video.rs` - `CellCores::close_all`, which prints the stop lines.
- `scripts/video-test.py` - `collagevideo_part`: after q with the collage open, six stops.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the crash is a core still decoding at the exit. **Would break if:** the crash loop
  still counts SIGSEGVs on the fix. Then another thread (a Lua script's, the event thread) is
  the one left. **DESIGN bet:** none.
- **Assumed:** closing six cores at q costs little. **Would break if:** q takes visibly longer with
  the collage open. Each close lets the vo go first (T-267: 259 -> 55 ms for one core). **DESIGN
  bet:** none.

## The runs (2026-11-14, this PC)
- collagevideo's new check: FAIL on 0.6.99 (0 stops at q), PASS on the fix (6); under
  `CV_HWDEC=vaapi-copy` PASS too.
- The crash loop (a scratch script on the same route: T-209's page, the cells on vaapi-copy by
  an mpv profile, w, the six first frames, q), standing in for the row's `PARTS=collagevideo`
  loop at 34 s a run:
  - 0.6.99: 0 SIGSEGV in 30 runs alone and 0 in 60 with four rigs side by side, the suite's
    parallel load (every run had six cells on vaapi-copy and 0 stops at q);
  - the fix: 0 in 30 alone and 0 in 60 side by side, 6 stops at every q.
- q to exit with the collage open: about 270 ms on both (6 runs each), so the close at q
  costs no visible time.

So the crash did not reproduce, and whether this order caused it is UNVERIFIED. The order itself
was wrong and is fixed. T-283 waits on a SIGSEGV at q in a later suite run: one on 0.6.100 or
later would show the cause is elsewhere (another thread left at the exit, or the driver's own
teardown).

## The release and the owner's test (0.6.100, 2026-11-14)
- installed-test on the package's binary, every suite forced (D-318 changes every painted pixel):
  video 285 / 285, collage 58 / 58 and 1 / 1, ipc 266 / 266, plugin 92 / 92 and 23 / 23, dialog
  31 / 31, chrome 34 / 34, compare 60 / 60 (145 s of 220 s).
- H-143 run 1, the collage's cores on vaapi-copy: 6 cells started, 6 cores closed at q, exit 0,
  blik closed at once. h143's scripted and minimal routes replayed headless, both CHECK ok.
- `/usr/bin/blik` is the package's binary (sha256 062b48b9...); tagged v0.6.100 (7ce1fd8).

## How to verify
- `PARTS=collagevideo just video-test`: "q with the collage open stops each of its six cores before
  blik exits (T-283)" FAILs on 0.6.99 and PASSes on the fix.
- `CV_HWDEC=vaapi-copy PARTS=collagevideo just video-test`: the same check under the crash's hwdec.
