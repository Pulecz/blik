# 0054 - Lossy WebP through the system libwebp

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-072 (amends D-068), D-073
- **Tag:** v0.6.7 -> 81c20b4 (owner package test H-14 + namcap on the built package,
  2026-10-07)
- **Done when:** webp is lossy at `[batch] webp_quality` (80); `--lossless` / chooser `W`
  lossless; `--max-size` works for lossy webp; EXIF + ICC in the RIFF container,
  Orientation reset; outputs decode in blik and `magick identify`; without the feature
  lossless + a note; tests (lossy PSNR floor, lossless exact, chunk order + flags, chooser
  `W`, config); PKGBUILD depends + features.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner's package test of 0.6.6 found blik's WebP export far bigger than the JPEG. It was
lossless - the pure-Rust encoder blik had cannot do lossy - and a lossless photo keeps all
its noise (RESEARCH_batch-uses.md use 19). WebP is now lossy by default, at quality 80;
lossless stays available for screenshots and graphics (`--lossless`, or `W` = shift+w in
the alt+x chooser).

The encoder is the system's libwebp (1.6.0 here), the same library cwebp and ImageMagick
use. blik reaches it through four C functions of its own (`src/webp.rs`) and finds it with
pkg-config, as it does libjpeg-turbo and libheif: nothing is compiled from C during the
build (the libwebp-sys crate would compile libwebp's sources every time; its option to use
the system library exists only in an unreleased version). It sits behind the cargo feature
`libwebp`, like `heif`; the package enables both. A build without it writes lossless WebP
and the summary says "lossy WebP not compiled in - written lossless".

libwebp's quick encode call returns the picture without metadata, so blik rebuilds the file
the way the WebP container spec orders it: a `VP8X` header chunk (flags for ICC, alpha,
EXIF, and the canvas size), the `ICCP` colour profile, the image data (`ALPH` + `VP8 `),
then `EXIF`. Lossless WebP still uses the pure-Rust encoder: libwebp's quick lossless call
changes the colour hidden under fully transparent pixels, the pure-Rust one keeps every
pixel exact.

## Concepts explained
- **FFI.** "Foreign function interface": Rust declaring C functions (`extern "C"`) and
  calling them inside `unsafe`, where the programmer - not the compiler - promises the
  pointers and lengths are right. Each promise is written down (`SAFETY:` comments); the
  buffer libwebp allocates is copied, then handed back to libwebp's own `WebPFree`.
- **RIFF chunks.** A WebP file is a list of tagged blocks (`VP8X`, `ICCP`, `VP8 `, ...),
  each with a 4-byte name, a length, the data, and a padding byte when the length is odd.

## Key files walked
- `crates/blik-core/src/webp.rs` - `encode_lossy` (FFI), `with_metadata` (container).
- `crates/blik-core/build.rs` - the pkg-config probe, only with `libwebp`.
- `crates/blik-core/src/encode.rs` - `Settings.webp_lossless`, `Format::has_quality`,
  `chooser_pick`, `NOTE_WEBP_LOSSLESS`.
- `crates/blik-core/src/batch.rs` - `webp_quality`, notes counted in `Summary`.
- `crates/blik/src/cli.rs` (`--lossless`), `crates/blik/src/main.rs` (chooser `W`).

## Measured (synthetic, release build, 2026-10-07)
The 2048x1536 photo-like test image (JPEG q85: 425 KB): blik lossy webp 164 KB
(ImageMagick's libwebp at q80: 175 KB), lossless 3,642 KB. `blik shrink --to webp --max-size
100K` -> 95.9 KB. exiftool on a webp from an orientation-6 source: Make kept, Orientation
normal, 3000x4000 upright; `magick identify` reads the files. Tests: 193 with heif + libwebp
(lossy round trip PSNR > 35 dB at q80), 180 in the pure-Rust build.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** libwebp's one-call encoder (default method, no "photo" preset) is good
  enough. **Would break if:** the owner sees banding or blur at q80 - the advanced
  `WebPEncode` with `WebPConfig` (preset, method 6, sharp YUV) is the next step.
  **DESIGN bet:** D-072.
- **Assumed:** every distro that builds blik has libwebp >= 1.0 with a pkg-config file.
  **Would break if:** a minimal system lacks it - the build fails loudly naming the feature;
  building without `libwebp` still works. **DESIGN bet:** D-072.
- **Assumed:** the container rebuild matches what readers expect. **Would break if:** a
  reader rejects the chunk layout - checked here with blik's decoder, ImageMagick and
  exiftool only. **DESIGN bet:** D-072.

## How to verify
- `make test` (webp.rs chunk order + flags, lossy round trip, encode WebP lossy / lossless
  metadata, chooser `W`, config `webp_quality`); `cargo test -p blik-core
  --no-default-features` (the note path).
- Owner (H-14, 2026-10-07, their own 10 photos, aggregate only): `convert --to webp` 62.4
  -> 8.7 MB, `--to jpeg` 62.4 -> 17.0 MB; in the export folder the lossless webp is big,
  the lossy one smaller than the jpg - "ok". namcap on the built package: the same four
  known warnings as 0.6.6 (ld-linux; wayland / libxkbcommon / vulkan-icd-loader are
  dlopen'ed); libwebp is linked and declared. The summary still said "XMP/IPTC/comments
  not carried 10" - WebP can hold XMP, and Panasonic files carry MPF previews that are not
  user metadata: T-044.
