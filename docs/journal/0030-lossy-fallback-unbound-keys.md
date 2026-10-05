# 0030 - lossy JPEG fallback (warn + confirm) + unbound-key feedback

- Date: 2026-09-22
- Commits / spikes: the two feat commits this file ships with (edit fallback; input
  feedback)
- DESIGN refs: sec 5 "Structural edit" + "Annotation", O-6 (amended), spike S8 (finding
  superseded)

## What + why
The v0.6 write-back refused any JPEG whose edges are not multiples of the compression block
size, because such a file cannot be rotated losslessly (spike S8). The owner superseded that
ruling 2026-09-22: a non-standard JPEG should still be fixable. The new default keeps the
honesty but adds a way through: the first press of alt+r (or any write key) on such a file
only WARNS in the status line
- "not MCU-aligned: rotate CW will re-encode (lossy, quality 95) - press again to confirm" -
and pressing the SAME key on the SAME image again decodes the pixels, rotates them, and
compresses a new JPEG. That second encode is a real one-time quality loss (each re-encode
rounds the pixel data again, like re-saving in an editor), which is why it never happens
silently. Two config keys steer it: `[edit] jpeg_lossy_fallback = false` restores the old
pure refusal, `jpeg_fallback_quality` (default 95, visually lossless for one generation)
sets the re-encode quality. `rotate_keeps_mtime` applies to this path too - the owner ruled
one mental model per operation.

The same pass built the one discoverability idea taken from the satty study (journal-less
research, RESEARCH_satty.md sec 4): pressing a key that is bound to nothing shows that key's
config spelling in the status line ("unbound: alt+k"), so a user learns exactly what to
write in `[keys.viewer]` without reading docs.

## Concepts explained (Rust / Wayland / GPU / terminal)
- Generation loss: JPEG stores rounded frequency data, not pixels. Decoding and re-encoding
  rounds again, so quality drips away a little on every save - unlike the block-shuffle
  rotate, which moves the stored data without touching it. Quality 95 makes one generation
  invisible; ten are not.
- Metadata splice: the turbojpeg encoder emits a bare image with no camera metadata. The
  fallback walks the original file's segment list (the same marker walk the EXIF patch
  uses), collects the metadata segments (EXIF, color profile, comments), and splices them
  into the new file, then resets the orientation tag - so the re-encoded photo keeps its
  camera data and stays honest.
- Enum result (`WriteOutcome`): the write function now answers one of three things -
  "written" (with the status message), "needs your confirm first" (nothing touched), or an
  error string. The caller (the app) holds the tiny confirm state: which image + which op is
  waiting for a second press. Any other key press or leaving the image clears it, so a stale
  confirm can never fire.

## Key files walked
- crates/blik-core/src/edit.rs - `EditOptions` / `WriteOutcome` / `jpeg::reencode` - the
  fallback ladder (perfect transform, else refuse / warn / re-encode) and the metadata
  splice.
- crates/blik-core/src/input.rs - `KeyChord::config_name` - the exact `[keys.*]` spelling of
  a chord, round-trip tested against the parser.
- crates/blik-core/src/config.rs - the two new `[edit]` keys with range checks.
- crates/blik/src/main.rs - `pending_lossy` on `App` + the unbound-chord status line in the
  key loop.

## Assumptions + risks (the postmortem ledger)
- Assumed: quality 95 with the original's chroma subsampling is "visually lossless once".
  Would break if: a user re-rotates the same odd-sized file many times - loss accumulates
  silently after the first confirm each time. DESIGN bet: the warn-per-press keeps the user
  aware; O-6 amendment.
- Assumed: copying APP1-APP15 + COM segments verbatim into the new file is safe. Would break
  if: a segment encodes something size-dependent (e.g. a thumbnail with the OLD orientation,
  or MPF offsets pointing into the old file). The EXIF thumbnail of a rotated photo will
  show the pre-rotate frame in tools that read it. DESIGN bet: viewer-visible honesty (tag
  reset) over byte-perfect sidecar data.
- Assumed: any imperfect-transform error means "not MCU-aligned". Would break if: a corrupt
  JPEG fails the transform for another reason - the warning text then misleads once, and the
  confirmed re-encode fails with the real decode error. Recoverable, file untouched.
- Assumed: an unbound key press is worth a status line. Would break if: some toolkit path
  floods repeats - guarded: auto-repeats and the recent-picker/prompt/dialog states never
  trigger it.

## How to verify
- `make test` - `jpeg_unaligned_warns_then_reencodes_on_confirm`,
  `jpeg_unaligned_pure_refusal_when_fallback_disabled`,
  `jpeg_lossy_fallback_carries_exif_and_keeps_mtime`, `chord_config_name_roundtrips`,
  `edit_section_parses_and_clamps` cover the new paths.
- GUI: open a 4001x3001 JPEG, alt+r -> warning status, file untouched; alt+r again -> image
  turns, status says "re-encoded ... NOT lossless", dims swap on disk, mtime kept. Press
  alt+k -> status "unbound: alt+k".

## Open questions
- Bulk rotate over a marked set (journal 0029) now also needs a bulk-confirm story when it
  lands.
