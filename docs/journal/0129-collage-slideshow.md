# 0129 - the collage, its slideshow and the progress bar (T-065)

- **Date:** 2026-10-11
- **Commits:** this commit (code, tests, the acceptance script, docs)
- **Tier:** 2
- **Decisions:** D-133 (collage + slideshow), D-138 (the progress bar, a media library organizer's ask), D-141 (the keys)
- **Done when:** T-065 (agreed 2026-10-11, D-133; amended by D-138):
  - each layout has a test: every rectangle inside the screen, none overlapping, each keeping
    its picture's aspect;
  - the settings work;
  - six cells decode at cell size inside `[perf] cache_mb`, and a selftest checks the memory;
  - a headless screenshot proof of each layout and of the fade;
  - a media library organizer's cursor cell, with `playlist-pos` = the cursor;
  - the progress bar near 0 % and near half way, standing still while paused and resuming
    from there, absent with the slideshow off, at `inf` and with `never`;
  - a CPU sample of a slideshow with and without the bar.

> Plain English for an owner who does not read Rust fluently.

## What + why
**The collage.** Press `w` and the folder shows several pictures at once: six by default, `+` /
`-` change it. The marked pictures are used instead when you have marks.
- **Layouts:** `v` cycles four of them:
  - justified rows (each picture at its own shape, rows of equal height);
  - a grid of equal cells;
  - masonry columns;
  - one large picture with a strip of the next ones.
- **The cursor:** an accent frame round one picture. The arrows and h / j / k / l move it,
  and left / right turn the page at its edge.
- **Paging:** space and backspace turn whole pages.
- **Full size:** Enter shows the cursor's picture full size (`+` / `-` zoom it there), and
  Enter goes back.
- **What is refused:** Delete, the cull keys, crop and the write-back edits, with a line
  telling you to close the collage first. You decide about culling inside the collage once
  you have used it (T-072).

**The cursor for a media library organizer.** The cursor is blik's current picture, so a media library organizer's keys act on it, and
`playlist-pos` follows it with an event on every move, as a media library organizer asked.

**The slideshow** (`s`) works in both views:
- **Collage modes:** in the collage it turns whole pages, the cursor on each page's first
  picture; `r` switches to rolling, where one cell at a time gets the next picture, the
  oldest first.
- **Speed:** `[` and `]` make it 0.5 s slower or faster, as in mpv.
- **Shuffle:** shift+s shuffles, each picture once a round.
- **Pause:** `p` now pauses the slideshow together with an animation. It is the same state a
  controller's `pause` sets, so a media library organizer sees it.
- **Resume:** the slideshow continues where it stood instead of starting the picture's time
  again.
- **Fade:** `slideshow_transition = "fade"` cross-fades (500 ms by default); the default stays
  a cut.

**The progress bar** is a media library organizer's ask, D-138:
- a 2 px line along the bottom edge fills over each picture's or page's time and stands still
  while paused;
- by default it shows when blik is windowed, as in your mpv;
- `slideshow_progress`, `_px` and `_color` change it;
- while it shows, blik repaints at most 30 times a second.

**Image sets.** `blik SET.toml` opens an image set's `files` list in its order.

**Measured:**
- **Page time:** with six 24 MP JPEGs, a collage page was ready in 194 ms. JPEGs now decode
  at 1/8, 1/4 or 1/2 size straight from the compressed data when that still covers their
  cell, and the page is ready in 48 ms. Memory is 13 MB for the page against the 256 MB
  cache; `--selftest-collage` prints both.
- **The test:** `just collage-test` drives all of this in the kit's private headless sway:
  47 checks, all PASS on the first run.
- **The progress bar's cost:** a slideshow with the bar showing took 1.0 % of one core (the
  fade run without it 2.5 %, the fade repainting every frame while it runs).
- **The other tests:** `just ipc-test` 108, `just compare-test` 36, `just url-test` 32 still
  pass.

## Concepts explained
- **A layout is a function.** Each layout takes the screen's size, the pictures' shapes and
  the gap, and returns one rectangle per picture. Every layout tries every row or column count
  and keeps the one that covers the most of the screen. A new layout is one function plus the
  shared test, which checks every rectangle is inside, apart and at its picture's shape.
- **Decoding at cell size.** blik normally decodes a picture in full and then scales it to the
  screen. For a cell a sixth of the screen that wastes most of the work. libjpeg-turbo can
  skip it: a JPEG is stored in 8 x 8 blocks, and it can decode each block to 1, 2 or 4 pixels
  instead of 64. The collage asks for that; the single viewer keeps decoding in full, so
  zooming there stays sharp.
- **A timer that pauses.** The slideshow's clock is a small `Timer` in blik-core. Pausing it
  keeps the time already run; resuming moves its start so the run continues. The progress bar
  reads the same timer, so it cannot drift from the slideshow.

## Key files walked
- `crates/blik-core/src/collage.rs` NEW: the four layouts, `neighbour` (the cursor's up /
  down), `page_of`; 7 tests.
- `crates/blik-core/src/slideshow.rs` NEW: `Order` (in order / shuffle), `Timer`,
  `Progress`, `stepped`; 6 tests.
- `crates/blik-core/src/input.rs`: the collage and slideshow commands and `Mode::Collage`.
  `config.rs`: `[collage]` and the `[view] slideshow_*` keys. `default-config.toml` documents
  them, so your next start writes a `config.toml.new`.
- `crates/blik-core/src/jpeg_thumb.rs`: `scaled_cover`. `prefetch.rs`: `Limits::scaled_jpeg`.
- `crates/blik-core/src/scan.rs`: `image_set`.
- `crates/blik/src/collage.rs` NEW: the collage's commands, page, textures and cursor, plus the
  slideshow step, the fade and the bar. `main.rs`: the collage path in the drawing, the
  read-ahead of a page, the timer, `p`, the bracket keys, `--selftest-collage`.
- `scripts/collage-test.py` NEW and `justfile` `collage-test`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a cell's layout may use 3:2 until its picture is decoded. **Would break if:**
  the next page is not read ahead in time (a slow NAS); then the page jumps once as the
  shapes arrive. **DESIGN bet:** D-133.
- **Assumed:** the cull keys are better refused than guessed inside the collage. **Would
  break if:** you expect Delete to act on the cursor's picture; T-072 is the question.
- **Assumed:** `p` pausing for good (until pressed again, across pictures) is what you want,
  as in mpv. **Would break if:** you used `p` to stop a single GIF and expect the next one to
  play; it now waits for `p`. **DESIGN bet:** D-141.
- **Assumed:** a GIF in a cell shows its first frame. Only the cursor's picture animates once
  it is shown full size.

## The owner's package test (H-54, 2026-10-11)
The installed 0.6.30 passed the collage test headless (47 of 47). The collage, its keys, the
slideshow and the line on the owner's photo copy: "y everything is perfect!". a media library organizer's picture
slideshow showed the line and a media library organizer's keys still worked: "y". One bug, on a media library organizer's side: `n`
(play this picture's actors) opens mpv, not blik; it went to a media library organizer as a handoff. Tag
v0.6.30 on dd4e3ce.

## How to verify
`just collage-test` (47), `just ipc-test` (108), `just compare-test` (36), `just url-test` (32),
`just test`, `just test-minimal`, clippy on both feature sets, `just fmt-check`;
`blik --selftest-collage DIR 6`. The real check is yours: H-54.
