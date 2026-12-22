# 0484 - the darker grey and own themes in `:` (T-493, T-494)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-417
- **Done when:** look-test's part `themes` picks a file in themes/ from `:`, edits it, picks it again and breaks it.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The grey theme goes from #777777 (18 % reflectance, the photographer's grey card) to #606060 (12 %): the owner
found it too bright. The rings on it gain by it, the accent's from 3.1:1 to 4.3:1.

A theme of one's own worked before, from `[ui] theme` at the start only, and nothing on the disk showed what a
theme file looks like. Now every file in `themes/` beside the config stands in the command list as
"theme: NAME", below the four shipped ones. A pick reads the file at that moment: change a colour, pick it
again, see it. A broken file says its line and the window keeps its colours. `blik theme grey` prints the
shipped file, so `blik theme grey > ~/.config/blik/themes/mine.toml` is the start.

One rule for both ways in: `read_theme` finds a name (your file first, then the shipped one) for the start and for
a pick. Before, `theme_dark` in the command list took the shipped dark even when a `themes/dark.toml` existed and
the start had used it.

## Key files walked
- `crates/blik-core/src/config.rs`: `read_theme`, `own_themes`, `switch_theme`; `palette.rs`: `theme_hits`.
- `crates/blik/src/palette_ui.rs`: `Line::Theme`; `cli.rs`: `run_theme`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a handful of files; the folder is read when the list opens, on the window's thread. **Would break
  if:** the config folder sits on a slow mount; the list would open late.
- An own theme is not a command: no key binds to it and it does not come first among the recent ones.

## How to verify
`LOOK=themes just look-test`; `blik theme grey`.
