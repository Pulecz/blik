# 0292 - colour management: a picture's profile is converted to sRGB in the viewer and the grid

- **Date:** 2026-11-10
- **Commits:** (this) `colour` module, `decode::profile_of`, `srgb::convert` in row bands, the
  viewer's and the grid's decode, `[view] colour_management`, `i`'s `colour` field
- **Tier:** 2
- **Decisions:** D-285 (D-105 the converter, S13)
- **Done when:** an embedded profile that is not sRGB shows converted to sRGB in the viewer and
  the grid (ICC in JPEG / PNG / WebP / TIFF / HEIF / AVIF / JPEG XL, HEIF / AVIF CICP), a P3 red
  within 1 of the sRGB value; untagged and sRGB files untouched; PQ / HLG / CMYK unconverted with
  a plate note; `[view] colour_management` turns it off; `i` names the profile; fixture tests per
  format; the open time on / off measured (a B-n) (T-052).

> Plain English for an owner who does not read Rust fluently.

## What + why
A photo from a phone or a camera set to Adobe RGB stores its colours in a wider space than the
screen's sRGB, and says so in an embedded profile. blik used to put those numbers on screen as if
they were sRGB, so a Display P3 photo looked dull and an Adobe RGB one washed out, while GNOME's
Loupe and the browsers showed it right. Now the decode reads the file's profile and, when it is
not sRGB, converts the pixels to sRGB before they reach the screen: in the viewer, and in the
grid's thumbs, so both show the same colours (D-285). The converter is the one `--srgb` has used
since 0.6.20 (moxcms, spike S13: within 1 step of lcms2).

What it shows: `i`'s full panel has a `colour` line (`colour: Display P3 -> sRGB`, `colour: sRGB
IEC61966-2.1`, `colour: no profile`); `--verbose` prints the same once per picture. An HDR
profile (PQ / HLG) needs tone mapping blik does not do, and a profile moxcms cannot read cannot be
converted; those are shown as decoded and the status plate says so, as the damaged-JPEG line
does. `[view] colour_management = false` turns it all off.

## Concepts explained
- **Where a profile lives.** Each format keeps it somewhere else: a JPEG in APP2 segments, a PNG
  in its iCCP chunk, a WebP in its ICCP chunk, a TIFF in tag 34675, a HEIF / AVIF in its colour
  box (an ICC profile, or just four code numbers from ITU-T H.273, the "colour tag" phones write),
  a JPEG XL in its header. `decode::profile_of` asks the right reader for each and returns either
  the ICC bytes or the colour tag's two numbers (primaries and transfer).
- **Skipping sRGB.** Many files carry an sRGB profile (cameras, editors), each a little different.
  Converting sRGB to sRGB costs the same as a real conversion and changes nothing, so blik first
  converts 27 test colours (each channel 0, 128, 255): if none moves by more than 1 step, the
  profile is sRGB in effect and the picture is left alone.
- **Row bands on threads.** A 24 MP conversion on one thread takes tens of milliseconds. Above
  1 MP the picture is cut into up to four bands of rows, each converted on its own thread inside a
  `std::thread::scope` (threads that must end before the function returns, so they may borrow the
  picture). The result is pixel for pixel the same as one thread's (a unit test checks it).
- **A process-wide switch.** `[view] colour_management` is read once when the config loads and
  kept in an `AtomicBool`, a flag every worker thread can read without a lock.

## Key files walked
- `crates/blik-core/src/colour.rs` (NEW) - `Profile`, `Colour` (what was done, its `line()` for
  `i` and its `note()` for the plate), `manage` for the viewer's frames, `manage_image` for one
  thumb or fit copy, the sRGB lattice check, the colour tag's moxcms profile.
- `crates/blik-core/src/decode.rs` - `profile_of` per backend, `heif::profile` (ICC first, else
  the colour tag), `jxl::profile` (libjxl's colour encoding as ICC), `tiff_icc`.
- `crates/blik-core/src/srgb.rs` - `convert` takes a parsed profile and a thread count;
  `to_srgb` (the batch commands') calls it on one thread as before.
- `crates/blik-core/src/prefetch.rs` - `decode_entry` reads the file once for the decode and the
  profile; a scaled JPEG's fit copy is converted after the scaling (fewer pixels).
- `crates/blik-core/src/thumbs.rs` - both thumb paths (the JPEG's own preview or scaled decode,
  the full decode) convert the thumb.
- `crates/blik/src/main.rs` - the `colour` field of `i`, the verbose line, the plate's note.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the screen is sRGB. **Would break if:** the owner's monitor is wide-gamut and
  calibrated; then sRGB pictures look oversaturated there too, a display-profile stage (post-1.0,
  the Wayland colour-management protocol) is the answer. **DESIGN bet:** D-285.
- **Assumed:** the image crate's TIFF decoder reads ICC. **Broke:** the P3 TIFF fixture showed
  image 0.25.10 answers None for a tag exiftool reads, so TIFF's profile now comes through
  kamadak-exif (`tiff_icc`), and `Meta::read` takes it from there too, which means
  `blik convert` / `--srgb` of a TIFF now keep or convert its profile where they silently lost it
  before. **Would break if:** a TIFF keeps its profile only in a later image of the file.
- **Assumed:** converting after the JPEG's scaled decode equals converting before it within a
  step. The conversion is per pixel and the scaling an average, so colours near the gamut's edge
  can differ by a step or two; the fit copy is replaced by the full decode on zoom.
- **Risk:** a grid thumb cached on disk before 0.6.84 (T-015, off by default) stays as decoded
  until the cache is cleared; the grid's `i` panel has no `colour` line (the thumb's result is
  not kept).
- **Measured (B-73):** the cost per open. A 24 MP Display P3 JPEG's scaled first paint takes
  3.3 ms more (33.1 against 29.8 ms off), its full decode 21.9 ms more (67.8 against 45.9, the
  conversion on four threads); sRGB-tagged and untagged files cost nothing measurable.
- **Owner check (H-124, 2026-11-11, 0.6.84):** the colour line and the switch's "not managed" line
  seen; on against off not told apart by eye, because h124 used a near-grey photo
  (cc0-camera-05, a snowflake): "can't tell on this photo". The test's slip, not the feature's
  (POSTMORTEM 2026-11-11); H-125 repeats the look on the photo with the largest measured delta.
- **Owner check (H-125, 2026-11-11, 0.6.85):** a colour card and its LargeRGB-tagged copy side
  by side (`--compare-pairs`): with colour management on the owner saw them the same, off the
  copy duller; on screen the panes measured dE00 0.25 and 9.2 (a screenshot, pane against pane).

## How to verify
```
just test        # colour::tests: P3 PNG / TIFF / HEIF (ICC) / AVIF (colour tag) / JPEG XL
                 # fixtures and blik-written JPEG / WebP show (215, 93, 0) within 1 (3 for JPEG);
                 # prefetch: the viewer's full and scaled paths; thumbs: the grid's thumb
```
Results (2026-11-10): 12 colour tests PASS; `just test`, `just test-minimal`, clippy on both
feature sets and `just fmt-check` clean. The fixtures (`testdata/colour-p3*`) are 16x12 of
(200, 100, 0) tagged Display P3, made with ImageMagick 7, heif-enc 1.23.7, avifenc and cjxl 0.12
(the commands in `colour::tests::fixture`'s comment); moxcms writes a 598-byte profile, which
libpng refuses (no multiple of 4), so the fixtures carry it padded to 600.
