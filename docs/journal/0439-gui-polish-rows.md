# 0439 - The GUI polish tips picked: 23 rows, the takes first (T-382, H-175)

- **Date:** 2026-12-18
- **Commits:** `this commit`
- **Tier:** 1
- **Decisions:** none new; rows T-441 .. T-463
- **Done when:** the owner's answer to H-175 is in TASKS as one row per tip, each with a size and a done-when;
  each "why" the page marked UNVERIFIED read in code first

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
T-382 asked the owner to pick from 51 polish tips that the Rust GUI study gathered from 25 viewers and
players (the page `t382-pick.html`, H-175). The owner, 2026-12-18: "yes on all B1-1,2,3,4,5,6, so including
Elevation levels with layered shadows for dialogs; the single-view part superseded by loupe#4, not later";
"agree with everything in the bar section, all rows that are marked later must become tasks row, same for
playe states, single view, info panel, culling and grid, and design systems, and nothing on the look";
"all take and later rows become task rows, we just prirotize the ones with 'take' and delay the ones with
'later'". So 19 takes (B1-3 moved up from later) and 8 laters; the skips and the has rows stay.

Before a row was written, each "why" the page marked UNVERIFIED was read in the code. Four takes turned out
done and got no row:
- lightphotos#1: the grid's cursor ring is `accent` and the mark's ring `mark`, blue and yellow (cyan and
  yellow in high-contrast), and the palette has three text roles already.
- lightphotos#3: the star plate shows only on a rated picture (list_filter.rs `stars` keeps 1 .. 5).
- simp#1: the `frame N/M` field shows only past one frame (blik-core lib.rs `is_animated`).
- opendj#6: the undo line names its action and count (cull.rs, `undo: moved N back`).

Four takes shrank to the part blik lacks:
- B1-5: the empty-after-a-filter line exists (T-303), so only the red for trash and delete is left.
- tsukimi#1: the tiles bar shows by its zone and holds for its lists, so only a tile row's hold on its
  buttons is left, plus the 3 px threshold.
- loupe#5: `i` leaves out empty fields, so only the 200-character cut is left.
- kadr#4: the video mark and the failed cross exist and the waiting look is T-444, so only the hover state
  is left.

One "why" was wrong as the page put it: tsukimi#1 said the bar was missing; it is the tile row that hides
under a resting pointer (buttons.rs `tile_row` counts `SHOWN_FOR` from the last move only).

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A motion event without motion:** Wayland and winit can deliver a pointer-moved event at the position the
  pointer already had (a focus change, a surface entering). Code that wakes on the event, not on a changed
  position, wakes for nothing: T-448.

## Key files walked
- `crates/blik/src/grid.rs` - `draw_cell` (waiting, failed, video, book, stars, mark, cursor), the column count.
- `crates/blik/src/video_tiles.rs` - `tiles_bar_shows`, the `PointerMoved` arm; `video_tiles/buttons.rs` -
  `tile_row`.
- `crates/blik/src/main.rs` - `STATUS_FADE`, `Command::ZoomIn`, the `frame N/M` field.
- `crates/blik/src/notice.rs` - `empty_list_line`; `crates/blik-core/src/stats.rs` - `info_line`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the four tips found done match what the owner wanted from them. **Would break if:** the
  owner meant more than the page said (for opendj#6, the folder named in the undo line too); then a row.
- **Assumed:** 23 rows are about two sessions (15 takes mostly S, 8 laters mostly M). **Would break if:**
  B1-1 (state colours) touches more widgets than the palette roles reach.

## How to verify
`grep -E '^[|] T-4(4[1-9]|5[0-9]|6[0-3]) ' TASKS.md` lists the 23 rows; `just progress` counts them.
