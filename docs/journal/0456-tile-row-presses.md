# 0456 - Where a press in a tiles window lands, said; the rowclick part

- **Date:** 2026-12-19
- **Commits:** 55f7943 (the press lines, rowclick), 10c57af + 72155b2 (T-447), this commit
  (T-471's cause, D-398)
- **Tier:** 2
- **Decisions:** D-396 (blik's own tile controls chosen; its default waits on T-471's fix),
  D-397 (T-447: the row stays under a resting pointer; amends D-360), D-398 (T-471: the bar
  holds while a tile's row shows; amends D-371)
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

    blik: tiles press MBTN_LEFT at 3236,233: row 2
    blik: tiles press MBTN_LEFT at 3236,233: row 2, not drawn there the frame before
    blik: tiles press MBTN_LEFT at 3236,233: tile 2 (no row; moved 2140 ms ago over tile 2)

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

## What the runs said, and T-447

The press lines and rowclick ran on 0.6.139's code plus them, on desktop and on testpc:
rowclick 30 of 30 on both, tile-ui 60 of 60 on desktop. B-98's misses did not come back, so
their cause stays unpinned (T-471's row lists what the runs ruled out); B-99 runs tile-ui on
testpc again on 0.6.140, whose log now names each miss's press line.

One lost click did reproduce, on both boxes: the pointer resting on a row button past the
row's 2 s, then a click. The press line said `tile 3 (no row; moved 2013 ms ago over tile
3)`: the row had hidden under the pointer and the click went to the tile under it. That is
T-447, a take of the owner's H-175, and it is fixed here (D-397): while the pointer rests on
the row or the tile's strip, their 2 s start again every frame, so they stay; and a move
under 3 points from where the last counted move ended is no move, so a hand resting on the
mouse neither wakes a hidden row nor keeps a shown one. rowclick now checks both: the rested
click is the button's, and a hidden row sleeps through a 2 px move and wakes at a 4 px one.
tilebuttons' hide check moves the pointer off the row first.

## T-471's cause: the bar's hide moved the row

0.6.140's first full route replay failed h168's pause click again (368 of 369), and this
time the press line said where it went: `tiles press MBTN_LEFT at 3253,229: tile 2 (the row
on tile 2; moved 20 ms ago over tile 2)`, with the row's pause button at y 233 to 261. The
press was 4 px above the button. Just before it the window said `tiles bar away`: the bar's
3 s hide (D-371) had fired, and since a hide reshapes every tile (D-376) the centred grid
moved 18 px down. The route had read the row's place before the hide (pause at y 215, centre
229) and pressed there after it. Nothing in blik was slow: the target moved between the aim
and the press, which a person meets the same way when the hide comes mid-aim.

The fix (D-398): the bar also holds while a tile's button row shows. A row shows while the
pointer works a tile (2 s after each move, and while it rests on the row, D-397), so the
reshape now comes only once the pointer has been still for 2 s plus the bar's 3 s. tilebar's
timing check measures from the row's hide accordingly. B-98's misses ran with the bar off,
so they are another cause, T-478, and B-99 reads it.

## B-99: the row's first layout (T-478)
bench_kit ran B-99 on testpc (0.6.140, blik's controls, 4 and 16 tiles, 30 clicks): one miss
in each window again, always the first click. This time the press lines said why. The window
printed tile 1's row twice before the press: first with words where icons belong ("pause" 50 px
wide, "sound" 52 px), then, one frame later, with icons, every button 29 px. tile-ui read the
first line and aimed at its pause; by the time the press arrived the row had moved and the
spot held back. blik draws a row with the faces it can draw now: the icon font is loaded on
first use and becomes live only on the next frame, so the very first row of a window is laid
out with words. The fix belongs to blik, not the harness: a person who clicks pause as soon as
the row appears gets back too. T-478 lays the row out once, at its icon widths.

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
- `crates/blik/src/video_tiles.rs` - `WAKE_MOVE`, `row_wakes`, `row_since` (T-447): the move
  rule and the hold, pure functions with their unit tests; `row_for` and the move arm call them.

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
