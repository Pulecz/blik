# 0094 - Grid thumbnails from the camera preview or a scaled decode (T-050, D-109)

- **Date:** 2026-10-08
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-109, O-4, D-013
- **Done when:** thumbnails/s and peak RSS before / after on `--selftest-thumbs`, unit tests (scale
  choice, preview pick, orientation, damaged preview), then the owner's folder (H-31)

> Plain English for an owner who does not read Rust fluently.

## What + why
Until now the grid made every thumbnail the expensive way. It decoded the whole 16 MP photo
(63 MiB of pixels) and shrank it to 256 px. On the owner's 153k folder that gave 53 thumbnails
a second and a 1.9 GB memory peak (journal 0019). The owner asked whether a disk cache is worth
it at all (D-109). The ruling: first make the thumbnail itself cheap, then decide the cache by the
numbers.

A JPEG thumbnail now comes from the first source that works:
1. **The camera's own preview.** Most cameras store small copies inside the file:
   - the EXIF thumbnail, usually 160x120, too small for the grid;
   - on many cameras a bigger image listed in the MPF index (the owner's Panasonic: 1920 px).

   blik takes the smallest one that still covers 256 px and has the photo's shape. A 16:9
   preview of a 4:3 photo would show a different crop, so it is skipped. The preview is the
   camera's rendering of the picture, which is fine at thumbnail size (owner, 2026-10-08).
2. **A scaled decode.** libjpeg-turbo decodes at 1/2, 1/4 or 1/8 of the size, straight from the
   compressed data. blik takes the smallest scale that still covers 256 px.
3. **The full decode,** as before: for a damaged file, a JPEG libjpeg-turbo refuses, or every other
   format.

The photo's EXIF orientation is applied in every case.

## Measured (2026-10-08, the bench set: ten of the owner's 16 MP G80 JPEGs, release build)
The new `--selftest-thumbs` JPEG pass thumbnails up to 100 JPEGs three ways on one thread:

| source | files it served | median per thumbnail |
|---|---|---|
| full decode (before) | 10 / 10 | 65.9 ms |
| camera preview | 10 / 10 | 7.4 ms (9x faster) |
| scaled decode | 10 / 10 | 29.9 ms (2.2x) |

The preview showed the same picture as the photo's own pixels in 10 of 10. The check samples a
16x16 brightness grid, so a preview turned the wrong way or of another picture would score high.

Why the scaled decode saves less: it still reads every compressed block (the Huffman decoding).
Only the last step, turning the blocks back into pixels, gets 64 times smaller.

The 10-file set is too small for a throughput or RSS figure while scrolling.

## The owner's folder (H-31, 2026-10-08)
17250 JPEGs, the installed 0.6.23 against this build, both `--selftest-thumbs` (scratch config,
the log held counts and times only):

| | 0.6.23 (full decode) | this build |
|---|---|---|
| thumbnails while scrolling | 1077 in 42 s (26/s) | 1046 in 42 s (25/s) |
| peak RSS | 993 MB | 553 MB |

One thread, 100 of the JPEGs: full decode median 22.5 ms (100 files), scaled decode 11.8 ms (70
files), camera preview 0 files. The cameras in this folder store no preview that covers 256 px,
so nothing was compared against the photo's pixels.

What this says:
- **Memory: fixed.** The peak fell by 44 %. The scaled decode holds an eighth or a quarter of the
  pixels in flight.
- **Speed: not moved, and not explained.** Six workers at 22.5 ms each should make about 250
  thumbnails a second. 26 means each one takes about 230 ms inside the pool. The one-thread pass
  times the decode only, not the file read. Every disk here is an SSD and RAM is 91 GB, so the
  second run read from the page cache, and it was no faster. Left: a few big files the median
  hides (the pool rate follows the mean), a network mount, or something in the pool itself.
  The next step times each part inside the pool (H-32).
- **30 of 100 not scaled.** Either the photo is under 512 px on its long side (1/2 would be
  under 256) or libjpeg-turbo refused it. Not told apart yet.

## Where the pool's time goes (the tooling for H-32)
`--selftest-thumbs` now says where the time goes:
- The one-thread pass times the file read too, and prints the median, mean and 90th percentile
  of each step, with the files' size (MB) and pixel count (MP). The pool's rate follows the mean,
  and a few big files move the mean without moving the median.
- It also says why a file was not scaled: under 512 px on its long side, or libjpeg-turbo
  refused it.
- A pool line after the scroll gives:
  - how many thumbnails each source made;
  - the read and decode time per thumbnail, summed over the workers;
  - how busy the workers were.

  Busy near 100 % means the per-thumbnail time explains the rate. Busy well under it means
  the pool is waiting on something else.

The first sandbox run (2000 hard links to the ten G80 files under target/) turned up a pool
fault. It decoded 2411 thumbnails for 2000 images (next section).

## The duplicate decodes (fixed)
Every scroll step hands the pool the whole window again, nearest first. A worker skipped an id
that was already decoded, but not one another worker was still decoding. So the next free worker
took the same photo again. On the sandbox that made 2411 decodes for 2000 images. On slow files
it is worse: a photo stays in flight across several scroll steps, and every step can send one
more worker to it.
- The pool now keeps the ids in flight, and a worker skips those.
- An id that `forget` drops while it is in flight (an undo restored the file) is thrown away
  when it lands and decoded again.
- Sandbox, twice: 2000 decodes for 2000 images, with 221 and 272 skips where a worker was
  already on that id.
- The unit test `a_refilled_window_does_not_decode_an_id_twice` makes 5 decodes for 2 images
  without the fix.

The fix serves the grid in the app as well, not just the bench. On the owner's folder the
duplicates turned out rare (H-32: 0 and 14 skips). The workers always take the newest cells, and
slow files are already behind the window when the next step comes. So the fix is not why H-32
ran faster than H-31.

## Where the time went on the owner's folder (H-32, 2026-10-08)
The folder is on sshfs (`stat -f`: fuse; the owner: sshfs). This build, twice back to back:

| | run 1 | run 2 |
|---|---|---|
| thumbnails while scrolling | 1645 in 42 s (39/s) | 2490 in 42 s (59/s) |
| per thumbnail in the pool: read + decode | 125.7 + 24.0 ms | 74.1 + 23.2 ms |
| workers busy | 98 % | 96 % |
| made by: scaled / full decode | 1233 / 412 | 1981 / 509 |
| peak RSS | 544 MB | 692 MB |

- **Answer: the file read.** Six workers divided by read + decode predicts 40 and 62/s, against
  39 and 59 measured. The read is 84 % of the time in run 1. Six reads in parallel moved about
  134 MB/s (2.8 MB mean file), close to a gigabit link. The second run reads partly from the cache
  sshfs keeps.
- **The folder's files:** median 0.5 MB, mean 2.8 MB, p90 10.6 MB; 2.1 MP median, 4.7 MP p90. Small
  photos, which is why the full decode is only 21-23 ms there.
- **29 of the 100 sampled ".jpg" files had no JPEG frame header,** yet all 100 decode in
  full. I first took this for a fault in my header walk (next section). H-33 settled it: all 29
  are "not a JPEG by its bytes", other formats under a .jpg name, which the magic-byte sniff
  (T-014) decodes anyway. They are a quarter of the pool's full decodes. `blik fixext` (T-034)
  lists them as a dry run.
- **For T-015:** a cached 256 px thumbnail removes the read on every revisit. That is the case
  D-109 kept the cache for. The owner ruled to build it, off by default (D-112).

T-050 is done. The memory peak is fixed, and the speed limit on the owner's folder is the file
read, not the decode.

## The frame-header fix
H-32 found 29 of 100 JPEGs "without a frame header". Yet all of them decode in full. H-33 then
showed all 29 are not JPEGs at all (other formats named .jpg), so the walk was right about them,
and the changes below don't help those files. They stay, as cheap robustness:
- **No gate on the scaled decode.** libjpeg-turbo reads its own header. A walk of mine that
  stops early no longer costs a file its scaled decode.
- **A sturdier walk.** It skips 0xFF fill bytes before a marker (the JPEG spec allows any
  number) and resyncs on stray bytes between segments, as libjpeg does with its "extraneous
  bytes before marker" warning. The walk still sizes the camera preview check.

The selftest now says why the walk stops:
- found after stray bytes;
- not a JPEG by its bytes (another format under a .jpg name; the magic-byte sniff of T-014
  still decodes it);
- cut short;
- scan before the header.

The next owner run (H-33) shows which one it was.

## Concepts explained
- **MPF (Multi-Picture Format).** A CIPA standard: an index in an APP2 segment listing extra JPEG
  images appended after the main one. `check::mpf_images` already read it for `blik check`
  (journal 0060); the thumbnailer now reuses it.
- **`Cow` (copy on write).** `previews` returns a mix: the MPF previews are slices of the file
  already in memory (borrowed, no copy), and the EXIF thumbnail is a copy, because the EXIF reader
  owns its own buffer. `Cow<[u8]>` holds either, so one list serves both.

## Key files walked
- `crates/blik-core/src/jpeg_thumb.rs` (new):
  - `thumb`, with `preview_thumb` / `scaled_thumb` for the selftest;
  - `sof_size`, `previews`, `embedded`, `scale_for`, `difference`.
- `crates/blik-core/src/thumbs.rs`: `decode_thumb` reads the file once, tries `jpeg_thumb`, then the
  full decode.
- `crates/blik-core/src/check.rs`: `mpf_images` is now crate-visible; `with_mpf` builds the test
  files.
- `crates/blik/src/main.rs`: `selftest_jpeg_sources`, part of `--selftest-thumbs`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** an MPF preview is stored turned the same way as the photo, so the photo's EXIF
  orientation applies to it. **Would break if:** a camera stores the preview already upright.
  Portrait photos would then show sideways in the grid. **Check:** the selftest's "differ"
  count. The bench set has no portrait photo, and the owner's folder (H-31) has no previews at
  all. UNVERIFIED.
- **Assumed:** a preview whose shape matches within 2 % shows the same framing. **Would break
  if:** a camera crops its preview a little. The grid would show a slightly different crop.
  Harmless at 256 px.
- **Assumed:** the camera's rendering is close enough to the file. **Would break if:** the photo
  was edited later and the editor kept the old preview. The grid then shows the photo before the
  edit. blik's own rotate drops nothing, but strip / recompress keep the MPF block (D-075).
  **DESIGN bet:** D-109. The difference check makes such files countable.
- **Assumed:** decoding thumbnails smaller removes the memory peak. HELD on the owner's folder
  (H-31): 993 -> 553 MB.
- **Assumed:** the decode limits the grid's thumbnail rate. BROKEN on the owner's folder (H-31):
  the decode halved and the rate stayed at 25-26/s. What limits it is UNVERIFIED (H-32).

## How to verify
- `just test`: `jpeg_thumb::tests::*` (8 tests), `thumbs::tests::a_refilled_window_does_not_decode_an_id_twice`.
- `blik --selftest-thumbs bench/images/g80-jpeg`: the source lines above.
- The owner: `sh h31.sh <folder>` (H-31). It runs the installed 0.6.23 and this build on the
  same folder, with counts and times only.
