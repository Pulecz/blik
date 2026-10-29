# 0194 - EXIF flips and 180 in place, one buffer fewer for 5 and 7 (T-151)

- **Date:** 2026-10-29
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-205 (one buffer per picture); S26 FAIL (journal 0192)
- **Done when:** 2 / 3 / 4 turn in place; every orientation 1-8 is byte-equal to today's
  `apply_orientation` on odd-sized pictures (tests). 5-8: the option S26 finds within its bar is
  built; if none meets it, the options go to the owner and 5-8 stay as today.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What changed
`exif::apply_orientation` used to build a new picture for every EXIF orientation, and for 5 and
7 two new ones (a mirrored copy, then a turned copy of that). Now:
- **2 (mirror), 3 (180), 4 (upside down)** happen inside the decoded buffer: reversing the
  pixels of each row, reversing all pixels, swapping rows top with bottom. No second picture.
- **5 and 7** mirror inside the buffer first, then turn into a new one: two pictures at the
  peak instead of three.
- **6 and 8** (what phones write for portrait photos) are as before: S26 found no way to turn a
  quarter without a second picture that stays within 1.3x the time.
A test runs every orientation (and the unknown values 0 and 9) on seven picture sizes, odd and
even sides, a single row, a single column, one pixel, and compares byte by byte with what the old
code (the image crate's functions) gives.

## Measured
`scripts/memcap-test.py` (B-33) on the 216 MP JPEG, this build against 817c4fd, with copies of
it tagged orientation 3 and 5 (`--extra`, folders made by hand in bench/scratch/memcap-extra):
- **orientation 3:** peak 1748 -> 926 MB, the same as upright; shown under a 1 GB cap where
  817c4fd is killed;
- **orientation 5:** 817c4fd is killed even under 2 GB (three pictures); this build shows it at
  1750 MB;
- **upright and orientation 6:** unchanged (926 and 1750 MB).
Times ran while another project's podman jobs loaded the box (load1 8-12); they read no slower
(orientation 3: 518 against 591 ms) but are not results.

## What the owner decides (T-154)
The quarter turns stay at twice the picture. S26's options, measured on the same 216 MP JPEG:
keep today's (2.06x, 652 ms); decode in 4 strips and turn each into place (1.31x memory, 1.67x
time; on a phone photo 1.34x and 1.22x); or a spike for a decode that hands over 16 rows at a
time (one pass, RGBA plus 16 rows; unmeasured; needs the libjpeg interface beside TurboJPEG).

## Assumptions and risks
- **Assumed:** the in-place flips are no slower than the image crate's copying ones; they touch
  each pixel once, sequentially. **Would break if:** a measurement on a quiet box shows
  otherwise (the run above was loaded).
- **Risk:** a picture whose buffer length does not match its size returned an empty image before
  and still does (tested); nothing else reads it.

## How to verify
- `cargo test -p blik-core exif` (`every_orientation_equals_imageops_on_odd_sizes`).
- The memcap command above; `exiftool -Orientation#=3` on a copy of a big JPEG for the extra
  folder.
