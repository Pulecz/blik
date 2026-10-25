# 0188 - the image crate decodes into one RGBA buffer, and a memory-cap test proves it

- **Date:** 2026-10-25
- **Commits:** (this) perf(decode): one RGBA buffer, widened in place, with a memory-cap test
- **Tier:** 2
- **Decisions:** D-205 (T-142's build: A' plus a memory-cap test)
- **Done when:** unit tests (the widening, RGB / RGBA / grey / 16-bit PNGs byte-equal to the old
  decode, the ceiling still refuses) and a memory-cap matrix (512 MB / 1 GB / 1.5 GB / 2 GB,
  `blik --selftest-decode`, today's build and this one) shows the 216 MP PNG killed by today's
  build and shown by this one at the same cap, every format's peak recorded (T-143)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A 12000 x 18000 PNG (216 MP) took about 1.5 GB to open: the image crate decoded it into an RGB
buffer (648 MB), then blik copied that into the RGBA buffer the screen wants (864 MB), and both
lived at once. Spike S24 (journal 0186) showed the picture fits in its RGBA size alone; the
owner ruled the in-place form, A' (D-205): one RGBA-sized buffer, the decoder writes RGB into its
first three quarters, then one pass from the back spreads each pixel to four bytes. No second
PNG decoder, and every format the image crate decodes as RGB gains the same (PNG, TIFF, BMP,
TGA, PNM, ...). Pictures already RGBA are read straight in; grey, 16-bit and float pictures keep
the old path. The viewer, the grid's cells and the batch tools all go through this one function.

The second half is a test anyone can rerun: `just memcap-test` runs `blik --selftest-decode` on
the same 216 MP picture in seven formats, each run inside a memory cap of 512 MB, 1 GB, 1.5 GB
and 2 GB, and prints for each whether blik showed it, refused it with its ceiling line, or was
killed by the cap, with the peak memory. `just memcap-test today=PATH` adds another build to
compare.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Widening in place, back to front.** Pixel n's RGB sits at byte 3n and its RGBA belongs at
  4n, always at or after it. Walking from the last pixel down, each write lands on bytes no
  pixel still unread needs. The code does it in blocks: the last quarter of the pixels first,
  whose RGBA bytes all lie past the RGB bytes of every pixel still to do, so Rust's
  `split_at_mut` can hand out the read side and the write side as two separate slices and
  the compiler checks they never overlap; then the quarter before that, and so on.
- **`as_chunks`.** Views a byte slice as `[u8; 3]` or `[u8; 4]` pixels, so the copy loop is
  written per pixel and compiled without per-byte bounds checks.
- **Limits, reserved once.** The image crate counts every allocation against `max_alloc`
  (D-202's ceiling). The new path reserves the RGBA buffer from that budget and hands the
  decoder only the rest, as the crate's own `decode()` did; a first draft that forgot this let
  a TIFF past the 1 GB cap get killed instead of refused.
- **A memory cap without root.** `systemd-run --user --scope -p MemoryMax=1024M -p
  MemorySwapMax=0 -- CMD` runs CMD in a fresh cgroup under the owner's own systemd: past the
  cap the kernel kills it, as a small machine would. The scope runs CMD itself, so the pid the
  caller started stays blik (r7-drive.py's new `--wrap` uses that for the GUI check).
- **`--selftest-decode` reads the config now.** It ran before `config::load`, so it always used
  the compiled-in 2048 MB ceiling; it now loads the config first and prints the ceiling in its
  header, which the cap test sets to the cap.

## Key files walked
- `crates/blik-core/src/decode.rs` - `decode_image_crate` (the decoder by colour type),
  `widen_rgb_in_place` (new), two new tests.
- `crates/blik/src/main.rs` - `run_selftest_decode` loads the config and names the ceiling.
- `scripts/memcap-test.py` (new) - `--make` the pictures in bench/scratch/memcap, then the
  matrix; prints labels and numbers only, never a path. `justfile` - `memcap-test`.
- `scripts/r7-drive.py` - `--wrap CMD`, a command put before blik (it must exec blik).

## Measured (desktop, 2026-10-25; one run per cell, peak = /usr/bin/time's max RSS)
`just memcap-test today=<HEAD's build>`; "killed" = the cap's kill, "refused" = blik's line.
- **PNG, the CC0 mosaic (385 MB on disk):** peak 1868 -> 1250 MB. At 1.5 GB today's build is
  killed, A' shows it. Decode 1339 -> 1268 ms (2 GB cap; one run each).
- **PNG, the owner's picture (19 MB; numbers only):** peak 1517 -> 899 MB. At 1 GB today's
  build is killed, A' shows it in 990 ms.
- **TIFF (deflate):** 1745 -> 1540 MB; at 1.5 GB today killed, A' shown; at 1 GB both are
  refused by the image crate's limit (the tiff crate holds its own whole-picture buffer).
- **No change** (they never took the image crate's RGB path): JPEG 924 MB (libjpeg-turbo writes
  RGBA); the EXIF-turned JPEG 1749 (the turn copies the picture); HEIF 1862 (blik copies
  libheif's plane); JPEG XL 1801, and killed even under a 512 MB cap, since its ceiling check
  is missing (DESIGN 19.1's "Not covered"); lossless WebP 1727 (2x its RGBA; cause UNVERIFIED).
- **512 MB:** every format but JPEG XL is refused by blik's ceiling, none killed.
- **The GUI** (`r7-drive.py --kit --wrap` under the same scope, the CC0 PNG, 1.5 GB cap): today's
  build is killed before its first paint; A' paints at 1389 ms, the full-size frame at 2759
  ms, idle RSS 389 MB.

The four formats that did not move are new rows, each S: T-148 HEIF's plane copy, T-149 JPEG
XL's ceiling and peak, T-150 lossless WebP's 2x, T-151 the EXIF turn's copy. Not a row: the
file's bytes stay in memory during the decode (the CC0 PNG's 1250 MB is 864 + its 385 MB file);
real PNGs this large compress far better (the owner's is 19 MB).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the image crate's `read_image` writes exactly `total_bytes()` and only into the
  slice it is given. **Would break if:** a decoder writes past w x h x 3 or pads rows; the
  byte-equal tests over six PNG kinds would catch it for PNG, not for TIFF / BMP / TGA.
  **DESIGN bet:** D-205.
- **Assumed:** the cap test's peak (max RSS of the selftest) stands for the viewer's. **Would
  break if:** the viewer holds a second copy the selftest does not (the GUI check at 1.5 GB
  says it does not, for PNG). **DESIGN bet:** D-205.
- **Assumed:** one run per cell is enough: the outcome (shown / killed) is the result, the
  peak moves by a few MB between runs. **Would break if:** a cap sits within a few MB of a
  peak; then the cell can flip between runs.

## How to verify
- `just memcap-test` (makes about 1 GB of pictures in bench/scratch/memcap once, then the
  matrix, about 3 min); `just memcap-test today=PATH` compares another build.
- `cargo test -p blik-core decode` - the widening and the byte-equal tests.
