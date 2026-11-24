# 0396 - uosc's next before blik's neighbours are in: blik's list follows the core (T-353)

- **Date:** 2026-11-24
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-352 (as built), D-192 (blik's neighbours in the core's playlist)
- **Done when:** a uosc button pressed before the inserts either moves blik's list too or is
  held until they are in, checked by a route that presses it at the first `time-pos` on testpc.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
When blik plays a video, it puts its previous and next items into the core's own playlist, so
uosc's prev / next buttons move through blik's list (D-192). It does that once the file plays.
For a moment after the start, the core's playlist holds only the file itself. uosc then does
something else: with one entry it opens the folder's next file itself, `loadfile PATH`. 0.6.113's
suites on testpc hit that moment twice. The core played bb-clip.mkv, blik's list stayed on
b-clip.mkv, and blik then put its neighbours around the wrong file.

blik cannot hold the button back, because uosc's binding runs inside the core. So blik follows
the core instead. It notices that the core started a file of its own, and moves its list to that
file. The fix is D-352.

## Concepts explained
- **Telling the core's own load from blik's.** The thread that hears libmpv's events notes the
  path of every file the core starts, until blik's next own load clears the list. A start that
  comes after the start of blik's own file, and names another file, is the core's own. A start
  that comes before it is blik's: in a fast riffle, an older load of blik's can be heard after
  blik asked for the next one, and it must never pull the list back.
- **Adopting what plays.** blik's list goes to the file the core chose. The next load of that
  file does not open it again; it takes what plays and adds that file's neighbours once it plays.
  If the core chose a file blik's list does not hold (uosc's own file types), blik loads its own
  file again.

## Key files walked
- `crates/blik/src/video.rs`: `Mirror::starts` and `note_start` (the event thread),
  `stray_of`, `strayed`, `reload`, and the adoption at the top of `load`; the unit test
  `a_start_after_blik_s_own_is_the_core_s_own_load`.
- `crates/blik/src/main.rs`: the video frame asks `strayed` before `moved`.
- `scripts/video-test.py`, the uosc part:
  - `stray_checks` decides the race with a scratch mpv script that runs `loadfile` at the core's
    first `start-file`, as uosc's folder next does. For a file in blik's list: the list moves to
    it, the file is adopted (no second `video load`), and its neighbours join the core. For a file
    outside the list: blik's own file plays again, with its neighbours.
  - Then four fresh starts with uosc's next at the first `time-pos`. Each start must end with
    blik's list on bb-clip, the core playing it, and the core's playlist holding blik's three
    items; the part prints which way each start went (`strayed` or `moved`). On testpc all four
    came after the inserts, which is why `stray_checks` exists.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the core's `path` at its start event names the file it starts. **Would break
  if:** a second start comes before the event thread reads it; then the list has the later path
  twice, and blik follows the later file, the one that plays. **DESIGN bet:** D-352.
- **Assumed:** uosc's folder order puts the same file next as blik's list. **Would break if:**
  the orders differ (uosc sorts its own way, and blik may sort by date). Then blik's list jumps
  to uosc's file, wherever it sits in blik's list: the list still matches what plays.

## How to verify
- `just test` 747 (the new `a_start_after_blik_s_own_is_the_core_s_own_load`), `just test-minimal`
  605, both clippy runs, `just fmt-check` clean; the unsafe inventory unchanged at 277 sites.
- `PARTS=uosc` on testpc through the fleet (`PARTS=uosc sh scripts/fleet-installed-test.sh
  target/release/blik testpc video`): 10 of 10 on the dev build. The same part on 0.6.119's
  package FAILs both `stray_checks` with T-353's own signature: blik's path b-clip.mkv, the core
  on bb-clip.mkv (or x-clip.mkv), its playlist of 3 built around the wrong file.
- The touched parts on testpc, `PARTS=uosc,riffle,keys,mpvkeys,slideshow_video,end`: 75 of 75,
  no stray in a riffle.
