# 0295 - the brisque plugin: OpenCV's BRISQUE score in `i`

- **Date:** 2026-11-11
- **Commits:** (this) plugins/brisque (the plugin, its model asset and NOTICE),
  scripts/brisque-weights.py, scripts/brisque-check.py, the host's `Runtime::brisque`,
  `plugin_jobs::Kind::Brisque`, `[plugins] brisque`, `i`'s line, plugin-test's BQ / BR
- **Tier:** 2
- **Decisions:** D-287 (the ruling), D-251 (why Luminary's score was not BRISQUE's)
- **Done when:** the `brisque` plugin's line in `i`; blik's score within 1 point of OpenCV's
  `cv2.quality.QualityBRISQUE` on 5 or more CC0 files given the same pixels; Luminary told
  (luminer T-014).

> Plain English for an owner who does not read Rust fluently.

## What + why
BRISQUE is a "no-reference" quality score: it rates a photo for blur, noise and compression
blocks without a clean original to compare against, 0 best to 100 worst. Its maths measures how
far the picture's local contrast statistics are from those of natural, undistorted photos, and a
small model trained on the LIVE database of rated photos turns those measures into the score.
D-251 found that the score Luminary computed fed the model with other measures than the ones it
was trained on; D-287 ruled that blik ports OpenCV's own version and checks it against OpenCV.

The plugin's score now matches OpenCV's on the ten CC0 camera photos to within 0.0234 points (the
done-when allowed 1), and on four generated frames to within 0.001. `i`'s full view gains a line
"BRISQUE 11.3 (0 best, 100 worst)", measured on the same 512 px copy as the assess line, off with
`[plugins] brisque = false`.

## Concepts explained
- **The model as data.** OpenCV ships the trained model as two text files (774 "support vectors"
  of 36 numbers each, their weights, and each measure's range). `scripts/brisque-weights.py`
  reads them through python-opencv, checks their SHA-256, and writes the same numbers as a
  118 KB binary, `plugins/brisque/src/brisque-live.bin`, which the plugin embeds; `--check`
  confirms the committed file still matches the sources. Their licence (Apache-2.0) and the LIVE
  authors' acknowledgement sit in `plugins/brisque/NOTICE`.
- **Matching another program's rounding.** The first port matched on photos within 0.45 points
  but missed a checkerboard frame by 1.16: in perfectly flat areas the local contrast is zero, and
  whether a pixel's value lands one rounding step above or below zero decides which side of the
  statistics it counts on. OpenCV's blur uses the processor's fused multiply-add (one rounding for
  `a * b + c`, its AVX2 code); a numpy check showed a blur written that way equals cv2's on every
  pixel, a plain one on a quarter. The plugin now does the same (through f64, as WebAssembly has
  no fused instruction), and the frame matches to 0.0000. OpenCV's half-size resize runs through
  Intel's IPP library, whose rounding cannot be read; it differs by about 1e-7 a pixel, which the
  0.0234 above includes.
- **A flat picture.** A picture of one colour has no contrast to measure; the fits divide zero by
  zero and the score is not a number. OpenCV returns that NaN as it is; blik's line says "BRISQUE
  not rated (no texture)". Under 16 px a side the plugin refuses (code -2).

## Key files walked
- `plugins/brisque/src/lib.rs` (NEW) - grey by OpenCV's fixed-point formula, the MSCN map
  (`mscn`, `blur`), the half scale (`resize_cubic`), the AGGD fits (`aggd_fit`, the gamma table
  and a Lanczos gamma function), the SVR (`Model::predict`); returns the score and the 36 features.
- `crates/blik-core/src/plugin.rs` - `Runtime::brisque` on the 512 px area copy, `brisque_line`,
  the tests against cv2's numbers on four frames.
- `crates/blik-core/src/plugin_jobs.rs` - `Kind::Brisque` on the fast lane after assess.
- `scripts/brisque-check.py` (NEW) - the done-when check: blik's dump of its own 512 px copies,
  cv2's score of each, PASS when every pair is under 1 point and 5 or more photos were compared.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** OpenCV 5.0.0's `QualityBRISQUE` is the reference (D-287). **Would break if:** a
  later OpenCV changes its arithmetic; the committed asset stays the 5.0.0-13 model (sha256 in
  NOTICE), and brisque-check.py shows the drift.
- **Assumed:** the LIVE model's verdicts mean something for today's cameras. **Would break if:**
  modern noise reduction reads as "natural"; camera-07 already scores 0.0 (clamped), so the line
  is a hint beside assess's raw numbers, never a cull rule (no threshold, as D-252's).
- **Risk:** the cubic half-size resize does not match IPP's rounding; a picture with large flat
  areas at the half scale could differ more than the photos here did.

## How to verify
```
python -I scripts/brisque-weights.py --check     # the asset matches OpenCV's files
python -I ../bench_kit/tools/busy.py -- python -I scripts/brisque-check.py
CASES=brisque python -I scripts/plugin-test.py   # BQ / BR headless, on target/release/blik
```
Results (2026-11-11): brisque-check PASS, 10 photos and 4 frames, the largest difference 0.0234
points (cc0-camera-01: blik 11.3091, cv2 11.2857); the plugin tests in `just test`; BQ / BR:
6 of 6 checks PASS (`CASES=brisque`, bench_kit's headless rig), "BRISQUE 49.7 (0 best, 100
worst)" on the grain frame in 35.3 ms with the module's first compile.

## Luminary
luminer's T-014 asked for the same port. The handoff (../luminer/image_viewer_organizator_handoff.md)
points at the plugin's file, the asset, the check script and the two rounding findings, so
Luminary can take blik's code under D-161's grant in the other direction, or check its own port
against the same numbers.
