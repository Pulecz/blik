# 0211 - the phone-processing line (T-095)

- **Date:** 2026-11-05
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-161 (Luminary's assessment code under GPL-3.0-or-later, with a header),
  D-160 (plugins of this kind are WASM, built in)
- **Done when:** Luminary's `detect` copied with D-161's header as a metadata plugin; unit
  tests on EXIF fixtures per vendor match Luminary's results (its 8 tests ported); the badge
  in the `i` overlay; `[plugins] phone`.

> Plain English for an owner who does not read Rust fluently.

## What + why
A phone does not just take a picture: it merges several frames, removes noise and maps tones
before the file exists (Google's HDR+, Apple's Smart HDR / Deep Fusion, Samsung's Scene
Optimizer). When culling, knowing that a sharp night shot came out of such a pipeline, not
out of the lens, explains what you see. The `i` overlay now says so in one line, for example
"phone processing: Google (HDR+ multi-frame merge)"; a camera's picture gets no line.
`[plugins] phone = false` turns it off.

## How it decides
The rules are Luminary's (the owner's photo-assessment project), copied under D-161's grant;
the plugin file's header names the source file (`comp_photo.rs`) and its commit (b36c2c1).
- EXIF Software containing "HDR+" is Google's pipeline; a Google make or a Pixel model
  without it is Google's camera app, unless the file is a DNG (close to raw).
- Apple make, or an iPhone / iPad model: every iPhone since the 6s processes this way;
  "ProRAW" in Software is noted.
- Samsung make, or an `SM-` model; OnePlus make or model; then a list of phone makes
  (Xiaomi, HUAWEI, Oppo, vivo, Motorola, Nokia, Sony, LG, HTC, ZTE, Realme, Nothing), or
  "phone" / "android" in the model.
- The line names the vendor (a generic phone by its make) and the one method that tells its
  pipeline apart; the methods every phone shares (noise reduction, tone mapping) are left
  out.
- Left out of the copy: Luminary's "what the photographer controlled vs the algorithm" lists
  and its JSON, which blik shows nowhere.

## A defect found in the copy
Luminary's phone-make list holds "Sony", so every Sony Alpha, RX100 or ZV-1 picture reads as
a phone's. blik's copy excludes Sony models starting ILCE, ILCA, DSC-, NEX-, SLT-, DSLR-,
ILME or ZV- (Sony's camera lines); an Xperia (`XQ-AT51`) still reads as a phone. A unit test
holds both. Luminary gets the note in the handoff T-096 writes (this plan's XMP step), since
one handoff per sibling stands at a time.

## Concepts explained
- **Metadata contract.** blik reads the EXIF itself and hands the plugin plain `key=value`
  lines; the plugin returns text. It never sees the file or the pixels. The shake-risk
  plugin uses the same contract, and both now get the same lines from one EXIF read per
  picture (`stats::exif_fields`, which replaced `shake_fields`).
- **A value cannot pose as a line.** A Make like "Google\nSoftware=HDR+" would add a fake
  line; `exif_fields` keeps only a text value's first line.

## Key files walked
- `plugins/phone/src/lib.rs` - `line` (the overlay text), `detect` and the vendor rules.
- `crates/blik-core/src/stats.rs` - `exif_fields` - Make / Model / Software / exposure /
  focal lines.
- `crates/blik-core/src/plugin.rs` - `Runtime::phone`; the ported tests
  (`phone_matches_luminarys_detect_per_vendor`).
- `crates/blik/src/main.rs` - one block runs both EXIF plugins on the first `i` per picture;
  the phone line after the tilt line, an error as "phone: <error>".
- `scripts/plugin-test.py` - H: a Pixel 8a JPEG gives the HDR+ line; I: `phone = false` runs
  nothing.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** EXIF Make / Model / Software are enough to tell a phone's pipeline. **Would
  break if:** a phone writes no Software tag or an app rewrites it (an editor's export says
  "GIMP" in Software): the vendor still shows from the make, the method may not. Apple's
  MakerNote and Samsung's SEFT trailer, which hold the real mode, are not read. **DESIGN
  bet:** D-161.
- **Assumed:** a Sony model starting with one of the eight camera prefixes is a camera.
  **Would break if:** Sony names a camera line otherwise (it would read as a phone) or a
  phone with one of them (it would read as a camera).
- **Assumed:** the make list's substring tests hold ("LG" anywhere in the make). **Would
  break if:** a camera make contains one of the names; none of the CC0 or test makes does.

## How to verify
- `cargo test -p blik-core --features wasm phone` - Luminary's eight cases, each vendor's
  signature, the generic make, Sony camera vs Xperia, no EXIF.
- `just plugin-test` - checks H and I against the release build.
- The owner's look is in H-90 (0.6.55): a phone-EXIF copy made with exiftool.
