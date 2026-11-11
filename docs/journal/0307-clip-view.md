# 0307 - Clip screens: one zoom and pan for every tile, and the flash

- **Date:** 2026-11-11
- **Commits:** 86a5df4 (the view, the flash, the part), 0f4ce67 .. 534581d (the part's detail lines,
  the fleet's grabs at a FAIL), b5c9664 (the part's edge check), 581e81a (the wheel's own ctrl),
  348b725 (a video build without ipc warned); (this) the results
- **Tier:** 2
- **Decisions:** D-265 (clip compare for ffmpegger), D-136 (the still compare's blink `b`), D-226
- **Done when:** see TASKS T-218: on a clip screen, holding `b` shows the reference's picture in the
  focused tile's place, its own on release, and `b` no longer reaches mpv's `cycle deband`; mpv's
  zoom keys (Alt++, Alt+-, Ctrl+WHEEL at the cursor, Alt+BS reset) zoom every tile to the same pixel
  scale about the same source pixel, and a drag pans every tile alike; a check reads the same
  places of every tile at 2x and 4x; `PARTS=clipzoom` checks it headless.

> Plain English for an owner who does not read Rust fluently.

## What + why
ffmpegger's third ask (DESIGN 27): to judge an encode, the owner looks closely at one spot and
flips between the encode and the source. Until now each tile zoomed on its own (mpv's keys went to
the focused tile only), so the tiles showed different parts of the picture. Now a zoom or a pan on a
clip screen moves every tile alike, and holding `b` swaps the focused tile's picture for the
reference's in place, the way `b` blinks in blik's still-picture compare.

## Concepts explained
- **mpv's zoom units.** `video-zoom` is a power of two (1 = 2x, 2 = 4x); `video-pan-x` / `-y` move
  the picture by a share of its zoomed size. blik keeps one zoom and one pan for the screen and
  gives every tile the same numbers, so the same source pixel sits at the same place in each.
- **Zooming about the pointer.** Ctrl+wheel keeps the picture's point under the pointer where it is,
  as mpv's own positioning script does: the pan is worked out again for the new zoom
  (`pan_about` in blik-core).
- **Tiles of different sizes.** With equal tiles the same numbers give the same pixel scale. A
  smaller tile would show the picture smaller, so while zoomed it zooms a little further, by how
  much smaller its fitted picture is than the reference's.
- **Why the keys stop at blik.** mpv's own Ctrl+wheel and Ctrl+drag run its positioning script,
  which would zoom or pan only the tile under the pointer and break the comparison.
- **How the part checks a zoom.** The part's clips are large flat colour areas with a barcode band.
  Comparing colours at points passed a picture drawn at the wrong zoom: a flat area matches at any
  nearby zoom (testpc: a grab with 8 of the 10 wheel notches drawn passed as 2x, and the drag check
  then compared against that stale picture). The part now finds the sharp edges along five rows and
  five columns of each zoomed tile and requires each to sit within 3 pixels of where the unzoomed
  picture puts it. The same grab checked against a zoom 0.2 off must fail (2-3 of 10 edges match),
  so the check can tell the zooms apart.
- **A wheel event can be two notches.** When the wheel turns fast, one window frame can carry two
  notches as one event; blik zooms by the event's size, never a fixed step per event.

## Key files walked
- `crates/blik/src/video_tiles/clip_view.rs` (NEW) - `ClipView`, `clip_view_frame` (each core gets
  the view once per change; the flash ends when its key is up), `clip_pointer`, `clip_view_key`,
  `clip_flash_source`.
- `crates/blik-core/src/clip_screens.rs` - `ViewOp`, `view_op_for_key`, `fit_size`, `pan_about`,
  `pan_by`.
- `crates/blik/src/video_tiles.rs` - the draw (the flashed texture and plate), the hooks.
- `scripts/video-test.py` - `clipzoom_part`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a screen's clips share one shape (ffmpegger's encodes of one source). **Would break
  if:** a screen mixes shapes; the zoom then lines up the centres and the reference's scale, not the
  pictures' edges.
- **Assumed:** nobody wants mpv's deband toggle on a clip screen. **Would break if:** the owner wants
  it; another key would carry it.
- **Risk:** the part drives the pointer's button down and up through bench_kit's private calls (its
  pointer has only a click); a kit change can break that line.

## Results (2026-11-11)
`PARTS=clipzoom` on testpc through the fleet wrapper (the band clips: the source three times and a
CRF 35 encode on one screen, paused):
- 0.6.86's package binary: 0 of 5 checks (no screen-wide zoom, `b` reached mpv).
- The final build (348b725): 5/5 in three runs in a row, 5-6 s a run. Alt++ ten and twenty times
  puts every tile at 2x and 4x about its centre, 8-10 edges a tile each within 3 pixels of where
  the unzoomed picture puts them, the source's three tiles alike within 0.04 levels; the same grab
  against a zoom 0.2 off matches 2-3 of 10. Alt+BS gives the unzoomed picture back. Ten Ctrl+wheel
  notches over a point of tile 2 zoom every tile 2x about that point. A Ctrl+drag of (-120, -60)
  moves every tile's picture by it. Holding `b` on the encode's tile shows the reference's picture
  there (0.04 levels from it), its own on release (29 levels), and mpv's `deband` stays off.

The first runs found one bug of blik's and two of the part's:
- **The last wheel notch went to mpv** (581e81a). blik read Ctrl from the window frame's state; a
  notch and the key's release can arrive in one frame, and that state then says released. Ten notches
  gave 0.90, not 1.00, and the last notch changed the tile's volume. Each wheel event and button press
  now carries its own Ctrl, which blik reads.
- **The part's check matched flat colours** (b5c9664), see "How the part checks a zoom" above: one
  testpc run in four passed.
- The fleet wrapper now brings back a part's two grabs at a FAIL (the part's own synthetic clips),
  which is how the stale picture was seen (534581d).
- A video build without the socket warned about an unused kind of view (since T-208, 0.6.74; no
  package affected), fixed in 348b725.

## How to verify
```
PARTS=clipzoom just video-test
```
