# 0096 - The bench image sets: sizes, formats, 10,000 files (T-022, D-114)

- **Date:** 2026-10-08
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-114, D-113, D-049, D-063
- **Done when:** owner-ruled set list (2026-10-08: "download different images, sizes, and formats"),
  generator script, SET.toml files, the panel-idle mode, all used by a ~10 minute check run; the
  long run is its own session (D-113)

> Plain English for an owner who does not read Rust fluently.

## What + why
Until now the bench had two sets of the owner's own files: ten 16 MP camera JPEGs and three
screenshots. Its "10,000-file folder" was 10,000 hard links to those ten JPEGs, so every
"file" was already in memory, which flatters every viewer. A v1.0 comparison on that would
say little about big photos, other formats or a real big folder.

T-022 adds three sets built from public photos:
- **`jpeg-sizes`:** real camera JPEGs from 1 MP to a 162 MP panorama, a progressive JPEG,
  and one tagged "turn 90 degrees" (EXIF orientation 6).
- **`formats`:** ONE 12 MP photo saved in every format blik reads: JPEG, PNG 8- and 16-bit,
  WebP lossy and lossless, AVIF, HEIC, JPEG XL (also as a lossless repack of the JPEG), TIFF
  and BMP. The pixels are the same, so any time difference is the decoder's. Plus real
  animated GIFs, an animated WebP, two SVGs, a transparent PNG and a 96 MP PNG.
- **`many-10k`:** 10,000 different JPEGs of 1-4 MP, cut from 20 photos at varied crops,
  scales and qualities. The median is about 2 MP, like the owner's own big folder (H-31).
  `--gallery` now copies these instead of linking ten files.

## How the files are made
- **`bench/fetch.py`** downloads 32 public photos from Wikimedia Commons featured pictures,
  all CC0, public domain, CC BY or CC BY-SA. `bench/images/SOURCES.toml` (tracked) pins each
  one's address, the SHA-1 Commons reports, its license and author. The files themselves are
  gitignored and never redistributed.
  - Wikimedia rate-limits bulk downloads: after nine files a second apart it answered
    HTTP 429 with "Retry-After: 600". fetch.py now waits 60 s between files and honours that
    header.
- **`bench/make-sets.py`** builds the sets with the local encoders (vips, ImageMagick,
  avifenc, heif-enc, cjxl, exiftool). It's deterministic: a fixed random seed for the
  10,000 crops, and `--check` rebuilds a set in scratch and compares the bytes.
- **`just bench-decode`** (NEW `blik --selftest-decode <dir>`) decodes every file of every
  set with no window. It prints per-format counts (ok, damaged, failed) and times, and no
  file names. It is the check that would have caught T-001, where every HEIF/AVIF was
  refused for three releases.
  - **It caught one at once:** `cargo build --release -p blik`, the command bench/README gave
    for the bench's blik, builds without the package's `heif` feature, so HEIC and AVIF
    failed. `just bench-build` now builds with the package's feature list. The older bench
    runs only used JPEG, PNG and WebP, so their numbers stand.
- **`bench.py --panel-idle`** (D-049): on the idle runs, blik's folder-tree panel is opened
  (key `t`, focus-guarded) and the idle CPU is sampled again. Viewers without a
  `panel_key` in viewers.toml get no panel rows.
- bench.py also copies TIFF, BMP and SVG into the scratch now.

## Measured (2026-10-08)
**The sets:**

| set | files | size | note |
|---|---|---|---|
| `_sources` (downloads) | 32 | 385 MB | all SHA-1 and SHA-256 checked |
| `jpeg-sizes` | 9 | 177 MB | 1 MP to 162 MP |
| `formats` | 19 | 207 MB | 12 MP x 11 codecs + animations, SVG, alpha, 96 MP PNG |
| `many-10k` | 10,000 | 4.5 GB | a 200-file sample: median 2.05 MP, range 1.0-4.0 MP, median file 0.36 MB |

- **Deterministic:** `--check` rebuilt `jpeg-sizes` 9 of 9 and `formats` 19 of 19 byte-identical.
  The first `formats` check found 18 of 19: ImageMagick stamps the write time into the
  16-bit PNG, now excluded. `many-10k` was not rebuilt (10,000 files); its seed is fixed.
- **`just bench-decode`:** 10,041 files, 0 failed, 0 damaged, in 82 s, every format in every set.

**The check run** (blik + swayimg + qView on DP-1, N = 1-3, tag `t022check`, load gate
overridden: these are not published numbers):
- Every set opened in all three viewers. The next key reached `second`, no sandbox drift, and
  no focus-guard failure.
- **n/a cells:** qView never shows the AVIF file ("no image content within 60 s"). That is the
  "a viewer without a format = n/a" case, now recorded. swayimg crashed once (SIGSEGV)
  opening the 10,000-file gallery and was relaunched by the harness.
- **`--panel-idle`:** blik idle CPU with the folder tree open, 0.0 %.
- **D-110 checked in passing:** blik's idle VRAM was 138 MB with the default config, against
  285 MB for 0.6.23's big blocks. The new default takes effect outside the bench seeds.
- **Two harness faults found and fixed:**
  - `panel_key = "t"` had no evdev name in `Keys.NAMES`, and the first run crashed at the
    first panel key. The viewer table's keys are now checked against `Keys.NAMES` when it
    loads.
  - **The gallery deadlocked blik.** `--verbose` prints the whole resolved list (439 KB for
    10,000 files) before the window maps. The harness read blik's stdout pipe (64 KB buffer)
    only after the window appeared, so blik blocked on its own output: "no window within
    60 s". blik's stdout now goes to a scratch file. The old 10k-hard-link gallery would have
    hit the same, but `--gallery` had never been run.
  - After the fix, gallery open to pixels on 10,000 distinct files: blik 357-403 ms, swayimg
    681-708 ms (N = 1-2).
- **Open to pixels, 1 MP JPEG, warm median of 3:** blik 250 ms, swayimg 92, qView 74. blik is
  slowest to open, the known O-13 startup cost (t_app_new 150-190 ms, T-016 after O-7). Next
  image: blik 35 ms, qView 37, swayimg 55.

## Key files walked
- `bench/fetch.py`, `bench/images/SOURCES.toml` (new): the downloads.
- `bench/make-sets.py` (new): the three sets and their SET.toml.
- `bench/bench.py`: `make_gallery_dir` (many-10k), `--panel-idle` in `run_idle`,
  `IMAGE_SUFFIXES`.
- `bench/viewers.toml`: blik's `panel_key`.
- `crates/blik/src/main.rs`: `run_selftest_decode`.
- `justfile` + `scripts/bench-decode.sh`: `bench-build`, `bench-decode`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** Commons featured pictures are a fair stand-in for "photos". **Would break if:**
  they are unusually sharp (featured pictures are chosen for detail), which makes JPEGs larger
  and decodes slower than the average snapshot. The owner's own sets stay in the matrix.
- **Assumed:** one master photo re-encoded per format isolates the decoder. **Would break
  if:** an encoder's settings (AVIF q70, HEIC q70, JXL distance 1) make one format unusually
  cheap or dear to decode. The settings are each tool's common default range.
- **Assumed:** the 10,000 crops behave like a real folder. **Would break if:** cropping from
  20 masters makes the files too alike. Every file is distinct bytes, so caches can't merge
  them. **DESIGN bet:** D-114.
- **Assumed:** the files stay at their Commons addresses. **Would break if:** a file is
  deleted or replaced there. The SHA-1 check stops the fetch, and the entry is then swapped
  for another.

## How to verify
- `python -I bench/fetch.py`: every file is there and matches its hashes.
- `python -I bench/make-sets.py --check --set formats,jpeg-sizes`: files byte-identical on a
  rebuild.
- `just bench-build && just bench-decode`: every set decodes, 0 failed.
- The check run: each set opens in blik, swayimg and qView; the next key reaches `second`;
  no sandbox drift.
