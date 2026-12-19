# 0446 - A stray start after blik's neighbours went in is caught too (T-465)

- **Date:** 2026-12-19
- **Commits:** `d9b035e`, this commit
- **Tier:** 2
- **Decisions:** D-352 (T-353's stray adoption), extended
- **Done when:** a start after the inserts whose path is not blik's current file or a neighbour is taken as a
  stray (in the list: the list goes to it; outside: blik's file again), a unit test on the order, and T-353's
  check passes with the stray held until after the inserts (the race decided the other way).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
blik plays a video in a libmpv core and, once the file plays, puts its list's previous and next items
around it in the core's playlist, so uosc's prev and next buttons have somewhere to go (T-129). T-353
(journal 0396) taught blik that the core can load a file by itself before those neighbours are in: uosc on
a one-entry playlist walks the folder with `loadfile`. blik saw that start, moved its list to the file or
loaded its own file again.

It only looked before the inserts. 0.6.136's first testpc run showed the other order: on a loaded box the
core's own `loadfile` started after blik's frame had put the neighbours in, `strayed` returned at once
because the neighbours were no longer pending, and the core played x-clip while blik's list said b-clip,
with the playlist built around the wrong file (both rigs; the same part alone passes, 10 of 10, on 0.6.135
and 0.6.136).

Now blik keeps the neighbours it inserted until the next load. A start after them that names blik's own
file or one of the two neighbours is still read the old way (a loop, or uosc's prev / next, which `moved`
follows by the core's playlist position). A start of any other file is the core's own load. That
`loadfile` replaced the playlist blik built, so blik does not adopt the playing file as T-353 does before
the inserts: it loads afresh, the file its list moved to, or its own file again, and the neighbours go in
once more.

The first testpc run of the new check failed on the fix too, a second order: the core's own `loadfile`
drops its playlist to the one stray file, at position 0, and blik heard that position before the stray's
start. `moved` read 1 -> 0 as uosc's prev and blik went to a-photo ("core moved -1"). After the inserts a
new position now counts as a move only once the core has started a file other than blik's own
(`move_waits`): until then `moved` waits a frame and `strayed` sees the start first. uosc's prev and next
start a neighbour, so blik follows them a frame later than before.

## Concepts explained (Rust / Wayland / GPU / terminal)
- `Option::filter` keeps a value only when a test holds: `stray_of(...).filter(|s| not a neighbour)` is
  the old answer with uosc's own moves taken out.
- `bool::then(|| x)` gives `Some(x)` when true and `None` when false: the adoption happens only for a stray
  that came before the inserts.

## Key files walked
- `crates/blik/src/video.rs` - `late_stray` (the rule, a pure function), the `inserted` field (set by
  `moved` with the inserts, cleared by every load), `strayed` (both orders), and the unit test
  `a_start_after_the_inserts_is_a_stray_unless_it_is_a_neighbour`.
- `crates/blik/src/video.rs` - `move_waits` (a new position waits for its start after the inserts) and
  its test `a_new_position_waits_for_its_start_after_the_inserts`.
- `scripts/video-test.py` - `stray_checks`' third case `late`: its scratch mpv script loads x-clip only
  once `playlist-count` reads 3, so the stray comes after the inserts every time.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** after the inserts the core starts blik's neighbours only through its playlist (uosc's prev /
  next, its own end of file). **Would break if:** the core `loadfile`s a neighbour's path by itself after
  the inserts: that start reads as a move, and blik's list can end one item off from what plays. Not seen;
  uosc walks the folder only on a one-entry playlist.
- **Assumed:** a move by uosc always starts its neighbour, so its start is heard. **Would break if:** the
  neighbour fails to open and the core never starts it: blik's list then stays put while the core sits on
  the failed entry (before, blik followed the position alone).
- **Assumed:** the core's `START_FILE` paths reach `starts` in the order the core started them (the event
  thread, as in journal 0396). **Would break if:** events were delivered out of order.

## How to verify
- `cargo test -p blik --bin blik -- stray position moved_dir`: the three tests pass; `just test` 799,
  `just test-minimal` 635, both clippy runs and `just fmt-check` clean; the unsafe inventory unchanged.
- On testpc, `PARTS=uosc sh scripts/fleet-installed-test.sh BLIK testpc video` (2026-12-19): the `late`
  check FAILs on 0.6.136's package (10 of 11) and on d9b035e's build ("core moved -1", blik on a-photo),
  and PASSes with `move_waits`, 11 of 11; `PARTS=uosc,riffle,keys,mpvkeys,slideshow_video,end` 78 of 78.
