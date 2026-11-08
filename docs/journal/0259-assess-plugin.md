# 0259 - The assess plugin: sharpness, exposure and noise in the `i` overlay

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-251 (T-091 split: the overlay line here, the sort and mark-below in
  T-164, BRISQUE in T-199), D-252 (the 512 px area copy, aspect kept), D-161 (Luminary's
  grant)
- **Done when:** T-091's line as D-251 rewrote it: the copied functions give Luminary's own
  numbers on the same generated frames; sharp above blurred, blown and crushed at 0.9 or
  more; `[plugins] assess` parses and turns it off; `just plugin-test` sees the line
  headless; blik's number on the CC0 camera set measured against the full picture's 512 px
  copy

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
`i` now shows one more line for a picture: "sharp 436, mean 117, blown 0.0 %, crushed 0.0 %,
noise 3 / 3 / 3". These are Luminary's four assessment measures, copied under the owner's
grant (D-161) into a new WASM plugin, `plugins/assess`. It runs once per picture, the first
time the overlay shows it: 31 ms for the first picture (the module is compiled then), 12-15
ms after that, on 17.7 MP photos (headless rig, release). The numbers are raw: Luminary has
not calibrated its "blurry" threshold yet (its O-4), so blik says nothing like "blurry".
Sorting the folder by sharpness and marking everything below a sharpness go to T-164, the
BRISQUE quality score to T-199 (D-251).

Two things in Luminary's own code changed what was copied:
- **It squeezes the picture.** `assess_image` resizes to `300.min(w) x 300.min(h)`, so a 3:2
  photo becomes a 300 x 300 square, squashed 1.5x across, before sharpness and noise are
  measured. blik measures the measure plugins' usual copy instead: at most 512 px on the
  long side, area-averaged, the shape kept (D-252).
- **Its BRISQUE score is not BRISQUE's.** The trained model expects fitted distribution
  parameters; Luminary feeds it a mean, a sigma, a skew and a kurtosis. Nothing of it was
  copied (T-199).

Both go to Luminary in blik's handoff, with a proposal that both tools measure the same
copy, so that one calibration serves both.

## Concepts explained
- **Variance of the Laplacian (sharpness):** the Laplacian is each pixel times -4 plus its
  four neighbours. It is near 0 where the picture is smooth and large at an edge. A sharp
  picture has many strong edges, so the spread (variance) of those values is large; blur
  flattens the edges and the variance falls. The headless check: a checkerboard reads 10601,
  the same board blurred by 3 pixels reads 126.
- **MAD noise:** the median of how far each channel's Laplacian lies from its own median.
  The median ignores the few big values at real edges, so what is left is mostly the grain.
- **Why the copy must be averaged:** taking every n-th pixel (the plain `shrink` the
  histogram uses) leaves out what lies between and turns fine detail into false edges, which
  the Laplacian counts. An area average keeps each edge's real contrast. A unit test checks
  that the plugin measures the averaged copy and that the nearest-pixel copy reads
  differently.
- **Bit-for-bit with Luminary:** a port has to copy more than the formula (the Rust KB
  lesson "Compat: read the peer's source"). Luminary turns colour to grey with the `image`
  crate's `to_luma8`. In image 0.25.10 that is not the integer formula in `color.rs`: it
  goes through f32 with coefficients that moxcms derives from the BT.709 primaries
  (0.21264784, 0.7151792, 0.07217304), then rounds. The integer formula was the first guess
  and gave a different grey for 8387072 of the 16777216 colours. The float path, as written
  in the plugin, gives the same grey for all 16777216, tested in a scratch crate against
  `to_luma8` itself. With that, the plugin's seven numbers equal Luminary's own on seven
  generated frames, exactly as f32
  (`assess_gives_luminarys_own_numbers_on_the_same_pixels`). The reference came from
  Luminary's functions copied verbatim into a scratch crate (assess.rs lines 27-134 at
  8491de3), built for x86_64 without FMA as Luminary's lock builds them.

## Key files walked
- `plugins/assess/src/lib.rs` - the measure contract; `laplacian_variance`, `channel_noise`,
  `mad`, `exposure_stats` (Luminary's, with the header D-161 asks for) and `luma`.
- `crates/blik-core/src/plugin.rs` - `Assess` and its `line()`, `Runtime::assess` (the area
  copy), the two tests.
- `crates/blik-core/src/config.rs`, `default-config.toml` - `[plugins] assess`.
- `crates/blik/src/main.rs` - measured once per picture while `i` shows it, the overlay line
  under the tilt hint; `--verbose` prints the line as shown.
- `scripts/plugin-test.py` - cases U, V, W.

## Measured: blik's copy against the full picture (the shared-input question)
blik measures a copy of the picture it has on screen. That is the fit copy, 1888 x 1416 for
these 4864 x 3648 photos on the rig, which libjpeg-turbo decoded scaled. A tool that starts
from the full decode makes its 512 px copy from every pixel instead. On the ten CC0 camera
photos (`bench/images/public-camera`):
- **blik's way:** headless rig, `i`, then Right.
- **The full way:** a scratch example; blik-core's full `decode_bytes`, then the same
  `Runtime::assess`.

The sharpness ratio (blik / full) was 0.985 to 1.024, median 0.989, at most 2.4 % apart. The
sharpness itself spans 33 to 4021 across the set, and the order of the ten is the same both
ways. The brightness differs by at most 0.21 (of 255). The noise differs by 1 in one channel
on three photos (the noise numbers are whole numbers). So one shared input holds within
about 2.5 %, far inside the 120x spread that a sharpness threshold has to cut.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a threshold Luminary calibrates on its own input carries over once both tools
  take the same 512 px copy. **Would break if:** Luminary keeps the 300 x 300 squeeze; then
  blik needs its own calibration. **DESIGN bet:** D-252.
- **Assumed:** wasm32 and x86_64 give the same f32 / f64 results for these sums (no FMA,
  IEEE add and multiply). This held on all seven frames. **Would break if:** Luminary is
  built for aarch64, where image 0.25.10 uses a fused multiply-add for the grey; then some
  greys differ by 1.
- **Assumed:** the measure runs on the copy shown when `i` first shows the picture. A
  picture whose first paint comes from the scaled JPEG decode (D-162) and whose fit copy
  follows is measured once, on whichever was ready. UNVERIFIED which one that was on the
  rig. The 2.4 % above includes it either way.
- **Assumed:** 12-31 ms on the window thread (the first call compiles the module) is
  acceptable, as the tilt plugin's 90 ms was (DESIGN 14.1).

## How to verify
- `cargo test -p blik-core --features wasm --lib assess`: the two tests.
- `just plugin-test`: 84 checks. U, V, W are the assess cases (sharp 10601 against blurred
  126; `assess = false` runs none).
- By eye: `blik ~/tmp/blik_test/PHOTOS` (any folder), then `i`. The line sits under the tilt
  hint.

## Luminary's answer (its handoff of 2026-11-08, applied in journal 0259's follow-up commit)
- **The shared input is taken** (luminer:D-019): Luminary's `assess_image` now decodes with
  the EXIF orientation applied, shrinks to at most 512 px with the plain mean rounded down,
  greys with `to_luma8` and runs the same three functions: `blik-assess-v1`. Its own `shrink_area`
  is written fresh for RGB (the same result for opaque pictures). No file has been read by both
  tools yet; O-4's numbers (luminer T-012, the owner's labelled G80 / G85 sets) are the check.
  One thing still differs on purpose: blik measures its fit copy, Luminary the full decode, at
  most 2.4 % apart on the CC0 set (above).
- **BRISQUE dropped** (luminer:D-018) until a real port, luminer T-014, which pairs with T-199.
- **The four reader defects fixed** (luminer:D-015), **the grant recorded** (luminer:D-014).
- **Sidecars:** blik writes none until Luminary's T-007 (D-256); Luminary writes no label.
- **Sony:** more camera lines the phone rule misses, UNVERIFIED as EXIF strings: T-205.

## Rust KB feedback
- The "Compat: read the peer's source" lesson's float-order point applied, and one more trap
  belongs beside it: a library's conversion helper can change implementation between minor
  versions. image 0.25's `to_luma8` left the integer formula still in `color.rs` for a float
  CICP path in `metadata/cicp.rs`. Reading the first function found is not enough. Follow
  the call from the method actually used (`DynamicImage::to_luma8` ->
  `cast_in_color_space`), and check every input exhaustively when the domain is small (2^24
  colours took seconds).
