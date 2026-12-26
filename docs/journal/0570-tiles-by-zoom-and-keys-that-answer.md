# 0570 - four wishes on a branch: the first half

- **Date:** 2026-12-26
- **Commits:** the commits of T-600, T-601, T-602 and the arithmetic of T-604, on the branch `next`
- **Tier:** 2
- **Tasks:** T-600, T-601, T-602, T-604
- **Decisions:** D-496 to D-500 (DESIGN 56)
- **Done when:** the four rows' lines; what is new to look at waits for the owner's yes to its drawing (D-401)

## What + why
The media library organizer sent four wishes of the owner's. They are built on a local branch, `next`, because 0.7.0
waits on `main` for its stamp and the public copy is made from `main` (D-496).

**A layout without a cut** (T-604, the arithmetic only). The letter asked for a layout that always fills the window and
cuts up to 10 % off a tile for it. The owner did not want any cut, and wanted to zoom: from 12 open tiles to 8, 6, 4, 3
and 2 and back.

Without a cut the question is which way to pack shapes that are given. `mosaic.rs` cuts the window in two again and again,
and each way to do that is a tree. A tree has one shape however large it is drawn, so whether it fits the window is known
at once. Each tile has a wish for a share of the window, falling with its number, and the best tree is the one with the
largest sum of wish times the logarithm of the area. The logarithm matters: no tile can vanish, since the logarithm of
nothing is infinitely bad.

The first try had a rule in place of the wish: no tile larger than one before it. With mixed shapes it squeezed the last
tiles to a line and left two thirds of the window black with three upright and wide ones. The wish does it without a rule.

What it covers of the owner's window, 3440 x 1440, against `best`:

| Tiles shown | mixed shapes, mosaic | best | all 16:9, mosaic | best |
|---|---|---|---|---|
| 12 | 98 % | 70 % | 97 % | 96 % |
| 8 | 97 % | 50 % | 98 % | 68 % |
| 6 | 95 % | 67 % | 96 % | 91 % |
| 4 | 79 % | 55 % | 96 % | 72 % |
| 3 | 90 % | 80 % | 92 % | 92 % |
| 2 | 96 % | 45 % | 69 % | 69 % |

It takes 9 ms for 12 tiles and 17 ms for 99, once each time a shape changes.

**A double click fills any tile** (T-600). The letter said it is there for every tile. It was there for one kind, blik's
own video tiles, and even those toggled the window's fullscreen on the way back: 2 of the new part's 8 checks passed on
0.7.0, 8 of 8 now. The controller starts view tiles, a whole blik in a cell, and that one took the clicks: on a picture
two steps on, on a video mpv's own double click.

The window now looks at the presses before any tile does. The first click acts at once, so it has already gone to the
next picture; the second one is withheld from everybody, goes back to the picture that was clicked and fills with it.

Reading that code showed a fault beside it. A long picture's place is kept as an offset from its middle, in points. When
the tile or the window changes size, the same offset is another place, so a page read at its top jumped towards its
middle. It keeps the row at the top edge now.

**Every key answers** (T-601). The first count was wrong in both directions: reading the code, few keys looked silent; the
first run over all 226 commands in the viewer named 18. Some had nothing to say because nobody had thought of the case (a
filter that is on already, a frame step on a still picture), some did nothing at all (a frame step from the menu or the
palette on a video never reached mpv; it does now). Now blik compares what is on screen before and after each command,
so the fallback word needs no help from the command: "the last one already", "scale: the width", "in the grid only". A new
suite, `scripts/answer-test.py`, sends every command twice in nine places and allows no silent one: 30 s on testpc. It
starts several windows at a time, so it runs alone after the other suites: beside them their rigs found the box busy.

**The slideshow reads** (T-602). A tall strip was read down already, a step each `slideshow_secs`. A step has its own time
now (`slideshow_scroll_secs`, 2.5 s), `slideshow_scroll = "smooth"` moves evenly, and the last screen keeps the page's
time. For comics the missing part was another one: a scale chosen on a page was gone on the next page, so nobody could read
a book at the width. It holds for the book now (D-501), and such a page starts at its top.

## Concepts explained
- **Dynamic programming:** the best tree for tiles 1 to 6 is made of a best tree for 1 to k and one for the rest. So the
  best trees of all short runs are made first and kept, and nothing is worked out twice. That is only right because the
  worth of a tree is a sum over its parts.
- **Why a logarithm turns a product into that sum:** a tile's share of the window is its share of its block, times the
  block's share of the next one, and so on. The logarithm of a product is the sum of the logarithms.

- **Why egui's own double click is not enough:** egui knows it when the button comes up the second time. mpv acts when it
  goes down. Whoever wants to keep the second press from mpv has to recognise it at the press.

- **Why compare the drawn size and not the scale's name:** on a picture that fits exactly, "fit" and "the width" are two
  names for one size. The key changed a field, and the reader saw nothing. So the note holds what is drawn.

## Key files walked
- `crates/blik-core/src/mosaic.rs` - `mosaic`, `Runs::made_of` - the trees; `Runs::place` - where the tiles lie.
- `crates/blik-core/src/tiles.rs` - `zoomed` - the next number of tiles.
- `crates/blik/src/video_tiles/pointer.rs` - `Pairs` - two presses that belong together; `tiles_mouse.rs` `double_click`.
- `crates/blik-core/src/input/answer.rs` - `Command::answer` - the table; `crates/blik/src/app/answers.rs` - `answer_begin`,
  `answer_end`, `unchanged` - the note, the comparison, the word.
- `crates/blik/src/app/strip_view.rs` - `strip_place`, `strip_to` - where a long picture stands, as a share of its height.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** two tiles that change seats at most four places apart find a good enough order. **Would break if:** a list
  has all its upright tiles at one end; then some black stays. **DESIGN bet:** D-497.

- **Assumed:** 0.35 s from press to press is always a pair for mpv too (it counts 0.3 s by its own clock). **Would break
  if:** a user's mpv.conf raises `input-doubleclick-time`; then the slow second press toggles fullscreen again.

- **Assumed:** the note in `on_screen` holds everything a `Shown` command can change. **Would break if:** a new thing on
  screen is left out of it; then its key says "nothing changed" words although it did. The suite cannot see that.

- **Assumed:** 75 % of the window in 2.5 s is slow enough to read in even motion. **Would break if:** the owner's comics
  have more text; the setting and `[` answer it. **DESIGN bet:** D-500.

## How to verify
`cargo test -p blik-core --lib -- mosaic zoom_goes`; `PARTS=tiledouble python -I scripts/video-test.py`; `just
answer-test`; `ONLY=slideshow just strip-test`
