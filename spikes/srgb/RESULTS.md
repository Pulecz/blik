# S13 - srgb: RESULTS

**Verdict: PASS (decisive, in floating point).** moxcms 0.8.1 with `prefer_fixed_point: false`
converts every 8-bit colour of five profiles to sRGB within 1 of lcms2. It does 16.7 MP in
43 ms on one thread, and refuses an HDR PQ profile with an error.

## Environment
- The dev box: 32 threads, Arch, rustc via Arch `rust`, 2026-10-07.
- Libraries: moxcms 0.8.1, image 0.25.10 (both already in blik's Cargo.lock); ImageMagick
  7.1.2-32 Q16-HDRI with lcms2 2.19.1.
- Synthetic data only (RUN.md).

## Measurements
The accuracy pictures hold all 16,777,216 8-bit colours.

| profile | fixed point (default): max / mean / samples > 1 | floating point: max / mean / > 1 | budget | verdict |
|---|---|---|---|---|
| a98 (Adobe RGB, v2) | 1 / 0.042 / 0 % | 1 / 0.036 / 0 % | 1 | ok |
| p3 (Display P3) | 2 / 0.033 / 0.0003 % | 1 / 0.023 / 0 % | 1 | ok in float |
| large-v2 (ProPhoto-like, D50) | 2 / 0.025 / 0.0007 % | 1 / 0.015 / 0 % | 1 | ok in float |
| clay-v4 (ICC v4) | 1 / 0.021 / 0 % | 1 / 0.015 / 0 % | 1 | ok |
| gray (gamma 2.2) | 1 / 0.082 / 0 % | 1 / 0.082 / 0 % | 1 | ok |
| a98, 16-bit, 6000 x 4000 | max 29 / 65535 (0.11 of an 8-bit step), mean 1.1 | the same | 1 step | ok |
| pq (BT.2100 HDR) | refused: `UnsupportedProfileConnection` | refused | an error | ok |

| speed | fixed point | floating point | budget |
|---|---|---|---|
| 16.7 MP 8-bit, 1 thread | 18 ms | 43 ms | 500 ms for 24 MP |
| 16.7 MP 8-bit, 32 threads | 4 ms | 5 ms | |
| 24 MP 16-bit, 1 thread | 119 ms | 114 ms | 500 ms |

The decode and encode around the conversion cost far more than the conversion itself.

## Decision
- moxcms wins: it is already compiled into blik and needs no C library. lcms2 would add the
  lcms2 / lcms2-sys crates (the -sys crate is not even in the local cargo cache) for no gain.
- Options: floating point and relative colorimetric. The fixed-point default is 2.4x faster,
  but it misses the criterion on two wide gamuts by 1 step on under 0.001 % of samples. At
  43 ms per 16.7 MP, speed is not the constraint.
- T-041 is built on this with fresh code (D-105).

## Gotchas found
- **moxcms `encode()` breaks ICC alignment.** It wrote a Display P3 profile of 598 bytes, which
  is not a multiple of 4 as ICC requires. libpng then dropped it ("iCCP: profile '_': 256h:
  invalid length", where 0x256 = 598), and ImageMagick silently passed the pixels through
  unconverted. The first run's "max 118" for p3 was that: the reference was wrong, not moxcms
  (`transicc` gave 214.9 / 92.6 / -70.5 for (200, 100, 0), and moxcms gave 215 / 93 / 0). The
  spike pads such profiles. blik must never write a moxcms-encoded profile unpadded; T-041
  writes no profile at all (sRGB is the untagged default).
- **ImageMagick does not fail** when it cannot read the embedded profile: it warns and copies.
  Do not use it as a reference without checking its warnings.
- **CMYK was not run:** PNG cannot hold CMYK. In blik a CMYK JPEG is turned into RGB by the
  decoder before any profile is seen. Applying a CMYK profile to those RGB pixels would be
  wrong, so T-041 converts only when the profile's colour space matches the decoded pixels
  (RGB or grey), and refuses anything else with the reason.
- **The spike's first 16-bit run** wrote big-endian samples where image's encoder expects
  native order (a max-65026 "difference"). Spike bug, fixed; recorded so the app code uses
  native order too.

## Follow-ups folded elsewhere
- DESIGN: D-105 records the verdict and T-041's shape.
- T-041 is unblocked.
