# 0312 - a view tile's own key binds win over the tiles' keys (a media library organizer's round 0353, ask a)

- **Date:** 2026-11-13
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-277 (a controller's bind wins over blik's tables), D-278, D-260
- **Done when:** T-254: a key bound on a view tile's socket runs that bind while the tile has the
  focus, ahead of `[keys.tiles]` (Tab: the bind's message on the view's socket, the focus stays);
  an unbound Tab still moves the focus and ctrl+Tab still cycles; `osd-overlay` over the view's
  socket draws inside the view tile; a `--version` feature word for a media library organizer.
- **Status:** T-254 done; ships in 0.6.89 with journal 0311's rows.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
The owner, through a media library organizer: "on images tab goes to next, doesn't display the metadata". a media library organizer starts a
list that holds a picture as a view tile, a whole blik view in its tile, and binds Tab on that tile's
socket to its info panel. The tiles window looked a key up in its own table first, and Tab is the
table's "next tile". A view tile got only the keys the table does not hold, so a media library organizer's bind never
ran. A plain tile already put its controller's binds first (D-277); the view tile's binds sit
inside the view's own socket state, where the window's lookup never looked. Now the window asks the
focused view whether its socket has the key bound, and if so hands the key to the view, which runs
the bind as any blik window does.

a media library organizer also asked whether its overlay (`osd-overlay`) draws inside a view tile. It did already, on
0.6.88 too: the check below sends it over tile 2's socket and sees it in tile 2's corner only.

Two `--version` words for a media library organizer to gate on: `view-tile-binds` (this) and `socket-header-fields`
(journal 0311's T-252, D-302).

## Concepts explained
- **Whose key is it.** A key press walks a short chain: an open dialog first, then a controller's
  bind, then blik's table for the mode, then the video. In a tiles window, the window's table came
  before the focused view's binds. The fix puts the view's binds ahead of the table, the same order
  as in a plain blik window.

## Key files walked
- `crates/blik/src/video_tiles.rs` - `tiles_key`: a chord the focused view's socket has bound goes
  to the view.
- `crates/blik/src/ipc.rs` - `IpcState::bound`.
- `crates/blik/src/main.rs` - the two feature words.
- `scripts/video-test.py` `viewtile_part` - the bind, ctrl+Tab, the overlay in its own tile, the
  unbound Tab.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a controller that binds a key on a view tile's socket wants that key there, even
  when it is a tiles key. **Would break if:** a media library organizer binds Tab on every tile and also expects Tab to
  move between tiles; then only ctrl+Tab and the alt keys move the focus from a view tile, as on a
  plain tile today. **DESIGN bet:** D-277.
- **Assumed:** a bind cannot be taken back over the socket (blik has no unbind; an empty or
  `ignore` bind uses the key up). **Would break if:** a media library organizer needs Tab back on a tile; then blik needs
  an unbind, a new row.

## Results (2026-11-13, `PARTS=viewtile`, the dev build against /usr/bin/blik 0.6.88)
- 0.6.88: FAIL, the bound Tab sent no message and moved the focus (the q check after it FAILs in
  turn, its focus elsewhere); the overlay check PASS (12.8 in tile 2's corner, 0.0 in tile 1's).
- This build: 16/16 PASS, 11 s: the bind's message came, the focus stayed, ctrl+Tab moved to tile
  2, the overlay drew in tile 2 only and went (12.8, then 0.0), an unbound Tab moved the focus back.
- Open tasks after this entry: 21 (20 open or waiting, T-144 parked).
- a media library organizer's report (handoff round 0363): Tab on a picture view tile, blik 0.6.89: the owner,
  2026-11-13, "H-173 works" (a media library organizer's item): a media library organizer's info panel shows in the tile and the tile keeps
  the focus; a media library organizer changed nothing for it (T-254).

## How to verify
```
PARTS=viewtile just video-test
```
