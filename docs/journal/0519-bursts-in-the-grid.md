# 0519 - bursts in the grid

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-433 (what is read, what is none), D-424 (BURST-A)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Twelve pictures of one moment looked like twelve pictures. They are joined by a line now, and can be one cell.

- **The rule stands alone** (`burst.rs`, no file and no window in it): given what is known of each picture's time it
  tells the bursts of a part of the list, and which pictures must be read before the others are sure. So the grid
  reads what is on screen and goes on outward only while a burst goes on.
- **Measured before it was a default:** 10,000 times take 1.6 to 2.2 s from a cold disk, 1,000 take 0.9 to 2.2 s over
  sshfs. All of a list is read only when all of it is to be folded, and it folds at once at the end, not cell by cell.
- **The grid still speaks of pictures, never of cells.** `Layout` alone knows that a cell may stand for several: where
  a picture is, what is under the pointer, what is one row down. Without a folded burst nothing changes, not even in
  time.
- **Which picture a folded cell shows matters**, because every key acts on it: the cursor's own if it is in there,
  else the first. Trash the shown one and the next one of the burst takes its place, the number goes down by one.
- **Hidden pictures are never marked unseen.** A range or an inversion passes them by. ctrl+g is the one key for all
  of a burst, and the plate counts the marked.
- **Without EXIF it is a guess and looks like one**: dashed, "by file time". A list with nothing in it but one such
  run is an unpacked folder; a line over every picture of it would tell nothing.
- The time order (shift+o) and the bursts share the times read; what one has read the other does not read again.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** three pictures in three seconds by hand are welcome as a burst. **Would break if:** you take a line
  under most of a day's pictures; `burst_gap_s = 0` asks for the same second.
- **Assumed:** four threads are enough to read times over a network mount; eight were no faster there.
- **Accepted:** the first alt+g in a folder of 10,000 over sshfs waits about 9 s for the times, with a line that
  counts.
- **Accepted:** a burst that loses pictures until two are left is none any more, and its cell comes apart.

## How to verify
`LOOK=burst python -I scripts/look-test.py` (20 checks), `cargo test -p blik-core --lib -- burst grid_layout`.
