# 0376 - a range of marks and the marks inverted (T-329)

- **Date:** 2026-11-24
- **Commits:** this entry's commit
- **Tier:** 2
- **Decisions:** D-341 (R1: alt+shift+m, ctrl+shift+m, shift+click in the grid; a filter's
  hidden pictures keep their marks)
- **Done when:** the two keys ruled; blik-core unit tests (a range forwards and backwards,
  with a filter on, an invert); the plate shows the new count; both key sets; a chrome-test
  case.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Marking twenty pictures in a row used to take twenty presses of m. Two keys shorten it:
- **alt+shift+m** marks every picture from the last one marked to the shown one, both
  ends included, in either direction. Shift+click on a grid cell does the same with that
  cell as the end, as file managers do.
- **ctrl+shift+m** flips every mark of the shown list. "Keep these three" becomes "mark
  these three, invert, trash". With a filter on (ctrl+f), the hidden pictures keep their
  marks, as ruled: an invert that changed pictures you cannot see would be a surprise.

The plate says the new count, and how many the range added or that it inverted ("12
marked (9 added by the range)").

### Where a range starts
The list remembers the picture marked last. When that one is no longer marked or no longer
in the list (unmarked, moved, hidden by a filter), the range starts at the marked picture
nearest the cursor, so the key never needs a mark you cannot see. With nothing marked it
says so ("mark a picture first"). After a range, its end is the next range's start, so
alt+shift+m can extend a selection in steps.

### No undo
Marks are one bit in memory (D-256), not file work, so neither key enters u's history; m
and shift+m never did either.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A set and a remembered id.** The marks are a `HashSet` of picture ids: order-free, so
  "the last marked" needs its own `Option<ItemId>` beside it. `None` is Rust's way to say
  "no such picture" without a magic number.

## Key files walked
- `crates/blik-core/src/playlist.rs` - `mark_anchor`, `mark_range`, `invert_marks`, three
  tests.
- `crates/blik/src/grid.rs` - shift+click as its own click kind; a `--verbose` line with
  the first cell's corner and the column count, so a suite's pointer finds a cell.
- `scripts/chrome-test.py` - the marks case: each set of marks is moved to a target and read
  back on disk.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** "the last marked" is the picture m (or a range) marked last; alt+m and
  alt+d's marks count too, ending at the last picture they marked in list order. **Would
  break if:** an owner expects a range after alt+m to start at the shown picture. **DESIGN
  bet:** D-341.
- **Assumed:** shift+click in the grid is free. **Would break if:** egui or the tree takes
  shift+click for its own selection later. **DESIGN bet:** D-341.

## How to verify
- `cargo test -p blik-core --lib playlist` and the key test
  `the_range_and_invert_marks_in_both_modes_and_both_key_sets`.
- `just bench-build`, then `python -I scripts/chrome-test.py`: 57/57 PASS, among them the
  five marks checks (a range both ways, the invert, shift+click, each moved to a target).
