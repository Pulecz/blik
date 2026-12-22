# 0513 - cells in the folder's shape

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-421 (the grid's cells)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A folder of 4:3 landscapes drew square cells, a quarter of each empty. The cells take the folder's shape now: 160 x 123 for
landscapes, 123 x 160 for portraits, and a folder with as many of each gets squares by itself. `[grid] cell` is the longer
side.

- **One layout, asked by everybody** (`grid_layout.rs` in blik-core, no window in it). Drawing, a click, the arrow and page
  keys,
  the zoom's fixed point and the thumbnails to load each had their own `row * cell` before. Now they ask "where is picture
  45",
  "which picture is at this point", "which one is a row down". Eleven tests walk 180 windows; the module already knows
  filled rows (T-513), which only the setting still lacks.
- **Where the shape comes from** (`grid_shape.rs`): the headers of the first 50 pictures, read on four threads, 64 KB a file
  (`sizes.rs`), a photo's turn by its EXIF included. The mean is geometric: 3:4 and 4:3 cancel out to a square, which a
  plain
  average of the two does not give. RAWs, videos and drawings tell no size in a header, so there the first
  thumbnails give it.
- **No flicker.** Until the shape is known the grid keeps the one of the folder before, and for the first 100 ms it paints
  no
  cells at all. When the shape comes later than that, the cursor's cell stays where it is on the screen.
- **Found on the way:** `blik --grid PICTURE` opened the grid at its top, however far down the picture was. It scrolls
  there now.
- The reading threads of shift+o's times became `Pass<T>` (`pass.rs`): "read one thing from each of many files", used by
  both.

`--verbose` has two new lines: `blik: grid shape S from the headers in N ms` and `blik: grid places from I: x,y,w,h ...`,
each
cell on screen in the window. The suites take a cell's place from there and calculate none themselves.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the first 50 pictures speak for the folder. **Would break if:** it starts with 50 screenshots before 2000
  photos;
  the photos are then fitted into tall cells, smaller than they could be, never cut.
- **Assumed:** a WebP that is turned by EXIF is rare: its EXIF stands at the file's end, past what is read, so it counts
  unturned.
- **Assumed:** 64 KB hold a photo's size. Where not, up to 1 MB is read.

## How to verify
`cargo test -p blik-core --lib -- grid_layout sizes`; `LOOK=cells python -I scripts/look-test.py` (10 checks on four
folders).
