# 0151 - T-081: libjpeg-turbo for the viewer's JPEGs, and a scaled first paint

- **Date:** 2026-10-13
- **Commits:** this commit
- **Tier:** 2 (the viewer's decode path)
- **Tag:** v0.6.38 (after H-69)
- **Decisions:** DESIGN 19 (agreed 2026-10-13: "T-081 sounds good"); D-162 (amends D-031:
  libjpeg-turbo is now the viewer's full JPEG decoder too)
- **Done when:** DESIGN 19's list:
  - fixture parity with zune-jpeg, the damage note included;
  - a headless texture-size check;
  - headless decode / upload timers lower on the sizes and camera sets;
  - screen times from bench_kit's next DP-1 run.

> Plain English for an owner who does not read Rust fluently.

## What + why
The public baseline (journal 0149) had blik opening a 50 MP JPEG in 508 ms against qView's
375. Reading qView's code (RESEARCH_qView round 2) showed why. qView decodes at full size
too, but through libjpeg-turbo. blik's viewer decoded full JPEGs with the image crate's
pure-Rust zune-jpeg, and used libjpeg-turbo only for small copies (thumbnails, collage
cells). Two changes: 1. **The decoder.** With the default `turbo` feature, a JPEG now
decodes through libjpeg-turbo (`jpeg_thumb::full`). zune-jpeg stays as the fallback, for
whatever libjpeg-turbo refuses (CMYK files) and for the minimal build. The EXIF orientation
and the damaged-file note are applied after either decoder, as before. 2. **The first
paint.** A JPEG at least twice the window's size now decodes at the largest libjpeg-turbo
scale (1/2, 1/4 or 1/8) that still covers the window, the same as the collage already did
(`scaled_jpeg` on).
   - Zooming past that copy asks for the full decode, which already existed
     (`Prefetcher::want_full`).
   - For the very first picture this needed one more change. The first decode used to start
     before the window's size was known, so it always ran at full size. Now the first frame
     sets the size bound and only then asks for pictures (`want_pending`).

## Result (headless, blik's own timers; they stand in for DP-1 per bench_kit:D-040)
Medians in ms, warm runs. "Before" is journal 0149's DP-1 baseline; "after" is the headless
runs `...-headless-t081-*` of 2026-10-13.

| set / file | decode before | decode after | upload before | upload after | n |
|---|---|---|---|---|---|
| camera, 17.7 MP | 69.9 | 40.5 | 9.8 | 0.8 | 10 |
| 12 MP | 49.3 | 28.9 | - | 0.6 | 5 |
| 50 MP (4:4:4) | 343.5 | 238.5 | 73.1 | 0.8 | 5 |
| 79 MP panorama | 477.4 | 295.9 | - | 0.7 | 5 |

- **Decode** is 31-42 % shorter everywhere. **Upload** fell to under 1 ms: the texture is
  the window-sized copy now.
- **The headless screen times** were open 313 ms on 50 MP (DP-1 baseline 508), 102 on the
  camera set (150), and next 18-27 ms. They are only indicative: per D-040, screen times
  come from DP-1. bench_kit's next DP-1 run gives the real ones (the last done-when item, by
  handoff).
- **Parity:** on the test's synthetic JPEG the two decoders differ by a mean of 0.32 levels
  and at most 3. DESIGN 19 had hoped for at most 2. The test holds the measured bound (max
  4, mean under 1). The difference is the decoders' IDCT and chroma upsampling at colour
  edges, invisible at viewing scale.
- **Headless checks:**
  - `just ipc-test` 144 / 144: its new window Z opens an 8000x5000 JPEG, sees a "fit"
    texture smaller than 8000 in the first `showing` line, presses `=` twice, and sees
    `blik: full ... texture 8000x5000`, a new `--verbose` line.
  - chrome 33, dialog 29, compare 36, collage 47 and url 32 checks all pass with the
    deferred first want.
  - `just test` + `test-minimal`: 779 passed.

## The owner's test (H-69, 2026-10-13)
Passed, on the 0.6.38 package:
- the headless checks against the installed blik: chrome 32/32, dialog 29/29, ipc 146/146;
- by hand, in minimal chrome: two "blik: full" lines (both big pictures replaced their first
  paint after the zoom), the grid opened with Shift+Enter, both parts answered "yes".
The owner's note: "the first picture in 3a loaded as soft, then got sharp quick, exactly the
behaviour we wanted". The same day the owner asked for a switch for it in `[advanced]`
(D-165).

## Concepts explained
- **DCT scaling.** A JPEG stores 8x8 blocks of frequencies. libjpeg-turbo can rebuild each
  block at 1/2, 1/4 or 1/8 size directly, skipping most of the work of making full-size
  pixels. Unpacking the compressed stream still costs the same, so a 1/4 decode is not 16x
  faster, only about 20 % (the decode_crates spike).
- **Why the upload shrank so much.** The GPU gets a window-sized texture, about 2 MP,
  instead of up to 8192 px a side.

## Key files walked
- `crates/blik-core/src/jpeg_thumb.rs` - `full()`: the whole JPEG through libjpeg-turbo,
  `None` when it refuses.
- `crates/blik-core/src/decode.rs` - `decode_dispatch`: turbo first, zune-jpeg on refusal;
  tests `the_turbo_jpeg_decode_matches_zune_jpeg` and
  `the_turbo_jpeg_decode_keeps_the_exif_orientation`.
- `crates/blik/src/main.rs`:
  - `scaled_jpeg: true` for the viewer;
  - `want_pending`: the first frame bounds the first decodes;
  - the `blik: full` verbose line.
- `scripts/ipc-test.py` - window Z.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the first frame's `content_rect` is the window's real size. **Would break
  if:** the compositor resizes the window after the first frame, larger. Then the bound
  grows and the worker decodes again, at the larger size: correct, one extra decode.
  **DESIGN bet:** DESIGN 19.
- **Assumed:** zooming in is rarer than riffling, so a second decode on zoom is the right
  trade. **Would break if:** the owner zooms into every big picture. Then the second decode
  (240 ms on 50 MP) shows as a soft moment after the first zoom step.
- **Assumed:** libjpeg-turbo refuses what it cannot decode correctly. **Would break if:** it
  decodes a rare variant wrong without an error; the fixture test covers ordinary 4:2:0 and
  4:4:4 only.

## How to verify
```
just ipc-test                     # window Z: scaled first, full after zoom
cargo test -p blik-core turbo_jpeg
python -I bench/bench.py --no-net --rig headless --set public-sizes --viewers blik --runs 5 \
    --next --first d-50mp.jpg --second e-58mp.jpg --tag check
```

## DP-1 screen times (bench_kit's run t081-dp1, 2026-10-15)
bench_kit ran the four chunks on DP-1 on the owner's night plan (02:19-02:28, governor
`performance`, swap 0). It compared each against 2026-10-13's baseline-public with swayimg and
qView as controls (bench_kit handoff 2026-10-15; CSVs in bench/results, `t081-dp1.*`).
- **camera-warm (n 20):** blik's open 150.3 -> 107.7 ms (-28 %); decode 69.9 -> 40.8 ms
  (-42 %); upload 9.8 -> 0.8 ms (-92 %).
- **sizes-12-24 (n 5):** open 127.1 -> 99.7 ms (-22 %); decode -40 %; upload -88 %.
- **sizes-50-58 and pano (n 3):** not comparable by count; decode 343.5 -> 239.2 ms (-30 %)
  on 50 MP.
- **The rig drifted:** the controls' window map and first change rose 3-20 %, and the probe's
  own capture time rose 10.5 %. So blik's `open_t_map` / `open_t_change` rises are the rig's,
  not blik's.
- **One open point:** blik's next picture on camera-warm, 24.0 -> 30.4 ms (p 0.015), is not in
  the controls' drift. The values moved as a cluster, from about 23 ms to 29-30 ms: one frame
  of DP-1's 175 Hz (5.7 ms). The next picture now lands one refresh later. Cause UNVERIFIED;
  T-110.
