# 0355 - The Phosphor font carried in blik, egui-phosphor dropped (T-292, D-322)

- **Date:** 2026-11-14
- **Commits:** (this) crates/blik/assets/Phosphor.ttf + LICENSE-Phosphor, chrome.rs,
  Cargo.toml, dist/PKGBUILD
- **Tier:** 2 (a dependency removed, an asset added; the look must not change)
- **Decisions:** D-322 (amends D-144), D-321 alongside (the accurate DCT, no code)
- **Done when:** (T-292's first half) blik's toolbar draws from a font it carries,
  egui-phosphor leaves Cargo.lock, a test checks every icon's code point is in the font, and
  the chrome views' screenshots are pixel-identical before and after

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
blik's toolbar icons are glyphs of the Phosphor icon font (D-144). Until now the font came
from the egui-phosphor crate, whose latest release (0.14.0) asks for egui 0.36. eframe 0.37
(T-292) would then build two eguis (journal 0353). The owner chose option (c) on 2026-11-14:
blik keeps the font itself.

What blik took from egui-phosphor was small:
- the font file's bytes;
- 18 names for code points, such as `CARET_LEFT` = U+E138. An icon font puts each icon at a
  code point in Unicode's private area, and drawing that one-character string draws the
  icon.

Both now live in blik:
- `crates/blik/assets/Phosphor.ttf` is the crate's own `res/Phosphor.ttf`, copied byte for
  byte (sha256 06b91e02..., 488,636 bytes). The binary carries the same bytes as before, so
  its size does not move.
- `GLYPHS` in chrome.rs maps the registry's icon names to the 18 code points, copied from
  egui-phosphor 0.14.0's table.
- The font is MIT. The licence is in `assets/LICENSE-Phosphor`, with the copyright line from
  Phosphor's own repository (the font's name table has none). The package installs it to
  /usr/share/licenses/blik/.

The whole font is carried, not a subset of the 18 glyphs. The size is the same as before, no
font tool is needed, and a new icon is one row in `GLYPHS`.

Back to the crate: once egui-phosphor ships a release for the egui blik uses (T-314).

## Measured
- `scripts/ui-shots.py` on bench_kit's headless sway at 1280x720, the 0.6.102 package
  against a release build of this change with the package's features: viewer-menus,
  viewer-toolbar, viewer-full, menu-bar-f10 and book (the comic book mark's glyph). 0 of
  921,600 pixels differ in each of the five. The toolbar shot shows the 17 icons, not the
  word labels.
- `just test` (the new test included), `just test-minimal`, both clippy runs with zero
  warnings, `just fmt-check` and `just deny` pass; `grep -c egui-phosphor Cargo.lock` prints
  0.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`include_bytes!`:** puts a file's bytes into the binary when it is compiled, as a
  `&'static [u8]`. egui-phosphor did the same inside its own crate, which is why the size
  holds.
- **A dev-dependency:** a crate only the tests use. The test reads the font's character map
  through skrifa, the font reader blik-core and egui already build, so Cargo.lock gains
  nothing.
- **Why not egui's own `has_glyph`:** with a font family of one font, egui treats that font
  as the replacement-glyph font too, and `has_glyph` then answers "no" for every character
  (epaint 0.36.2 text/font.rs). skrifa reads the font's table directly.

## Key files walked
- `crates/blik/src/chrome.rs`: `PHOSPHOR_TTF`, `GLYPHS`, `glyph`, `load_icons`, the test.
- `crates/blik-core/src/chrome.rs`: `Command::icon`, `TOOLBAR` (the names the test walks).
- egui-phosphor 0.14.0: `res/Phosphor.ttf`, `src/variants/codepoints.rs`, `README.md`
  (licences).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the copied code points are right. **Would break if:** a code point is
  mistyped and lands on another icon. The test catches a code point the font lacks, not a
  wrong icon that exists; the pixel check of the chrome views caught none (0 pixels differ).
- **Assumed:** the licence text from github.com/phosphor-icons/web is the font's. **Would
  break if:** the font's licence changed after 0.14.0's copy. egui-phosphor's README names
  that file.

## How to verify
- `sha256sum crates/blik/assets/Phosphor.ttf` against egui-phosphor 0.14.0's
  res/Phosphor.ttf.
- `cargo test -p blik every_icon_is_in_the_carried_font`.
- `grep -c egui-phosphor Cargo.lock` prints 0.
