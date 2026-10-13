# 0155 - Spike S20: libjxl decodes JPEG XL ten times faster than jxl-oxide (T-082)

- **Date:** 2026-10-13
- **Commits:** this commit
- **Tier:** 3 (spike S20)
- **Decisions:** D-158 (the order), D-159 / D-129 (jpegxl-rs's licence no longer blocks it);
  the adoption is the owner's ruling, a D-row after it
- **Done when:** spikes/jxl_decoders with RUN.md + RESULTS.md (Verdict), decode ms per file
  of public-formats' two JXL files and the camera set re-encoded, binary size and build cost
  of each, the owner's ruling as a D-row

> Plain English for an owner who does not read Rust fluently.

## What + why
blik reads JPEG XL with jxl-oxide, a decoder written in Rust. In the public baseline
(journal 0149) blik opened a 12 MP JPEG XL in 289 ms on DP-1, and swayimg, which uses the
reference library libjxl, in 142. jpegxl-rs, the Rust binding to libjxl, had been turned
down only because of its licence, and D-129 removed that reason.

The spike decodes the same files with both:
- public-formats' two JPEG XL files;
- the ten CC0 camera photos re-encoded with `cjxl -d 1`.
It alternates the decoders over 7 rounds and compares their pixels. libjxl ran two ways: its
thread pool on every core, and its "resizable" runner, which picks a thread count per
picture (swayimg's way, RESEARCH_swayimg round 2).

## Results
**Verdict: PASS for libjxl** (spikes/jxl_decoders/RESULTS.md):
- **12 MP:** 245 -> 28 ms;
- **17.7 MP camera photos:** 363 -> 35 ms;
- **ratio:** 0.09-0.11x against a bar of 0.7x;
- **pixels:** within 1 level on every file;
- **binary:** libjxl adds 0.07 MB to the stripped binary (it links the system library);
  jxl-oxide adds 2.85 MB.
The libjxl package is already on this box for ffmpeg, swayimg, geeqie, glycin, gimp and
others.

## What the owner rules
Switch blik's `jxl` feature from jxl-oxide to libjxl. The proposal, each option and what it
gives up are in the final report of this session and in RESULTS.md's Decision section. Only
after the ruling: a D-row, then the switch as its own task.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the 32-thread box's ratio holds on small machines. **Would break if:**
  libjxl's speed comes mostly from threads; on the 4-thread Toshiba the ratio may shrink.
  jxl-oxide uses every core too (rayon), so both lose alike. UNVERIFIED.
- **Assumed:** a 1-level difference is rounding. **Would break if:** a colour-managed file
  (ICC) decodes differently; none of these files carries an unusual profile.
- **Assumed:** the system libjxl stays ABI 0.12 for jpegxl-rs 0.16. **Would break if:** Arch
  moves libjxl to 0.13 before jpegxl-rs follows; the package would then need a rebuild, as
  with libheif today.

## How to verify
- `cargo build --release --manifest-path spikes/jxl_decoders/Cargo.toml`, then
  `spikes/jxl_decoders/target/release/blik-spike-s20 7 <files.jxl>`.
- The camera set: `cjxl --lossless_jpeg=0 -d 1 <photo.jpg> <photo.jxl>` per file.

## The ruling (2026-10-14)
Adopted: "adopt libjxl (recommended)" (D-168). The switch is T-105.
