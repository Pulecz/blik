# S25 - heif_tiles: RESULTS

**Verdict: FAIL (2026-10-29)** on the peak bar, as written before the run: tiles decoded into one
RGBA buffer peak at 1.29-1.47x the RGBA size on the 216 MP grid HEIF (bar: 1.10x), 1.58-1.78x on
the camera grid. The other three bars PASS with one libheif context per worker thread: 0.81x the
whole decode's time on 4 threads, 0.44x on 8 (bar 1.1x); the pixels equal the whole decode, 0
differ; 20 of 20 concurrent runs give one checksum. The gain is still large: 1840 -> 1129 MiB on
4 threads (-39 %), under T-148's own 1.5 GB mark. Whether that is enough for T-148 is the
owner's ruling (the bar was the plan's, not a measured need).

## Where and how
- 2026-10-29 ~18:00, desktop (Ryzen 9 9950X3D, 32 threads, 94 GB, NVMe), kernel 7.2.11; libheif
  1.23.7, libde265 1.1.3; release build. The box free (`marker.py`), load1 0.51 at the start, a
  5 s load sampler beside the run: no rustc at any sample, load1 at most 3.59 (the run's own
  8-thread decodes at the end).
- A first pass at ~17:50 ran while another project's `cargo test` started (the owner, mid-run:
  "numbers are bad"); it was stopped and its logs deleted. A second pass with one shared context
  only, on a quiet box, gave the same `whole` and `tiles` numbers as the final one within 1.5 %.
- 3 rounds, each mode its own process under `/usr/bin/time`; medians below, peak = the largest of
  the three. Raw logs: `results/2026-10-29-cc0-216mp.log`, `results/2026-10-29-cc0-camera-01-grid512.log`;
  table by `summary.py`.

## Numbers (ms from the open to the RGBA buffer, the file read excluded; peak RSS in MiB)
216 MP grid HEIF, 12000 x 18000, 6 x 9 tiles of 2048 px, 76 MiB file; RGBA 823 MiB:

| mode | threads | ms | x whole | peak MiB | peak / RGBA |
|---|---|---|---|---|---|
| `whole` (blik today: libheif's picture, then a copy) | libheif's 4 | 2109 | 1.00 | 1840 | 2.24 |
| `tiles`, one context | 1 | 6427 | 3.05 | 1067 | 1.30 |
| | 2 | 5909 | 2.80 | 1079 | 1.31 |
| | 4 | 5912 | 2.80 | 1108 | 1.35 |
| | 8 | 5935 | 2.81 | 1223 | 1.49 |
| `tilesctx`, a context per worker | 1 | 6415 | 3.04 | 1058 | 1.29 |
| | 2 | 3297 | 1.56 | 1073 | 1.30 |
| | 4 | 1703 | 0.81 | 1129 | 1.37 |
| | 8 | 926 | 0.44 | 1209 | 1.47 |

Camera grid HEIC, 4864 x 3648 (17.7 MP), 10 x 8 tiles of 512 px, 6 MiB file; RGBA 67 MiB:

| mode | threads | ms | x whole | peak MiB | peak / RGBA |
|---|---|---|---|---|---|
| `whole` | libheif's 4 | 211 | 1.00 | 172 | 2.57 |
| `tiles`, one context | 1 | 661 | 3.13 | 106 | 1.58 |
| | 2 | 607 | 2.88 | 107 | 1.60 |
| | 4 | 617 | 2.92 | 111 | 1.66 |
| | 8 | 612 | 2.90 | 119 | 1.78 |
| `tilesctx`, a context per worker | 1 | 656 | 3.11 | 106 | 1.58 |
| | 2 | 329 | 1.56 | 108 | 1.61 |
| | 4 | 167 | 0.79 | 111 | 1.66 |
| | 8 | 88 | 0.42 | 119 | 1.78 |

- `diff` (whole against tiles, 8 workers with their own contexts): 0 of 216,000,000 and 0 of
  17,743,872 pixels differ. libheif converts YCbCr to RGB per tile the same way it does inside
  its own grid decode.
- 20 runs of `tilesctx` on 8 threads per picture: one checksum, equal to `whole`'s; no crash.

## What the numbers say
- **One context decodes one tile at a time.** On a shared context, 8 threads take 5.9 s like
  1 thread's 6.4 s: libheif serializes decodes per context (a lock, by the timing; its source is
  UNVERIFIED). Its own whole decode runs 4 tiles at once (`libheif_threads=4`), hence 2.1 s.
- **A context per worker scales.** The context reads the same bytes without a copy
  (`heif_context_read_from_memory_without_copy`); 4 workers match libheif's own 4 threads
  (0.81x, the copy is gone) and 8 halve it.
- **The peak above RGBA.** On 1 thread the 216 MP picture peaks 235 MiB above its RGBA: 76 MiB
  is the file (blik holds it during every decode, today too), about 33 MiB the process with
  libheif (the camera picture's peak less its RGBA and file). The other ~126 MiB, and the 15-28
  MiB each extra worker adds (1-2 MiB on the camera's 512 px tiles), are libheif's and
  libde265's per-decode buffers or the allocator keeping freed tiles; which is UNVERIFIED. The
  bar of RGBA + 10 % left no room for the file itself (9 % of the RGBA here), so it could only
  pass on a picture whose file is tiny.
- **Today's peak is the copy.** `whole` holds libheif's picture and blik's copy at once:
  1840 = 2 x 823 + 194.

## Decision
FAIL: T-148 is not built in this plan (it needed a PASS, tier 3). For the owner, the case as
measured: with a context per worker on 4 threads, a 216 MP grid HEIF opens in 0.81x today's time
at 1129 MiB instead of 1840 (shown under a 1.5 GB cap, where today's is killed), pixels equal.
Building it needs blik's own FFI to libheif's tile API (libheif >= 1.19; libheif-rs 1.1 cannot
reach it).

## Gotchas
- The tile API exists only from libheif 1.19 (`heif_tiling.h`); libheif-rs 1.1.0's bundled
  bindings stop at 1.18.2.
- A picture libheif stores as one item (not a grid) reports one tile; the tile path then equals
  the whole decode and gains nothing.
- `heif_image_handle_decode_image_tile` returns the full tile size at the right and bottom edges;
  the paste clips it to the picture.
- Rust 2021 closures capture a struct's field, not the struct: a raw-pointer wrapper needs a
  method (`OutPtr::get`) or the closure is not `Send`.
