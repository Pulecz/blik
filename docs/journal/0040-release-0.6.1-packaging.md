# 0040 - 0.6.1: the HEIF/AVIF fix released, packaging per /pkgbuild

- **Date:** 2026-10-06
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-052 (amends D-032)
- **Tag:** v0.6.1 (on aa369d2, after the owner's package test)
- **Done when:** `make dist` writes dist/blik-0.6.1.tar.gz from a clean tree; `namcap
  dist/PKGBUILD` clean or answered by a comment; the namcap error on 0.6.0 is fixed.

> No Rust changed beyond the version number.

## What + why
The T-001 fix (journal 0038) was committed, but the version stayed 0.6.0, so `make dist`
still staged blik-0.6.0.tar.gz. Built that way, the fix would have shipped as a second
0.6.0-1: pacman and the other machines see no update for an unchanged version-release
(make-dist.md 8). The owner caught it. The cause was mine: D-032 already made the bump the
agent's job, and instead of doing it I filed the release as a question (TODO_human H-7).
D-052 now says it outright - a shipped-bug fix gets its bump unasked - and CLAUDE.md's
release line carries that reason.

The owner also asked for the release to go through the /pkgbuild skill (their packaging
standard, `a packaging standard/make-dist.md`). Ruling the same day: adopt it, with one
exception - the agent runs `make dist` and namcap only; the owner runs `cd dist && makepkg
-sircf` (D-032's reason stands: two makepkg runs in one dist/ clobbered each other). The
audit against the skill found:

- **A real packaging bug:** namcap on the 0.6.0 package reported `E: Dependency
  libjpeg-turbo detected and not included` - the lossless-rotate feature (`turbo`, v0.6.0)
  links libturbojpeg, and the PKGBUILD never listed it. Every machine without
  libjpeg-turbo would have failed to start blik. Added.
- `depends`: `gcc-libs` -> `glibc` + `libgcc` (what the binary links). wayland,
  libxkbcommon and vulkan-icd-loader stay with a comment: namcap cannot see them because
  winit and wgpu load them at run time (the binary names `libwayland-client.so.0`,
  `libxkbcommon.so.0`, `libvulkan.so.1`). fontconfig dropped: neither linked nor loaded,
  and blik never asks resvg for system fonts. libheif out of makedepends (it is a depend).
- The `url` pointed at a GitHub repository that does not exist (no git remote); removed,
  with a comment answering namcap's "Missing url". Maintainer address corrected.
- `check()` ran the tests with `--release`, which turns off overflow checks and
  `debug_assert!`; now a debug test build. `RUSTUP_TOOLCHAIN=stable`, `CARGO_TARGET_DIR`
  and `cargo fetch --target host-tuple` per the Arch Rust guidelines.
- LTO stays on: no crate in the build compiles C (turbojpeg-sys and libheif-sys link the
  system libraries through pkg-config); the comment says when that would change.
- `make dist` now refuses a tree whose tracked files differ from HEAD (`ALLOW_DIRTY=1`
  overrides) and rebuilds the tarball on every run - before, a tarball already present for
  the same version was silently reused, so a later commit could miss the package.
- The driver should be a justfile for a Rust project (make-dist.md 7b); not now, T-023.

## Key files walked
- `dist/PKGBUILD`, `Makefile` (`dist`, `check-pkgver`), `Cargo.toml` + `Cargo.lock`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** fontconfig is not needed at run time. **Would break if:** a library loads
  `libfontconfig.so` by a name the binary's strings do not show, or resvg is later given
  system fonts - then it comes back as a depend. **DESIGN bet:** D-052.
- **Assumed:** the owner's `makepkg -sircf` runs check() in debug mode in reasonable time
  (one extra debug build of the workspace). **Would break if:** it is too slow to bear -
  then `--release` returns with a comment, a recorded trade.

## How to verify
- `namcap dist/PKGBUILD` -> no output beyond the answered url line; `make dist` -> `wrote
  dist/blik-0.6.1.tar.gz`; `tar tzf dist/blik-0.6.1.tar.gz | head -1` -> `blik-0.6.1/...`.
- After the owner's build: `namcap dist/blik-0.6.1-1-x86_64.pkg.tar.zst` shows no `E:`
  line (TODO_human H-8).

## Owner's package test (2026-10-06, TODO_human H-8)
Built with `makepkg -sircf`, AVIF files open in the viewer and the grid. namcap on
blik-0.6.1-1: no `E:` line; four `W:` lines, all expected - `ld-linux-x86-64.so.2` "unused"
(the dynamic loader, namcap noise) and wayland / libxkbcommon / vulkan-icd-loader "may not
be needed" (dlopen'd, answered in the PKGBUILD comment). Tagged v0.6.1. The owner is moving
tmp_broken_avifs/ to a media library organizer for the essence task.
