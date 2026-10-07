# 0072 - Leaner builds: two free trims and one `avif-out` feature

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-087 (supersedes D-059's core / standard / full split; updates D-060)
- **Done when:** the two trims are in every build, AVIF output is the `avif-out` feature,
  the PKGBUILD has a documented `_features=` line, `make test-minimal` runs the minimal
  build; both test matrices and clippy pass; the package binary shrinks by ~2.7 MB.

> Plain English for an owner who does not read Rust fluently.

## What + why
T-025 (journal 0071) showed where blik's size comes from. The owner ruled the result
(D-087):
- **Every build drops what blik never uses.** The image library now compiles only the
  formats blik opens or writes (JPEG, PNG, GIF, WebP, BMP, TIFF). Exotic ones like EXR and
  TGA are out. The SVG renderer loses its text engine; it never had fonts, so SVG text did
  not render before either. A new test pins that SVG shapes still render. The package
  binary goes from 31.07 MB to 28.39 MB, with no feature lost.
- **AVIF output is a switch, `avif-out`.** On in the package. Off saves 3.4 MB more, and
  `convert --to avif` / the chooser's `a` say "AVIF output not compiled in". AVIF viewing
  is separate and unaffected.
- **No other tiers.** Gating the folder tree, edits or the batch commands would save under a
  megabyte and double the code paths to test. D-059's core / standard / full plan is
  superseded.

For people building the package themselves, `dist/PKGBUILD` now starts with
`_features=(turbo avif-out heif libwebp)`, one comment per switch. Removing a word builds
without it; an empty list is the minimal pure-Rust build. `make test-minimal` runs every
test of that minimal build (243 tests). `make test-features` tries each switch alone. It first
needed the cargo-hack tool; on Arch that package depends on rustup, which replaced the owner's
rust package (H-22), so it is now `scripts/test-features.sh`: plain cargo, no features first,
then each switch named in crates/blik/Cargo.toml alone. First run (2026-10-07, rust 1.99.0):
all pass - no features 244 tests, turbo 258, avif-out 245, heif 246, libwebp 245.

## Concepts explained
- **default-features.** A library's own on-by-default switches. `default-features = false`
  plus an explicit list keeps only what is named.

## Key files walked
- `crates/blik-core/Cargo.toml`, `crates/blik/Cargo.toml` - the trims, `avif-out`, the
  pass-through switches (`blik --no-default-features` = minimal).
- `crates/blik-core/src/encode.rs` - `AVIF_OUT`, `NOTE_NO_AVIF`; `crates/blik/src/cli.rs` +
  `main.rs` refuse AVIF early when it is off.
- `dist/PKGBUILD` (`_features`), `Makefile` (`test-minimal`, `test-features`),
  `scripts/test-features.sh`.

## Measured (2026-10-07)
Package build (turbo + avif-out + heif + libwebp), stripped: 28,393,208 bytes (0.6.13:
31,067,608). `convert --to avif` still writes AVIF. Tests: 261 full, 243 minimal; clippy
clean in both.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nobody opens EXR / TGA / ICO / PNM / QOI / DDS / HDR with blik. **Would break
  if:** a user does - blik never listed those extensions, so they never appeared in a folder
  view. Opening one by name now fails with "unsupported format". **DESIGN bet:** D-087.

## How to verify
- `make test`, `make test-minimal`; `cargo clippy --workspace --all-targets` with
  `--features blik/heif,blik/libwebp` and with `--no-default-features`.
- Owner: H-21 installs the package (same features, smaller binary).

## Owner test (H-21, 2026-10-07)
Installed /usr/bin/blik: 27,823,208 bytes (0.6.13: 31.1 MB; makepkg strips a little more
than `strip -o`). `convert --to avif`: 1 written, 9.0 -> 1.8 MB in 3.9 s. The SVG test
(rectangle + circle) and the photo viewer behave as before. Tagged v0.6.14 -> bac0098.
