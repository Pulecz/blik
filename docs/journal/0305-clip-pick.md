# 0305 - Clip screens: the pick, `y` / `=`, over the socket and to a file

- **Date:** 2026-11-11
- **Commits:** d1c7098 (the pick, the part); (this) the results
- **Tier:** 2
- **Decisions:** D-265 (clip compare for ffmpegger), D-019 (never overwrite a file), D-226
  (each tile an mpv with its own keys)
- **Done when:** on a clip screen `y` marks the focused tile preferred and `=` the screen "no
  visible difference", the status plate `picked: LABEL` or `picked: same`, a new pick on a screen
  replacing its old one; the socket's `blik-clip-pick` (observable) is `{"n", "screen", "tile",
  "label", "path"}` or `{"n", "screen", "same": true}`, N counting the picks, null before the first,
  and `blik-clip-picks` each screen's last pick as a list; `--clip-picks FILE` appends each pick as
  `K<TAB>T<TAB>LABEL<TAB>PATH` or `K<TAB>same`, an existing FILE refused before a window opens
  (D-019); `PARTS=clippick` checks each line headless, `just test` the line format.

> Plain English for an owner who does not read Rust fluently.

## What + why
ffmpegger's fourth ask (DESIGN 27): after looking at a screen of clips, the owner says which one
looks best, or that they look the same, and ffmpegger takes the CRF from that answer. `y` picks the
tile with the focus outline, `=` says "no visible difference". ffmpegger can read the answer two
ways: it watches a property on blik's socket and is told the moment a pick is made, or, with no
socket, it reads a file blik appends one line to per pick.

## Concepts explained
- **The clip, not the place.** Tiles can be moved (alt+b, alt+shift+arrows), so "the third tile on
  screen" is not a stable name. Each tile now remembers which clip of the screen it plays (`clip`,
  0 the reference), and a pick reports that clip's number, label and path.
- **A counter in the answer.** An observer is told when a property's value changes. Picking the same
  tile twice would give the same value, and no notice. `n` counts the picks, so every pick is a
  change.
- **Log and state.** The file gets every pick, the replaced ones too, in order: it is a log. The
  socket's `blik-clip-picks` holds only each screen's last pick: the state. ffmpegger takes the state
  from the socket, or the last line per screen from the file.
- **One list of blik's own properties.** A tiles window passes most socket requests on to the
  focused tile's mpv; blik answers a few itself. Those were listed by hand in three places, and
  T-216's bug (journal 0303) was one list missing `blik-clip-screen`. They are one function in
  blik-core now (`Prop::is_window_own`), so the two new properties could not be missed.
- **A key that means two things.** `y` and `=` are unbound in mpv 0.41, so without clip screens
  they still reach the tile's mpv, which ignores them (and a user's own input.conf may bind them);
  only while screens are open are they blik's (`Command::clip_screens_only`).

## Key files walked
- `crates/blik-core/src/clip_screens.rs` - `Pick`, `pick_line` (the file's line).
- `crates/blik-core/src/ipc.rs` - `Prop::ClipPick`, `Prop::ClipPicks`, `Prop::is_window_own`.
- `crates/blik-core/src/input.rs` - `clip_pick` / `clip_pick_same`, `clip_screens_only`.
- `crates/blik/src/video_tiles.rs` - `clip_pick`, `clip_pick_make`, `clip_pick_json`,
  `clip_picks_json`, `Tile::clip`.
- `crates/blik/src/main.rs` - `--clip-picks FILE`, made new before the window opens.
- `scripts/video-test.py` - `clippick_part`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** ffmpegger reads one pick per screen. **Would break if:** it wants several ranked
  picks per screen; the format has room (another key, another line kind) but none is built.
- **Assumed:** a list loaded again over the socket starts its picks afresh. **Would break if:**
  ffmpegger reloads the same list mid-session and expects the earlier picks; the file still holds
  them.
- **Risk:** a pick made on a tile a helper added (`--tile-into`) is refused with a line; such a
  tile is not one of the screen's clips.

## Results (2026-11-11)
`PARTS=clippick` on testpc through the fleet wrapper (this PC encodes, D-294):
- 0.6.86's package binary: FAIL, 0 of 2 checks (it takes no `--clip-picks`, so the first check
  fails and the part cannot run to its end): the part fails without T-219, as it must.
- the release build of d1c7098: 8/8 PASS in 6 s (33 s by the clock with the payload). The existing
  file refused and kept; null and `[null, null]` before a pick; `y` on tile 2 seen as the verbose
  line, the property and a property-change event; `y` on tile 3 replacing screen 1's pick; `=` on
  screen 2; `y` after alt+b moved the tile to place 1 still naming clip 2; the file's four lines
  in order; without screens `y` and `=` reach the tile's mpv.
- Not read headless: the status plate's words (`screen K of M, picked: LABEL`). A pixel read shows
  only that the plate is lit; the owner's package test reads them (H-129).
- Before the commit, `just test` caught the built-in table binding `=` as `Char('=')` where the
  config template's `equals` is `Key::Equals` (`template_reproduces_defaults`); fixed in d1c7098.

## How to verify
```
PARTS=clippick just video-test
```
