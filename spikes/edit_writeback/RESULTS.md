# S8 edit_writeback spike - RESULTS

**Verdict: PASS** (2026-09-16, release build, all R1-R5 green; harness exits 0)

Machine: the dev box (same as every blik measurement); libjpeg-turbo 3.2.0-2 system library
via pkg-config; turbojpeg crate 1.5.1 (default cmake source build turned OFF - features
`pkg-config` + `require-simd` only).

## Numbers (one run, `cargo run --release`)

| check | result |
|-------|--------|
| R1 lossless ops, 24MP 4:2:0 6000x4000 | rot90 259 ms, rot180 105 ms, rot270 231 ms, hflip 81 ms, vflip 170 ms (budget 300) |
| R1 roundtrip | rot90 then rot270 -> decoded pixels byte-identical to the original decode |
| R1 `perfect=true` on 4001x3001 | rejects ALL five ops (both edges have partial MCU blocks) |
| R1 `trim=true` rot90 on 4001x3001 | works, output 2992x4001 - trims the 9 px partial-MCU strip |
| R2 markers | default transform (no `copy_none`) copies the EXIF APP1; Orientation still 6 after rot90 |
| R2 byte patch | in-place APP1/TIFF walk + 2-byte write resets Orientation 6 -> 1; kamadak-exif re-reads 1 |
| R3 case A (exif 6, no view rotate) | physical Rot90 + tag reset: max diff 3 vs on-screen reference (CCW reference diff 255 - direction confirmed CW) |
| R3 case B (exif 6 + view CW) | physical Rot180 + tag reset: max diff 0 |
| R4 PNG 3840x2160 | decode + rotate90 + encode 163 ms (budget 1000); roundtrip pixel-identical |
| R5 mtime | filetime restores the exact original mtime after tmp+rename |

## Findings the app build must carry

1. **turbojpeg dependency shape**: `default-features = false, features = ["pkg-config",
   "require-simd"]` - the crate's DEFAULT builds libjpeg-turbo from source with cmake; the
   system library (Arch libjpeg-turbo, already a transitive system presence) is the right
   dependency.
2. **Imperfect transforms - REFUSE, do not trim** (proposed, owner to confirm): on a JPEG
   whose width/height is not a multiple of the MCU size (16x16 at 4:2:0, 8x8 at 4:4:4),
   `perfect=true` errors; `trim=true` silently CUTS up to 15 px off an edge. Camera JPEGs
   are MCU-aligned in practice; the unaligned ones are crops/screenshots. blik's promise is
   lossless - so set `perfect=true`, catch the error, and refuse with a status message (same
   shape as the lossy-format refusal). Trim stays available behind a future config key if
   anyone asks.
3. **EXIF reset is a ~60-line byte patch, no new crate**: walk JPEG segments to the
   `Exif\0\0` APP1, read TIFF byte order + IFD0 offset, find tag 0x0112 type SHORT,
   overwrite the 2-byte value in place ON THE TRANSFORMED BYTES (the transform copies the
   segment verbatim). kamadak-exif stays read-only; img-parts not needed (ruled out: an
   extra dependency for a 2-byte write).
4. **90-degree decode rounding**: a rot90/rot270 output decodes within +-3 counts of
   decode-then-rotate (libjpeg-turbo's integer IDCT rounds rows-then-columns, transposed
   coefficients round differently); rot180/flips are exact. The DCT data is identical - R1's
   roundtrip is byte-exact - so this is display-invisible. App tests must compare with
   tolerance 4 on 90-degree paths, exact on 180/flip.
5. **Composition rule validated** (2 cases): net physical op = (orientation-to-upright) then
   (view rotation), then Orientation := 1. The full 8-orientations x 4-view-states table is
   app-code work with unit tests per cell; the mechanism is proven.
6. **Write path**: tmp beside the target + rename + `filetime::set_file_mtime` restore -
   exactly the `recent.rs` save pattern plus mtime. `[edit] rotate_keeps_mtime = true`
   default per owner ruling.

## What was NOT measured
- Progressive JPEGs (transform should handle them; app tests need a progressive fixture).
- Real camera files (spike synthesizes; the first GUI proof on scratch COPIES of real-shaped
  files covers it).
- Crop (later v0.6.x slice; `TransformCrop` exists, x/y must be MCU-aligned - same refusal
  logic).

Spike code is throwaway (SPIKE GATE): patterns above get rewritten fresh in blik-core
`edit.rs`.
