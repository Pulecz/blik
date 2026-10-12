# 0147 - T-068: CC0 public picture sets for the published numbers

- **Date:** 2026-10-12
- **Commits:** (this) for the picks and the set builders; the fetch, the build and a
  headless chunk on each set follow once bench_kit's runs are over (the owner: nothing heavy
  while the kit benchmarks)
- **Tier:** 2
- **Decisions:** D-153 (CC0 / public domain only), D-114 (the fetch rules: Wikimedia hosts,
  hashes, never redistributed), D-152 (benchmarks are blik + 2 controls until the release)
- **Done when:** (TASKS T-068) a `public-*` set fetched by checksum, every bench mode runs
  on it, proof shots come from it only.

> Plain English for an owner who does not read Rust fluently.

## What + why
You: "T-068 first so we start benchmarks on the CC0 pictures", then "CC0 / public domain
only". The bench's public images so far (D-114) were mostly CC BY-SA, which would need a
credit line on every published chart and screenshot. These 17 files need none.

Picked through the Commons API (metadata only: each file's licence, size and camera as
Commons reports them):
- **public-camera** (your g80-jpeg's role): ten frames from one photographer's Panasonic
  DMC-FZ1000 at 4864x3648 (17.7 MP, close to your G80's 16 MP), 5-16 MB each: a fjord twice
  (just the lens, then with a polarizing filter: two consecutive shots of one scene, as your
  first two are), a heat exchanger, a cirrus cloud, two snow-crystal frames, a spruce
  forest, granite cliffs, a tinder fungus, tugboats.
- **public-sizes** (jpeg-sizes' role): 1 MP (made), 12 MP (Panasonic G1, 4000x3000), 24 MP
  (Nikon D7200), 50 MP (Canon 5DS), 58 MP (Nikon Z7 II), a 79 MP panorama (the FZ1000
  again), a 155 MP panorama (Z7 II), a progressive JPEG and one with EXIF orientation 6
  (both made).
- **public-formats** (formats' role): the 12 MP photo in every format blik reads, plus the
  public-domain / CC0 extras already pinned (an alpha PNG, an animated GIF, two SVGs, NASA's
  96 MP PNG), a new CC0 big animated GIF (1203x1770, 25 MB) for the CC BY-SA one, and a 31
  MP PNG made from the CC0 58 MP photo for the CC BY-SA one.

About 339 MB to download. `bench/make-sets.py --set
public-camera,public-sizes,public-formats` builds the folders and their SET.toml;
`bench/fetch.py` pins each file's sha256 at the first fetch.

## Results (after bench_kit's runs, 13:00-13:40)
- **Fetched:** all 17 files from Wikimedia, each checked against its SHA-1, their sha256 now
  pinned in SOURCES.toml. Wikimedia's rate limit stopped the download for 10 minutes after
  eight quick files (a `429` with `Retry-After: 600`; `--pause 1` asked for it).
- **Built:** public-camera 10 files (103 MB), public-sizes 9 (224 MB), public-formats 19
  (257 MB); their SET.toml files are tracked.
- **Every bench mode on them, headless** (run `t068-check`, blik + swayimg + qView): camera
  open 150 ms, next 24 ms, idle and zoom; 50 / 58 MP open 498 ms; the 79 / 155 MP panoramas
  open 587 ms; the AVIF opens in 145 ms; the gallery. Each run's capture time 5-7 ms.
- **Two wasted runs, both the session's:** the first formats chunk ran on a `cargo build`
  without `heif`, so blik's AVIF opens each sat out their timeout (qView has no AVIF reader
  at all); the second asked for `next` on a set whose files are one photo, so each next
  waited 10 s for a change. bench.py's preflight now refuses a blik that lacks `turbo`,
  `heif`, `libwebp` or `jxl` and names `just bench-build`; the formats chunk has no
  `--next`. The owner: "all other benchmarks had to wait for your failure".
- **T-068 is done:** proof shots for published numbers come from these sets (the night's
  `baseline-public`, journal 0148).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** Commons' licence field is right for each file. **Would break if:** a file is
  relicensed or deleted; the pinned SHA-1 then fails the fetch loudly.
- **Assumed:** a 17.7 MP Panasonic set stands in for the 16 MP G80 set in published numbers;
  the private g80-jpeg set stays for regression runs.
- **Risk:** two of the ten camera frames are snow crystals (much fine detail); they decode
  slower than an average photo.

## How to verify
`python -I bench/fetch.py --only <the cc0-* names>`; `python -I bench/make-sets.py --set
public-camera,public-sizes,public-formats`; the licences: `grep -A7 'name = "cc0-'
bench/images/SOURCES.toml | grep license`.
