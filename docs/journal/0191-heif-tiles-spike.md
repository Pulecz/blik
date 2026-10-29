# 0191 - S25 heif_tiles: HEIF tile by tile into one buffer (FAIL on the peak bar)

- **Date:** 2026-10-29
- **Commits:** (this)
- **Tier:** 3 (spike S25)
- **Decisions:** D-205 (one buffer per picture, T-143); none new
- **Done when:** S25's four bars measured on the 216 MP grid HEIF and a camera grid HEIC
  (spikes/heif_tiles/RUN.md); a verdict.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## Why
blik opens a HEIF the way libheif-rs offers it: libheif decodes the whole picture into its own
buffer, and blik copies the rows into its own. Both are alive at the same moment, so a 216 MP
HEIF needs 2.24x its pixels in memory and is killed under a 1.5 GB cap (journal 0188). Big
HEIFs are stored as a grid of tiles (phones use 512 px tiles). libheif 1.19 added a way to
decode one tile at a time; each tile could go straight into blik's buffer, and the second whole
picture would never exist.

## What the spike found
- **It works, and the pixels are the same.** Tile by tile gives exactly the bytes of libheif's
  whole decode (0 pixels differ on either picture), and 20 runs with 8 threads at once never
  crashed or differed.
- **One context is a single lane.** libheif decodes the tiles of one opened file one at a time,
  whatever the number of threads asking: 8 threads took as long as 1, three times the whole
  decode (libheif's own decode runs 4 tiles at once). Opening the file once per worker thread
  (cheap: each opening reads the same bytes in place) lifts that: 4 workers take 0.81x today's
  time, 8 take 0.44x.
- **The memory falls, but not to the bar.** 1840 -> 1129 MiB on 4 workers (-39 %). The bar,
  written before the run, was the RGBA size plus 10 %; the result is plus 37 %. The file
  itself (76 MiB, held during every decode, today too) is 9 % of the RGBA, and libheif's own
  per-decode buffers are another ~126 MiB plus 15-28 MiB per extra worker (which buffers is
  UNVERIFIED). So the bar could only pass on a picture whose file is tiny.

## Verdict
FAIL, as the bar was written. The spike gate says tier 3 code waits on a PASS, so T-148 is not
built in this plan. The measured case for the owner: a 216 MP grid HEIF opens faster than today
(0.81x on 4 workers) at 1129 MiB instead of 1840, shown under a 1.5 GB cap where today's build
is killed; blik would need its own FFI to libheif's tile API (libheif >= 1.19), as `webp.rs`
does for libwebp.

## Assumptions and risks
- **Assumed:** the serialization is per context, not global: 8 contexts ran 6.9x faster than 1.
  **Would break if:** a later libheif adds a global lock; the per-worker gain would vanish.
- **Assumed:** a 2048 px tile grid is how huge HEIFs are stored. **Would break if:** a camera
  writes one huge HEVC frame; then libheif reports one tile and nothing changes (no gain, no loss).
- **Risk:** the 1.29-1.47x peak is on one picture; a file with a larger compressed size per
  pixel peaks higher, since the file is held whole.

## How to verify
- spikes/heif_tiles/RUN.md's commands; `python -I spikes/heif_tiles/summary.py
  spikes/heif_tiles/results/2026-10-29-cc0-216mp.log`.

## Rust KB feedback
- Rust 2021's precise closure capture took a raw-pointer field out of its `Sync` wrapper
  (`ptr.0`), and the closure stopped being `Send`; a method on the wrapper (`ptr.get()`) keeps
  the whole wrapper captured. Not a shipped bug; for the KB's FFI / threads notes if it has one.
