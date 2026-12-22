# 0472 - the grid: even margins, a gradient while a cell waits, a hover (T-442, T-444, T-454)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-407 (the states); D-169 (speed first), D-324 (the cell's steps)
- **Done when:** a grid at three window widths has equal margins, a waiting cell shows the
  gradient, the cell under the pointer its state (pixels, with 0.6.145's suite part).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The grid laid whole cells from the left and left the rest of the width, up to a cell less a pixel,
empty at the right. That rest now goes into the gaps between the columns, with the same 8 px at
both sides. With two to four large columns the gap would be wide enough to read as a missing
column, so a gap stops at a quarter of a cell and what is left stays at the sides.

A cell whose picture is still being read was a flat grey square, which looks like a grey picture.
It is a soft gradient now, still, with no fade when the picture lands. The cell under the pointer
lifts a little off the grid and gets a thin line; the cursor's blue ring and the mark's yellow one
stay the strong ones.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Pitch:** the distance from one column's left edge to the next: the cell plus its gap. It is
  rarely a whole number, so each column's edge is rounded by itself: gaps differ by one pixel at
  most, and no thumbnail sits between two pixels, where it would blur.
- **A mesh:** four corners with a colour each and two triangles; the graphics card mixes the colours
  in between. It costs what the flat square cost.
- **Who owns a gap:** a click in a gap goes to the nearer cell, so no click between two pictures is
  lost, as before, when there were no gaps.

## Key files walked
- `crates/blik/src/grid.rs` (`Columns`, `waiting_cell`, `draw`); `style.rs` (`thumb_waiting`); the
  `grid layout` line ends in `, pitch P`, read by `chrome-test.py`, `plugin-test.py` and
  `route-replay.py`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the scroll bar (10 px wide under the pointer) fits the 8 px margin and the 6 px
  around a thumbnail. **Would break if:** egui's bar grew past 14.
- **Assumed:** the pointer resting on the grid while keys move the cursor may keep its cell lit.
- `geometry` still counts the columns as before, so the row and page keys move as they did.

## How to verify
`cargo test -p blik column_tests`; the grid part of the chrome suite.
