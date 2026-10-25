# 0183 - blik's own decode ceiling: a 216 MP PNG opens

- **Date:** 2026-10-25
- **Commits:** (this) fix(decode): blik's own decode ceiling, `[perf] decode_max_mb`
- **Tier:** 2
- **Decisions:** D-202 (DESIGN 19.1)
- **Done when:** a 12000 x 18000 PNG decodes with the default config; over the ceiling the
  error names the size, the need, the limit and the key; unit tests (refusal from the header
  for PNG and JPEG, the image crate's limit follows the value, config parse / fallback)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner opened `~/tmp/blik-bench/img-pics3/ep0mrmz61gxh1.png` (a 12000 x 18000 PNG, 18.9 MB
on disk) and blik showed "decode error: Memory limit exceeded". It should not have: the
picture is valid, and the machine has the memory. blik never chose a limit. The viewer
decodes a PNG through the image crate, and the image crate, asked with no limits, uses its own
default of 512 MiB of allocations (image 0.25.10, `src/io/limits.rs`). This picture's RGB
pixels alone are 648 MB, so the image crate stopped before it began. JPEG and WebP go through
libjpeg-turbo and libwebp, which had no limit at all: a big enough JPEG would simply fill the
memory.

The owner ruled "Own camp, 2 GB, configurable": blik now has `[perf] decode_max_mb`, default
2048, the most one picture may take as RGBA (width x height x 4 bytes; 2048 MiB is a 536 MP
picture). blik reads the width and height from the file's header first and refuses a picture
over the ceiling before any decoder allocates, with a line that says why and which key moves
it: "12000 x 18000 needs 824 MB decoded, over the 512 MB limit ([perf] decode_max_mb)". The
image crate's own allocation limit is set to the same value, so it can no longer trip first
with its vaguer message.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A process-wide setting in an atomic.** The ceiling lives in one `static AtomicUsize` in
  `decode.rs`. An atomic is a number that many threads can read and write safely without a
  lock; here the config loader writes it once and every decoder thread (the viewer's
  read-ahead, the six grid workers, the batch workers) reads it. `config::load` sets it
  itself, so no command that loads its config can forget to.
- **A testable inner function.** Unit tests run in parallel threads inside one process, so a
  test that changed the shared ceiling would change it under every other test. The decoders
  therefore take the ceiling as an argument (`decode_dispatch(ext, bytes, max_mb)`), the public
  `decode_bytes` passes the shared value, and the tests pass their own (4 MB refuses a 1100 x
  1000 picture, 8 MB decodes it).
- **`into_rgba8` against `to_rgba8`.** Both turn a decoded picture into RGBA. `to_rgba8`
  always makes a copy; `into_rgba8` hands over the buffer as it is when the picture already is
  RGBA, and converts only otherwise. An RGBA PNG no longer sits in memory twice.

## Key files walked
- `crates/blik-core/src/decode.rs` - `DECODE_MAX_MB`, `set_max_mb`, `image_limits`,
  `open_image` (the edit paths' decode), `check_size` (the refusal and its message),
  `header_size` (width and height from the header only); the raster branch of
  `decode_dispatch` checks before libjpeg-turbo, libwebp and the image crate; HEIF checks
  libheif's handle before it decodes.
- `crates/blik-core/src/config.rs` - `DEFAULT_DECODE_MAX_MB`, the `[perf] decode_max_mb` key;
  `load` hands the value to the decoders.
- `crates/blik-core/src/edit.rs` - crop and the PNG rewrite decode through `open_image`.
- `crates/blik-core/default-config.toml` - the key's comment: sizes of common pictures, the
  peak while a PNG decodes, the grid's workers.

## Measured (2026-10-25, desktop, `--selftest-decode`, scratch XDG dirs, `/usr/bin/time`)
| build | picture | result | decode | peak RSS |
|---|---|---|---|---|
| 0.6.50 release | synthetic 12000 x 18000 RGB PNG (a gradient, 0.7 MB) | decode error: Memory limit exceeded | - | 61 MB |
| 0.6.50 release | the owner's PNG (same size and type, 18.9 MB) | decode error: Memory limit exceeded | - | 76 MB |
| this build | synthetic | 1 ok, 216.0 MP | 171 ms | 1501 MB |
| this build | the owner's PNG | 1 ok, 216.0 MP | 1010 ms | 1518 MB |

The peak is what the arithmetic says: 648 MB of RGB from the PNG decoder, plus the 864 MB
RGBA copy while it converts. Nothing of the owner's picture was looked at; the selftest
prints counts, times and the megapixels only.

The viewer itself, 0.6.51's release build in bench_kit's private headless sway (glow, RX 9070
XT; `scripts/r7-drive.py --kit --modes default --opens 1 --steps 3` on the synthetic PNG): first
paint 276 ms from the spawn (decode 171, scale to the 8192 texture limit 40, upload 0.4), the
full-size frame at 548 ms, no decode error; idle RSS 393 MB once shown, less than the 824 MiB
frame (that the cache keeps only the fit copy is UNVERIFIED); `equal` (zoom in) and `minus`
(zoom out) three times each, every key behind a focus guard.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 2048 MiB is a safe default on the machines blik runs on (8 GB and up).
  **Would break if:** a 4 GB machine opens a 500 MP picture: 2 GB of RGBA plus the
  decoder's own buffer can push it into swap. T-141 sizes the default to the RAM at the first
  start. **DESIGN bet:** D-202.
- **Assumed:** the header's width and height are the decoded size. **Would break if:** a
  format's header understates it (an animated GIF or WebP with many frames holds frames x
  canvas); the image crate's own limit still catches its share, the frame decoder is not
  covered. **DESIGN bet:** D-202.
- **Assumed:** a peak of about 1.5 GB for one 216 MP PNG is acceptable. **Would break if:**
  the grid's six workers meet six such pictures at once: up to 9 GB. T-142 explores decoding
  to screen size instead. **DESIGN bet:** D-202.
- **Assumed:** JPEG XL needs no ceiling yet. **Would break if:** a huge JXL arrives; libjxl
  reads its header inside its one decode call, so blik cannot check first without a second
  parse.

## How to verify
- `just test` (the unit tests `decode_ceiling_refuses_from_the_header_and_names_the_key`,
  `image_crate_allocates_up_to_the_ceiling_not_its_own_default`,
  `perf_decode_max_mb_parses_defaults_and_falls_back`).
- `blik --selftest-decode DIR` on a folder with a 12000 x 18000 PNG: `1 ok`, `largest 216.0 MP`.
- The owner's H-85 step 5, PASSED 2026-10-25 on the 0.6.51 package: the PNG shows with no
  error line and `+` zooms in ("big png: yes").

## Rust KB feedback
- The lesson ("a library's default limit is a decision you did not make") is committed in the
  KB itself (rust_lesson_learned, its own commit).
