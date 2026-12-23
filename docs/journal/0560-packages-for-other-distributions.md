# 0560 - Packages for Fedora, openSUSE, Debian and Nix

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Tasks:** T-549, T-550, T-551
- **Decisions:** D-457, D-458 (DESIGN 51)
- **Disk:** a run leaves its packages and logs in `pkg/*/out` (ignored by git), up to 300 MB, and build images in podman, 2 to
  3 GB each

## What + why
0.7.0 is for Linux, and Linux is more than Arch (D-449). Each recipe builds blik from a release's tag in a container, so this
PC's own libraries cannot help by accident, then installs the package in a second, fresh container and looks at the screen
there: a red picture, then a clip that is blue and turns green.

| for | result | time |
|---|---|---|
| Fedora 45 | PASS | 19 min, held to 10 threads |
| openSUSE Tumbleweed | PASS | 8 min at full speed |
| Debian 13 | tests and lintian without errors, PASS | 10 min on testpc, before the fast tests |
| Debian testing | the same, PASS | 11 min on testpc, before the fast tests |
| Nix | PASS, on testpc | 11 min |

## Concepts explained
- **A vendored build.** A distribution's build has no network, so the sources of the 400 crates travel with it: `cargo vendor`
  writes them into one folder by the versions of Cargo.lock.
- **Backports.** Debian 13 keeps the Rust of its release day. Its backports carry newer ones, built for Debian 13; only Rust
  comes from there.
- **What a packaging tool cannot see.** rpm and dpkg read which libraries a program is linked with. blik opens libmpv and
  libarchive while it runs, so they are named by hand in each recipe.
- **A wrapper.** Nix keeps each library in a folder of its own and nothing in `/usr/lib`. blik there is a small script that
  says where the libraries are and starts the real program.

## Decision ledger
- **Assumed:** a build of today says something about a build at the 0.7.0 tag. Fedora, Tumbleweed, Debian testing and Nix move
  on; the recipes run again at the release.
- **Assumed:** the processor's renderer in a container stands for a graphics card at home. The packages are the first thing to
  ask about when somebody reports a black window.
- **Risk:** a distribution moves a library to a new number (libmpv.so.3). rpm and dpkg then refuse the upgrade rather than break
  blik, and a new build is needed.
- **Ruled out:** building libjxl and libjpeg-turbo into the package for Debian 13 and Fedora. Their security fixes would be
  ours to ship.
- **Left out of the tests, by name:** two that want the mount table of a whole system (a build root is a folder), two that want
  libarchive 3.8.11 where it is older, three that decode HEVC on Fedora and openSUSE, which ship no decoder.

## What went wrong on the way
About eight builds failed one after another, most of them after minutes of compiling: files that `dh_clean` deletes and cargo
counts, no `rust-lld` on Debian and Nix, tests that need `bsdtar`, a licence file marked executable, a Tumbleweed image older
than its repository. The cheap order came too late: ask the build image first (which linker, which library versions, do the
macros expand) and try the smoke test on a package that exists; `--no-fail-fast` shows every red test in one build.

The recipes were also slow. `dist/PKGBUILD` compiles the libraries for the tests without optimisation (journal 0053), and that
line had not come along, so 360 libraries were optimised twice. It cost the owner an evening. Both recipes have it now, and
these packages are built at the public release only (D-458).

**Under GNOME** (Debian 13, gnome-shell without a monitor in a container, a made-up login service): blik has a title bar with
three buttons, the first-start question, a picture, and an H.264 clip plays.

**A black clip that was not ours.** On Debian 13 the small test clip stayed black. mpv's own window was black as well, four
starts of four, with Mesa 25.0's llvmpipe, and showed it with softpipe, the other software renderer. A first explanation (the
OpenGL version) came from one lucky start and was wrong; three or four starts of each setting, side by side in 15 seconds, gave
the right one.

## How to verify
`just rpm TAG`, `just deb TAG`, `just nix-check TAG`; each ends in PASS or names the log.

