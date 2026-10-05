# 0029 - v0.6 slice A: rotate/flip write-back (alt = act on the file)

- Date: 2026-09-16
- Commits / spikes: the feat commit carrying this entry; gated by spike S8
  (spikes/edit_writeback, journal 0028)
- DESIGN refs: sec 5 "Structural edit" (rotate/flip line -> BUILT), sec 4 keys, D-3, O-6
  (answered)

## What + why

blik could rotate the VIEW since v0.1.x; this slice rotates the FILE. `alt+r` /
`alt+shift+r` rotate on disk, `alt+h` / `alt+v` flip, in the viewer and in the grid (alt =
"act on the file"; plain `r` stays the view rotate). What lands on disk is exactly what the
user sees, plus the requested op: the file's EXIF orientation and the viewer's current
rotation are folded into the same physical transform, the view rotation resets to zero (it
is in the file now), and the EXIF Orientation tag is reset to 1 so other viewers do not
rotate the pixels a second time.

JPEG is transformed losslessly by libjpeg-turbo (the compressed 8x8 blocks are reordered and
transposed, pixels never re-encoded); PNG is decoded, rotated and re-encoded, which is
lossless by nature; anything lossy (webp/avif/heif/gif) is refused with a status message,
because re-encoding those loses quality on every save. A JPEG whose width or height is not a
multiple of the encoding block (16 px at the usual chroma subsampling) cannot be transformed
losslessly at its edges - blik REFUSES those too (message in the status line) rather than
silently cutting up to 15 px off, which is what the library's "trim" mode would do. The
overwrite is atomic (tmp file + rename), and by default the file keeps its original
modified-time (`[edit] rotate_keeps_mtime = true`) - a lossless rotate does not change what
the photo is, so date-sorted folders stay put. Undo is rotating back.

## Concepts explained (Rust / JPEG)

- **The dihedral group in `edit::Orient`**: every EXIF orientation (1..8), every view
  rotation and every requested op is "maybe flip horizontally, then rotate clockwise 0-3
  quarter turns" - eight possible states, and combining any two gives another of the eight.
  That closure is what lets "EXIF 6 + view rotated once + user presses flip" collapse into
  ONE lossless transform instead of three passes. The composition rule has one subtlety (a
  flip turns a following clockwise rotation into a counter-clockwise one), so a unit test
  checks all 64 combinations against reference pixel operations rather than trusting the
  algebra.
- **Feature-gated C dependency**: the turbojpeg crate would by default download and compile
  its own libjpeg-turbo with cmake; blik links the system library via pkg-config instead
  (the crate's `pkg-config` feature) - the right shape for a distro package. The whole JPEG
  path sits behind a default-on `turbo` cargo feature, so `--no-default-features` still
  builds pure-Rust (JPEG write-back then refuses with a message), same pattern as the `heif`
  feature.
- **Patching two bytes instead of rewriting metadata**: the lossless transform copies the
  EXIF segment verbatim, so the Orientation tag still claims the pixels need rotating.
  Rather than pull in a metadata-writing crate, `edit.rs` walks the JPEG segments to the
  Exif APP1, reads the TIFF byte order, finds tag 0x0112 in IFD0 and overwrites its 2-byte
  value with 1, in place. If that walk fails on a file whose orientation was readable, blik
  refuses the whole write - it never writes a file whose metadata lies about its pixels.

## Key files walked

- crates/blik-core/src/edit.rs - `Orient` (the group), `write_transform` (dispatch by
  extension, refusal messages), `overwrite_atomic` (tmp+rename+mtime), the JPEG module
  (transform + EXIF patch) - all fresh code, patterns from spike S8.
- crates/blik-core/src/input.rs - four new commands (`write_rotate_cw` etc.), alt-modifier
  default binds in viewer AND grid, never auto-repeating.
- crates/blik/src/main.rs - `App::write_edit`: current item's path, view quarters (viewer
  mode only - the grid shows unrotated thumbs), then on success drop the
  decoded/thumb/texture caches for that one image and refocus so the re-decode shows the
  written file.
- crates/blik-core/src/config.rs + default-config.toml - `[edit] rotate_keeps_mtime` and the
  key documentation.

## Assumptions + risks (the postmortem ledger)

- Assumed: refusing non-MCU-aligned JPEGs is the right default (spike S8 proposal, owner to
  confirm). Would break if: the owner's real folders are full of unaligned JPEGs (crops,
  screenshots saved as .jpg) - rotate then refuses often and a trim-behind-a-config-key
  fallback gets built. DESIGN bet: "no pixel harm" over convenience.
- Assumed: extension dispatch (.jpg/.jpeg/.png) is enough; a mis-extensioned file gets the
  wrong path (a PNG named .jpg fails the JPEG transform with a message - no damage, just a
  refusal). Would break if: users routinely carry mis-extensioned files; then dispatch moves
  to magic bytes like the decode path. DESIGN bet: refusal-not-damage makes wrong dispatch
  harmless.
- Assumed: dropping prefetch + thumbnail + texture caches for the one edited id, then
  `refocus`, is enough for every surface to show the new pixels. Would break if: some cache
  keys survive (e.g. a stale grid texture) - the GUI proof looks for exactly that. DESIGN
  bet: id-keyed caches (v0.4/v0.5 structure) make invalidation local.
- Assumed: alt+letter chords reach the app under sway (egui reports `alt`). Would break if:
  a WM binding swallows alt+r globally; the keys are TOML-rebindable, so the fix is one
  config line.

## How to verify

```
make test          # 124 core + 8 bin; edit.rs: 64-case composition, JPEG/PNG roundtrips, refusals
make check && cargo clippy --workspace --all-targets   # clippy clean
./target/release/blik --selftest bench/scratch/img-g80-jpeg   # unchanged (RSS ~108 MB)
```
GUI: open a scratch COPY of a JPEG folder, `alt+r` - the image turns and the status line
says "rotated CW on disk (lossless)"; quit, reopen - still rotated; `exiftool` (or blik's
`i` overlay after rotating an orientation-6 file) shows Orientation = 1; a .webp answers
"write-back is lossless-only ... kept as is".

## Open questions

- Imperfect-transform REFUSE confirmed as final? (S8 proposal; a `[edit]` trim key is the
  fallback if real folders hit it.)
- Rotate across the MARKED set (bulk rotate) - not built; single current image only in this
  slice.
- Progressive-JPEG fixture in the tests (S8 "not measured").
