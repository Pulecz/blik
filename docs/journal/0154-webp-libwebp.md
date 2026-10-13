# 0154 - T-083: still WebP through libwebp (lossy 185 -> 67 ms, lossless 170 -> 134 ms)

- **Date:** 2026-10-13
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-158 (the work order), D-072 (libwebp already linked, for encoding), D-051
  (fixture tests for a decoder behind a feature)
- **Done when:** a static WebP decodes through libwebp when the `libwebp` feature is on (fixture
  tests, D-051); a formats chunk for lossy WebP in the matrix; a headless run of both

> Plain English for an owner who does not read Rust fluently.

## What + why
The public baseline (journal 0149) showed qView opening a 12 MP lossless WebP in 167 ms and
blik in 216. qView reads WebP through libwebp (Qt's plugin links it; RESEARCH_qView round 2),
and blik read it through the image crate's pure-Rust decoder. Lossy WebP was not in that
run at all.

blik already links libwebp for writing lossy WebP (D-072). Now a still WebP is also read
through it:
- **The code:** `webp::decode_still` uses libwebp's "advanced" decoding call, with its
  threading option on (`use_threads`, as swayimg sets it; RESEARCH_swayimg round 2).
- **Animated WebP** stays on the image crate, which decodes frame by frame.
- **Fallback:** without the `libwebp` feature, or for a file libwebp refuses, blik falls back
  to the image crate as before.

## Results
blik's own decode timer (`--selftest-decode`), the old binary against the new one, alternated,
7 rounds, medians:
- lossy 12 MP (`04-webp-lossy.webp`): 185 -> 67 ms (-64 %);
- lossless 12 MP (`05-webp-lossless.webp`): 170 -> 134 ms (-21 %).

Headless, spawn to the picture on screen, 5 warm runs each (run `t083-webp`, CSVs in
bench/results):
- **lossy:** blik 125 ms, qView 131, swayimg 158. blik is now the fastest of the three.
- **lossless:** blik 183 ms, qView 166, swayimg 210. qView still leads by 17 ms. Its window
  maps at 35 ms against blik's 50; the rest is the decode (libwebp's lossless path is
  single-threaded).

## Concepts explained
- **libwebp's advanced API:** besides the one-call decoders, libwebp has a decode call that
  takes a settings struct: threads, output colour layout, scaling, cropping. blik copies
  that struct's layout from libwebp's C header field for field, and libwebp checks the
  layout version (the "ABI" number 0x0210) before it uses it.
- **External memory:** blik hands libwebp its own pixel buffer, so the picture is written
  straight into memory blik owns, with no copy afterwards.

## Key files walked
- `crates/blik-core/src/webp.rs`:
  - `decode_still`;
  - `mod dec`, the C structs and the four functions;
  - tests `libwebp_still_decode_matches_the_image_crate` and
    `libwebp_still_decode_refuses_animations_and_garbage`.
- `crates/blik-core/src/decode.rs` - `decode_dispatch`: a WebP tries `webp::decode_still`
  first, as a JPEG tries libjpeg-turbo.
- `bench/bench.py` - `BLIK_BIN` takes another build of blik.
  `target/release/blik` stays as it is for bench_kit's pending t081-dp1 run (its handoff
  promised that).
- `bench/matrix.toml`:
  - `formats-webp-lossy` in baseline-public, for the next DP-1 baseline;
  - the headless run `t083-webp`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the mirrored structs match the installed libwebp. **Would break if:** a
  libwebp with another decoder ABI major version is installed. libwebp then refuses the
  call, and blik falls back to the image crate, slower but correct.
- **Assumed:** libwebp and image-webp give the same pixels. **Evidence:** the test sees
  lossless pictures exactly equal, lossy ones within 3 levels, alpha exact.
- **Assumed:** headless numbers stand in for blik's own timers only (bench_kit:D-040).
  **Would break if:** someone quotes the headless open times as screen times. DP-1's
  formats chunks come with the next baseline.

## How to verify
- `just test` runs the two WebP tests (the package's feature set includes `libwebp`).
- `blik --selftest-decode <a folder holding one WebP>` with each binary, alternated.
- `BLIK_BIN=<a blik build> python -I bench/chunks.py --run t083-webp --redo` (headless; no
  display taken).

## Owner test (H-70, 2026-10-14, package 0.6.39-1)
Both WebP pictures opened at once (16 `showing` lines for them across the session); the owner:
"y", "all good". Tagged v0.6.39.
