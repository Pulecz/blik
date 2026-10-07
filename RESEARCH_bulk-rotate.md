# RESEARCH: bulk rotate / flip over marks (T-005)

Status: LIVING inventory (D-028; findings only - verdicts live in DESIGN.md). Last verified:
2026-10-07. Changelog: 2026-10-07 written for T-005 (D-043: research before building).

The question (D-043): when the write-back rotate / flip keys act on a marked set, some JPEGs
turn losslessly and some do not (width or height not a multiple of the MCU, 8 or 16 px).
How do other tools handle such a mixed set, and what should blik do?

## blik today
- One image: alt+r / alt+shift+r / alt+h / alt+v write the turn into the file
  (`edit::write_transform`): JPEG via turbojpeg, lossless when MCU-aligned; PNG
  re-encoded losslessly; any other format refused ("write-back is lossless-only").
- An unaligned JPEG: a warning, then a second press re-encodes at `[edit]
  jpeg_fallback_quality` (95); `jpeg_lossy_fallback = false` = refusal. Trim was rejected
  (D-038).
- CLI `blik orient` (D-075): unaligned JPEGs skipped and counted
  (`batch::SKIP_UNALIGNED`); `--allow-lossy` re-encodes them (`edit::upright_jpeg`,
  `Upright::Unaligned`).
- Every write is one undo-history entry (D-061). The write keys act on the current image
  only; cull keys already use marked-if-any-else-current.

## Findings per tool
1. **jpegtran** (libjpeg-turbo, `man jpegtran`): default leaves the untransformable edge
   blocks in place (a visible strip on the wrong side); `-trim` drops them (not
   reversible); `-perfect` fails instead. No batch policy - the caller decides, e.g. the
   man page's `jpegtran -perfect || djpeg | pnmflip | cjpeg` fallback.
2. **exiftran** (fbida, mankier.com/1/exiftran): many files per call (`-ai *.jpeg`);
   default trims a strip of a few pixels "rather than offering a damaged image"; `-np`
   keeps the size with the damaged edge. Silent: no per-file report of which files lost
   pixels.
3. **Geeqie** (local /usr/lib/geeqie/geeqie-rotate): rotation is a view-time orientation
   kept in Geeqie's own XMP sidecar; "write rotation to file" loops `exiftran -aip` per
   file, so it inherits exiftran's silent trim.
4. **gThumb 2.x / 3.x** (GNOME bugzilla 455883, 329129): a dialog per image, "This
   transformation may introduce small image distortions along one or more edges, because
   the image dimensions are not multiples of 8", buttons Trim / Cancel / OK (OK = keep the
   distorted edge).
5. **gThumb master (Vala rewrite)** (src/Ext/Tools/Internal/ImageRotation.vala, last
   change 2026-07-16): JPEG, TIFF and WebP are rotated by changing the EXIF Orientation
   tag only; pixels untouched, never a lossless-or-not question. With the
   "change image" flag it decodes, turns and re-encodes with the saver preferences: no
   lossless path at all.
6. **digiKam** (core/libs/jpegutils/jpegutils.cpp, KDE bug 320107): libjpeg transform with
   `perfect = true`, `trim = false`; when it fails, it silently re-encodes at the source's
   estimated quality (`getJpegQuality`). Batch (Batch Queue Manager, album view) uses the
   same path: no prompt, no count.
7. **XnView MP** (forum p=172691): lossless rotate trims the edge (1000x1000 -> 992x1000
   with 16x16 MCU); no per-set option; the setting "Use lossless rotation (if possible)" off
   = re-encode always. Batch convert cannot do lossless rotation (forum p=184983).
8. **IrfanView** (forum / Wikipedia citations): lossless rotation in its own dialog; an
   unaligned image "will be truncated". The dialog's exact checkboxes: UNVERIFIED.
9. **Shotwell 0.20** (launchpad bug 644168): lossy rotation (re-encode).
10. **nomacs 3.23** (installed here): not checked - UNVERIFIED.

## Patterns
- **Silent trim** (exiftran, Geeqie, XnView MP, IrfanView): pixels lost, no report.
- **Silent re-encode** (digiKam, Shotwell, gThumb master with "change image"): quality loss,
  no report.
- **Tag only** (gThumb master default): always instant and lossless. Depends on every later
  viewer, uploader and printer honouring EXIF Orientation; PNG has no common place for it.
- **Ask per image** (gThumb 3): fine for one image, unusable for 40 marked files.
- **Nobody** found here shows one summary for a set ("9 lossless, 3 need re-encode") before
  acting. That is the gap blik's existing pieces already cover: the alignment check is a
  header read, and `blik orient` already counts skipped files.

## PROPOSED (for the owner's ruling)
- The write keys (alt+r, alt+shift+r, alt+h, alt+v) act on marked-if-any-else-current,
  like the cull keys.
- With more than one target, blik reads the headers first (no decode). One prompt, only
  when something is not lossless:
  `rotate 12: 9 lossless, 3 re-encode at q95, 0 unsupported - Enter all / s lossless only /
  Esc cancel`.
- `jpeg_lossy_fallback = false` drops the Enter choice; unaligned files are skipped and
  counted.
- PNG stays lossless re-encode. WebP, AVIF, HEIC, GIF are skipped + counted, as for one
  image today.
- No trim (D-038). No tag-only mode: blik's write keys promise changed pixels, and a tag
  is only as good as the next program that reads it (the view-only `r` stays as it is).
- The whole set is ONE undo-history entry (D-061): `u` turns all of them back.
- Runs on the batch worker with a progress line (the alt+s / alt+x pattern).
