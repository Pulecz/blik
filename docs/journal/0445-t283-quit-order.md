# 0445 - T-283 closed: q with the collage open on vaapi-copy, the quit order read, 31 runs clean

- **Date:** 2026-12-18
- **Commits:** `this commit`
- **Tier:** 2
- **Decisions:** none (D-328's closes, read)
- **Done when:** the quit path's order at q with the collage open is read, and the crash reproduced in a loop
  or closed as not reproduced with that order written here (the plan's step 6)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
T-283: once in 7 runs on 0.6.97 (2026-11-14, desktop, beside three other rigs), q with the collage open and its
cores on `hwdec=vaapi-copy` died on SIGSEGV in a libmpv thread copying a decoded frame back from VA-API
(`av_hwframe_transfer_data` -> `vaGetImage` -> radeonsi). The lead: blik's exit tearing things down while a
decode thread still copied. 0.6.99 (journal 0338) made q close the collage's cores first; 90 runs after it saw
no crash, and the row was parked until the crash showed again.

## The quit order, read (main.rs `on_exit`, video.rs, collage_video.rs)
1. `begin_video_closes`: every core (the viewer's, each collage cell's, each tile's) is sent `vid no` at once,
   and its 2 s `CLOSE_WAIT` starts (D-328), so stuck cores cost the exit one wait in all.
2. The viewer's core closes: `vo_first` waits until the core says its video output is gone (or the 2 s pass);
   its render context is freed on eframe's OpenGL thread; then a closer thread runs mpv's `quit`, joins the
   core's event thread and calls `mpv_terminate_destroy`.
3. The same for each collage cell (`CellCores::close_all`), then the tiles.
4. The socket's shutdown; `on_exit` returns, eframe ends, and `main` calls `video::wait_closes()` before it
   returns: each closer thread is waited for up to its own deadline.

`mpv_terminate_destroy` returns only once the core's threads ended, its decoders' among them. So a decode
thread can outlive `main` only in a core that is stuck past its 2 s, and such a core prints `blik: video core
NAME stuck in libmpv, left behind after 2000 ms`. In the order as it stands, no core's VA display goes while
its own decode thread runs.

## The loop
testpc (Radeon Navi 22, radeonsi's VA driver, as desktop's), the bench build of 2026-12-18 (0.6.135 + D-393),
`CV_HWDEC=vaapi-copy PARTS=collagevideo REPEAT=30 sh scripts/fleet-installed-test.sh` (b5cddb1), then once more
with the hwdec line (152ac5d): 31 of 31 runs rc 0, 24 of 24 checks each, among them "q with the collage open
quits blik with 0" and "q with the collage open stops each of its six cores before blik exits". No `stuck`
line, no signal. The extra run's line: `the viewer's hwdec-current vaapi-copy`. With 0.6.99's 90, 121 runs
without the crash since the reorder.

Not repeated: desktop with three other rigs beside it, the load the crash met. That is the owner's box, busy by
default; testpc alone did not show it. A new crash at q under vaapi-copy reopens the row with its trace.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the 0.6.97 crash was the exit racing a running decode, which 0.6.99's order removed.
  **Would break if:** it was a radeonsi fault under load alone; then it returns beside other GPU work, its
  trace naming libgallium again, and goes to Mesa with that trace.

## How to verify
`CV_HWDEC=vaapi-copy PARTS=collagevideo REPEAT=30 sh scripts/fleet-installed-test.sh target/release/blik testpc
video` reads 30 of 30 rc 0 and a `NOTE  collagevideo: CV_HWDEC=vaapi-copy` line per run.
