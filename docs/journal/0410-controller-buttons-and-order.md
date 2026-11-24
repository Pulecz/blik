# 0410 - a controller's own buttons and the tiles' order on the socket (T-367)

- **Date:** 2026-11-24
- **Commits:** the feat commit with this entry
- **Tier:** 2
- **Decisions:** D-361, D-362 (DESIGN 40.5, 40.6)
- **Done when:** DESIGN 40 ruled; video-test cases for add, click, remove and the order after a
  reorder; the a media library organizer handoff written; journal (T-367's row)

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner, 2026-11-24: a media library organizer adds buttons of its own to blik's tiles window, "a media library organizer's 'n', open new
tile with this actor" is one, and a media library organizer saves a whole tile set. blik now gives a media library organizer two things.

**Its own buttons.** a media library organizer sends one socket line per button:
`["blik", "button_add", ID, PLACE, ICON, LABEL, MESSAGE]`.
- PLACE `bar`: the button sits at the bar's far end, after blik's own;
- PLACE `tile`: on the window's socket, in every tile's row; on a tile's own socket, in that tile's
  row only. The controller's buttons come first in the row and are dropped first on a narrow tile.
- ICON is a Phosphor code point such as `U+E3D4`, LABEL the tooltip and screen reader words,
  MESSAGE the words that come back.

A click sends MESSAGE back as mpv's `client-message` event. A bar button's goes to the window's
socket, a tile button's to that tile's own socket, so a media library organizer knows which tile was clicked. a media library organizer
already handles that event for its Tab binding (`script-message a media library organizer info`), so a button is handled
like a key. The same ID again replaces a button, `["blik", "button_remove", ID]` removes it, and at
most 8 fit per place. A wrong line gets mpv's `"invalid parameter"`, with blik's reason on stderr
under `--verbose`.

**The order.** `blik-tiles-order` on the window's socket lists the tiles' own socket paths in place
order. a media library organizer can read it, observe it, or set it: a set with the same paths in another order puts the
tiles in that order. With `blik-tiles-layout` and each tile's `path` / `time-pos`, that is
everything a saved tile set needs. blik keeps no saved set itself.

## Concepts explained
- **Which socket a message goes to.** A plain tile's socket is served by the tiles window. A view
  tile, the kind a media library organizer starts for every list, is a whole blik view inside the window, and its socket
  is that view's own. So a view tile's own buttons are kept by its view, and a click on them goes out
  through the view's socket. A tile with no socket of its own shows none of the window's tile
  buttons: its click's message would have nowhere to go.
- **A permutation, not clicks.** The reorder mode (T-365) turns clicks into an order where place 1 is
  the layout's big place. A socket set already is the order, so it puts the tiles in it directly
  (`Tiles::put_in_order`, shared with the mode).

## Key files walked
- `crates/blik-core/src/ipc.rs`: `CtlButton::parse` (the checks), `ButtonAdd` / `ButtonRemove`,
  `Prop::TilesOrder` / `SetProp::TilesOrder`, their unit tests.
- `crates/blik/src/video_tiles/ctl.rs` (NEW):
  - `Ctl`, the button blik keeps;
  - `tile_ctls` (a tile's list), `tile_socket`, `ctl_click` (the message out);
  - `button_add` / `button_remove` (including the font check), `tiles_order_value` /
    `tiles_order_set_later`.
- `crates/blik/src/video_tiles/bar.rs` (the far end) and `buttons.rs` (the row's left end,
  `TileButton::Ctl`).
- `crates/blik/src/ipc.rs`: the routes (a tile's socket keeps these lines from its mpv),
  `Server::path`.
- `scripts/video-test.py` `tilectl_part`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a media library organizer reads `client-message` on each tile's socket, as for its Tab binding. **Would
  break if:** a media library organizer only listens on the window's socket; a bar button works there either way.
- **Assumed:** buttons live as long as the window, and a media library organizer adds them again when it reconnects.
  **Would break if:** a media library organizer expects blik to remember them across windows.
- **Risk:** a code point blik's font lacks is refused only once the font is live. In the window's
  first frame the range check alone runs, so such a button would draw as an empty box.
- **Found on the way:** the `video`-without-`ipc` build fails to compile since T-332, and `ipc`
  alone warns; neither build runs in any check (T-383).

## How to verify
- `PARTS=tilectl just video-test`.
- By hand: a tiles window on `W.sock`, then `{"command": ["blik", "button_add", "b1", "bar", "U+E2F6",
  "Hi", "a media library organizer hi"]}` from a client that prints the events (`socat - UNIX-CONNECT:W.sock`); a click
  on the new button prints `{"event":"client-message","args":["a media library organizer","hi"]}`.

## Results
- testpc, `PARTS=tilectl`: 8/8 on the bench build, which lacks `chrome-icons`, so the font's own
  check did not run there; installed-test runs it on the package. The note saying so was lost until
  004eebf.
- The a media library organizer handoff: ../a media library organizer/image_viewer_organizator_handoff.md. It covers the new UI for a media library organizer's
  docs, the button protocol step by step, `n` as a tile button (user-plus U+E4D0), the saved set,
  and eight more button ideas with code points checked in blik's font.
- 0.6.124's package (sha256 90874cba..., with `chrome-icons`) on testpc: chrome-test 118/118,
  dialog-test 32/32, ipc-test 266/266, the video suite 488/488 in 293 s of its 309 s budget;
  route-replay `ROUTES=all` 201/201 here, h168's 56 among them.
- tilectl on the package ran the font check the bench build skips: 8/8, no NOTE.
