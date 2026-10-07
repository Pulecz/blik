# 0087 - `--srgb`: wide-gamut photos converted to sRGB (T-041)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-105 (from spike S13, journal 0086); D-065 (batch use 17), D-019 (never
  replace)
- **Done when:** spike PASS, then tests with a wide-gamut fixture.

> Plain English for an owner who does not read Rust fluently.

## What + why
`blik shrink --srgb` and `blik convert --srgb` rewrite a picture that carries an embedded colour
profile (Adobe RGB, Display P3, ...) as sRGB and leave the profile out of the copy.
- **The problem:** many web tools, chat apps and older viewers ignore profiles, and so does
  blik's own viewer until v0.9. They show such a photo dull, because they read its numbers as
  if they were sRGB.
- **The fix:** after the conversion the numbers ARE sRGB, so it looks the same everywhere.

What happens to each kind of file:
- **Untagged pictures** (most camera JPEGs) are sRGB already and come out unchanged.
- **Metadata:** EXIF, XMP and the rest still travel as before; only the colour profile is
  dropped. In a JPEG that means the ICC APP2 segments.
- **A profile that cannot be converted fails that file**, with the reason, rather than being
  copied wrongly:
  - a CMYK profile: blik's decoder has already turned the CMYK pixels into RGB, so the profile
    no longer fits them;
  - an HDR profile (PQ / HLG): it needs tone mapping;
  - an unreadable profile.
- **Animations:** an animation with a profile is refused. GIFs never have one.

## Concepts explained
- **Converting vs relabelling.** Simply deleting the profile would change how the photo looks:
  the numbers would then be read as sRGB. Converting changes the numbers so that, read as
  sRGB, they show the colours the profile meant.
- **Out-of-gamut colours.** A Display P3 red is redder than any sRGB red. Relative
  colorimetric clips it to the reddest sRGB red and keeps every colour both spaces share
  exactly.

## Key files walked
- `crates/blik-core/src/srgb.rs`:
  - `to_srgb`: an RGB profile through `Layout::Rgba`, alpha untouched; a grey profile on the
    grey channel;
  - the HDR guard via the profile's CICP tag (moxcms's own PQ profile would otherwise
    convert, with clipped highlights);
  - `options()`: floating point, relative colorimetric (S13).
- `crates/blik-core/src/batch.rs`:
  - `Job::srgb`;
  - the profile is read even with `--metadata none`;
  - the "already fits, copy as it is" shortcut is skipped when a profile must be converted;
  - `NOTE_SRGB` in the summary.
- `crates/blik-core/src/jpeg_meta.rs` - `without_icc` drops the profile's APP2 segments from
  the carried JPEG metadata.
- `crates/blik/src/cli.rs` - `--srgb` (strip / orient / optimize refuse it as an encoder flag).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a wide-gamut photo carries an ICC profile. **Would break if:** the camera only
  marks Adobe RGB in EXIF (ColorSpace = uncalibrated plus the R03 interoperability index), as
  some DSLRs do without embedding a profile. Such a file is treated as untagged sRGB and left
  unconverted. Reading the EXIF hint would be a follow-up if the owner meets one.
- **Assumed:** converting before resizing is fine. **Would break if:** someone wants
  linear-light resampling; blik resamples in the stored curve everywhere, with or without
  `--srgb`.
- **Assumed:** moxcms stays as accurate as S13 measured. **Would break if:** an image /
  moxcms update changes its maths. `srgb::tests` pins 6 Display P3 colours to lcms2's values
  within 1. **DESIGN bet:** D-105.

## How to verify
- `just test`:
  - `srgb::tests`:
    - Display P3 colours equal lcms2's `transicc` values within 1, alpha untouched;
    - a gamma 2.2 grey profile maps to the sRGB curve;
    - CMYK, PQ, HLG and garbage profiles are refused and leave the pixels alone.
  - `batch::tests::srgb_converts_tagged_pictures_and_drops_the_profile`:
    - P3 PNG and JPEG convert to (215, 93, 0), the profile is gone and EXIF is kept;
    - an untagged PNG stays pixel-identical;
    - without `--srgb` the profile is kept.
  - `batch::tests::srgb_fails_a_file_whose_profile_cannot_convert`.
  - `tests/cli_strip.rs` - `strip --srgb` refused.
- Owner: `h28.sh` converts a generated Display P3 picture with and without `--srgb` and
  compares them in Firefox (colour-managed).

## Owner test (H-28, 2026-10-07)
- **The generated Adobe RGB picture:** the `--srgb` copy has no profile, and the source keeps
  its own (exiftool, CHECK ok). The red corner went from 248 (the numbers in Adobe RGB) to 255
  (the same red in sRGB, clipped).
- **In Firefox (colour-managed),** the owner: "Only the 3-profile-dropped.png has different
  colours which is expected". The `--srgb` copy looks like the original, and the copy with the
  profile simply dropped does not.
- **The owner's 10 Panasonic JPEGs with `--srgb`:** 10 written, none "converted to sRGB". They
  carry no profile, so there was nothing to convert.
- Tagged v0.6.20.
