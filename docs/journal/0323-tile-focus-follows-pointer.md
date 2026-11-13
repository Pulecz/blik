# 0323 - a tile's focus follows the pointer (T-271)

- **Date:** 2026-11-13
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-313
- **Done when:** with the default, a pointer move into another tile focuses it (the `blik: tile
  focus N (pointer)` line, the window socket answers for it); with `tile_focus = "click"` a move
  focuses none and a click does; an unknown value warns and keeps `pointer`; `PARTS=tiles just
  video-test` passes.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
In the tiles window (DESIGN 25) a tile got the focus by Tab, ctrl+Tab, alt+arrows or a click; the
pointer over a tile went only into that tile's mpv (its OSC, uosc's buttons). The owner asked for
the focus to follow the pointer and ruled it the default: "hover to focus is more natural". The new
key `[video] tile_focus` is `"pointer"` (the default) or `"click"` (the old way). The focus decides
which tile has the sound (`tile_sound = "focused"`), which tile the window socket answers for, and
where keys go, so a hover now moves all three, as a click did.

Three cases must not move the focus, and each has its own guard:
- **A window opened under a still pointer.** The compositor tells the window the pointer entered,
  with its place; that first report is not a move. blik keeps the pointer's last place inside the
  window and counts a report as a move only when a last place exists and differs; the pointer
  leaving the window clears it. Without this, every tiles window opened under the pointer would
  start on the tile under it instead of tile 1.
- **A layout changing under a still pointer** (alt+l, a closed tile, a reorder): no pointer report
  comes at all, so nothing happens; the tile under the pointer changes, the focus stays.
- **A held button.** A press goes to one tile until its release (a drag in uosc's timeline, a pan
  in the clip compare); crossing into another tile meanwhile must not hand the focus over.

A filled window (a double click, alt+enter) shows only the focused tile, so the pointer can only
be over that one. A click still focuses in both modes and still goes into the tile: an image tile's
click forwards it as before (T-208).

## The tests
`PARTS=tiles just video-test`, 35 checks (33 before). The six-tile launch moves the pointer twice
into tile 2 (the first move may be the window's enter) and checks the focus line `blik: tile focus 2
(pointer)` and that the window socket now answers with tile 2's file. The three-tile `tile_sound =
"all"` launch also sets `tile_focus = "click"`, so the click mode costs no launch of its own: two
moves into tile 2, then Tab. Tab from tile 1 reaches 2; had a move focused 2, Tab would reach 3. So
the check waits on the Tab's own focus line instead of a fixed pause standing in for "nothing
happened". Then a click on tile 3 focuses it.

Two older checks moved the pointer over tiles and assumed the focus stayed:
- `tiles`: "a click on tile 6 focuses it" now reads "a move and a click"; the click alone is proved
  in the click mode.
- `clipzoom`: its Ctrl+drag pan focused the tile under the pointer, and the flash step then pressed
  Tab twice from an assumed tile 1 and landed elsewhere (the reference showed in another tile's
  place, read 33 against at most 3). It now presses Tab until tile 3 has the focus, each press
  waiting for its focus line. 5 of 5 after; `mute` (pointer clicks on tiles, with uosc) 8 of 8
  unchanged.

## Concepts explained
- **A small pure function for the rule.** `pointer_focus(by_pointer, focus, under, held, moved)`
  holds the whole decision and returns the tile to focus or nothing; the event loop only gathers
  its five inputs. The unit test walks each guard without a window.
- **Strict config.** `tile_focus` goes through `section_choice` like the other `[video]` choices:
  an unknown word warns once at the start and the default holds (the strict-config rule).

## Key files walked
- `crates/blik/src/video_tiles.rs` - `pointer_focus`, the `PointerMoved` / `PointerGone` arms,
  `last_pointer`, the hint line.
- `crates/blik-core/src/config.rs` - `TileFocus`, `video_tile_focus`.
- `scripts/video-test.py` - `tiles_part` (pointer and click mode), `clipzoom_part`'s Tab loop.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the compositor reports no pointer motion when only the window's content changes.
  **Would break if:** it does (sway sends none on a redraw; a compositor that re-sends the place on
  a resize would focus the tile under a still pointer after alt+l). Then the guard becomes a
  distance from the last place.
- **Assumed:** a media library organizer wants its tiles' focus to follow the pointer too, since the owner drives a media library organizer's
  tiles with the mouse. **Would break if:** a media library organizer relies on the focus staying where its socket set
  it; `tile_focus = "click"` gives the old way, and the a media library organizer handoff names the change.
- **Known cost:** a pointer crossing the window on its way elsewhere moves the focus, and the
  sound, through each tile it crosses (D-313's "against").

## How to verify
- `just test` (`the_pointer_focuses_another_tile_only_when_asked_and_no_button_is_held`,
  `video_tiles_keys_parse_and_warn`).
- `PARTS=tiles just video-test`: 35 of 35; `PARTS=clipzoom`: 5 of 5; `PARTS=mute`: 8 of 8.
