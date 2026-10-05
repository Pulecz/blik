# 0028 - S8 edit_writeback spike: lossless rotate/flip on disk is safe to build

- Date: 2026-09-16
- Commits / spikes: spikes/edit_writeback (spike commit); v0.6 slice A build follows
  separately
- DESIGN refs: sec 5 "Structural edit", sec 6 S8, O-6 (answered)

## What + why

v0.6's first slice writes rotate/flip back to the user's files - the first time blik
MODIFIES an image on disk, so the SPIKE GATE applies before any app code. The owner ruled
the slice's shape this session: rotate + flip only (crop later), overwrite in place
atomically with no backup (the edit is lossless, undo = rotate back), JPEG + PNG only (lossy
formats refused with a message), and a `[edit] rotate_keeps_mtime = true` config key -
rotating does not really change the photo, so its timestamp stays; later crop/resize will
always update mtime, no key.

The spike proves the whole chain on synthesized fixtures: turbojpeg's lossless transform
does all five ops on a 24MP JPEG in 81-259 ms and a rotate-there-and-back decodes
byte-identical; the transform copies EXIF, and a ~60-line in-place byte patch resets the
Orientation tag to 1 so EXIF-aware viewers do not double-rotate; EXIF orientation and the
user's view rotation compose into one physical operation; PNG re-encode is pixel-lossless
and fast; and the tmp+rename+mtime-restore write path works. Verdict PASS - the build can
start.

The one real surprise: JPEGs whose dimensions are not multiples of the MCU block (16x16 at
the usual 4:2:0 subsampling) CANNOT be rotated losslessly - libjpeg-turbo either refuses
(`perfect`) or silently cuts up to 15 px off an edge (`trim`). Camera JPEGs are aligned;
crops and screenshots often are not. Proposed policy (owner to confirm): refuse with a
status message, never trim.

## Concepts explained (Rust / JPEG)

- **Lossless JPEG transform**: a JPEG stores 8x8 frequency blocks (DCT), not pixels.
  Rotating by 90 degrees reorders the blocks and transposes each one's coefficients - no
  decode, no re-encode, no generation loss. That is why the there-and-back test comes out
  byte-identical where a normal "decode, rotate, save" loses a little every time.
- **MCU alignment**: with chroma subsampling the blocks pair up into 16x16 "minimum coded
  units". An image edge that ends mid-unit has a partial block that cannot be moved to the
  other side, so a transform touching that edge cannot be lossless. This is a format
  property, not a library flaw.
- **The +-3 rounding wrinkle**: a 90-degree-rotated file decodes within 3 counts of "decode
  then rotate the pixels" - the decoder's integer maths rounds rows-then-columns, and
  transposed data rounds slightly differently. The stored data is identical (the roundtrip
  proves it); only the final rounding differs. Invisible on screen; app tests compare with
  tolerance 4 on 90-degree paths and exactly on 180/flips.
- **EXIF byte patch**: the transform copies metadata segments verbatim, so the Orientation
  tag still says "rotate me" after the pixels were physically rotated. The fix walks the
  JPEG segments to the EXIF block, reads the TIFF byte order, finds tag 0x0112 and
  overwrites its 2-byte value with 1 ("upright") in place - no metadata-writing crate
  needed.

## Key files walked

- spikes/edit_writeback/src/main.rs - the whole harness: fixture synthesis (including a
  hand-built EXIF APP1), `patch_orientation` (the byte patch the app will re-implement
  fresh), R1-R5 checks.
- spikes/edit_writeback/RESULTS.md - numbers + the six findings the app build must carry.
- ~/.cargo/registry/.../turbojpeg-1.5.1/src/transform.rs - `Transform { op, perfect, trim,
  copy_none }` - the API surface, read-only.

## Assumptions + risks (the postmortem ledger)

- Assumed: system libjpeg-turbo (3.2.0) via pkg-config; the turbojpeg crate's DEFAULT cmake
  source-build is disabled. Would break if: a distro ships a turbojpeg ABI the crate's
  bindings mismatch. DESIGN bet: prefer proven system libraries, pin the crate.
- Assumed: camera JPEGs are MCU-aligned, so refusing imperfect transforms rarely bites real
  photos. Would break if: the owner's cameras emit unaligned JPEGs - then rotate refuses
  everywhere and the policy needs the trim-behind-a-key fallback. Check on the first GUI
  proof over real-shaped copies.
- Assumed: resetting Orientation to 1 in the FIRST Exif APP1 is enough. Would break if: a
  file carries a second orientation source blik does not touch (XMP `tiff:Orientation`);
  most viewers prefer EXIF, but a mismatch would show in tools that prefer XMP. Logged, not
  handled in slice A.
- Assumed: synthesized gradients behave like camera files for timing. Would break if: real
  progressive JPEGs transform much slower; the budget has 15% headroom and the app path is
  user-triggered (not per-frame), so a miss degrades feel, not correctness.

## How to verify

```
cd spikes/edit_writeback
cargo run --release
```
Every line PASS, final `VERDICT: PASS (all R1-R5)`, exit 0. Fixtures live under
bench/scratch/edit-writeback/ (gitignored, synthesized fresh each run).

## Open questions

- Imperfect-transform policy REFUSE vs TRIM - proposed REFUSE, owner to confirm before the
  build hard-codes it (RESULTS finding 2).
- Progressive-JPEG fixture for app tests (RESULTS "not measured").
