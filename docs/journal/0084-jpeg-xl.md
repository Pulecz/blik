# 0084 - JPEG XL: view .jxl, `blik recompress` JPEG <-> JPEG XL (T-040)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-100; D-068 (jxl-oxide approved; its djxl restore superseded), D-014 (argv
  hooks), D-051 (fixture tests), D-019 (never replace)
- **Done when:** decode fixtures pass, the hook round trip restores identical JPEG bytes.

> Plain English for an owner who does not read Rust fluently.

## What + why
Two things, one format.

**blik opens JPEG XL.** a media library organizer will keep its big PNGs as lossless JPEG XL (its handoff of
2026-10-07: about 380 GB saved), and blik has to show them.
- The decoder is jxl-oxide, written in Rust. libjxl's own Rust binding is GPL, which blik
  does not link (D-068).
- A file is recognised by its first bytes, so a `.jxl` named `.png` still opens.
- blik shows the first frame, turned upright as the file's header says.

**`blik recompress -o DIR INPUT...`** stores each JPEG as `NAME.jxl`, a JPEG XL that holds the
JPEG's own bytes.
- It is about 20 % smaller and loses nothing: `--restore` gives back the identical JPEG, bit
  for bit.
- The forward step runs libjxl's `cjxl --lossless_jpeg=1` as a separate program. It is
  started directly, not through a shell, and writes a temporary file that blik reads back.
- Before writing, blik restores the result in memory and compares it with the original. A
  file that does not come back identical is not written.
- `--restore` needs no program: jxl-oxide rebuilds the JPEG itself. The plan had `djxl` for
  this; doing it in blik is one tool fewer, and it is the same code that checks the forward
  step.
- Without `cjxl` installed, blik stops with "install libjxl" before touching a file.

**Cost, measured.**
- **Binary size:** the stripped binary grows by 3,215,472 bytes (29.37 -> 32.59 MB). That is
  more than the ~1 MB D-094 used for "on by default". It stays on because it opens a format,
  like HEIF, rather than adding an output; `--no-default-features` drops it.
- **Decode time** on a synthetic 24 MP picture (6000 x 4000; 32 threads), with `blik check`
  as the full decode:

  | picture | lossless JXL | the same as PNG | libjxl's `djxl` |
  |---|---|---|---|
  | noisy | 0.50 s | 0.17 s | 0.28 s |
  | smooth | 0.45 s | 0.13 s | 0.24 s |

  The viewer decodes ahead, so half a second per big picture hides behind riffling.

## Concepts explained
- **JPEG reconstruction data.** `cjxl --lossless_jpeg=1` does not decode the JPEG to pixels.
  It re-packs the JPEG's own compressed blocks more tightly and keeps a small recipe of how
  the original file was laid out (markers, EXIF, the order of everything). Following that
  recipe gives back the original file exactly. A JPEG XL made from pixels (a PNG, say) has no
  such recipe, so restore skips it: making a JPEG from it would be a new, lossy file.
- **Argv hook.** blik runs another program by handing it a list of arguments (program name,
  flags, file names), never a shell command line. No file name can be read as a command.

## Key files walked
- `crates/blik-core/src/decode.rs`:
  - `looks_like_jxl` (the two signatures), `Backend::Jxl`;
  - `mod jxl`: `decode_jxl` (grey, grey + alpha, RGB, RGBA to RGBA8; CMYK refused); a stub
    when the feature is off.
- `crates/blik-core/src/recompress.rs`:
  - `ready`, `tool_available`;
  - `to_jxl` (cjxl, then the byte-exact check), `restore_jpeg`.
- `crates/blik-core/src/batch.rs` - `Op::Recompress`, `recompress_one` and three skip reasons.
- `crates/blik-core/src/check.rs` - `Kind::Jxl`: a partial check (no checksum inside).
- `clipboard.rs` (`image/jxl`), `organize.rs` (fixext: `.jxl`), `scan.rs` (`jxl` listed).
- `crates/blik/src/cli.rs` - `recompress` in the fix family (`--restore`).
- `crates/blik-core/testdata/jxl-*` - 10 small fixtures, how they were made in `decode.rs`.
- `dist/PKGBUILD` - `jxl` in `_features`, `optdepends` libjxl.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** jxl-oxide restores every JPEG that cjxl packs. **Would break if:** a camera's
  odd JPEG (the owner's Panasonic MPF trailer) does not come back identical. In that case
  recompress refuses that file, so nothing is lost; h27.sh counts it on the owner's 10 photos.
- **Assumed:** no colour management is fine for now. **Would break if:** a media library organizer's PNGs carry
  wide-gamut ICC profiles: they show as dull or oversaturated as they would from the PNG
  today (v0.9 colour work, T-041).
- **Assumed:** 3.2 MB is worth it. **Would break if:** the owner rules size first. Then the
  feature leaves the default set; the package keeps it. **DESIGN bet:** D-100.
- **Assumed:** a first frame is enough for animated JPEG XL. **Would break if:** someone
  keeps animations as JXL; they are rare.

## How to verify
- `make test`:
  - `decode::tests`:
    - lossless and container JXL decode to the PNG's exact pixels;
    - alpha is kept;
    - 16-bit equals the 16-bit PNG's 8-bit pixels;
    - lossy is within 24;
    - orientation 6 comes out 24 x 32;
    - a `.jxl` named `.png` opens;
    - `check` says Ok, and Damaged for half a file;
    - the clipboard MIME is `image/jxl`.
  - `recompress::tests` - the stored JPEG comes back byte for byte; a pixel JXL has none; the
    cjxl round trip (prints SKIP when cjxl is missing).
  - `tests/cli_recompress.rs` - recompress and restore through the binary (identical bytes,
    PNG skipped); restore of a pixel JXL skipped; flag errors.
- `make test-minimal` - without the feature, `.jxl` says "not compiled in".
- Owner: `h27.sh` recompresses the 10 test photos, restores them (CHECK: 10 identical) and
  shows one JPEG XL in blik.

## Owner test (H-27, 2026-10-07)
`h27.sh` on the owner's 10 Panasonic photos:
- `blik recompress`: 10 written, 62.4 -> 50.6 MB (-19.0 %).
- `--restore`: all 10 JPEGs byte-identical to the originals (`cmp`, CHECK ok), the MPF
  trailer after each picture included. The ledger's first assumption held.
- A real 16 MP photo made lossless JPEG XL decodes with 0 pixels different from its PNG.
- The owner riffled the JPEG XL files in blik: "they do look okay".
- namcap on the built package: the 4 known warnings. Tagged v0.6.19.

The owner asked whether JPEG XL really beats WebP at the same quality (a media library organizer's decision). a media library organizer's
sample (196 PNGs, a media library organizer journal 0208) was lossless on both sides - the same pixels - with JXL at
57.3 % of the bytes and WebP at 67.1 %. But WebP ran at effort 4 of 6 (govips' default) and
JXL at cjxl's default 7 of 10, so the effort was not equal; WebP at 6 is slower still and
likely only a few % smaller (UNVERIFIED). For JPEGs WebP has no lossless route at all. Noted
to a media library organizer (informational handoff).
