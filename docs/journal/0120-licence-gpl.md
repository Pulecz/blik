# 0120 - Licence: GPL-3.0-or-later

- **Date:** 2026-10-11
- **Commits:** this commit
- **Tier:** 2 (the licence text is 674 lines; the change itself is a licence swap)
- **Decisions:** D-129
- **Done when:** the tree, Cargo.toml and dist/PKGBUILD all say GPL-3.0-or-later, the FSF text is
  in `COPYING`, the vendored eframe keeps its own licence, namcap and docs-check are clean.

> Plain English for an owner who does not read Rust fluently.

## What + why
blik was MIT OR Apache-2.0, the usual pair in Rust. Both let anyone put blik's code into a
closed-source program, as long as they keep the copyright line (MIT) or the licence and a
NOTICE file (Apache). You ruled that out: "I don't want closed-source projects taking things
from blik and putting it in their closed source mess". GPL-3.0-or-later says that whoever hands
out a program containing blik's code must hand out that whole program's source under the GPL
too. It is also public_release_standard's default.

## Concepts explained
- **What GPL does not cover.** Copyright protects code, not ideas. The cull loop, the undo
  design and the bench method are written up in DESIGN, which is published with the code; anyone
  may build the same features from scratch. No licence stops that.
- **"or later"** lets a future GPL version apply too; the FSF's usual wording.
- **Mixing licences.** The vendored eframe fork stays MIT OR Apache-2.0 inside a GPL blik; that
  direction is allowed. Every dependency fits GPL-3: egui, wgpu and image are MIT / Apache,
  libheif is LGPL, libjpeg-turbo BSD-style, rav1e, oxipng and jxl-oxide permissive. Programs that
  only talk to blik over a socket or HTTP are separate programs; the GPL does not reach them.
- **Code written by models.** US Copyright Office guidance says purely machine-generated material
  has no human author, and EU law asks for a human's own creation as well. How much protection
  this licence gives vibecoded code is unsettled law; your rulings and design work may count.
  Not legal advice.

## Key files walked
- `COPYING` - the FSF text, copied from the system's own copy (sha256 8ceb4b9ee5adedde..., the
  same in two packages).
- `Cargo.toml` `license`, `dist/PKGBUILD` `license=()` and `package()`: the package no longer
  installs licence files; GPL-3.0-or-later is a common SPDX id that Arch's `licenses` package
  already ships (make-dist.md 6c).
- `README.md` - a licence section; `RESEARCH_batch-uses.md` point 5 - jpegxl-rs (GPL) now fits.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no dependency is GPL-incompatible. **Would break if:** a new dependency is
  licensed against it (some "non-commercial" or GPL-2.0-only code). Each new dependency's D-row
  names its licence. **DESIGN bet:** D-129.
- **Risk:** the installed 0.6.25 package still says MIT / Apache in its metadata until the next
  release; nothing is published, so nothing depends on it.

## How to verify
```
cargo metadata --format-version 1 --no-deps --offline | grep -o '"license":"[^"]*"'
namcap dist/PKGBUILD
```
Both crates say `GPL-3.0-or-later`; namcap prints only the "Missing url" line the PKGBUILD
answers in a comment.
