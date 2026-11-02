# 0199 - the collage's on-screen pictures as a socket property (T-158)

- **Date:** 2026-11-02
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-211 (the name, both in 0.6.53), D-210, D-132 (the IPC subset it extends)
- **Done when:** T-158's, agreed 2026-11-02 with the plan: `blik-collage` is a JSON array of the
  playlist indexes the collage draws, in placement order, `[]` without a collage page;
  `get_property` answers it any time; `observe_property` sends one event per change and none
  without one; `playlist-pos` stays the cursor; a unit test for the name; collage-test.py checks
  each change over the socket.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
a media library organizer counts how long you look at each picture ("engaged time"). In blik's collage it only saw
the cursor picture (`playlist-pos`), so five of six pictures on screen counted nothing. The
owner ruled in a media library organizer (a media library organizer:D-217) that every picture on screen counts, by a share a media library organizer chooses;
a media library organizer only needs blik to say which pictures those are. blik now answers a new property,
`blik-collage`: the list positions of the pictures the collage draws, in the order it places
them, and an empty list when no collage page is up (the single viewer, compare, the grid, or a
collage cell opened full size).

The list is the cells that got a rectangle on the last frame drawn, not the cells blik intends
to show: a layout that fits fewer cells than the count leaves the rest off screen, and those must
not count.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Observed properties are compared, not pushed:** blik's socket already re-reads every
  observed property once a frame and sends an event only when the value differs from the last
  one it sent (`ipc_sync`). So the collage code needed no new "tell a media library organizer" calls: a page turn, a
  rolling cell or a `+` changes the list, and the next frame's comparison sends it.
- **`#[cfg(feature = "ipc")]`**: the helper exists only in builds with the socket; the minimal
  build would otherwise warn that nothing calls it (zero warnings is the rule).
- **Read-only:** a `set_property blik-collage` gets mpv's "property unavailable", as
  `playlist-count` does.

## Key files walked
- `crates/blik-core/src/ipc.rs` - `Prop::Collage`, its name and the read-only refusal.
- `crates/blik/src/collage.rs` - `collage_indexes`: cells zipped with last frame's rectangles.
- `crates/blik/src/ipc.rs` - `prop_value` answers it.
- `scripts/collage-test.py` - a second socket client observes it through the whole run.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** last frame's rectangles are what is on screen. **Would break if:** a draw skips
  a cell that has a rectangle (a picture not decoded yet still gets its 3:2 placeholder, so it
  counts while it loads). **DESIGN bet:** D-211.
- **Assumed:** a media library organizer reads `[]` as "fall back to the cursor". **Would break if:** a media library organizer treats an
  empty list as "count nothing" in the single viewer; its handoff says it falls back.
- **Risk:** a collage that changes every frame (a fade) would send an event per frame; the list
  holds indexes, not pixels, so a fade does not change it.

## The test run (2026-11-02)
`just collage-test`: 59 of 59, the 12 new `blik-collage` checks among them (`[]` before, `[0..5]`
open, `[0..6]` after `+`, `[6..11]` after a page turn, `[]` with a cell full size, no event in a
quiet second, a rolling step replacing one index in place, `[]` after Esc, no two equal events in
a row). `cargo test` 465 passed (minimal 409; the two real-trash tests skipped, T-162), clippy 0
on both builds. `just ipc-test` did not start: the kit's rig refused a box loaded by five long
ffmpeg encodes (load 15); it runs before the release.

## How to verify
- `cargo test -p blik-core ipc` - the name and the refusal.
- `just collage-test` - the property's checks (before, open, `+`, `-`, a page turn, back, full
  size, back, quiet for 1 s, a rolling step, Esc, no event without a change).
