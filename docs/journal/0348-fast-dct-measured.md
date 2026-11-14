# 0348 - libjpeg-turbo's fast DCT measured: about 1 % faster, up to 19 levels off (T-291, B-79)

- **Date:** 2026-11-14
- **Commits:** (this) the record only; the experiment build lived in the session's scratch folder
- **Tier:** 2 (a measurement that decides a possible change)
- **Decisions:** none yet; the change is the owner's ruling (T-291's done-when)
- **Done when:** blik's own decode timer on the CC0 public-camera set, headless, with and without
  the fast DCT (an experiment build, never committed), each 10 opens, and the largest per-pixel
  difference of the two decodes, filed as a B-n

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The viewer research's round 2 (journal 0343) read that imv decodes every JPEG with libjpeg-turbo's
"fast DCT" flag. A JPEG stores its picture as frequencies, and the decoder turns them back into
pixels with an inverse DCT. libjpeg-turbo has an accurate integer version (blik's default) and a
fast one that rounds more. On old CPUs the fast one saved real time. On a CPU with wide SIMD
both are vectorised, so the gain may be gone, and the rounding moves pixels.

The experiment build switched the flag on blik's two full-size JPEG paths and measured
blik's own decoder on the ten 17.7 MP public-camera photos (B-79):
- **Time:** the fast DCT is 0.8-1.6 % shorter per photo, 0.5-1.1 ms of 52-102 ms. It is faster in
  every photo, but by little.
- **Pixels:** up to 10-19 levels off (of 255) in some sample of every photo; on average 0.6-1.0 a
  sample; 3.6-12 % of the samples more than 2 levels off. That is visible on a smooth gradient or
  under shift+f focus peaking, and it would change what blik's sharpness sort (T-164) and the
  near-duplicate marks (T-101) see.

The proposal for the owner: keep the accurate DCT. One millisecond in eighty does not pay for
pixels that differ from what every other accurate decoder shows.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`[patch.crates-io]`:** a line in a workspace's Cargo.toml that builds a local copy of a
  crate in place of the published one. The experiment used it to add one setter to a scratch copy
  of the turbojpeg crate; the repo's own build never sees it.
- **Interleaved runs:** the two modes ran turn about (accurate, fast, accurate, ...), pinned to
  one core, so a slow drift of the machine falls on both equally.

## Key files walked
- `crates/blik-core/src/jpeg_thumb.rs` - `full`, the full-size decode through the turbojpeg crate.
- `crates/blik-core/src/jpeg_turn.rs` - `Decoder`, the turned decode through turbojpeg-sys.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** `--selftest-decode`'s per-file time is the viewer's decode. **Would break if:** the
  viewer's first paint took another path; it decodes scaled first (D-162), where the DCT flag was
  not measured. **DESIGN bet:** D-162.
- **Assumed:** desktop's result holds on the fleet's older CPUs. **Would break if:** a CPU without
  AVX2 gains much more; not measured there (UNVERIFIED). **DESIGN bet:** none.

## How to verify
- BENCHMARKS B-79's numbers; the experiment build is not in the repo (T-291's done-when: never
  committed). Rebuilding it: a scratch copy of the tree, a turbojpeg 1.5.1 copy with
  `set_fast_dct` calling `TJPARAM_FASTDCT`, the two decode paths calling it.
