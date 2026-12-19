# 0459 - a tile's row waits for the icon font, so it is laid out once (T-478)

- **Date:** 2026-12-19
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new; T-478 (B-98, B-99)
- **Done when:** in a `chrome-icons` build a tile's first row prints one `blik: tile N buttons`
  line, every button at the icon width (video-test's firstrow part), and a rerun of B-99 on
  the fixed package shows 0 misses in every window.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
B-99 showed every window's first row click going to the wrong button: the row was drawn
twice, first with words where its icons belong, then a frame later with icons, and the
buttons moved between the two. blik loads its icon font on first use; egui makes a font it is
given drawable only from the next pass. So the pass that first showed a row (in a window
whose tiles bar is off, nothing showed an icon earlier) laid it out with words. Now that pass
shows no row: it has just asked for the next pass, and the next pass lays the row out with
its icons, once. The row appears one frame (about 16 ms) later than before, and only the
first time in a window.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`cfg!(feature = "chrome-icons")`:** a build without the icon font (`just bench-build`
  leaves it out) only ever draws words, so it never waits; the check costs nothing there.
- **A pass, not a frame:** egui runs its UI code in passes; a font added in one pass is bound
  when the next one starts. blik's `load_icons` already answered "not yet" for the adding pass;
  the row simply listens to that answer now.

## Key files walked
- `crates/blik/src/video_tiles/buttons.rs` (`tile_row`), `crates/blik/src/chrome.rs`
  (`load_icons`, `face`), `scripts/video-test.py` (`firstrow_part`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the pass after `load_icons` added the font has it bound (0.6.140's second row
  line, a pass later, had icons). **Would break if:** egui bound fonts later; the row would
  still lay out with words once, and firstrow on the package catches it.
- **Left as is:** the tiles bar also lays out with words on its first pass, but it shows as
  the window opens, before any click can reach it, and deferring it would reshape the tiles
  twice (D-371).

## How to verify
`BLIK=/usr/bin/blik PARTS=firstrow python -I scripts/video-test.py` fails on 0.6.140 (two
row lines, pause 50 px then 29 px) and passes on the fixed package (one line, uniform widths).
On a `just bench-build` binary it checks only "laid out once".

## GUI KB feedback
- An icon font loaded on first use made the first draw of a button row use word faces and
  the next pass icons; a click aimed at the first layout hit the neighbour. A row whose faces
  depend on a font that binds next pass should skip that pass rather than lay out twice.
