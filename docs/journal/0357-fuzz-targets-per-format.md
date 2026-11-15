# 0357 - Fuzz targets per format, 15 minutes each, 25 of 26 planted crashes found (T-295)

- **Date:** 2026-11-14
- **Commits:** (this) fuzz/ (the crate, 26 targets), scripts/fuzz-run.py, the justfile's
  fuzz parts; e65acc5 (T-316, the crash the runs found)
- **Tier:** 2 (a new crate outside the package, the security work of T-107)
- **Decisions:** D-319 (cargo-fuzz in `fuzz/`, RUSTC_BOOTSTRAP=1); D-171 (a security audit
  before 1.0)
- **Done when:** (T-295) fuzz/ with a target per entry point, each run 15 min with
  `-use_value_profile=1` and no open crash, a planted crash caught in each target's budget,
  the runs in a journal entry

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A fuzzer feeds a function millions of made-up inputs and watches for a crash, a hang or a
runaway allocation. libFuzzer, the one cargo-fuzz drives, is coverage-guided: it keeps an
input that reached code no earlier input reached and mutates the kept ones further. blik
opens files from anywhere, so every function that reads a stranger's bytes gets a target:
its own parsers (EXIF, the JPEG header walk, RAW previews, XMP, ComicInfo, the control
socket's lines, config.toml, LUTs, URLs) and its wrappers of the C decoders (libjpeg-turbo,
libwebp, libheif, libjxl, libarchive) and the Rust ones (the image crate, resvg).

How do we know a 15-minute run is long enough to find anything? Each target is also built
with a planted crash: it panics when the input starts with the three bytes `PLT`. A run that
does not find that in its budget proves little about the real code. This is the Rust KB's
cargo-fuzz lesson; auditer checks its own fuzzing the same way (auditer C-15).

The first runs (earlier on 2026-11-14) found two real defects, both fixed in 0.6.102:
- T-298: a 72-byte GIF asked 2.2 GB, and animations were not held to the ceiling (journal
  0347);
- T-299: libjpeg-turbo and libwebp allocated past the ceiling (journal 0349).

Twelve of the fifteen targets found their planted crash, after 46,167 to 2,411,286 inputs
(comicinfo the fewest, url the most). Three did not, in 900 s each:
- `check` (4.29M inputs);
- `image` (6.12M);
- `libheif` (1.96M).

They were the targets that covered several formats at once: the first byte picked the
format. Their corpora (the kept inputs) grew to 6.4k-10.2k and their features (the distinct
pieces of coverage) to 26k-37k. The search spread over every format, and the planted branch
was one feature among tens of thousands.

## The split
The owner ruled on 2026-11-14: split those three per format and run them here. That gives 13
targets:
- `image_png`, `image_gif`, `image_bmp`, `image_tiff`, `image_svg`, `image_sniff` (a file
  without an extension);
- `check_jpeg`, `check_png`, `check_webp`, `check_gif`, `check_bmff`;
- `libheif_decode`, `libheif_profile`.

`lut` was added too. The `config` target already reached the LUT parser, but shared its time
with config.toml and colour values.

blik picks a decoder by the file's first bytes (its "magic"), not by the name's extension
(decode.rs `backend_for`, check.rs `sniff`). A target named "png" that only passed the
extension "png" would still wander into every format. So:
- each format's target puts that format's magic in front of an input that lacks it
  (`with_magic` in fuzz/src/lib.rs); a seed file that already has it stays as it is;
- the SVG and HEIF targets skip an input blik would hand to another decoder
  (`stays_on`). Without it, image_svg's corpus filled with GIFs, and a profile of its corpus
  replay showed 29 % of the time in the GIF decoder.

The old corpora of 21k inputs were sorted into the new targets by their magic.
scripts/fuzz-run.py now:
- starts the next target as soon as a slot frees (a planted run ends at its find), where it
  used to wait for the oldest run;
- writes a 1x1 GIF, a 1x1 BMP, a small SVG and a small LUT as seeds, since testdata has
  none.

## Measured
All runs were 900 s per target with `-use_value_profile=1` and a 256 MB decode ceiling
unless said, at most 22 cores at once on this PC (the owner's ruling), from
fuzz/work/*.log:
- Run 1, the 13 new targets, real: no crash in any. Inputs per target: check_gif 0.10M,
  image_gif 0.16M, libheif_decode 0.35M, check_bmff 0.57M, image_sniff 1.82M, image_png
  2.04M, check_jpeg 2.22M, image_svg 2.51M, image_bmp 3.14M, image_tiff 3.46M, check_png
  15.0M, libheif_profile 19.5M, check_webp 19.6M.
- Run 1, planted: 9 of 13 found it, within 3 s (check_png) to about 5 min
  (libheif_profile). 4 did not: image_gif (0.11M inputs), check_gif (0.23M), image_svg
  (2.22M), libheif_decode (2.22M).
- The GIF targets ran about 150 inputs a second. The cost was the GIF decoder filling each
  frame's canvas pixel by pixel (`ImageBuffer::from_fn` in the image crate's
  `GifFrameIterator`, 28 % of a profiled replay), on canvases up to the ceiling.
  image_gif's corpus of 1,371 inputs replays in 3.42 s at 256 MB, 1.72 s at 16 and 0.11 s
  at 4. The GIF targets now run under a 4 MB ceiling (`init_mb(4)` in the two
  targets, so auditer's runner gets it too; the runs here set it through the runner first,
  the same 4 MB). A larger canvas is refused by the ceiling's check, which the run
  still covers; the frame code is the same at any size.
- Run 2, the four that missed, with the 4 MB GIF ceiling and the SVG / HEIF skip:
  - planted: check_gif found it in 6 s, image_gif in 19 s, libheif_decode in 20 s;
    image_svg did not, in 20.1M inputs at 22,000 a second;
  - real: image_gif 1.59M inputs and check_gif 3.10M (ten and thirty times run 1's),
    image_svg 19.6M, no crash. libheif_decode crashed at 354 s: T-316, below.
- Run 3, libheif_profile with the HEIF skip: no crash in 23.4M inputs; planted found in 54
  s.
- Run 4, lut: no crash in 58.3M inputs (the config target's three parsers had 3.6M
  together); planted found in 3 s.
- Run 5, libheif_decode after T-316's fix: no crash in 10.3M inputs; planted found in 62 s.
- The twelve kept targets ran their 900 s with no crash earlier the same day:
  - turbojpeg and libwebp at 11:51-12:06, after T-299's fix (4ab0e90, 11:45);
  - the other ten at 11:19-11:34.

  Since then only the SVG path changed (T-300), and image_svg covers it.

## T-316, the crash the split found
The grid's own size in a HEIF said 0 wide, while its picture said 200 x 130. blik's tile
path then:
- checked 0 x 130 against the ceiling (0 bytes, so it passed);
- made an empty buffer;
- cut it into bands of `tile height x 0 x 4` bytes. Rust's `chunks_mut` panics on a chunk
  size of 0.

In blik the decode runs inside `catch_unwind`, so nothing crashed. The open said "the
decoder crashed on it (chunk size must be non-zero)", since the tile path shipped in 0.6.54.
Now a grid 0 wide or high takes the whole-picture path. libheif refuses this file there with
its own words ("Image reference cycle"). The fuzzer's 1,326-byte input is
testdata/fuzz-grid-zero-width.heic, and its test fails without the guard.
On the 0.6.104 package (H-147, 2026-11-15) `blik convert` on that file printed no panic
line and libheif's "Image reference cycle" once, and wrote nothing; the same script
replayed on 0.6.103 printed the panic.

## image_svg, unproven
image_svg found no crash in 19.6M + 2.5M inputs. But it never found its planted one either.
Its planted corpus reached inputs starting with `P` 18 times and `PL` twice, never `PLT`.
Speed was not the cause (22,000 inputs a second): resvg's parser has a large space of
coverage, and libFuzzer spends its time there. Its planted run reached 26,731 features in
900 s; the real runs of image_png and check_png reached 16,675 and 10,430. So a clean
image_svg run proves less than the others. T-317 holds it, and auditer is asked for a longer
run.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Coverage-guided fuzzing:** the compiler adds a counter to every branch; libFuzzer keeps
  an input that moves a counter no other input moved. The value profile
  (`-use_value_profile=1`) also counts how close a comparison came, so a fuzzer can climb a
  multi-byte check one byte at a time.
- **Why the C libraries are fuzzed blind:** only code compiled for the fuzz build gets those
  counters. libheif, libjpeg-turbo, libwebp, libjxl and libarchive are the system's own
  copies, so libFuzzer sees blik's wrapper around them, not their insides. With the skip,
  libheif_decode's coverage fell from 4,814 to 998 branches: most of what it had counted
  was other formats' Rust code. Their own projects fuzz their insides.
- **`Cow` (copy on write):** `with_magic` returns the input as it is when it already starts
  with the magic, and a new buffer only when it must add it.

## Key files walked
- `fuzz/src/lib.rs`: `plant`, `init` / `init_mb` (the ceiling), `with_magic`,
  `stays_on`.
- `fuzz/fuzz_targets/*.rs`: one entry point each.
- `scripts/fuzz-run.py`: `SEEDS`, `WRITTEN`, `seed`, `start`, `finish`, the slot
  workers.
- `crates/blik-core/src/heif_tiles.rs`: `Opened::tiling` (T-316's guard).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a target that finds a planted 3-byte crash within its budget would find a
  real crash of that depth. **Would break if:** real bugs sit behind longer checks (a
  checksum, a 4-byte tag in a deep box). The plant is a floor, not a proof.
- **Assumed:** a 4 MB ceiling hides no GIF defect. **Would break if:** a bug needs a canvas
  over 1M pixels to show. The size check above it still runs, and the frame code has no
  size-dependent branch.
- **Assumed:** the SVG / HEIF skip loses nothing. **Would break if:** blik's dispatch and
  `check::sniff` disagree on a file. The skip uses `sniff`; an input both would send to SVG
  or HEIF is fuzzed.
- **Not proven:** image_svg (above). The C decoders' insides (blind, above).

## How to verify
- `python -I scripts/fuzz-run.py --plant --seconds 900 --jobs 9` (every target, about 30
  min; image_svg's line is the known miss).
- `just fuzz` (900 s a target, 8 at once by default).
- `cargo test -p blik-core --features heif --lib a_grid_zero_wide`.
