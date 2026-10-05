# 0015 - Arch packaging (dist/ + PKGBUILD) + XDG config conformance

- Date: 2026-08-27
- Commits: bd8eabb (core config), 0a3e68f (bin init/notice), this (packaging + docs)
- Follows: ../a packaging standard (make-dist.md + xdg-config-defaults.md)

## What + why
So the owner can install blik and daily-drive it (surface pain points) before v0.2. Two
conformant pieces.

1. Config (xdg-config-defaults.md): 3-layer path resolution (`BLIK_CONFIG_HOME` >
   `XDG_CONFIG_HOME`/blik > `~/.config/blik`; + `BLIK_STATE_HOME` for the marker); a
   complete shipped default template (`crates/blik-core/default-config.toml`, drift-tested
   to equal `Keymap::defaults()`); `blik init` seeds it (explicit - never auto / first-run /
   package); `maybe_write_template_update()` writes `config.toml.new` when the shipped
   defaults change (marker advances FIRST, failures silent, user file untouched).
2. Packaging (make-dist.md): version 0.1.0; `LICENSE-MIT` + `LICENSE-APACHE` added; Makefile
   `dist`/`build`/`install`/`uninstall` staging into `dist/` (install PRINTS the pacman
   command, never sudo); `dist/PKGBUILD` builds `cargo --frozen --release -p blik --features
   heif`, `check()` runs the tests, `package()` installs binary + both licenses +
   `config.toml.example` + README.

## Two documented divergences from the standard
- Config OVERLAY vs replace: blik overlays the user's config on the built-in defaults (a
  partial config tweaks one key), not the standard's "config fully replaces defaults" - the
  right model for a keymap (a partial config must not disable every unlisted key). No hidden
  layer: the defaults live in the shipped template that `blik init` writes complete.
- Hash: FNV-1a (change-detection) instead of filtrum's sha256 - no crypto dep for a courtesy
  notice.

## Verified
- 14 blik-core tests incl. template==defaults, path precedence, `init`, and the `.new`
  mechanism.
- Under `BLIK_CONFIG_HOME` isolation: `blik init` writes then reports-exists; the real
  `~/.config` is untouched; a fresh init does not spuriously write `.new`.
- `make dist` -> `blik-0.1.0.tar.gz` (top dir `blik-0.1.0`, includes vendor/eframe, 109
  tracked files); `make build` -> `dist/blik-0.1.0-1-x86_64.pkg.tar.zst` (8.2 MB) via
  makepkg; `check()` (tests) ran in the build. `sudo pacman -U ...` is the owner's step.

## namcap notes (a real pain-point-finder)
- FALSE POSITIVES: namcap flags wayland / libxkbcommon / fontconfig / vulkan-icd-loader as
  "may not be needed" because wgpu + winit `dlopen` them at runtime (not in the ELF NEEDED).
  They ARE required; kept. libheif is linked directly (no warning). glibc/gcc-libs are the
  base runtime.
- FIXED: "Package contains reference to $srcdir" - Rust bakes source paths into panic
  strings. Added `RUSTFLAGS=--remap-path-prefix=$srcdir=/` in build()/check() so the shipped
  binary carries no build path.

## Assumptions + risks
- `url` in the PKGBUILD is a placeholder (no public remote yet). depends began as a guess,
  refined via namcap; re-run namcap if the dep set drifts. The heif feature is ON (owner's
  choice) -> libheif is a make + runtime dep.

## How to verify
- `make build`; `sudo pacman -U dist/blik-0.1.0-1-*.pkg.tar.zst`; `blik init`; edit
  `~/.config/blik/config.toml`; break a line -> warning on next run, app still opens.
