# 0377 - the rating threshold (alt+f) and the stars on grid cells (T-330)

- **Date:** 2026-11-24
- **Commits:** this entry's commit
- **Tier:** 2
- **Decisions:** D-341 (R2: alt+f steps the threshold and turns `rated` on; `[grid] stars =
  true`, drawn only where a sidecar holds a rating), D-279, D-256
- **Done when:** the way to pick a threshold ruled; unit tests for the threshold; the stars on
  a cell behind `[grid] stars`; a plugin-test case on generated sidecars.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner's idea 4 was mostly built: `i` shows a sidecar's rating (T-096), and ctrl+f's
`rated` state shows the pictures with one star or more (T-200). Two parts were missing.
- **A threshold.** alt+f raises `rated`'s lowest rating a star at a time: 2+, 3+, 4+, 5+, and
  round to 1+. From any filter state, it also switches to `rated`, so "only my 4- and 5-star
  shots" is three presses with no ctrl+f first. The threshold stays for the session: ctrl+f's
  `rated` in the next folder uses it, and the plate always says which ("filter: rated 3+, 9 of
  120"; at 1+ it used to say just "rated").
- **Stars in the grid.** A cell whose sidecar holds a rating of 1 to 5 shows a small dark
  plate in its top-left corner, with the star glyph and the number. Book covers use the same
  plate in the other corner. Unrated (0) and rejected (-1) show nothing. `[grid] stars =
  false` turns the stars off, and then no sidecar is read for them.

### The cost on a slow mount
The stars need every picture's sidecar. blik reads them once per folder, on a worker thread,
the same read the filter uses. On sshfs that is one file open per picture, as the filter
already paid. The grid draws at once without stars, and the stars appear when the read is
done.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`clamp`.** `min_rating.clamp(1, 5)` holds a number inside a range. A threshold out of
  range never filters everything away; it acts as the nearest end.
- **A font that is live from the next frame.** The star is a glyph of the Phosphor icon font,
  which egui loads on first use and can draw only from the next frame (the GUI KB's add_font
  lesson). Until then the plate says "rated". A build without the icon font
  (`chrome-icons`, as `just bench-build`) always shows the word, and the suite expects the one
  the binary's `--version` names.

## Key files walked
- `crates/blik-core/src/filter.rs` - `next_min_rating`, the threshold in `shows`, `label`,
  `plate`; a test of every threshold over ratings -1 .. 5.
- `crates/blik/src/chrome.rs` - `corner_mark`, the plate shared by books and stars.
- `crates/blik/src/grid.rs` - the stars per cell, the sidecar read started by the grid, a
  `--verbose` line with each plate's place.
- `scripts/plugin-test.py` - SA (the threshold over the socket), SB / SC (the plates in a grim
  shot, on and off).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a sidecar is `photo.jpg.xmp`, as `i` and the filter read it. **Would break
  if:** a tool writes `photo.xmp` (UNVERIFIED which do); those ratings show nowhere in blik yet.
  **DESIGN bet:** D-341.
- **Assumed:** the sidecars do not change while a folder is open. **Would break if:** Luminary
  rates pictures while blik shows the folder; the stars stay as read until the folder is
  opened again (T-326's watch could refresh them). **DESIGN bet:** D-256.

## How to verify
- `cargo test -p blik-core --lib filter`.
- A release build with the icon font (`cargo build --release -p blik --features
  heif,libwebp,wasm`), then `CASES=list python -I scripts/plugin-test.py`: 56/56 PASS, SA
  stepping 2+ .. 5+ and back to 1+, SB the five plates dark with light ink and the star glyph.
