# 0431 - auditer's eleven: six fixes, the fuzz book target on any runner, libjxl read, three accepted

- **Date:** 2026-12-14
- **Commits:** `this commit`
- **Tier:** 2
- **Decisions:** D-202 (the decode ceiling the fixes extend), D-171 (security before 1.0)
- **Done when:** each of auditer's 11 ids (its findings of 2026-11-28: 9 from the re-review of
  0.6.125's fixes, 2 from the fuzz run) has a row with a fix and its test, a reading, or an
  accepted risk with its reason (T-420 .. T-430)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
auditer re-read 0.6.125's security fixes and fuzzed the targets blik had not run long. Its answers:

- **SVG (T-420, MEDIUM).** Since T-377 blik decodes each picture an SVG embeds and hands the
  renderer its own PNG. Each one was checked against the ceiling alone, while the renderer's tree
  keeps all of them for the whole render. They now share one sum per SVG.
- **JPEG edits (T-421, MEDIUM).** libjpeg-turbo's lossless rotate, flip, optimize and crop size
  their arrays from the file's header. A few-KB file claiming 65000 x 65000 asked for tens of GB
  when the owner rotated it. The header is checked against the ceiling first, as the lossy path
  already did. (libjpeg-turbo itself refuses past 65500 px a side.)
- **HEIF grid (T-422, LOW).** blik budgets the tiles in flight by their declared size, while
  libheif decodes a tile at the size its stream codes. Each tile worker's own libheif context now
  carries a memory budget, its share of what the picture's buffer leaves of the ceiling, and
  libheif refuses an allocation past it. The budget field exists from libheif 1.20, so the package
  now depends on libheif >= 1.20, and an older one is refused with a line.
- **Comic books (T-423, LOW).** libarchive was opened with every format and every filter. Three
  of the filters (lrzip, grzip, lzop) run outside programs on the file's bytes. A book now opens
  only as zip, rar, rar5, tar or 7z, with no filter.
- **The fuzz book target (T-424, HIGH, of the runner).** T-379 made the target refuse to write
  its file without the run's folder, so auditer's runner stopped at the first input and libarchive
  went unfuzzed. Without `BLIK_FUZZ_DIR` the target now makes a folder of its own.
- **libjxl (T-425, MEDIUM).** Read, not fixed: no out-of-memory in 7.5 M inputs here (peak 700
  MB), the reproducer alone 43 MB, and auditer's own report showed 24 MB of live heap. The growth
  is the sanitizer's allocator.
- **The bench (T-426, T-427, LOW).** The cull run's key now goes through the key checks the other
  keys do. Argument placeholders are filled in one pass, so a file name holding `{dir}` stays as
  it is.
- **Accepted (T-428 .. T-430, LOW).** A client of the window's socket can name a tile's socket path
  and log file. The socket is the owner's own (umask 077), and its client already holds mpv's whole
  command set, `log-file` included. A list's entries all carry the socket's HTTP header fields to
  their own hosts; the controller that sets the fields writes the list, and mpv sends them for
  every entry too.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **An atomic sum with a ceiling:** `AtomicU64::try_update` adds a picture's bytes only when the
  sum stays under the ceiling; on false nothing is added. The renderer's callback can run on any
  thread, so the sum is atomic.
- **A C struct's prefix:** libheif hands out a pointer to the context's own limits. blik declares
  the struct only up to the field it writes (`#[repr(C)]` keeps C's layout), checks the struct's
  version first, and leaves the later fields alone.
- **dlsym per format:** libarchive is opened at the first book (`dlopen`); each
  `archive_read_support_format_*` is looked up by name, so a missing one fails loudly at the first
  book.

## Key files walked
- `crates/blik-core/src/decode.rs` - `svg::options`, `charge`.
- `crates/blik-core/src/edit.rs` - `jpeg::within_ceiling` before each transform.
- `crates/blik-core/src/heif_tiles.rs` - `Limits`, `Opened::budget`, the workers' share.
- `crates/blik-core/src/archive.rs` - `support_formats`.
- `fuzz/src/lib.rs` - `as_book`, `own_dir`.
- `bench/bench.py` - `fill`, the cull key in the check loop, `--selftest-viewer-spec`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** libheif counts a context's tile allocations against `max_total_memory`. **Would
  break if:** a libheif release counts less; the unit test (a 64 px tile refused under 1000
  bytes) catches it on the build machine's libheif. **DESIGN bet:** D-202.
- **Assumed:** an honest tile fits a worker's share (YUV planes, then RGBA). **Would break if:**
  a picture near the ceiling with big tiles; libheif then refuses it with its own line, loudly.
- **Assumed:** no book in use is a compressed tar. **Would break if:** one is; it is refused as
  unrecognised, and a `gzip` filter, which runs in the library, could come back alone.
- **Assumed:** libjxl's fuzz growth is the sanitizer's. **Would break if:** a longer run on the
  shipped build (no sanitizer) grows too; then blik keeps memory across decodes.

## How to verify
`just test` (`an_svgs_embedded_pictures_share_one_ceiling`,
`the_lossless_transforms_are_held_to_the_ceiling`, `a_workers_context_holds_its_tiles_to_its_share`,
`only_the_five_book_containers_open`); `just bench-test` (`--selftest-viewer-spec`); the libarchive
target with `BLIK_FUZZ_DIR` unset: `env -u BLIK_FUZZ_DIR fuzz/target/x86_64-unknown-linux-gnu/release/libarchive DIR
-runs=2000`.
