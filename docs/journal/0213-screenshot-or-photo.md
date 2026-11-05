# 0213 - screenshot or photo (T-102)

- **Date:** 2026-11-05
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-163 (plugin M: text-like edges and missing camera EXIF, no machine
  learning), D-220 (the row closes on the overlay line; the filter is T-164's)
- **Done when:** unit tests on generated screenshots (text on flat colour) and the CC0
  photos, every one classed right; the overlay line; `[plugins] screenshot`.

> Plain English for an owner who does not read Rust fluently.

## What + why
Camera folders collect screenshots: a map, a ticket, a chat. The `i` overlay now says "looks
like a screenshot: 84 % flat, no camera EXIF" on such a picture and nothing on a photo.
Hiding screenshots from a camera folder's list is T-164's, with the other plugin filters
(D-220). `[plugins] screenshot = false` turns the line off.

## How it decides
Two numbers from the plugin, on blik's 512 px copy:
- **flat**: the share of pixels exactly equal to their right and lower neighbours. A screen
  is mostly flat fills; a camera's sensor noise leaves almost no two neighbours equal.
- **edges**: the share of neighbouring pixel pairs whose brightness jumps by more than 48 of
  255: the sharp strokes of text and borders.

blik multiplies them and calls the picture a screenshot at 0.006 or more, unless the file
carries a camera's EXIF (a Make, Model, exposure time or focal length): then it is a photo
whatever its pixels say. A screenshot tool writes at most a Software line.

## What the data said (the first rule failed)
Measured on drawn screens (PIL's font, three colour schemes), the same saved as JPEG 90 /
75, and the ten CC0 camera photos, at 512 px as blik copies them:
- flat alone: drawn screens 0.84, JPEG'd 0.53 to 0.67, photos at most 0.07. The first rule
  was "flat 0.3 or more". It failed on the test copies: the CC0 photos saved small as JPEG
  85 (the committed fixtures) reach 0.11, and the night photo 0.39, because JPEG merges its
  blacks into exactly equal pixels.
- a ratio of "text-like" edges (a jump next to an unchanged pair, a glyph's stroke on a flat
  fill) was the second idea: drawn screens 0.41 to 0.43, but JPEG's ringing pulls the JPEG'd
  screens to 0.06 to 0.22 and the photos sit at 0.05 to 0.09. Dropped.
- edges alone: screens of text about 0.08 to 0.16, but a textured photo 0.23 (CC0 08).
- flat AND edges: the night photo has edges 0.0001. A rule "flat 0.3 and edges 0.01" held
  until the unit test's generated screen (denser text) went through JPEG 75: flat 0.21,
  edges 0.16. JPEG trades a screen's flat for edges.
- the product flat x edges holds both: photos at most 0.0026 (CC0 01), generated screens
  0.12 drawn and 0.014 to 0.034 after JPEG 75, PIL's screens 0.05 and up. The bar 0.006 sits
  about 2.3 times from each side.

## The fixtures
`crates/blik-core/testdata/cc0-camera-01.jpg` .. `-10.jpg`: the ten CC0 photos (Wikimedia
Commons, one photographer's Panasonic DMC-FZ1000 frames; `bench/images/SOURCES.toml` names
each source and author) at 384 px, shrunk by nearest pixel as blik's own copy is, saved as
JPEG 85 without EXIF, 332 KB together. The unit test judges them by their pixels alone, so
the EXIF guard does not help them pass.

## Key files walked
- `plugins/screenshot/src/lib.rs` - `stats` - the two shares.
- `crates/blik-core/src/plugin.rs` - `Screen` (`SCORE`, `is_screenshot`, `line`),
  `Runtime::screenshot`; the test with generated screens (three colour schemes, drawn and
  through JPEG 75), the ten fixtures, a blank frame.
- `crates/blik-core/src/stats.rs` - `camera_exif`.
- `crates/blik/src/main.rs` - the compute block (it reads the EXIF for the camera check) and
  the line after the tilt line.
- `scripts/plugin-test.py` - L: a PIL-drawn text screen as PNG gives the line; M: the same
  as a JPEG with a camera's EXIF gives none; N: `screenshot = false` runs nothing.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** ten photos of one camera stand for photos. **Would break if:** a photo with
  big clipped highlights or a flat studio background, stripped of its EXIF (blik's own
  `strip` does that), reaches the bar: it reads "looks like a screenshot". **DESIGN bet:**
  D-163.
- **Assumed:** screenshots have text. **Would break if:** a screenshot of a mostly empty
  desktop or a game: few sharp edges, read as a photo (the safe side for a cull).
- **Known:** a drawing, a cartoon or a chart (flat fills and outlines, no camera EXIF) reads
  as a screenshot. The hint says "looks like"; T-164's filter should name what it hides.
- **Assumed:** the EXIF read here (a second one per picture, after the shake / phone
  block's) costs nothing worth sharing a cache for: it reads the file's first bytes, which
  the first read left in the page cache.

## How to verify
- `cargo test -p blik-core --features wasm screenshot` - the generated screens, the ten
  fixtures, a blank frame, the wording.
- `just plugin-test` - checks L, M and N.
- The owner's look is in H-90 (0.6.55).
