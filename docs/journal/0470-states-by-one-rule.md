# 0470 - states by one rule; what deletes is drawn in the alert colour (T-441, T-445)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-407; D-324 (the palette), D-403 (a tile strip's own colours stay)
- **Done when:** one function makes every state's colour from the palette, egui's widgets, the
  tree and the command palette use it, a test holds each state's contrast in every theme; the
  trash controls draw in `alert`.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A theme named 15 colours, and the rest (a button under the pointer, a pressed one, the line
between two menu groups) stayed the greys egui ships for its own dark look. The black and the
high-contrast theme had the dark theme's buttons. Now every such colour is computed: the ground a
control sits on, moved a fixed share toward the text colour, or toward the accent for "selected".
On the dark theme most of these greys move by 3 steps of 255 or less. What does move there: a
selected button and palette line go from egui's teal to the tree's blue; the tree's row under the
pointer is as light as a menu's (45 to 63); a button's words are the theme's white (215 to 235).

Trash and delete are drawn in the theme's alert colour (the amber a failure has): the toolbar's
button, the menu's row, the palette's lines, and a controller's button that shows the trash icon.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Contrast ratio:** WCAG's number for how far apart two colours are, 1:1 (the same) to 21:1
  (black on white). 4.5:1 is the floor for text, 7:1 the high-contrast theme's own promise.
- **An explicit colour beats a widget's:** egui gives a button's text the state's colour unless
  the text has its own. A held tile button turns amber, and an amber icon on it would vanish, so
  that button takes its icon's colour as a value (`Look::ink`) and drops it while held.

## Key files walked
- `crates/blik-core/src/config.rs` (`States`, `blend`, `Palette::states`);
  `crates/blik/src/style.rs` (`apply_visuals`); `input.rs` (`Command::destroys`); `chrome.rs`
  (`inked`); `video_tiles/ctl.rs` (`Ctl::ink`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a control sits on the panel colour or the grid's. **Would break if:** one is drawn
  on the canvas or a picture; it needs its own ground (`states(ground)` takes any).
- **Assumed:** the owner's own theme keeps text and panel far apart. **Would break if:** they are
  close: the states come out faint, as the text itself would.

## How to verify
`cargo test -p blik-core states`, `cargo test -p blik style::`; `scripts/ui-shots.py` per `THEME=`
against 0.6.144's set.
