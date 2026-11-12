# 0309 - The video suite's fleet rows: the collage's load alone, uosc on the fleet box, clipzoom at 2x

- **Date:** 2026-11-12
- **Commits:** 21a286a (the collage's load part, uosc and thumbfast shipped, the NOTE lines);
  (this) clipzoom's zoom check; the results below in a later commit
- **Tier:** 2
- **Decisions:** D-299 (new); D-290 (a part's timing bar judged alone), D-294 (the suites on
  testpc)
- **Done when:** the plan of 2026-11-12 ("So video tasks are next"): T-243, the six-cell load
  phase runs while no other rig plays a video and the video suite PASSes three 4-rig runs in a
  row on desktop, its seconds against the 150 s budget; T-244, a fleet run has uosc 5.13.0, its
  eight checks PASS on testpc, and a part skipped for a missing tool prints a NOTE line that
  `just installed-test` shows; T-247, the cause of clipzoom's 2x FAIL on desktop is named and the
  check passes three runs on desktop and on testpc. T-239 (journal 0302) closes when testpc's PASS
  list equals desktop's on one package.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
Two of the video suite's rows came from desktop's first four-rig run (journal 0302).

**The collage's frame gaps (T-243).** The part `collagevideo` plays six 1080p cells and checks
that the window's frames come at most 33 ms apart over 5 s. Beside three other rigs that also
play videos it FAILed in 2 of 3 runs (75, 180, 122 ms); alone it passed 6 of 6 (8-9 ms). The
gap measures the box's load as much as blik, so that check now runs in its own part,
`collageload`, which is in `SOLO_PARTS`: it runs after the parallel phase, alone on rig 1, as
`tiles`, `clipsync` and `clipzoom` do. The rest of `collagevideo` (the sound, the wheel, the
reshape, Enter, the marks, the loop, the slideshow) stays in the parallel phase. The whole part
alone would add its ~40 s to the suite's wall time, past the 150 s budget; the load phase alone
adds about 10 s (blik's start, `w`, the six plays, the 5 s window).

**uosc on testpc (T-244).** The uosc and mute-uosc parts load uosc and thumbfast (public mpv
scripts) from mpvtender's plugin folder. testpc has no such folder, so those eight checks were
skipped there with a line that started with `skip`, which `just installed-test` does not show
and no count includes: testpc's run counted 346 checks, desktop's 354, and nothing said why. Now
the fleet wrapper ships uosc's 40 files and `thumbfast.lua` with the payload (D-299), into
`bench/plugins/` on the box, and the box's suite is told where they are through `BLIK_UOSC` and
`BLIK_THUMBFAST`. A part that is skipped because a tool or file is missing now prints a `NOTE`
line, which installed-test shows like a PASS or a FAIL.

**clipzoom at 2x on desktop (T-247).** The part checks that Alt++ zooms every tile of a clip
screen about its centre. It compared the strong edges (sharp brightness steps) along a few rows
and columns of the zoomed grab with the edges of the unzoomed grab at the matching place. On
desktop the 2x check failed every run: 10 of 13 edges placed, the bar 90 %. blik was right; the
check was not:
- The 3 misses sat inside testsrc2's noise squares. At 2x the detector sees several separate
  steps in that noise; at 1x it merges them into one run, so they have no partner.
- With noise steps filtered out, 2 of 6 runs failed the other way. The edges left were mostly
  the barcode band's (the clip's frame number, across the picture's middle), and the band's
  bottom edge is the tile's centre, which stays put at any zoom. So the control (the same grab
  against a zoom 0.2 off, which must fail) passed too.
- In one of those runs the "4x" grab was taken at 3.7x, before blik's 4x frame was on screen.

The check now reads the whole picture: over a 36 x 26 grid of each tile, the mean colour
difference between the zoomed grab and the unzoomed grab read at the source point (a "misfit").
At the zoom blik shows it is 3.1-5.6; at 0.2 off it is 12.6 or more; the early 3.7x grab gave
9.5. A tile passes at a misfit of at most 8, and Alt++ also needs the control at least twice as
large. The wait for the zoomed picture now ends only when both hold, so it waits for the frame at
the asked zoom.

## Concepts explained
- **A solo part.** The video suite splits its parts over four headless rigs to finish in about
  two minutes. A check that times something (frame gaps, dropped frames, CPU) then measures the
  other rigs' load too. Such parts are listed in `SOLO_PARTS` and run after the others, alone.
- **Why ship rather than install.** An install on testpc would be exarch's or bench_kit's work
  (another session, a handoff). Shipping 41 public files (600 KB) beside the 1.2 GB of sets is
  free and keeps the version the suite uses here.

## Key files walked
- `scripts/video-test.py` - `collage_page` and `collage_plays` (shared by both collage parts),
  `collageload_part`, `SOLO_PARTS`, `PART_SECONDS`, `PART_AREAS`, `PART_ORDER`; `UOSC` /
  `THUMBFAST` from the environment; the NOTE lines.
- `scripts/fleet-installed-test.sh` - the plugins' `--ship` pairs and the two variables on the
  box.
- `scripts/video-test.py` `clipzoom_part` - `misfit` and its bilinear read `rgb` in place of
  `edges` / `matches`; the Alt++ wait reads the control.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the six-cell load phase alone measures blik, not the box. **Would break if:** a
  gap over 33 ms appears with the part alone; then blik's collage misses frames under its own
  load, a blik bug. **DESIGN bet:** D-290.
- **Assumed:** mpvtender's copy stays uosc 5.13.0. **Would break if:** mpvtender updates uosc;
  then both boxes run the newer one, and a changed button name FAILs on both.
  **DESIGN bet:** D-299.
- **Assumed:** the suite's 150 s budget holds with one more solo part. **Would break if:** the
  three runs below pass it; then the budget is the owner's to rule.

- **Assumed:** a misfit of at most 8 and a control twice as large hold on other boxes' rig sizes.
  **Would break if:** a box's tile is much smaller (fewer pixels per source pixel, a larger
  misfit at the right zoom); testpc's three runs below test it.

## Results
(filled in by the results commit)

## How to verify
```
VIDEO=all DRY=1 python -I scripts/video-test.py | grep collage   # both parts picked
VIDEO=all SUITES=video just installed-test                       # here: collageload alone at the end
FORCE_FLEET=1 VIDEO=all SUITES=video just installed-test         # testpc: the uosc checks PASS
```
