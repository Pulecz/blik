# 0341 - The hunt for T-280 / T-282 / T-284 on testpc, and T-254's stale frame (T-289)

- **Date:** 2026-11-14
- **Commits:** `f446a70` (T-289: the overlay check takes the paused frame once it is still), (this)
- **Tier:** 1 (a test script's wait; this entry records a measured result)
- **Decisions:** none new (D-294 the suites on testpc, D-290 waits on events)
- **Done when:** the plan's step 6: 10 full video suite runs, each FAIL of T-280 / T-282 /
  T-284 read and placed, none: each row says "not reproduced"; T-289's row: 10 PARTS=viewtile
  runs on testpc in a row PASS
- **Tag:** none (scripts only, no release)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Three suite FAILs from desktop's runs of 2026-11-13 and 2026-11-14 had no cause yet:
- T-280: uosc's next not followed by blik's list, and a view tile's frames 134 ms apart;
- T-282: a `tilechurn` tile dark at its 1 s sample after a file change;
- T-284: clipzoom's Alt+BS leaving three paused tiles zoomed.

Each had come once in tens of runs. The plan was 10 full video suite runs on the dev build
(0.6.100's code). This PC was busy (the owner's browser over the rig bar), so the runs went to
testpc through the fleet (`scripts/fleet-installed-test.sh`, every part named, so no pass mark
skips a part). Testpc has 16 threads, so 2 rigs (D-294), not this PC's 4. A run took 263-266 s
of testpc's 309 s budget, plus about 38 s to ship the binary, the scripts and the sets.
The 10 runs took 49 min, against the plan's ~30 min for this PC.

None of the three came back. Each of their checks PASSed in 10 of 10 runs:
- T-280: "uosc's next moves blik's list" and "while a view plays its clip the window's frames
  keep their pace";
- T-282: tilechurn's "every lit sample of each tile's log at least 0.9";
- T-284: "clipzoom: Alt+BS gives every tile its unzoomed picture back".

Testpc's GPU is an RX 6700 XT on amdgpu, so radeonsi too (bench_kit DESIGN 15), and T-282's
vaapi path was the same. But all three FAILs came on desktop with 4 rigs side by side, some only
beside another rig's videos. So "not reproduced on testpc" is weaker than a desktop count, and
each row keeps waiting on its next FAIL.

One other check FAILed instead, in 4 of 10 runs (runs 1, 5, 8, 9):
- the check: T-254's "osd-overlay over a view tile's socket draws inside that tile only, and
  goes";
- each FAIL read the same: `tile 2 with 13.2, after none 0.6; tile 1 0.0`;
- a PASS reads 12.8 / 0.0.

Here, `PARTS=viewtile` on 0.6.99 (dithering on) and 0.6.100 (off, D-318) gave both modes on
both binaries, so D-318 is not its cause. The check pauses tile 2, grabs a "before" picture of
its corner, draws an overlay, then removes it and waits for the corner to match "before" again.
The two extra numbers fit one story: the pause's reply came before the paused tile's last frame
reached the screen. "Before" was then a frame no longer shown:
- the overlay's difference read 0.4 more;
- after the removal, 0.6 of that stale difference stayed.

T-289 makes "before" the first of two equal grabs of the paused corner (a still tile), and the
check's detail now says whether the tile was still.

The verify: 10 `PARTS=viewtile` runs on testpc in a row through the fleet, about 42 s each,
7 min in all: the check PASSed 10 of 10. Unfixed, 4 in 9 or 10 runs showed the stale mode, so
10 PASS by chance is about 0.3 to 0.6 %.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A reply is not a frame on screen:** mpv answers `set_property pause` once its core has
  paused. The window shows that core's last frame only after blik's next render and the
  compositor's next refresh, a few milliseconds later. A grab in between sees the frame before
  it. Waiting for two equal grabs waits on the screen itself, the event the check needs
  (D-290), not on a fixed sleep.
- **As often on both boxes:** the stale mode showed in 4 of 10 testpc runs and in 4 of 9
  `PARTS=viewtile` runs here (1 of 5 on 0.6.99, 3 of 4 on 0.6.100), so the box is not what
  makes the race; the gap between the reply and the frame on screen is a few milliseconds on
  either.

## Key files walked
- `scripts/video-test.py` - `viewtile_part`, the T-254 overlay check - `before2` from
  `suite_waits.settled` with exact equality.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a paused tile's corner is exactly still once its last frame shows (no dither
  noise since D-318, no clock or OSD in that corner). **Would break if:** a paused tile redraws
  with a changing value (an OSD bar fading in that corner); `settled` would then return its
  2 s timeout's grab, and the detail's `paused tile still False` names it.
  **DESIGN bet:** D-290.
- **Assumed:** testpc's 0 of 10 says little about desktop's 4-rig load. **Would break if:**
  T-280 / T-282 / T-284 are box-independent after all; then they are rarer than once in 10
  runs on 0.6.100's code. **DESIGN bet:** D-294.

## How to verify
- `PARTS=viewtile bash scripts/fleet-installed-test.sh target/release/blik testpc video`, ten
  times in a row: the T-254 overlay check PASSes each time.
- The hunt's logs were scratch files, read and dropped: the counts above are the record.
