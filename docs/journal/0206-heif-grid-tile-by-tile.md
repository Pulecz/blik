# 0206 - a HEIF / AVIF grid picture decodes tile by tile into blik's one buffer (T-148)

- **Date:** 2026-11-03
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-216, D-213, D-205, D-202, D-051
- **Done when:** T-148's: a committed tiny grid HEIC decodes byte-equal to today's path in `just
  test` (D-051); the 216 MP grid HEIF shows under a 1.5 GiB cap with its peak about 1.37x its
  RGBA (`scripts/memcap-test.py`); a 12 MP grid HEIC opens within 1.1x of today's time.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Big HEIF pictures (a phone's, a stitched panorama's) are stored as a grid of small pictures,
tiles, each compressed on its own. blik asked libheif for the whole picture: libheif decoded
every tile into a picture of its own, and blik copied that into its buffer, so both were held
at once, 2.24x the picture's RGBA. A 216 MP grid HEIF peaked at 1857 MiB and was killed under
a 1.5 GiB cap.

Now blik asks libheif for one tile at a time and copies its rows straight into the one buffer
it keeps; the tile's own picture is freed at once. Up to 4 workers decode tiles side by side,
each with its own libheif context over the same file bytes (spike S25 found one shared context
decodes one tile at a time). The 216 MP picture now peaks at 1052-1054 MiB, 1.28x its RGBA,
under S25's 1.37x, and shows under a 1.5 GiB cap. A 12 MP phone HEIC (a grid of 512 px tiles)
opens in 0.83x the old time.

The first build handed each worker a whole row of tiles. A phone grid has 6 rows for 4 workers,
so the last round ran with two workers idle, and the 12 MP picture took 1.109x the old time,
over the 1.10 bar. Handing out single tiles (each row's band of the buffer behind its own lock,
held only for the copy) brought it to 0.83x.

A one-tile HEIF / AVIF (most AVIFs and small HEICs) and a grid with a rotation, mirror or crop
property keep the old path: a turned grid's tiles sit in the stored picture's coordinates, and
the old path already turns it right.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Our own FFI:** libheif is a C library. blik reached it through `libheif-rs`, a Rust wrapper,
  whose 1.1 has no tile functions. So `heif_tiles.rs` declares the thirteen C functions it calls
  itself (`extern "C"` with `#[link(name = "heif")]`), as `webp.rs` does for libwebp. Each call
  is `unsafe`, with a `SAFETY:` note saying why the pointers are valid. libheif 1.19 added the
  tile functions, so the package now needs `libheif>=1.19`.
- **Disjoint slices for threads:** the buffer is cut with `chunks_mut` into one band of rows per
  tile row. Each band is a separate `&mut [u8]` behind its own `Mutex`, so workers copying into
  different rows never wait on each other; two tiles of the same row take turns only for the
  copy, which is short next to the decode. The next tile to decode is one shared counter
  (`AtomicU32::fetch_add`).
- **Scoped threads:** `std::thread::scope` lets the workers borrow the file bytes and the bands,
  because the scope waits for every worker before it returns.

## Key files walked
- `crates/blik-core/src/heif_tiles.rs` (new) - the FFI, the "is it a plain grid" check, the
  per-tile copy clipped where the grid overhangs the picture, the workers.
- `crates/blik-core/src/decode.rs` - `decode_heif` tries the tile path first; the old body is
  `decode_heif_whole`; the fixture test compares the two.
- `crates/blik-core/testdata/grid-64.heic`, `grid-alpha-64.heic` - 200 x 130 in a 4 x 3 grid of
  64 px tiles that overhang the right and bottom edges; the second carries an alpha grid.
- `dist/PKGBUILD` - `libheif>=1.19`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** libheif decodes a tile with the same colour conversion as the whole picture.
  **Would break if:** a libheif release changed one path only; the fixture test (colour and
  alpha) fails then.
- **Assumed:** a grid's tiles are full tile size, also at the edges. **Would break if:** a file
  stores short edge tiles; blik refuses it with "smaller than its place", loudly.
- **Risk:** a turned or mirrored grid HEIF still peaks at about 2.2x (the old path). The owner's
  phone HEICs carry their turn in EXIF or `irot`; an `irot` grid keeps the old path.
- **Risk:** the tile API is new in libheif (1.19, 2024); an Arch downgrade below it fails to
  link, which the PKGBUILD floor states.

## The test run (2026-11-03)
`just test` 469, `just test-minimal` 412, clippy 0 on both builds, `just fmt-check` clean.
Filed as image_viewer_organizator:B-41 (desktop, headless, 0.6.53's package against this tree's
release build; the decode path is the only difference between them):
- `scripts/memcap-test.py --formats heif --caps 1024,1536,2048`: 0.6.53 killed at 1024 and 1536
  MiB, shown at 2048 with 1857 MiB, 2181 ms. The final build shown at 1536 and 2048 with 1054 /
  1052 MiB, 1774 / 1779 ms, killed at 1024 (1040 MiB). The row-per-worker build had shown at
  1024 too (1026-1046 MiB): the margin under 1 GiB is about 20 MiB either way, not a claim.
- A 12 MP grid HEIC (4032 x 3024 cut from bench/images/public-camera/cc0-camera-01.jpg, 8 x 6
  tiles of 512 px, `heif-enc -q 80`), 5 copies per `--selftest-decode`, 20 rounds alternating:
  0.6.53 median 138 ms (136-143), the final build 114.5 ms (113-118), 0.83x. The row-per-worker
  build: 137 vs 152 ms, 1.109x. Before the run no thread but `ps` was running (load1 15 from
  this session's own build just before, lagging); after it four nice-19 pypy3 processes of
  another session were, so the last rounds may have shared the box: both builds alternated, and
  the ranges do not overlap.

## How to verify
- `cargo test -p blik-core --features heif grid_heic` - the two fixtures byte-equal.
- `python -I scripts/memcap-test.py --make --formats heif` then `python -I
  scripts/memcap-test.py --blik today=/usr/bin/blik --blik new=target/release/blik --formats heif`.
