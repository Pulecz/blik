# 0351 - An SVG reads no outside file; two more JPEG buffers under the ceiling (T-300, T-301)

- **Date:** 2026-11-14
- **Commits:** (this) decode.rs `svg::options`, check.rs `jpeg_decode_within`, edit.rs
  `reencode_bytes_within`, four unit tests
- **Tier:** 2 (a decode behaviour that ships: an SVG no longer draws outside files)
- **Decisions:** D-320 (an SVG reads no outside file), D-202 (the decode ceiling), D-171
- **Done when:** (T-300, the owner's ruling 2026-11-14) the SVG that ran `blik check` into a 512 MB
  cap decodes or is refused under it, a unit test fails without the fix, `just test` passes;
  (T-301) both buffers hold libjpeg-turbo's size to the ceiling, a unit test each fails without it

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
**T-300.** An SVG can contain an `<image>` element: a picture drawn inside the vector picture,
either embedded in the file (a `data:` address, the bytes written out in base64) or named by a
path. blik handed resvg its default options, and those read any path an `<image>` names, whole,
with no size limit. Writing DESIGN 34 (the threat model) turned that up: on the 0.6.101 package,
`blik check` on a 160-byte SVG ran into a 512 MB memory cap and was killed. The viewer is worse
off than `blik check`, because the read-ahead decodes the pictures next to the one shown: such an
SVG only has to sit in the folder.

Now blik gives resvg options of its own (D-320):
- an `<image>` that names a path draws nothing. That is what a browser does with an SVG shown
  as a picture (an `<img>`): it loads no outside files either;
- an embedded picture's size is read from its header and held to blik's decode ceiling before
  resvg decodes it; one over the ceiling draws nothing, the rest of the SVG still draws;
- an SVG embedded in an SVG passes (usvg itself lets the inner one hold no images).

What is lost: an SVG that names a picture by an absolute path now shows without it. A relative
path mostly failed already, because resvg resolved it against blik's working folder, not the
SVG's (blik never set usvg's `resources_dir`).

**T-301.** After T-299 (the JPEG and WebP wrappers that allocated past the ceiling) every other
place that reads a JPEG's size through libjpeg-turbo and allocates from it was read. Two did not
check the ceiling: `blik check`'s own JPEG decode, and the lossy fallback of a rotate (the
confirmed re-encode when a lossless turn is impossible). Both now hold the size to the ceiling
first and say "over the N MB limit ([perf] decode_max_mb)".

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A boxed closure as a hook:** usvg's `ImageHrefResolver` holds two functions,
  `Box<dyn Fn(...)>`: one for embedded data, one for a path. blik's data hook checks the size and
  then calls usvg's own default (`default_data_resolver()`, captured with `move`); its path hook
  always answers `None`, "nothing here".
- **`..Options::default()`:** struct update syntax: every field not named is taken from the
  default, so blik changes only the resolver.

## Key files walked
- `crates/blik-core/src/decode.rs` - `svg::options` (the resolver), `svg::decode_svg` now takes
  the ceiling; tests `an_svg_reads_no_outside_file`, `an_svgs_embedded_picture_is_held_to_the_ceiling`.
- `crates/blik-core/src/check.rs` - `jpeg_decode_within`; test `the_jpeg_check_is_held_to_the_ceiling`.
- `crates/blik-core/src/edit.rs` - `jpeg::reencode_bytes_within`; test
  `the_lossy_fallback_is_held_to_the_ceiling`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the embedded picture's header size (the image crate's reader) is the size resvg
  decodes to. resvg 0.44 decodes with png, zune-jpeg, gif and image-webp, the same parsers the
  image crate uses, though not always the same version. **Would break if:** the two read a
  header differently (T-299's lesson); then the check passes and resvg allocates. **DESIGN bet:**
  D-202.
- **Assumed:** no one relies on an SVG drawing a picture by path in blik. **Would break if:** an
  owner's icon or diagram set does; D-320 then gets a `[view]` switch, as the owner rules.
- **Not covered:** libjpeg-turbo's working memory in a lossless transform (rotate, crop) on a JPEG
  the user picked; DESIGN 34's gap on decoders' working memory.

## How to verify
- `cargo test -p blik-core --features turbo,libwebp,heif,jxl --lib -- held_to_the_ceiling
  outside_file two_parsers`: 8 pass; each new test fails with its guard removed (checked one
  guard at a time in scratch copies, 2026-11-14).
- On the 0.6.102 package: the 160-byte SVG under a 512 MB cap is decoded or refused, not killed
  (step 13's check).
