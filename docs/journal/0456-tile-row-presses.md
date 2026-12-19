# 0456 - Where a press in a tiles window lands, said; the rowclick part

- **Date:** 2026-12-19
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-396 (blik's own tile controls chosen; its default waits on T-471's fix)
- **Done when:** (this entry's step) every primary press and release in a tiles window prints
  under `--verbose` what it landed on; a part `rowclick` clicks 30 row buttons and names each
  miss's press line; tile-ui's CSV names each missed click and its log prints the window's
  lines around it. (T-471's own done-when, the cause named and fixed, follows.)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
B-98 on testpc lost exactly one of blik's row clicks in every window (1 of 3, 1 of 10, 1 of
10); the h168 route replay lost one pause click in 369 checks. In both, a click aimed at a
row button changed nothing and said nothing, so nobody could tell where it went: to the tile
under the row, to a row that had just hidden, or to a row drawn one frame too late. Before
changing anything, blik now says it. Each press and release in a tiles window prints one
line under `--verbose`:

    blik: tiles press left at 3236,233: row 2
    blik: tiles press left at 3236,233: row 2, not drawn there the frame before
    blik: tiles press left at 3236,233: tile 2 (no row; moved 2140 ms ago over tile 2)

`row N` means the press fell on tile N's row; "not drawn there the frame before" flags the
case where egui cannot give the press to the row's button, since it hit-tests a press against
the widgets of the frame before, so a row new in this frame takes no press. `tile N (...)`
names a press that missed every row, with the row's state and how long ago the pointer last
moved (the row shows for 2 s after a move). `timeline N`, `bar`, `list` and `no tile` cover
the rest. The existing `blik: tile buttons hidden` line is unchanged: tests match it exactly.

A video-test part `rowclick` then clicks 30 row buttons, pause and next in turn, over a core
video tile, a video view tile and a picture view tile (h168's view tiles and B-98's core tile
in one window), the pointer resting 0.65 s or 1.6 s on each button before it moves on. Each
click must print its `blik: tile N button NAME` line; a miss prints the window's press line
and the row lines around it. Last, one click after the row hid under a resting pointer
(T-447's case) is reported, not checked. tile-ui.py names each missed click in its CSV note
and prints the same lines in its log, so the next bench_kit run carries the cause with it.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **egui's press hit test:** egui runs one pass per frame and decides which widget a press
  belongs to from the widget rects the frame before registered. A button that appears in the
  same frame as the press cannot be pressed in that frame; its click needs the press and the
  release on it.
- **`press_target`:** a plain function from the rects and the press point to the words, so
  a unit test pins every wording without a window.

## Key files walked
- `crates/blik/src/video_tiles.rs` - `PressRects`, `press_target`, and the line at the top
  of `tiles_content`'s event loop (before the clip-screen and the row's own filters, so a
  press they take is still said).
- `scripts/video-test.py` - `rowclick_part`.
- `bench/tile-ui.py` - `Run.clicks` and `Run.said_around`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the event loop sees every press of the frame, the row's included. **Would
  break if:** a row click returns from `tiles_content` before the loop; that frame's line is
  the button's own `blik: tile N button NAME`, which is enough. **DESIGN bet:** D-396.
- **Assumed:** a frame-old row rect is what egui hit-tests. **Would break if:** egui moves
  to the same-frame hit test; the "not drawn there the frame before" note would then name a
  harmless case.

## How to verify
`cargo test -p blik a_press_names_what_it_landed_on`; `VIDEO=1 PARTS=rowclick SUITES=video sh
scripts/installed-test.sh target/release/blik` prints 30 row clicks and the T-447 note.
