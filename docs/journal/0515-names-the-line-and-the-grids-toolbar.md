# 0515 - names, the line below the grid, the grid's own toolbar

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-422 (names, the line, the toolbar's own set)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The grid said no name, laid its counters over the pictures, and its toolbar turned and zoomed the picture hidden behind it.

- **Names.** shift+n writes them under the pictures, `[grid] names = true` starts with them. A cell gets 18 px higher, the
  picture in it stays as large. `[grid] name_format` says what stands there, and only what it names is read: `{name}`
  alone opens no file; `{size} {dims} {date} {time}` are read on four threads for the pictures on screen; `{rating}` and
  `{label}` come from the one read of the XMP files that the stars use. What is not known leaves no gap. A token that does
  not exist is said at the start, with the list of the right ones.
- **`{name}` is the whole file name**, with its ending, as the approved drawing shows. In the rename pattern the same word is
  the name without it. A RAW and its JPEG would else have the same words under them. The manual says which is which.
- **The line.** "3 of 48  P1260003.jpg  2 marked, 38.6 MiB", at the right the filter, the order and the cells' size. A message
  ("moved 2 ...") stands in it instead of the name. The marked files' sizes are read once each, off the window's thread.
- **The toolbar** has its own set while the grid is open: back to the picture, tree, smaller, larger, names, order,
  filter, invert the marks, Move to with the nine folders, undo, trash, slideshow, information, help. The order's and the
  filter's buttons say what they are at. Zoom, fit and turn are refused in the grid from everywhere (menu, `:` palette, a
  key bound to them), with a line that says why.

## Found on the way
- PageDown in the grid counted the window's whole height as visible, the bars included, so with menus and toolbar it could
  jump over a row. The bars' height is taken off now.
- With `shape = "rows"` (0514) a picture turned in the grid kept the cell of its old shape. It gets the new one at once now.
- chrome-test's "a step of the cell size is drawn in 2.6 ms" failed three times today. It is no slowdown: old and new
  blik in turns take 0.067 and 0.068 ms a picture, but cells in the folder's shape put 117 on that screen instead of 78
  (T-512). The budget is the same as before, per picture now.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nobody turns or zooms the hidden picture from the grid on purpose. **Would break if:** a controller sends
  `rotate_cw` to a blik that shows its grid; it gets the refusal line instead of a turned picture later.
- **Assumed:** a name's facts stay true while the list is open, unless blik changes the file (a turn, a crop: read again).
  **Would break if:** another program edits it; F5 or opening the folder again reads it.
- **Accepted:** in the minimal mode the first mark brings the line, so the grid gets 24 px lower then. No cell moves.

## How to verify
`cargo test -p blik-core --lib -- cell_name grid_layout chrome palette`; `LOOK=names,rows python -I scripts/look-test.py`.
