# 0572 - the bar on a comic

- **Date:** 2026-12-27
- **Commits:** the commit of T-603, on the branch `next`
- **Tier:** 2
- **Tasks:** T-603
- **Decisions:** D-502 (DESIGN 56.5)
- **Done when:** T-603's line; the owner looks at it with 0.8.0's package

## What + why
A picture's strip (D-412) was left out where the page scrolls and where two pages stand side by side, so a reader of a
comic had no place in the book and no seconds. It is there now. On a page that is read down the band fills with the
reading; a double page shows both numbers and counts as read to its end. The seconds count down while the slideshow runs.

With the pointer away two thin lines stay: white the time to the next step, amber the place in the book.

## Concepts explained
- **One number for two drawings:** the band and the amber line both take `read_share`, so they cannot say two things.
- **A press that asks once:** the strip compared the place under the pointer with the shown one. On a double page the second
  number leads to a page that is shown already, and a held press asked for it in every frame. It remembers what it asked.

## Key files walked
- `crates/blik/src/app/strip_view.rs` - `read_share`, `slide_left`.
- `crates/blik/src/picture_strip.rs` - the words, the seconds, the press.
- `crates/blik/src/collage.rs` - `draw_book_line`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a wheel turned on the strip is over before the pointer is on the page. **Would break if:** the hand moves
  within a fifth of a second: egui spreads a turn over some frames, and the page takes the rest, which starts its time
  anew. A test that was that fast saw it. **DESIGN bet:** none.

## How to verify
`LOOK=bookbar python -I scripts/look-test.py`
