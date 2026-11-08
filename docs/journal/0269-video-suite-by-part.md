# 0269 - The release's video suite by part: times and skips (T-212)

- **Date:** 2026-11-08
- **Commits:** (this commit)
- **Tier:** 2 (test scripts only)
- **Decisions:** D-263 (this change), D-231 (the 5-minute limit), D-249 (the suite only on
  video changes), D-258 (one run per suite in a release)
- **Done when:** (the plan, 2026-11-08) `DRY=1` prints each part's pick and why; a change to
  video_tiles.rs picks the five tile parts, to videotools.rs the three tool parts, to a doc
  none; installed-test prints the part seconds of its next video run

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
0.6.75's release ran the video suite for 312 s, past the 5 minutes the owner set (D-231). The
owner chose "Time parts, skip by area". The suite already timed each part (`part tiles: 21
s`), but installed-test kept only the PASS / FAIL lines, and `just clean` removed the file
that held the times. So the times now print in installed-test's summary, the slowest first.

The skips work like the suites' own (D-258), one level down: each part names the files its
code lives in (`PART_AREAS`), and installed-test hands the suite the last tag (`SINCE`). A
part runs when one of its files changed since that tag. A release that touches only the tiles
runs the five tile parts; one that touches the video tools runs those three. main.rs and
video.rs are in most parts' files, because most video behaviour passes through them, so a
release that changes them still runs most of the suite. That is the accepted cost: a skipped
part can miss a break that comes through a file it does not list.

## Concepts explained
- **`git diff --name-only TAG..HEAD`** lists the files changed between the last release and
  now; the suite compares each part's files against that list. Uncommitted changes are not in
  it, which is right for a release (the package is built from the committed tree).
- **A dry run** (`DRY=1`) prints the pick and why ("changed: video_tiles.rs") without the rig,
  so a session can see before a 5-minute run what will run.

## Key files walked
- `scripts/video-test.py`: `PART_AREAS`, `PART_ORDER`, `part_pick`, the `DRY` branch of `main`.
- `scripts/installed-test.sh`: `SINCE` passed to the suites, `VIDEO=all`, the dry run's part
  list, the part seconds after the suite.

## Measured
- `DRY=1 SINCE=v0.6.75`: 27 parts skipped (nothing changed since the tag). `SINCE=v0.6.73`:
  all 27 run (video.rs changed), checked against `git diff --name-only v0.6.73..HEAD`.
- With a fake changed list: video_tiles.rs -> tiles, tilesock, tilehttp, viewtile, redraw;
  videotools.rs -> tools, rotated, containers; collage.rs -> slideshow_video; README.md ->
  none; `PARTS=grid,cc0` -> grid, cc0.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** each part's files are named right. **Would break if:** a part's behaviour
  lives in a file it does not list (a helper module, a blik-core file); a change there skips
  the part and a break ships. Each new part gets its entry when it is written. **DESIGN bet:**
  D-263.
- **Assumed:** main.rs in most parts keeps the risk small. **Would break if:** a release
  changes only a blik-core file a part depends on without listing it.

## How to verify
- `DRY=1 SINCE=v0.6.75 python -I scripts/video-test.py` prints the pick.
- `DRY=1 just installed-test` prints the suites and, for the video suite, the parts.
