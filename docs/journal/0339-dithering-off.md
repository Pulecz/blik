# 0339 - eframe's dithering off (T-245, D-318)

- **Date:** 2026-11-14
- **Commits:** (this) the switch, clipsync's tighter bounds and chrome-test's 100 % check
- **Tier:** 2
- **Decisions:** D-318 (new)
- **Done when:** T-245's row after the ruling: two tiles of one source read byte-identical on
  screen, and a picture's pixels at 100 % equal its decode

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
eframe paints every textured rectangle through egui's own shader. That shader can "dither": just
before a pixel is written as 8 bits, it adds a tiny noise that depends on where the pixel is on
the screen. That hides bands in soft gradients. blik never set it, so it was on (eframe's
default).

The shader source showed the noise is less than half a level (scaled by 0.95). A pixel whose
value is already an exact 8-bit level, like a photo at 100 % on whole pixels, rounds back to the
same value. So a picture at 100 % was never changed. Only in-between values move: a scaled
picture, where the GPU blends neighbouring pixels, and a video tile's frame. Those values were
rounded by their place on screen, so two tiles of one clip came out 1 level apart in places.

You ruled it off everywhere (D-318). In-between values now round to the nearest level, the same
at every place on screen. The cost is the UI's soft gradients (popup shadows), which may band a
little on an 8-bit screen.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **One switch for the window:** eframe hands the setting to its painter once, at start
  (`NativeOptions.dithering`). A picture cannot go without it while the UI keeps it; that would
  need a painter of our own.
- **The 100 % check:** chrome-test draws a 256 x 64 picture that holds every red level, shows it
  at scale actual, and finds it in a screen grab by its first row. Every byte of all 64 rows must
  match. That also proves the picture sits on whole pixels: at a half-pixel position the GPU would
  blend each pair of neighbours and the row would match nowhere.

## Key files walked
- `crates/blik/src/main.rs` - `NativeOptions`: `dithering: false`.
- `scripts/video-test.py` - `clipsync_part`: the HDR pair byte-identical (`== 0`), the SDR pair
  within S29b's hardware bound (`<= 1`).
- `scripts/chrome-test.py` - `levels_picture`, `find_exact` and the D-318 check.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the two HDR tiles sit at the same sub-pixel phase. **Would break if:** clipsync's
  `== 0` FAILs with the dither off: then the tiles' placement differs, and the GPU's blend differs
  with it. **DESIGN bet:** D-318.
- **Assumed:** nobody misses the dither in blik's UI. **Would break if:** a popup's shadow or a
  plate's edge shows bands. That is visible by eye only on a dark gradient. **DESIGN bet:** D-318.

## The runs (2026-11-14, this PC)
- clipsync: the HDR pair 0 bytes apart (it was up to 1, 3586 bytes, with the dither); the SDR pair
  1 level apart in 6 sampled bytes (S29b's hardware bound).
- chrome-test 35 / 35: the 256 x 64 picture at 100 % byte for byte on screen, so it sits on whole
  pixels.

## How to verify
- `PARTS=clipsync just video-test`: the HDR pair byte-identical, the SDR pair within 1.
- `just chrome-test`: "a 256 x 64 picture of every level at 100 % shows byte for byte on screen
  (D-318)".
