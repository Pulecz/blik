# 0079 - `blik optimize`: same pixels, fewer bytes (T-038)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-094 (owner 2026-10-07: measure oxipng, then decide), D-068 (crate approved
  in principle), D-066 (the produce family), D-087 (features)
- **Done when:** pixels identical, metadata kept, size never grows (else the original is
  copied).

> Plain English for an owner who does not read Rust fluently.

## What + why
`blik optimize -o DIR INPUT...` writes smaller copies that decode to exactly the same pixels.
- **JPEG:** a JPEG stores its picture as blocks of numbers and then packs those numbers with a
  code table. Most cameras use a generic table. libjpeg-turbo rebuilds the table for this one
  photo ("optimized Huffman tables"), so the same numbers take fewer bytes. Nothing about the
  picture changes, and every metadata segment (EXIF, ICC, XMP, camera previews) is copied.
  `--progressive` re-packs into the progressive layout, often a little smaller again.
- **PNG:** oxipng tries other filter and compression settings and keeps the smallest. All
  chunks stay. `--level 0-6` sets the effort (default 2).
- **Never larger:** a file that would not get smaller is copied as it is and counted as
  "copied as-is".
- **Other formats** are skipped with the reason.

**oxipng's weight (your ruling: measure, then decide).**
- oxipng with its bundled C library adds 402,880 bytes (+1.4 %).
- Linking the system libdeflate instead (Arch has 1.26 installed) adds 287,288 bytes (+1.0 %)
  and compiles no C in the build. That matters because the PKGBUILD keeps makepkg's link-time
  optimization, which C code built inside a Rust build can break.
- Under the 1 MB line, so `png-squeeze` is on by default and in the package's `_features`.
- The PKGBUILD now depends on `libdeflate`. The pure-Rust build (`--no-default-features`)
  leaves it out and skips PNGs with "optimizer not compiled in".

## Concepts explained
- **Lossless re-coding.** The decoded pixels are bit-identical before and after; the tests
  decode both and compare every byte.
- **pkg-config linking.** The Rust wrapper asks the system where libdeflate is and links to
  it, the same way blik already links libjpeg-turbo, libheif and libwebp.

## Key files walked
- `crates/blik-core/src/edit.rs` - `optimize_jpeg` / `jpeg::optimize_bytes` (a transform with
  no operation, only the coding options).
- `crates/blik-core/src/batch.rs` - `Op::Optimize`, `optimize_one`, `squeeze_png`,
  `PNG_SQUEEZE`, the skip reasons.
- `crates/blik/src/cli.rs` - `--progressive`, `--level`; encoder flags refused.
- `crates/blik-core/Cargo.toml`, `dist/PKGBUILD` - the feature and the libdeflate dependency.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** libjpeg-turbo's transform with no operation copies every marker (`copy_none`
  false). **Would break if:** a libjpeg-turbo version changed that default. The test compares
  all metadata segments before and after, so it would fail. **DESIGN bet:** D-094.
- **Assumed:** pkg-config finds libdeflate on every machine that builds the package.
  **Would break if:** it is missing. libdeflate-sys then falls back to compiling its bundled
  C, which may clash with makepkg's lto. `depends=` installs it, so a makepkg build always has
  it.

## How to verify
- `make test`: `batch::tests::optimize_shrinks_keeps_pixels_and_markers_and_never_grows`,
  `tests/cli_optimize.rs`.
- Owner (H-25): optimize copies of the test photos; sizes before / after; the exiftool tag
  count is unchanged.

## Owner test (H-25, 2026-10-07)
`blik optimize` on the owner's PHOTOS (the 10 camera JPEGs, no `-r`):
- 10 written, 62.4 -> 54.0 MB (-13.5 %);
- exiftool listed 197 tags before and after on the same photo.

namcap on the built 0.6.17 package showed only the 4 known warnings (libdeflate accepted).
Tagged v0.6.17.
