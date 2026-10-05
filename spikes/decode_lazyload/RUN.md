# S2 - decode + lazy-load: RUN

## Risk this answers
DESIGN principle 1 ("open-to-pixels fast") and principle 2 ("riffle, do not click").
Concretely:
- How long from `blik photo.jpg` to decoded pixels for the owner's real images?
- Is EXIF orientation available so images show right-side-up?
- How fast can a real folder be scanned (path list only, no decode)?
- Can a dedicated background thread decode neighbors fast enough that "next" is instant
  (swayimg's read-ahead model)?

## Prerequisites
- Rust (1.98 ok). First build fetches crates: image, kamadak-exif, walkdir.
- One or more real image folders. Pick a small one and a big one (thousands of files).

## Commands (run these; they are cheap and read-only on your images)
```
cd spikes/decode_lazyload

# build once
cargo build --release

# single file - open-to-pixels + EXIF orientation
./target/release/blik-spike-s2-decode-lazyload /path/to/one/photo.jpg

# a folder - scan time + first-image latency + sequential vs threaded-prefetch of the first
# N
./target/release/blik-spike-s2-decode-lazyload /path/to/photos 8

# COLD vs WARM cache matters. Run the folder command twice: the first hits disk (cold),
# the second hits the OS file cache (warm). Record both.
# To force cold on Linux (optional, needs your own root action; NOT for Claude to run):
#   echo 3 | sudo tee /proc/sys/vm/drop_caches
```

## Pass/fail budget (decide PASS/FAIL against these in RESULTS.md)
- open-to-pixels, warm cache, typical JPEG (a few MB): < 100 ms. (Stretch: < 50 ms.)
- scan of ~10k files: < 1 s.
- threaded prefetch keeps up: average decode/image is smaller than a comfortable browse
  interval (say < 150 ms/image on the machine), so the read-ahead thread stays ahead of
  next/next/next.
- EXIF orientation is readable on images that have it.

Results go in RESULTS.md.
