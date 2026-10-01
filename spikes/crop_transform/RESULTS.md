# Spike S9 - crop_transform - RESULTS

Verdict: PASS (2026-10-01) - lossless JPEG crop via one turbojpeg Transform is safe to build,
with the semantics below (one of which contradicts the crate's own documentation).

Environment: Arch, libjpeg-turbo 3.2.0 (system, pkg-config), turbojpeg crate 1.5.1, Ryzen
9950X3D, `cargo run --release`.

## Findings

1. THE CROP REGION IS IN DESTINATION SPACE - the op is applied FIRST, then the crop. The
   turbojpeg crate doc says the opposite ("Crop the input image before applying the
   transform"); the first harness run failed exactly there: crop (32,16,64,48) + Rot90 on a
   256x128 source produced a 64x48 output = the rect cut from the ROTATED image (crop-first
   would give 48x64). Consequence for blik: the rect the user frames on screen (EXIF x view
   rotation applied = the op's destination) is passed to TransformCrop AS-IS - no coordinate
   mapping at all. R1 pixel-compare: max diff 4 or less against rotate-then-crop at 4:4:4.
2. Alignment: crop x must be a multiple of the DEST image's MCU width, y of its MCU height
   (exact libjpeg error quoted in the run log: "x must be a multiple of 16 and y must be a
   multiple of 8" on 4:2:2). w/h are FREE (70x50 accepted at 4:2:0, 4:2:2 and 4:4:4) - only
   the origin needs snapping. MCU per subsampling: 4:2:0 16x16, 4:2:2 16x8, 4:4:4 8x8
   (crate `Subsamp::mcu_width/height` agree).
3. The grid is checked AFTER the op: 4:2:2 (16x8) + Rot90 accepts x%8/y%16 and refuses
   x%16/y%8 - an axis-swapping net transform swaps the snap grid the UI must use.
4. Crop can NOT rescue a rotate on an unaligned source: Rot90 + any crop on 101x71 4:2:0 is
   still "Transform is not perfect" (the op transforms the whole image before cropping).
   But op None + crop works on that same unaligned file (None is always perfect). So: crop
   of an unrotated view is lossless on EVERY JPEG; crop under a rotated view of an
   unaligned JPEG is refused - the user crops first, then rotates (lossy confirm if needed).
5. EXIF: the APP1 is copied verbatim (Orientation still 6 after the transform - the app
   patches it to 1, same as rotate). Any EXIF pixel-dimension tags (0xA002/0xA003, inside
   the ExifIFD) therefore go STALE after a crop - and already do after a rotate. DECISION:
   recorded as a known limitation, NOT patched in v1: real decoders read the SOF dimensions,
   and patching would need an ExifIFD-pointer-following writer for marginal gain. Revisit if
   a real tool misbehaves on a blik-cropped file.
6. Speed, 6000x4000 (24MP) cropped to 4000x3000 at (16,16): 4:2:0 21 ms, 4:2:2 27 ms,
   4:4:4 49 ms. Faster than a rotate of the same file (S8: 81-259 ms) - less data out.
7. Re-hit S8 finding 3: 4:2:0 chroma upsampling is not rotation-invariant, so rotate-compare
   fixtures must be 4:4:4; 90-degree paths need the integer-IDCT tolerance (4).

## What the app build takes from this (patterns, not code)
- `edit::write_crop`: display rect -> TransformCrop as-is, net op from EXIF x view, perfect,
  origin-grid pre-check for a friendly message, orientation patch, atomic overwrite, mtime
  always updated.
- `edit::crop_grid`: MCU of the file's subsampling, axes swapped when the net rotation is
  90/270 - the UI's snap grid.
- UI snaps ONLY the origin; w/h stay free.
