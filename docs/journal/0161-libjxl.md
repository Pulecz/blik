# 0161 - T-105: JPEG XL through libjxl (12 MP decode 191 -> 26 ms)

- **Date:** 2026-10-16
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-168 (libjxl adopted), spike S20 (journal 0155)
- **Done when:** a JPEG XL decodes through libjxl with the `jxl` feature (fixture tests against
  jxl-oxide's pixels, within 1 level, run before jxl-oxide is removed); a headless open of
  public-formats' 08 and 09 is faster; the PKGBUILD depends on libjxl; `blik recompress
  --restore` still works

> Plain English for an owner who does not read Rust fluently.

## What + why
You ruled "adopt libjxl" after spike S20 showed it ten times faster than jxl-oxide. blik now
reads JPEG XL through the system's libjxl, the reference library swayimg also uses:
- **Viewing:** libjxl's "resizable" thread runner picks a thread count per picture, as swayimg
  does. blik asks for 8-bit RGBA, as before.
- **Orientation:** libjxl reports the picture's size before rotation, so for orientations 5-8
  blik swaps width and height (the fixture with orientation 6 opens upright, 24 x 32).
- **`blik recompress --restore`:** libjxl rebuilds the stored JPEG too (jpegxl-rs's
  `reconstruct`). The byte-for-byte test against the original JPEG passes.
- **Package:** `libjxl` moved from optdepends to depends. The minimal build has no JPEG XL
  viewing now; it had pure-Rust jxl-oxide before.

## Results
- **Against jxl-oxide, before it was removed:** a temporary test decoded all six fixtures and
  public-formats' two files with both decoders. The largest difference was 1 level on every
  file; the rotated fixture matched in size.
- **One existing test needed a looser bound:** a 16-bit fixture. The PNG path rounds 16 to 8
  bits as v / 257; libjxl rounds its own way, 1 level off at most. jxl-oxide had matched
  exactly.
- **blik's own decode timer**, old binary against new, 7 rounds alternating: 12 MP 191 -> 26 ms;
  the JPEG-transcoded file 170 -> 19 ms.
- **Headless open of the 12 MP file:** blik 103 ms, swayimg 144 ms (both on libjxl). The run
  was forced past the preflight under a load of about 16 from other sessions. On DP-1 last week
  it was blik 289 against swayimg 142.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** Arch keeps libjxl at a version jpegxl-rs 0.16 links (0.12 today). **Would break
  if:** a libjxl 0.13 soname change lands; the package then needs a rebuild, as with libheif.
- **Assumed:** libjxl's 1-level difference is rounding, not colour. **Would break if:** a file
  with an unusual ICC profile renders differently; blik still has no colour management (T-052).
- **Assumed:** CMYK JPEG XL stays rare. jxl-oxide refused it; libjxl decodes the colour channels
  without the black one, so such a file would look wrong rather than refuse. UNVERIFIED (no
  fixture).

## How to verify
- `just test` (the fixture tests, the restore test); `blik --selftest-decode` on a folder with
  `08-jxl.jxl`.

## Owner test (H-71, 2026-10-16, package 0.6.40-1)
h71: every check ok (the version, blik links libjxl, the recompress round trip gave identical
bytes, both JPEG XL files shown, no decode error), "y". The owner's note: "They are the same
images though, so it's hard to tell, let's do another test with different JPEG XL". So h71b
shows six different photos (five encoded with `cjxl -d 1`, one transcoded JPEG); the tag waits
on it.
h71b (2026-10-16): six different JPEG XL photos; the owner: "H-71 done, JPEG XL decoding indeed
very fast, closed, worth benching on slow z20 and other". Tagged v0.6.40; the slow boxes' run is
asked of bench_kit.
