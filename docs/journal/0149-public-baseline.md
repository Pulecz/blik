# 0149 - T-054 done: blik 0.6.36's baseline on the CC0 sets; bench_kit closes O-1

- **Date:** 2026-10-13
- **Commits:** this commit
- **Tier:** 2 (a bench run's results, T-054 closed)
- **Decisions:** none new. Folds in bench_kit:D-040 (the kit's O-1 verdict: which headless
  numbers may stand in for DP-1); runs under D-152 (blik + 2 unpublished controls) and D-153
  (CC0 sets).
- **Done when:** (TASKS T-054) the repeat check PASS recorded, every baseline chunk done,
  BENCHMARKS.md gets a baseline section with the manifests cited. (Written for 0.6.24; T-068
  and D-152 moved it to the CC0 sets and the current release.)

> Plain English for an owner who does not read Rust fluently.

## What + why
The kit's night of 2026-10-13 never started, so both of blik's DP-1 runs went back to
bench_kit as one run (journal 0148, the owner: "Simply handoff the plan to do 45+40 minutes
run in bench_kit"). The kit ran them in one queue, `nights/2026-10-13-blik.toml`,
12:02-13:33:
- `parity3`, 43 min: the kit's O-1 run 3;
- `baseline-public`, 48 min: this task. All 29 chunks were done and none failed.
- **The box:** up 5:10 at the start, governor `performance`, no swayidle, DP-1 at
  3440x1440@175Hz. Foreign cores on blik's own L3 averaged 0.18.
- **The binary:** blik 0.6.36, the bench build from 2081ba3. The kit's report came back as a
  handoff, and every number in it matches my own reading of the CSVs.

## Result
**Repeat check: PASS.** rel-A against rel-B and rel-A against rel-C (after 10 min) both flag
0 of 31 comparable rows. The later numbers are trusted.

blik's numbers, as warm medians in ms (`open` = spawn to the picture on screen, `next` = key
to the next picture on screen, decode = blik's own timer):

| set / file | open | next | decode | n |
|---|---|---|---|---|
| camera, ten 17.7 MP JPEGs (camera-warm) | 150.3 | 24.0 | 69.9 | 20 |
| camera, file cache dropped (cold) | 163.1 | - | - | 10 |
| sizes: 12 MP -> 24 MP | 127.1 | 32.4 | 49.3 | 5 |
| sizes: 50 MP -> 58 MP | 507.7 | 27.1 | 343.5 | 3 |
| sizes: 79 MP -> 155 MP panoramas | 594.1 | 27.2 | 477.4 | 3 |
| formats: JPEG (12 MP) | 120.3 | - | 40.2 | 5 |
| formats: PNG 8-bit | 140.4 | - | 58.4 | 5 |
| formats: WebP lossless | 216.0 | - | 138.2 | 5 |
| formats: AVIF | 145.0 | - | 65.7 | 5 |
| formats: HEIC | 424.4 | - | 326.5 | 5 |
| formats: JPEG XL | 288.8 | - | 195.5 | 5 |
| formats: animated GIF | 128.9 | - | 64.8 | 5 |
| formats: SVG (big) | 190.5 | 23.1 | 109.7 | 5 |
| formats: PNG 96 MP | 654.7 | - | 476.8 | 5 |
| grid start (`--grid`), camera set | 228.5 | - | - | 5 |

- **Start-up:** the window maps at 49-51 ms and the toolkit is ready at 39-40 ms in every
  set, so a picture's open time above ~90 ms is its decode plus the upload (9.8 ms for 17.7
  MP).
- **Next stays at one or two frames (23-32 ms) for every size, the 155 MP panorama too.**
  The next picture is decoded before the key comes (the prefetch, D-107); the controls
  decode on the key, and their next grows with the picture.
- **Idle:** CPU 0.0 %; resident memory 214.5 MB right after an open, 297.3 MB after riffling
  the camera set (decoded neighbours held for next); VRAM 144-193 MB.
- **Where blik is slowest:** JPEG XL (its pure-Rust decoder, jxl-oxide, takes 195 ms for 12
  MP; a control built on libjxl opens the same file in about half blik's time); HEIC (326 ms
  decode); WebP lossless (138 ms). The CSVs hold the controls' numbers; D-152 keeps them
  unpublished until the pre-release comparison (T-069).

**Parity (the kit's O-1, run 3):** parity-rel FAIL (1 flagged of 37), parity-g80 FAIL (8 of
60), parity-gallery PASS (0 of 15). Every flagged row is another viewer's screen time
(loupe, nsxiv, oculante, imv, pqiv, qView), none of them blik's. Correction from bench_kit
(2026-10-13, after this entry): on the gallery pair the capture moved (blik's gallery-warm
`probe_capture_ms` 10.6 ms on DP-1 against 6.1 headless), so those screen rows were `cap `
and not judged; the kit's report had wrongly said the capture held on every pair. pqiv's
`next_t_image` has no value in any run, and four viewers' fit to the expected picture is low
(T-097). The kit's verdict (bench_kit:D-040):
- **The headless rig may stand in for DP-1** for blik's 12 internal timers (`blik_t_*`,
  `blik_decode_ms`, `blik_scale_ms`, `blik_upload_ms`), idle CPU / GTT / VRAM and
  `probe_delta_internal`.
- **It never stands in for** idle RSS or the four screen times (`open_t_map`,
  `open_t_image`, `open_t_change`, `next_t_image`): those come from DP-1.
- bench/README now says so.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** one run per set is a baseline. **Would break if:** a later run on the same
  uptime band moves blik's numbers past the compare bar without a code change. **DESIGN
  bet:** D-113, D-152.
- **Assumed:** the sizes chunks measure what their names say. **Would break if:** blik
  downscales a big picture before the upload (it does, to the GPU's texture limit, journal
  0017), so `next` on 155 MP shows a downscaled texture. That is what a viewer shows; a
  full-resolution number needs a zoom-to-100 % mode, which the bench does not have.
- **Assumed:** the controls (swayimg, qView) only check the rig. **Would break if:** someone
  quotes their numbers before T-069.

## How to verify
```
python -I bench/chunks.py --status baseline-public
python -I bench/compare.py bench/results/2026-10-13-desktop-public-camera-baseline-public-rel-A.csv -- bench/results/2026-10-13-desktop-public-camera-baseline-public-rel-C.csv
```
`bench/results/baseline-public.verdict.md` and `parity3.verdict.md` hold every chunk's line.
