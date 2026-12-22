# 0471 - a grey theme for judging colour; every line on a plate (T-455)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-408; D-324 (themes), D-150 (the plate), D-407
- **Done when:** `theme = "grey"` loads, text is 7:1 on its plates and panel, the rings 3:1 on
  the grey (tests); a shot on a public picture looks right (with 0.6.145's checks).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A picture looks lighter on a dark surround and darker on a light one. People who judge colour put
a neutral mid grey around it, and blik had no such theme. The catch: neither white nor black text
reads well on mid grey. So blik writes nothing on it. Lines that used to sit straight on the
canvas or on a picture with a thin shadow (the marked count, CULL ARMED, SLIDESHOW, "decoding 3 of
20", an empty folder's line) now sit on the same dark plate as the status line, in every theme.

`theme_grey` switches to it for the session, like the other three; `[ui] theme = "grey"` keeps it.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **18 % grey:** the surface that reflects 18 % of the light; it looks halfway between black and
  white. In a picture file that is #777777.
- **Why the test names what sits where:** a contrast floor means something only for a pair that is
  drawn. The grid's ground carries rings and lifted cells, never words, so words are not tested
  there.

## Key files walked
- `crates/blik-core/themes/grey.toml`; `config.rs` (`THEMES`, `contrast`, `Palette::states`'s
  hover line); `crates/blik/src/style.rs` (`plated`) and its callers in `main.rs`, `grid.rs`,
  `compare.rs`, `video_tiles.rs`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nothing else writes on the canvas. **Would break if:** a new line used
  `painter.text` there; on the grey theme it would read badly, and no test sees that.
- **Assumed:** a video's letterbox in the canvas grey is wanted, as a picture's is.

## How to verify
`cargo test -p blik-core theme`; `THEME=grey python -I scripts/ui-shots.py`.
