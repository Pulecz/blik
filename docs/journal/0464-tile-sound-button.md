# 0464 - a tile's sound button mutes the tile you hear (T-488)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-406 (new); D-269 (a tile's own mute), D-403 (the strip)
- **Done when:** a click on a tile's sound button mutes the tile that has the sound, a second
  click unmutes it, and the button of a tile without the sound gives it the sound, under the
  default `tile_sound = "focused"` (unit tests; t369's two halves and the mute part on testpc;
  h185 on the package, H-189).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner clicked the speaker in a tile's top-right row (uosc's mode, the owner's config) to
mute it, and nothing happened. Under the default `tile_sound = "focused"` the button was built as
"sound here": it moved the focus, and with it the sound, to its tile. On the tile that already
had the sound it did nothing. Only `tile_sound = "all"` made it mute, and the suite pressed it
only there, so the default never had a check. The strip's speaker (`tile_ui = "blik"`) had the
same gap. Now the button flips what its icon shows (D-406): on the tile you hear it mutes and
unmutes, as `m` does there; on another tile it gives that tile the sound and clears the tile's
own mute, so a click on a crossed speaker always ends in sound. The row's icon is crossed while
the tile is muted, as the strip's already was, and its words say what a click does.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Deciding before the state changes:** the click moves the focus first (every tile button
  does), so whether the tile "had the sound" is read before that move, into one value (`take`),
  and the button's arm reads that value, not the focus after it.
- **A small enum instead of two booleans:** `SoundClick::Toggle` / `SoundClick::Take` names the
  two outcomes, and `sound_click(all, has_sound)` is a pure function the test checks in every
  combination; the drawing (`sound_face`) and the click share it, so the words cannot promise
  what the click does not do.
- **The user's own mute (D-269):** under "focused" blik mutes every tile but the focused one, and
  remembers the mute the user set on each (`OwnMute`), giving it back when the focus returns.
  `hear()` clears that memory for a tile that takes the sound by its button.
- **`cycle mute` instead of the `m` key:** the button sends mpv's command, so it mutes even when a
  user's input.conf binds `m` to something else.

## Key files walked
- `crates/blik/src/video_tiles/buttons.rs` (`tile_button`, `sound_click`, `sound_face`, the
  row's faces), `crates/blik/src/video_tiles/timeline.rs` (the strip's speaker),
  `crates/blik/src/video.rs` (`OwnMute::hear`), `crates/blik/src/video_tiles.rs` (the frame's
  sound-follows-focus block, unchanged), `crates/blik/src/main.rs` (`tile_mute` for view tiles).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a click on a muted tile's speaker means "I want to hear this one", even when the
  user had muted it on its own before. **Would break if:** someone keeps a tile muted on purpose
  and clicks its speaker only to focus it; the tile is then heard (its `m` mutes it again).
- **Under the default focus:** `tile_focus = "pointer"` focuses the tile the pointer moves
  into, so the tile whose button you click already has the sound and the click mutes or
  unmutes it; a tile that comes back muted (its own mute) is unmuted by a click. Giving the
  sound to another tile by its button is `tile_focus = "click"`'s case, checked by the unit
  test only.
- **Assumed:** "has the sound" under "focused" is "has the focus" (the frame gives the sound to
  the focused tile). **Would break if:** a held tile (another tile fills the window, T-363) is
  clicked; the fill's release decides its mute as before.
- **Left as is:** the row's sound button leaves with uosc's tile mode (T-477); after T-476 the
  default tile has the sound only on its strip.

## How to verify
`just test` (`the_sound_button_mutes_the_tile_that_has_the_sound_and_gives_it_to_another`).
The video suite's t369 part, both halves under the default sound: a click on the strip's and
the row's sound mutes the tile you hear, a second unmutes it; the mute part's two tiles: tile
1's sound button unmutes tile 1 when the focus comes back to it muted. The owner's
h185-tile-sound.sh on the package (H-189).

## GUI KB feedback
- A toggle button built for one mode ("sound here" under focused sound) and tested only in the
  other mode ("all") can do nothing in the default: a button's suite check runs in the default
  config first, and its icon shows the state its click flips.
