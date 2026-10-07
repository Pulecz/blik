# 0081 - `blik sheet`: contact sheets with names (T-037)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-097; D-065 (the batch list), D-068 (it had approved ab_glyph + a bundled
  font - not needed after all)
- **Done when:** golden-image test on generated thumbnails; here as pixel probes, see below.

> Plain English for an owner who does not read Rust fluently.

## What + why
`blik sheet -o DIR Holiday/` writes `DIR/Holiday-sheet.jpg`: the folder's photos as a grid of
small upright pictures, with each file name under its picture.
- **Layout:** 6 across, 8 rows, 256 pixel cells by default. More photos make
  `Holiday-sheet-01.jpg`, `-02.jpg`, and so on.
- **Options:** `--cols`, `--rows`, `--size`, `--no-labels`; `-r` gives every subfolder its own
  sheets.
- **Long names** are cut with "...". A photo that does not decode leaves an empty cell, but
  its name is still written, so you see what is missing.

**Writing text without a new library.** The font, glyph reader and rasterizer were all
already compiled in:
- the GUI ships the Ubuntu Light font (egui's default font);
- egui reads fonts with a library called skrifa;
- the SVG renderer fills shapes with tiny-skia.

`blik sheet` uses those three: skrifa turns each letter into an outline, tiny-skia fills it
smoothly. No new code was downloaded, and the binary did not grow by a font. D-068 had
planned ab_glyph plus a font file of our own; this replaces that.

## Concepts explained
- **Glyph outline.** A letter in a font is stored as curves, not pixels. Drawing it means
  tracing those curves at the wanted size and filling the inside with anti-aliased edges, which
  is what makes small text readable.
- **Baseline.** The line letters sit on. Letters are drawn from it upward; the font says how
  far each letter moves the pen to the right ("advance").

## Key files walked
- `crates/blik-core/src/sheet.rs`:
  - `Layout` (sizes, paging), `render` (one page), `write_all` (pages, names, never replace);
  - `draw_text`, `fit_label`, `text_width` (the labels).
- `crates/blik/src/cli.rs` - `run_sheet`, `SHEET_USAGE`.
- `crates/blik/tests/cli_sheet.rs` - 5 photos at 2 x 1 per page give 3 sheets; the usage
  errors.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** Ubuntu Light covers the owner's file names. **Would break if:** a name uses a
  script the font lacks (CJK, emoji) - those letters become gaps. Camera names are ASCII.
- **Assumed:** decoding every photo in full is fast enough for a sheet (6 at a time, like
  dupes). **Would break if:** a folder of 50 MP photos feels slow - then a scaled-down JPEG
  decode is the fix.
- **Assumed:** epaint_default_fonts keeps shipping Ubuntu Light. **Would break if:** an egui
  update drops it - the build fails at once (a missing constant), not silently. **DESIGN bet:**
  D-097.

## How to verify
- `make test`:
  - `sheet::tests`: layout and page names; the label cut and ink; a page with a red and a
    blue thumbnail in their cells, an empty cell for a broken file, a name under cell 1;
    paging and never-replace;
  - `tests/cli_sheet.rs`.
- Rendered here by hand on 8 generated photos and looked at: a 4 x 2 grid, the long name cut
  with "...".
- Owner: `h26.sh` shows a sheet of the test photos in blik.

## Owner test (H-26, 2026-10-07)
`h26.sh` wrote one sheet of the 10 test photos (CHECK ok) and the owner looked at it in blik:
grid and names seen. Their verdict on the look: "looks like a screenshot of windows explorer,
which means it's bad". The light 242 grey is out; T-047 adds themes (light 230 grey as the new
default, dark, print, custom RGB). Tagged v0.6.18.
