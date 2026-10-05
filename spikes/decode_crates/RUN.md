# Decode-crate spike (v0.4.2 perf core): RUN

## Risk this answers
DESIGN O-8 (decode-to-fit) and O-13/O-14 (journal 0024): before blik caches neighbours at
fit size, which SCALER can afford to run per image on the prefetch worker, and is the
decoder blik ships (image 0.25: zune-jpeg for JPEG, png for PNG) the right one, or does
libjpeg-turbo's DCT scaling / zune-png buy enough to justify a second backend behind the
`Decoder` trait (crates/blik-core/src/decode.rs)?

## Prerequisites
- Rust 1.98; system libjpeg-turbo 3.2 (`pkg-config --modversion libturbojpeg`); first build
  fetches png, zune-png, zune-jpeg, turbojpeg, fast_image_resize.
- The bench fixtures in `bench/scratch/img-g80-jpeg/` and `bench/scratch/img-pics2/` (made
  by `python3 bench/bench.py --preflight`; any JPEG / PNG works).

## Commands (headless, read-only, ~15 s)
```
cd spikes/decode_crates
cargo build --release
R=../../bench/scratch
./target/release/decode-spike --runs 20 --fit 3440x1416 \
  "$R/img-g80-jpeg/P1260112.JPG" "$R/img-g80-jpeg/P1260713.JPG" \
  "$R/img-pics2/Screenshot 2026-08-15 at 20-03-54 a tall page.png" \
  "$R/img-pics2/Screenshot 2026-08-22 at 13-13-44 a wide page.png"
```
Each row = median / p95 of 20 timed runs after two warm-ups, single thread, same bytes in
memory (no file I/O in the timing). `--fit WxH` is the draw region the scale step targets.
Results: RESULTS.md.
