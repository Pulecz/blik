# 0514 - rows filled to the edge

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-421 (the grid's cells)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
`[grid] shape = "rows"` gives every picture its own shape and makes each row end at the window's edge. A row's height
follows from what is in it. Nothing is cut; only a panorama wider than 2.5 to 1 is fitted into its cell, since its
thumbnail is no longer than that.

- **Every picture's size is needed, not 50.** After the folder's shape is known, the sizes of all the others are read in
  the background, by their distance from the cursor: what is on screen comes first, above and below alike.
- **What is on screen never moves.** A size that comes late changes the rows outside the window at once. The rows you
  look at are kept as they are ("held") and get their real shapes once they are scrolled away.
- **The first picture is right from the start.** The grid waits up to 100 ms for the sizes on screen before it paints,
  and it jumps to the cursor before that, not after. Without this the sizes read first were those of the wrong rows.
- **The list counts its changes** (`Playlist::changes`), so rows are laid out again only when the list, the window, the
  cell or a size has changed, not in every frame.

## What the tests found
- Reading order got lost in a hash map (a table without order), so the pictures on screen came at random. Now a list.
- A thumbnail that arrived in the same frame told a size the layout did not know yet, and the grid painted the old
  layout. It paints only a layout that knows every size read so far.
- **Reading 10,000 sizes took 15.6 s** on the network mount, 5.4 s now. Each file was read 64 KB deep, though half have
  their size in the first 4 KB: it is read in steps now (4 KB, 64 KB, 1 MB). And each size woke the window; after the
  first 256 it wakes ten times a second at most (454 frames in the same run, 1352 before).

Drawing time on 10,000 pictures at 1920x1080, blik 0.6.148 against this build, one run each: a step of the cell size
2.9 to 4.5 ms before, 2.4 to 4.8 with `folder`, 2.8 to 5.4 with `rows`. The proper before / after is T-512's, at the release.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a JPEG's EXIF stands before its size, so what tells the size tells the turn. **Would break if:** a program
  writes the EXIF after it; the picture then gets an unturned cell and is fitted into it.
- **Assumed:** 100 ms are enough for the sizes on screen. On a slower mount the grid paints with the folder's shape for
  the missing ones, and those rows stay so until scrolled away.
- **Accepted:** the scroll bar's length changes while a large folder is read, since the rows below do.

## How to verify
`cargo test -p blik-core --lib -- grid_layout playlist sizes`; `LOOK=rows,cells python -I scripts/look-test.py` (16 checks: each
row ends at the scroll bar, each picture's frame is visible on all four sides, Up goes to the nearest cell above).
