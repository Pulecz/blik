# S25 - heif_tiles: RUN

**Risk (T-148, journal 0188):** blik opens a HEIF by letting libheif decode the whole picture,
then copying its rows into blik's own buffer (`decode_heif`, `copy_rgba8_plane`). Both copies
are alive at once: a 216 MP grid HEIF peaks at 1862 MB and is killed under a 1.5 GB cap.
libheif 1.19+ can decode one tile of a grid at a time (`heif_image_handle_get_image_tiling`,
`heif_image_handle_decode_image_tile`), so the tiles could go straight into blik's buffer. The
unknowns: whether several threads may decode tiles of one handle at once, whether the pixels
equal the whole decode (colour conversion per tile, at the tile edges), and the speed against
libheif's own parallel grid decode.

**Criterion (written before the run, the plan of 2026-10-26):** PASS when, on the 216 MP grid
HEIF (2048 px tiles) and on the camera-sized grid HEIC (512 px tiles):
- tiles decoded into one RGBA buffer peak at <= RGBA + 10 %;
- the median time is <= 1.1x libheif's whole decode at both sizes;
- the pixels equal the whole decode, or differ only on tile-edge pixels (count and max stated);
- concurrent tile decodes on one handle are stable over 20 runs (equal checksums, no crash).

The plan named a "12 MP" camera HEIC; the CC0 camera photos are 4864 x 3648 (17.7 MP), so the
camera picture is 17.7 MP.

**What the session runs** (from the repo root, on a quiet box: `marker.py` free, load1 < 1):
```
python -I ../bench_kit/tools/marker.py
cargo build --release --offline --manifest-path spikes/heif_tiles/Cargo.toml
python -I scripts/memcap-test.py --make
sh spikes/heif_tiles/make-pictures.sh
python -I ../bench_kit/tools/marker.py plan --start "S25 heif_tiles timed runs"
python -I ../bench_kit/tools/busy.py -- sh spikes/heif_tiles/run.sh bench/scratch/s25/cc0-camera-01-grid512.heic
python -I ../bench_kit/tools/busy.py -- sh spikes/heif_tiles/run.sh bench/scratch/memcap/heif/cc0-216mp.heic
python -I ../bench_kit/tools/marker.py plan --end
```
- `make-pictures.sh`: `heif-enc --cut-tiles 512 -q 80` on bench/images/public-camera's
  cc0-camera-01.jpg (10 x 8 tiles). The 216 MP one is memcap-test's (`heif-enc --cut-tiles
  2048 -q 80 -p preset=ultrafast`, 6 x 9 tiles).
- `run.sh PICTURE`: 3 rounds of `whole`, then `tiles` (one shared context) and `tilesctx` (a
  context per worker, added after the first pass showed one context decoding one tile at a
  time) on 1, 2, 4 and 8 threads, every decode
  in its own process under `/usr/bin/time` (peak RSS); the binary prints its own ms (the file
  read excluded), a checksum of the RGBA bytes and VmHWM. Then `diff` (both decodes in one
  process; a differing pixel is "on an edge" when it sits in a tile's first or last row or
  column) and 20 `tilesctx` runs on 8 threads, whose checksums must all be equal to `whole`'s.
- The binary (`src/main.rs`) has its own `extern "C"` block for the sixteen libheif calls; no
  crate.

Results: RESULTS.md, logs in results/.
