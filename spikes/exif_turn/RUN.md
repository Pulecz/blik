# S26 - exif_turn: RUN

**Risk (T-151, journal 0188):** a JPEG whose EXIF says "turn 90 degrees" (orientation 6 or 8,
what phones write) is decoded, then turned by `exif::apply_orientation` with `image::imageops`
into a new buffer: both are alive at once. A 216 MP turned JPEG peaks at 1749 MB against 924
upright and is killed under a 1.5 GB cap. Orientations 5 and 7 make three buffers
(`rotate90(&flip_horizontal(&buf))`). Flips and 180 can turn in place; 90 and 270 have no
measured cheap way.

**Criterion (written before the run, the plan of 2026-10-26):** an option is built in T-151 when
its peak is <= RGBA + 15 %, its time <= 1.3x today's decode + turn, and its pixels equal today's
(for (b): the largest difference stated, at most 2 levels). If none meets that, the options
with their numbers go to the owner and 5-8 stay as today.

**The ways** (`src/main.rs`, all for orientation 6, a clockwise turn):
- (a) `today`: libjpeg-turbo decodes to RGBA, `image::imageops::rotate90` makes the turned copy.
- (b) `lossless`: libjpeg-turbo's lossless ROT90 of the file (`trim`), decoded straight into
  the final buffer at an offset; the rows the transform trimmed (a height not a multiple of
  the 16-row MCU) are decoded from the original with a cropping region and turned into the
  left columns.
- (c) `inplace`: decode, then turn the buffer in place by following the permutation's cycles,
  a bitmap (1 bit per pixel) marking the pixels already moved.
- (d) `strips N`: N horizontal strips of whole MCU rows, each decoded by its own cropped
  libjpeg-turbo decode (`tj3SetCroppingRegion`) into one strip buffer, then turned into the
  final buffer 16 rows at a time (each output row gets 64 contiguous bytes). Every cropped
  decode reads the file from its start, so the time grows with N.
- The GPU turning the texture is costed from blik's code only (RESULTS.md), not run.

**Pictures:** memcap-test's 216 MP turned JPEG (12000 x 18000, orientation 6; both sides are
multiples of 16, so (b) trims nothing) and `make-pictures.sh`'s CC0 camera photo cropped to
4859 x 3643, orientation 6, twice: 4:4:4 (vips's default at Q 90; 8-row MCUs, (b) trims 3
rows) and 4:2:0 as phones write it (16-row MCUs, (b) trims 11 rows). The 216 MP one is 4:4:4.

**What the session runs** (from the repo root, on a quiet box: `marker.py` free, load1 < 1):
```
python -I ../bench_kit/tools/marker.py
cargo build --release --offline --manifest-path spikes/exif_turn/Cargo.toml
python -I scripts/memcap-test.py --make
sh spikes/exif_turn/make-pictures.sh
python -I ../bench_kit/tools/marker.py plan --start "S26 exif_turn timed runs"
python -I ../bench_kit/tools/busy.py -- sh spikes/exif_turn/run.sh bench/scratch/s26/cc0-camera-02-4859x3643-444-turned.jpg
python -I ../bench_kit/tools/busy.py -- sh spikes/exif_turn/run.sh bench/scratch/s26/cc0-camera-02-4859x3643-420-turned.jpg
python -I ../bench_kit/tools/busy.py -- sh spikes/exif_turn/run.sh bench/scratch/memcap/jpg-turned/cc0-216mp-turned.jpg
python -I ../bench_kit/tools/marker.py plan --end
```
- `run.sh PICTURE`: 3 rounds of every way (strips at 4, 8 and 16), each its own process under
  `/usr/bin/time` (peak RSS); the binary prints its own ms (the file read excluded), a checksum
  and VmHWM. Then `compare`: each way against (a), differing pixels and the largest difference.

Results: RESULTS.md, logs in results/.
