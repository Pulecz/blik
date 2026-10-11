# 0118 - The manifest names the GPU and decoder packages and diffs two runs (T-061)

- **Date:** 2026-10-11
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new (journal 0097's manifest, extended)
- **Done when:** one command says what differed between the rigs of two runs; checked on the
  2026-10-09 / 2026-10-11 pair that journal 0117 had to correct.

> Plain English for an owner who does not read Rust fluently.

## What + why
You asked to keep noting every package that could affect the GPU, "not just kernel, mesa,
radeon drivers and such". Every installed package was already noted: each result CSV has a
`.packages.txt` beside it with the full `pacman -Q` (3405 lines today). What was missing is
a way to read it. Journal 0117 said "the packages are the same" after checking only the
handful the manifest names; 87 others had changed.

Two changes:
- **Named packages.** The manifest itself now lists, with versions:
  - the GPU and display stack: mesa, Vulkan, libdrm, libglvnd, LLVM (the GL driver's
    shader compiler), SPIR-V tools, wayland, pixman, sway, wlroots, Xwayland, grim and every
    linux-firmware package;
  - the decoders and toolkits the twelve viewers draw with: libjpeg-turbo, libpng, libwebp,
    libavif, dav1d, aom, libheif, libjxl, giflib, librsvg, libtiff, gdk-pixbuf2, imlib2,
    glycin, GTK 3 and 4, Qt 5 and 6;
  - per GPU, its VBIOS version.
- **A diff.** `python -I bench/manifest.py --diff A.manifest.json B.manifest.json` prints
  what differs between two runs. It covers the kernel and its command line, the named
  packages, the GPUs and outputs, the open windows by app, the GPU's power level, then
  every other changed package with both versions.

## What the diff found at once (2026-10-09 09:00 vs 2026-10-11 11:10)
- Open windows 26 -> 62: foot 25 -> 61, editor 0 -> 1, another program 1 -> 0. This is T-061's
  first lead.
- 87 other packages changed. Of the twelve contenders only Geeqie: 3.2 -> 3.3. Part of
  Geeqie's faster open and next on 2026-10-11 is its own update.
- No GPU or display package changed.

## Key files walked
- `bench/manifest.py`: `GPU_PACKAGES`, `DECODE_PACKAGES`, `graphics()`, `diff()`,
  `selftest()`.
- `justfile`: `bench-test` runs `--selftest`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the named lists cover what moves a viewer's numbers. **Would break if:** a
  change outside them moves numbers. The diff still prints every other changed package, so
  nothing is hidden, only not named.
- **Risk:** the open-windows count is a proxy. It counts windows, not how busy they keep
  sway. Spike S16 tests whether busy clients move the probe's delay.

## How to verify
```
just bench-test
python -I bench/manifest.py --diff bench/results/2026-10-09-desktop-probecheck-pc.manifest.json bench/results/2026-10-11-desktop-t060-dp1-rel-A.manifest.json | head -6
```
The first prints `manifest selftest: ok`. The second starts with `open windows: 26 -> 62`
and `open windows foot: 25 -> 61`.
