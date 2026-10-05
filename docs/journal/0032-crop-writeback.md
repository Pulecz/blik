# 0032 - crop write-back (alt+c rubber-band, lossless MCU-snap)

- Date: 2026-10-01
- Commits / spikes: the feat commit this file ships with; gated by spike S9 (journal 0031)
- DESIGN refs: sec 5 "Structural edit" (crop BUILT), sec 6 S9, O-6; RESEARCH_satty sec 5

## What + why
The owner picked the crop slice (2026-10-01). alt+c in the viewer opens crop mode: drag a
rubber-band over the image, resize it by 8 handles, move it by dragging inside, with the
satty modifier grammar (Alt = centered on the start point, Shift = snap the shape to a
builtin aspect list - 1:1, 4:3, 3:2, 16:9 and their inverses - Ctrl = square). Enter writes
the crop to disk, Esc cancels. While the mode is up it owns the keyboard (no quit-on-Esc,
no navigation under the overlay) and the drag (no panning); wheel zoom and middle-click fit
still work so the user can zoom while framing.

The write is LOSSLESS by construction on JPEG: spike S9 proved the crop region is cut from
the TRANSFORMED image (destination space), so the on-screen rect goes to turbojpeg as-is,
composed with the EXIF x view-rotation op in ONE transform; only the rect's ORIGIN must sit
on the compression grid (16x16 / 16x8 / 8x8 by subsampling, axes swapped under a 90-degree
net), and the UI snaps it there live - what you see is what lands. Width and height are
free. PNG is cropped pixel-exact and re-encoded. Lossy formats are refused with the usual
message. The mtime ALWAYS updates - a crop changes what the photo is (owner ruling
2026-09-16, no config key). The EXIF Orientation tag is reset to 1 like rotate does.

One sharp edge, straight from S9: an unaligned JPEG (edges not block multiples) crops fine
while UNROTATED, but under a rotated view the single transform is imperfect and the write is
refused with the file untouched - crop first, rotate after (the rotate then offers its own
lossy confirm, journal 0030).

Also recorded, not built: bulk rotate/flip over the marked set. The owner ruled it "not
needed right now" - DESIGN sec 5 carries it as a possible future feature, research first.

## Concepts explained (Rust / Wayland / GPU / terminal)
- Display space == crop space: the viewer shows the decoded image with EXIF and the r-key
  rotation applied; turbojpeg cuts the region AFTER applying that same net transform. So the
  code needs zero coordinate mapping - the rectangle drawn on screen, scaled from screen
  pixels to image pixels, IS the argument. The screen-to-image scale is the same center +
  scale + pan math the painter uses, factored into one helper so the overlay, the pointer
  and the painter can never disagree.
- Mode-owned keyboard: like the exit dialog, crop mode consumes all key presses and reacts
  only to Enter/Escape. The alternative (keys keep working) would let `q` quit or Space
  navigate away mid-frame with half a crop pending.
- Live snapping: every drag frame the float rect is clamped to the image and its origin
  rounded to the grid; the user sees the snapped rect the whole time, not a surprise jump
  on Enter.

## Key files walked
- crates/blik-core/src/edit.rs - `CropRect`, `write_crop`, `jpeg::crop`, `crop_grid` - the
  write path, the friendly off-grid refusal, the dest-grid swap.
- crates/blik/src/main.rs - `CropState`/`CropDrag`, `enter_crop`, `apply_crop`,
  `crop_pointer`, `drag_rect`, `clamp_snap`, the overlay paint (dim + border + handles +
  size label), `after_disk_edit` (the cache flush shared with rotate).
- crates/blik-core/src/input.rs - `Command::Crop` ("crop", alt+c, viewer table only).

## Assumptions + risks (the postmortem ledger)
- Assumed: op-then-crop stays libjpeg-turbo's order. Would break if: a future major flips it
  to match the crate doc. DESIGN bet: S9; the unit test `jpeg_crop_is_lossless_and_frames_
  the_display` re-proves the order on every test run.
- Assumed: snapping only the origin (max 15 px) is acceptable framing precision. Would
  break if: someone needs pixel-exact JPEG crops - that would need the lossy re-encode
  path. DESIGN bet: sec 5 crop line (snap policy, owner-ruled 2026-10-01).
- Assumed: EXIF pixel-dimension tags going stale after a crop is harmless. Would break if:
  a tool trusts EXIF dims over the bitstream. DESIGN bet: S9 finding 5, recorded limitation.
- Assumed: handle hit-radius 12 screen px and 8 px handles are usable at any zoom. Would
  break if: deep zoom-out makes the rect smaller than its handles. Cosmetic; revisit on use.
- FOUND BY THE GUI PROOF (fixed in the follow-up commit): the Enter that applied a crop
  cleared the mode and then fell through to the normal key loop IN THE SAME FRAME, toggling
  the grid (Esc would have quit the app). The "crop owns the keyboard" flag is now sampled
  BEFORE the crop handling runs. Lesson for the ledger: a mode that clears itself while
  handling a key must not let the key's guard be re-evaluated later that frame.

## How to verify
- `make test`: `jpeg_crop_is_lossless_and_frames_the_display`,
  `jpeg_crop_off_grid_and_rotated_unaligned_are_refused`,
  `crop_grid_swaps_with_the_net_rotation`,
  `png_crop_is_exact_and_composes_with_view_rotation`, `crop_updates_mtime_always`,
  `crop_refuses_lossy_formats_and_empty_rects`.
- GUI: alt+c on a JPEG, drag - the rect's origin sticks to the grid and the size label
  tracks; Enter - status "cropped to WxH on disk (lossless)", the file's dimensions match
  the label, Orientation reads 1, the mtime is fresh. Esc anywhere cancels.

## Open questions
- Aspect list as `[edit] crop_aspect_ratios` config key (builtin for now) - unruled nicety.
- Bulk rotate/flip over marks: future feature, research first (owner 2026-10-01).
