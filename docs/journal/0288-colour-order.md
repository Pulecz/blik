# 0288 - shift+o orders by colour too

- **Date:** 2026-11-10
- **Commits:** (this) `SortBy`, the colour step of `sort_next`, the CO case in `scripts/plugin-test.py`;
  `sharpness::colour_order` and the pass's swatch came with T-200's commit (journal 0287)
- **Tier:** 2
- **Decisions:** D-280 (DESIGN 28)
- **Done when:** T-232's row: the pass keeps the colours plugin's largest swatch; `colour_order`
  unit-tested; the plate `order: by colour`; a headless case orders red, yellow, green, blue and grey
  pictures by hue; the pass's cost per picture before / after in this entry.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner ruled "In shift+o's cycle": shift+o now steps the list's own order -> sharpest first ->
by colour -> the list's own order. By colour puts the pictures in rainbow order of their main
colour (red, orange, yellow, green, blue, violet, magenta), then the grey ones from dark to light,
then the files that have no colour (a video, a book). A folder of a day's photos then groups
the sunsets, the greenery and the sea, and a run of near-black or snow pictures sits together at
the end.

## Concepts explained
- **The main colour.** shift+o's folder pass already decodes each picture once at about 512 px
  for its sharpness (D-252); the colours plugin (T-103, the swatches under `i`) now runs on that
  same copy, and the pass keeps its largest swatch. No second decode, no disk cache (D-253).
- **Hue and chroma.** A colour's hue is its angle on the colour wheel (red 0, green 120, blue 240
  degrees). A colour with almost no difference between its red, green and blue (little chroma) is
  a grey whatever its tiny tint, so it sorts by lightness instead of by an unstable hue.
- **Plugins off stay off.** With `[plugins] colours = false` the pass does not run the plugin, and
  shift+o skips the colour step; the status line says why when it goes back to the list's order.

## Key files walked
- `crates/blik/src/main.rs` - `SortBy`, `sort_next`'s three steps, `apply_sharp_order` by sharpness or
  by colour (both read the hidden pictures of a filter too, by id, once per ordering).
- `crates/blik-core/src/sharpness.rs` - `colour_order` and its test (with journal 0287's commit).
- `scripts/plugin-test.py` - `colour_cases` (CO).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the largest swatch is the picture's colour. **Would break if:** a picture of two
  strong colours (a red car on a blue wall) splits near half and half; it sorts by the larger only.
- **Assumed:** the extra plugins are cheap beside the decode. **Would break if:** the pass gets
  noticeably slower. Measured (B-72): they are not cheap, 35 ms a file on its worker (+43 %),
  the ten photos 163 -> 224 ms; the window never waits on them. `[plugins] colours = false` and
  `screenshot = false` give 0.6.82's pass back (and lose the colour order and the no-screenshots
  filter); running them only when a state asks for them would decode each file twice.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test -p blik-core --features wasm --lib -- colour_order
CASES=list python -I scripts/plugin-test.py
```
Results (2026-11-10): the unit test PASSes; CO 3 / 3 PASS (red, yellow, green, blue, grey after
the second shift+o; the folder's order after the third). The pass with and without the two
plugins (image_viewer_organizator:B-72, 0.6.83's package, three runs each): the ten CC0 camera
photos in 224 ms with them, 163 ms without, 163 ms on 0.6.82; 117 / 82 / 82 ms a file.
