# 0449 - The toolbar's Phosphor icons from egui-phosphor again (T-314)

- **Date:** 2026-12-19
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-144 (the icons), D-322 (its "back to the crate" clause, now done)
- **Done when:** blik takes Phosphor's font and code points from egui-phosphor, one egui in the build, the
  toolbar's checks pass.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
blik's toolbar draws its icons with the Phosphor icon font. When blik moved to egui 0.37 (T-292),
egui-phosphor only supported egui 0.36, and taking it would have built two eguis, so D-322 copied the font
file and its code points into blik and said to go back to the crate once a release caught up. egui-phosphor
0.15.0 (2026-12-03) asks egui 0.38, the egui blik moved to in T-464 (journal 0447).

Now the font comes from the crate (`Variant::Regular.font_bytes()`, its `regular` feature alone) and the
33 code points from its constants (`egui_phosphor::regular::CARET_LEFT` ...): a new icon is a name, never a
hand-copied number. The crate's font is byte for byte the file blik carried (488,636 bytes), so the toolbar
looks the same. blik keeps adding the font in its own family at the highest priority, and does not take the
crate's 0.1 downward nudge: that is for icons set inside a line of text, while blik draws an icon alone on a
button. `crates/blik/assets/Phosphor.ttf` is gone from the tree; `LICENSE-Phosphor` stays and still ships,
since the font is still in the binary.

## Concepts explained (Rust / Wayland / GPU / terminal)
- `optional = true` plus `chrome-icons = ["dep:egui-phosphor"]`: the crate is compiled only when the feature
  is on, as the font was before; a build without `chrome-icons` shows words on the toolbar and carries no
  font.
- A `const fn` (`font_bytes`) can fill a `static`, so the font is still a constant in the binary, not read at
  run time.

## Key files walked
- `crates/blik/Cargo.toml` - the dependency and the feature.
- `crates/blik/src/chrome.rs` - `PHOSPHOR_TTF`, `GLYPHS`, the test `every_icon_is_in_the_font`.
- `crates/blik/assets/LICENSE-Phosphor`, `dist/PKGBUILD` - the licence note.
- `DESIGN.md` - D-144 and D-322.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** egui-phosphor keeps following egui's releases. **Would break if:** it lags again at the next
  egui blik takes: the D-322 way (carry the font, the constants copied once) is the fallback, a small change.
- **Assumed:** the crate's code point constants match its font. **Would break if:** they drift; the unit test
  checks every icon blik names against the font's own character map.

## How to verify
- `cargo tree -d -p blik | grep -E '^(egui|epaint|emath|ecolor|eframe) '` prints nothing.
- `just test` 799 (`every_icon_is_in_the_font`), `just test-minimal` 635, both clippy runs, `just
  clippy-features` (`chrome-icons` alone builds the crate in), `just deny`, `just unsafe-check`.
- `just chrome-test` 119 of 119: the toolbar logs its 17 buttons in `toolbar` and `full`.
