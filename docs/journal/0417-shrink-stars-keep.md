# 0417 - a media library organizer's stars, the bar that shrinks the tiles, a kept tile button, trash 5.4 (T-392, T-393, T-395, T-380)

- **Date:** 2026-11-26
- **Commits:** see each part
- **Tier:** 2
- **Decisions:** D-376, D-377, D-379
- **Done when:** the rows' own (TASKS T-392, T-393, T-395, T-380)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why

### T-392: a media library organizer's rating stars drew as boxes (D-379)
a media library organizer's Tab panel and its item toast carry the rating as U+2605 (a filled star) and U+2606 (an
empty one). In a view tile, which is what a media library organizer opens its video lists as, blik draws that text
itself with egui. egui 0.37 split its fonts: `default_fonts` now holds only Ubuntu-Light, Hack
and a few icons. The two emoji fonts that hold the stars, NotoEmoji and emoji-icon-font, moved
behind a new feature, `monochrome_emoji_fonts`. blik moved to eframe 0.37 in 0.6.103 (T-292) and
asked for `default_fonts` only. So from 0.6.103 to 0.6.129 every star, check mark or emoji in
blik's own text was a box (POSTMORTEM 2026-11-26).

eframe does not pass that feature on, so blik's Cargo.toml names egui itself, at eframe's exact
version and only for the feature. Cargo merges the features of one crate at one version, so blik
still builds one egui, the one eframe uses. The arboard line next to it is the same trick. The
fonts add 743 KB to the binary.

A plain tile is a libmpv core: its OSD text goes through libass and fontconfig, as in mpv, and
blik sets no OSD font there, so a plain tile was never affected.

Checks: a unit test asks egui's font set for U+2605, U+2606 and U+2714. `--verbose` prints
`blik: show-text glyphs missing N (first U+XXXX)` and the same for `osd-overlay`: a count and a
code point, never the text. ipc-test sends a media library organizer's toast and panel shapes with the stars and wants
0 missing.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the feature-only `egui` entry stays at eframe's exact version. **Would break if:**
  an eframe bump leaves it behind; Cargo then builds two copies of egui. The release's
  `cargo tree -d` shows it, and `just check` fails on the type mismatch. **DESIGN bet:** D-379.

## How to verify
- `cargo test -p blik text_font_has_the_stars`.
- `just ipc-test`: "A: show-text and osd-overlay draw a media library organizer's stars (no glyph missing)".
- The owner: Tab on a rated file in a tiles window from a media library organizer shows stars.
