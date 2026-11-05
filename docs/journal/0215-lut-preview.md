# 0215 - LUT preview: shift+l walks the .cube files (T-093)

- **Date:** 2026-11-05
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-221 (the `data_get` import), D-160 (plugin D, a pixel plugin, never
  saved)
- **Done when:** the `data_get` import; a `.cube` parser; LUT files from
  `$XDG_CONFIG_HOME/blik/luts/`; `shift+l` cycles off -> each LUT -> off, the status line
  names it; identity and invert LUTs give the expected pixels in a unit test; never saved.

> Plain English for an owner who does not read Rust fluently.

## What + why
A LUT (look-up table) is a colour recipe: for every colour in, the colour out. Film looks,
camera log-to-normal conversions and grading presets ship as `.cube` files, the format
Resolve, Photoshop and most LUT packs write. Put them in `~/.config/blik/luts/`, and
shift+l shows the picture through the first one, the next press through the second, and
after the last one the picture is plain again. The status line names the LUT and says
"preview, not saved": the file on disk never changes. `[plugins] lut = false` turns the key
off.

## How it works
- **blik reads the file, the plugin applies it.** A plugin cannot open files (DESIGN 14.1),
  so blik parses the `.cube` text itself (`lut::parse`) and hands the plugin the table as
  numbers. Until now a plugin could only ask for single numbers by name (`params_get`); a
  33-point LUT is 35,937 colours. The owner ruled one new import (D-221): `data_get` copies
  a named block of bytes into the plugin's own memory. It is still the only way in: no
  files, network or clock.
- **Trilinear interpolation.** A LUT holds the answer only at grid points (17, 33 or 65 a
  side). A colour between them takes the eight grid points around it and mixes their
  answers by how near it is to each, the standard way every grading tool reads a 3D LUT.
- **On a copy of what the screen gets.** The plugin runs on a copy of the shown frame,
  shrunk to the GPU's largest texture first, every time the picture goes to the GPU (a new
  picture, the full decode replacing the quick fit copy, a frame of an animation).
- **Loud on a bad file.** A file that does not parse is named with its line in an amber
  status line (and on stderr) and skipped; the others still cycle. Anything the parser does
  not know (a 1D LUT, an unknown keyword) is refused rather than half read: a LUT that half
  loads shows wrong colours with no word why. The folder is read again once the cycle is
  back to off, so a LUT added while blik runs shows without a restart.

## Measured
On desktop, headless (bench_kit's rig, release build, a 33-point LUT, three 17.7 MP CC0
camera photos, one-off script, not a B-n): the LUT on the fit copy blik shows first (1888 x
1416, 2.7 MP) takes 78-93 ms per picture; after zooming in, on the full decode (4864 x 3648)
568 ms. Both run on the window thread, so the window stops for that long, once per picture
(and once more when the full decode replaces the fit copy). Not fixed here: the done-when
sets no time, and moving the LUT off the window thread is its own row if the owner wants it.
The plugin-test's 800 x 600 picture: 15-28 ms.

## Concepts explained
- **`.cube`.** Plain text: `LUT_3D_SIZE 33`, an optional input range (`DOMAIN_MIN` /
  `DOMAIN_MAX`, or Resolve's `LUT_3D_INPUT_RANGE`), then one `r g b` line per grid point,
  red changing fastest.
- **Why a copy, not the picture.** The decoded picture is shared with the read-ahead cache
  and the edits (rotate, crop) that write files; the preview touches none of them.

## Key files walked
- `crates/blik-core/src/lut.rs` (NEW) - `parse`, `load_dir`, `read_small` (non-blocking, a
  regular file of at most 32 MiB), `Lut::block`; tests on a hand-written file, every refusal
  with its line, a folder with a broken file and a non-LUT.
- `crates/blik-core/src/plugin.rs` - the `data_get` import, `pixel_with`, `lut`; the test
  `lut_identity_and_invert_give_the_expected_pixels` (identity at 2 and 17 points, invert,
  a curve between grid points, no block and a short block refused).
- `plugins/lut/` (NEW) - the plugin.
- `crates/blik/src/main.rs` - `lut_next`, `lut_preview`, the upload when the LUT changes.
- `crates/blik-core/src/input.rs`, `chrome.rs`, `config.rs`, `default-config.toml` - the
  `lut_next` command on shift+l, its View menu row, `[plugins] lut`.
- `scripts/plugin-test.py` - Q: three files (invert, broken, identity), shift+l three
  times, the screen's middle pixel inverted, then plain, then plain; R: `lut = false`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** LUTs are made for sRGB pictures in 0..1. **Would break if:** a LUT expects
  log footage (a camera's log-to-Rec.709 LUT on an ordinary JPEG): the colours look wrong,
  which is the LUT, not blik. **DESIGN bet:** D-160.
- **Assumed:** a stop of about 80 ms per picture (570 ms on a zoomed 17.7 MP decode) is
  acceptable for a preview. **Would break if:** someone riffles with a LUT on and feels each
  step, or an animation's large frames each pay it: then the LUT moves off the window thread
  (a row, the owner's call).
- **Assumed:** a tiled strip without the LUT is acceptable. **Would break if:** someone
  grades webtoon strips; the status line says it is not applied.

## How to verify
- `cargo test -p blik-core --features wasm -- lut` - the parser and the pixels.
- `just plugin-test` - checks Q and R.
- The owner's look was H-90 (0.6.55), below.

## The owner's test (H-90, 2026-11-05, blik 0.6.55)
Every answer yes: the tilt, phone, five colour boxes, screenshot and XMP lines in the `i`
overlay, the panel tidy; shift+l cycled mono, warm, off, each named; zoomed in the LUT
stayed on; the photo on disk unchanged (md5). On the press: "didn't meassure, not super
fast, but quick enough, case for bench anyway" (that bench is T-167); on the zoom: "I didn't
notice any stop". v0.6.55 tagged on 4dc1fb1 after `just installed-test` on the installed
package.
