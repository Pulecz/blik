# 0050 - `blik shrink` and `blik convert`: the first batch commands

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-064, D-067, D-069 (D-054, D-019)
- **Tag:** v0.6.5 -> 05ddcaf (owner package test H-12, 2026-10-07)
- **Done when:** both commands run headless with `-o DIR` required; sources byte-identical;
  no file in DIR ever replaced; photos upright with Orientation 1; metadata kept as far as
  the format can (losses counted); animated skipped unless `--first-frame`; never enlarges;
  an image that already fits is copied byte for byte; `--max-size` met or refused loudly;
  `--fill` exact; summary + exit codes; tests on generated images + a CLI test; pure-Rust
  build tested.

> Plain English for an owner who does not read Rust fluently.

## What + why
v0.7's first slice: two commands that make NEW files from photos without opening a window.
`blik shrink -o DIR photos/` writes copies whose long edge is at most 2048 px (JPEG quality
85); `blik convert -o DIR --to avif photos/` writes the same pictures in another format. The
owner ruled the scope (D-064), the defaults and the folder layout (D-069): a folder given
with `-r` keeps its subfolders under DIR. The GUI key for the same operations is the next
slice, because writing over the image on screen is the riskier path.

Three rules carry the data safety. The sources are only read - the code never opens them for
writing. A file that already sits in DIR is never replaced: the new one becomes `name
(1).jpg`, and the file is created with "create, and fail if it exists" semantics, so even
two workers racing for one name cannot overwrite each other (D-019). And a run that hits a
broken file says so: that file is reported on stderr and the exit code is 1, while the rest
still finish.

What "keep all metadata" (D-067) means per format: a JPEG output takes every metadata
segment of a JPEG source verbatim (EXIF, ICC colour profile, XMP, IPTC, comments); PNG and
WebP take EXIF + ICC; AVIF takes EXIF only. Whatever a format cannot hold is named per file
and counted in the summary - never dropped silently. GPS-only stripping is not here yet; it
comes with the strip command (T-032).

An image that already fits, in the same format, upright and within any `--max-size`, is
copied byte for byte instead of re-encoded: re-encoding a JPEG that needed no change would
only lose quality.

## Concepts explained
- **Workers.** `std::thread::scope` starts N threads that take the next image from a shared
  counter until none are left; the scope guarantees all threads finish before the function
  returns. No new library. Default N = up to 4: each worker holds a full-size picture.
- **Decode upright, write upright.** blik decodes with the EXIF rotation applied, so the
  pixels written are already the right way up; the carried EXIF gets Orientation = 1 or
  every other viewer would rotate them a second time.
- **Lanczos3 vs Box.** The viewer shrinks with a cheap Box filter (a display copy is thrown
  away); files written for keeps use Lanczos3, the sharper filter libvips and ImageMagick
  use, with transparency handled so hidden colour under clear pixels does not bleed.
- **`--max-size` as a search.** JPEG / AVIF quality is searched between the requested
  quality and 30 by halving the range (at most 7 encodes). If even quality 30 is too big,
  that file is not written and the message names the size reached.

## Key files walked
- `crates/blik-core/src/batch.rs` - `plan` (inputs -> items + output folders), `run`
  (workers), `process` (one image), `write_new` (never-overwrite write), `Summary`.
- `crates/blik-core/src/encode.rs` - `encode` (jpeg via libjpeg-turbo or the pure-Rust
  encoder, png, webp lossless, avif), `Meta::read` (source metadata).
- `crates/blik-core/src/jpeg_meta.rs` - JPEG metadata bytes, moved out of the `turbo`-only
  edit code so every build has them; EXIF / ICC extract and rebuild.
- `crates/blik/src/cli.rs` - flags over the `[batch]` config, summary, exit codes.

## Measured (synthetic, this rig, release build, 2026-10-07)
20 generated 4000x3000 JPEGs (3.9 MB each, ImageMagick plasma), `blik shrink`: 0.58 s wall
with the default 4 workers (513 MB peak RSS), 1.68 s with 1 worker (141 MB), 0.46 s with 8
(866 MB) - 4 is the default for memory, not speed. 77.1 MB -> 8.5 MB. `blik convert --to
avif` of the 20 shrunk 2048x1536 files: 7.1 s at avif_speed 4, 6 and 8 alike (2.4 MB out),
2.2 s at speed 10 (2.6 MB); default stays 6. exiftool on an orientation-6 source: output
1536x2048, Orientation normal, Make kept. Sources' sha256 unchanged after every run. Owner's
package test (H-12, 10 of their own photos, aggregate only): sources' sha256 unchanged;
shrink 10 written, 62.4 MB -> 4.5 MB; convert to AVIF 10 written, 4.5 MB -> 2.1 MB in 3.2 s
wall - rav1e threads on every core (about 20 at once) although `-j` is 4: `-j` counts
images, not encoder threads (owner: leave it). Outputs looked right in blik.

## After the package test
The owner's run printed one "XMP/IPTC/comments not carried" line per photo - ten lines
saying the same thing, and on a folder of a thousand the summary would scroll away. The
summary now counts losses per kind (`not carried: ICC 2, XMP/IPTC/comments 10`) and `-v`
lists the files; failures still print per file. `--help` also says that an AVIF encode uses
every core by itself, so `-j` counts images, not CPU (owner: leave it that way).

## Side fix
The pure-Rust build (`--no-default-features`) could not compile blik-core's tests: the JPEG
edit tests used libjpeg-turbo without a feature gate. They are gated now, and the PNG undo
tests no longer depend on a turbo-only helper - so 173 tests run in that build.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 4 workers fit any machine blik targets (about 130 MB each at 12 MP). **Would
  break if:** 50 MP files on a small-RAM box - `-j 1` / `[batch] jobs` is the lever; the
  slow-box check (R-7, H-4) should include a batch run. **DESIGN bet:** D-069.
- **Assumed:** zune-jpeg (the decoder) and libjpeg-turbo agree on what a damaged JPEG is.
  **Would break if:** a truncated file decodes "fine" with grey padding and gets shrunk
  without a word - exactly what spike S12 / `blik check` (T-033) examine. **DESIGN bet:**
  D-064.
- **Assumed:** ravif's AVIF without ICC is acceptable for web copies. **Would break if:**
  wide-gamut sources look washed out as AVIF - the summary already counts the loss; the fix
  is the v0.9 colour work (T-041). **DESIGN bet:** D-067.

## How to verify
- `make test` (batch, encode, jpeg_meta, config `[batch]`, `tests/cli_batch.rs`); `cargo
  test -p blik-core --no-default-features`.
- Owner (H-12): `blik shrink -o /tmp/shrunk <a photo folder>` - read the summary line, open
  a few outputs, and check the sources did not change.
