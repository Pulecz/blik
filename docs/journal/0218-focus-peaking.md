# 0218 - Focus peaking and clipping on shift+f (T-092)

- **Date:** 2026-11-05
- **Commits:** (this commit)
- **Tier:** 2 (a new pixel plugin, a key, a config key)
- **Decisions:** D-160 B (focus peaking + clipping, the pixel contract), D-167 (WASM plugins)
- **Done when:** a headless pixel probe sees the peaking colour on a sharp edge and none on a
  blurred copy; the key; the owner's test (H-92).

> Plain English for an owner who does not read Rust fluently.

## What + why
FastRawViewer and cameras show which parts of a photo are in focus by painting the sharp edges
in a colour, and show blown highlights and crushed shadows in red and blue. The owner picked
this as plugin B (D-160). shift+f now does it over the shown picture; the file never changes.
Green is a sharp edge, red a highlight with a channel at 253 or more, blue a shadow with every
channel at 2 or less. Clipping wins over an edge (an edge inside a blown sky tells nothing).

## How the plugin tells a sharp edge from a soft one
The first idea, the strength of the slope across an edge (Sobel), marks a soft edge of high
contrast as readily as a sharp edge of low contrast: blurring a step by a Gaussian of 2 pixels
keeps 1/5 of its slope. The plugin uses the curvature instead, the 3 x 3 Laplacian (four times
the pixel minus its four neighbours), on the luma: the same blur keeps only about 1/18 of it
(a short script in the session: 255 -> 14.1). A sharp step of 40 grey levels is marked, a step
of 255 levels blurred by 2 pixels is not. The numbers are the plugin's parameters (`threshold`
40, `blown` 253, `crushed` 2); blik passes none, so there is no config key yet.

## Measured
- The unit test `peaking_marks_a_sharp_edge_and_not_a_blurred_one`: a 60 -> 190 step marks
  both columns at the step in every inner row; a 3 x 3 blown and a crushed patch come out red
  and blue; the same step blurred by a Gaussian of 3 pixels comes out unchanged.
- plugin-test S (headless, an 800 x 600 picture shown at 2.37x): before the key no peaking
  colours on screen; after shift+f 7920 green, 20164 red and 20164 blue pixels; Right to the
  blurred copy: 0 green; shift+f and Left: 0 of each. The plugin took 19 ms the first time
  (the module compiles) and 3 ms after. T: `[plugins] peaking = false`, nothing marked.

## Concepts explained
- **The pixel contract.** blik copies the frame into the plugin's sandboxed memory, the
  plugin changes it in place, blik reads it back and uploads it as the texture (DESIGN 14.1).
  The plugin never sees the file.
- **Luma first.** The plugin computes the grey value of every pixel before it paints any
  mark, so a green mark never counts as an edge for the pixel next to it.

## Key files walked
- `plugins/peaking/` (NEW) - the plugin; `crates/blik-core/build.rs` and `plugin.rs`
  (`BUILT_IN`, `Runtime::peaking`, the test).
- `crates/blik-core/src/input.rs`, `chrome.rs`, `config.rs`, `default-config.toml` -
  `peaking_toggle` on shift+f, its View menu row "Focus peaking (preview)", `[plugins]
  peaking`.
- `crates/blik/src/main.rs` - `peaking_toggle`, `peaking_preview` (after the LUT's), the
  upload when it changes.
- `scripts/plugin-test.py` - S and T.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a threshold of 40 on an 8-bit luma suits photos at fit size. **Would break
  if:** a noisy high-ISO photo shown 1:1 lights up green all over (noise has curvature too),
  or a soft but in-focus portrait shows almost none; the parameter is there for a config key
  if the owner's look says so. **DESIGN bet:** D-160.
- **Assumed:** marks on the fit copy say enough about focus. **Would break if:** the fit copy
  is so small that a slightly soft photo still looks sharp; zooming in re-runs the plugin on
  the full decode.
- **Assumed:** the window thread can pay it (3 ms at 800 x 600, so about 20-40 ms on a
  screen-size fit copy, UNVERIFIED; about 10x that on a zoomed 17.7 MP decode, UNVERIFIED).
  **Would break if:** riffling with peaking on feels each step; then it moves off the window
  thread, a row for the owner, like the LUT's.

## How to verify
- `cargo test -p blik-core --features wasm -- peaking`.
- `just plugin-test` (74 checks; S and T are T-092's).
- The owner's look was H-92 (0.6.56), below.

## The owner's test (H-92, 2026-11-05, blik 0.6.56)
Every answer yes: on the drawn pictures shift+f drew the green line on the sharp edge, the
pink square red and the black square blue, with the status line; the blurred copy showed no
green at all; the second shift+f turned the marks off. On a CC0 camera photo the green
followed what is in focus, and the photo on disk did not change (the script's check). Zoomed
in with peaking on: "almost no stop, was fast". v0.6.56 tagged on bd0b5cc; `just
installed-test` on the package printed the release build's pass (once per version, D-188).
