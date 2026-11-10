# 0290 - i on a picture steps short -> full -> off

- **Date:** 2026-11-10
- **Commits:** (this) `crates/blik/src/info_view.rs`, the new `InfoField`s and `[info] full_fields`,
  `stats::info_line`, the sidecar's `rating_line` / `label_line`, the grid's panel, the IV case in
  `scripts/plugin-test.py`
- **Tier:** 2
- **Decisions:** D-282 (DESIGN 29)
- **Done when:** T-106's row: `[info] full_fields` (strict, DESIGN 29's default) with camera, lens,
  exposure, aperture, iso, focal, taken, rating, label and plugins; EXIF read off the window thread;
  the plugin lines at full only; the grid draws the panel; video and tiles unchanged; unit tests of the
  field names and the EXIF lines; a headless case of the three levels; 0.6.82 FAILs it.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner asked on 2026-10-14 to tune the info views "in more detailed way what info to be
displayed, what order and so on", and ruled "i cycles short / full" on 2026-11-10. On a picture
the first `i` now shows the short panel (`[info] fields`, as before), the second the full one
(`[info] full_fields`), the third hides it. The full panel adds the camera, lens, exposure time,
f-number, ISO, focal length (with its 35 mm equivalent) and capture date from the file's EXIF,
the rating and label from its XMP sidecar, then the plugins' lines, histogram and swatches. The
grid gets the same panel for its selected picture. A video and the tiles keep `i` on / off.

## Concepts explained
- **One list of names, two lists.** Both config lists take the same field names, so the owner
  can move `camera` into the short panel, or `plugins` back into it, and pick each list's order.
  An unknown name warns at start (strict config).
- **The plugins at the second press.** The plugins (histogram, swatches, tilt, sharpness and so on)
  each run a small program over the picture; at the short panel none runs now, so a riffle with
  the short panel on costs nothing extra. That is the ruled trade: one more press to see them.
- **EXIF off the window thread.** Reading a file's EXIF means opening and parsing it; on a network
  disk that can take long, so a thread reads it once per picture and the lines appear when it is
  done (`blik: info exif ...` under `--verbose`). The same reader `blik stats` uses (`stats::facts`)
  gives the values, now with the exposure time and the 35 mm focal length.
- **The grid has no picture decoded.** The grid draws thumbnails, so the panel there takes the
  size from the file's header and leaves out what needs the full picture (zoom, rotation, frame,
  the plugins). `i` was not bound in the grid before; it is now.

## Key files walked
- `crates/blik/src/info_view.rs` - the three levels, the sidecar and EXIF reads, the field lines,
  the plugins' lines at the `plugins` field, the grid's lines.
- `crates/blik/src/main.rs` - the viewer's panel walks the level's list; the plugins are asked only
  when `plugins` shows; `blik: picture info: ...` under `--verbose`.
- `crates/blik/src/grid.rs` - the panel at the grid's top left, `blik: grid info: ...`.
- `crates/blik-core/src/config.rs` - the new `InfoField`s, `default_full_info_fields`,
  `[info] full_fields`; a test.
- `crates/blik-core/src/stats.rs` - `info_line` (the EXIF text), `Facts.exposure` / `focal35`; a test.
- `crates/blik-core/src/xmp.rs` - `rating_line` / `label_line` (the overlay's old XMP line uses them).
- `crates/blik-core/src/input.rs`, `default-config.toml` - `i` in the grid; `full_fields` documented.
- `scripts/plugin-test.py` (the plugin cases press `i` twice now), `scripts/video-test.py` (a picture's
  first `i` says `info short`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the owner wants the plugins out of the first press. **Would break if:** the histogram
  is wanted at once; then `plugins` goes into `[info] fields`, no code change.
- **Assumed:** a picture's EXIF does not change while it is shown. **Would break if:** an edit
  writes new EXIF; the panel keeps the first read until the picture changes.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- \
    cargo test -p blik-core --features wasm --lib -- info_line rating_and_label full_info_fields
CASES=list python -I scripts/plugin-test.py
BLIK=/usr/bin/blik CASES=list python -I scripts/plugin-test.py    # 0.6.82: FAILs
```
Results (2026-11-10): the unit tests PASS. IV 7 / 7 PASS: the first `i` showed `cam.jpg | 1/1 |
640 x 480 px | JPG | 5.5 KiB | Fit 295% of actual size` and no plugin ran; the second added the
path, mtime, `Panasonic DMC-FZ1000`, `1/250 s`, `f/2.8`, `ISO 200`, `35 mm`, `taken 2026-10-07
14:32:05`, `rated 4 of 5`, `label Blue` and ran the plugins; the third hid it; in the grid `i`
showed `cam.jpg | 1/1 | 640 x 480 px | JPG | 5.5 KiB`. With it CASES=list is 34 / 34.
