# 0230 - A socket per video tile, and `blik --tile-into` for a media library organizer (T-169)

- **Date:** 2026-11-06
- **Commits:** (this commit); the ruling 9e69b5b
- **Tier:** 2
- **Decisions:** D-227 (a socket per tile, the helper), D-226 (the tiles), D-211 (the EDL check)
- **Done when (TASKS T-169, agreed 2026-11-06, D-227):** `blik --tile-into=WINDOW_SOCK
  [--input-ipc-server=SOCK] [FILE ...]` sends the window answering on WINDOW_SOCK `blik-tile-open
  SOCK FILE ...`; when nothing answers there it starts that window itself (several helpers at
  once end in one window); then it waits until its tile closes (exit 0; a refusal: exit 1 and its
  line). The tile answers on SOCK as one mpv, except `focused` (window focus and the outline),
  `quit` (that tile), `keybind` / `script-message` / `observe_property` (the tile's own),
  `loadlist` / `loadfile` (through blik's EDL check). A tile that closes sends `shutdown`,
  removes SOCK and ends its helper; a window with no tiles waits and quits at its last tile's
  close. A plain viewer refuses. `PARTS=tilesock just video-test` checks each line headless and
  prints the helper's memory; a media library organizer is told by handoff; released as 0.6.59.

> Plain English for an owner who does not read Rust fluently.

## What + why
a media library organizer drives every player it starts the same way: it starts a program with a socket path, talks
to that socket (what plays, where it is, whether its window has the keyboard), and when the
program exits it books the watch time and lays the other windows out again. With 0.6.58 a list
of videos could play as tiles in one blik window, but only the focused tile answered the
window's socket, so a media library organizer could not drive six tiles the way it drives six windows.

The owner picked the form (D-227): a small helper, `blik --tile-into=WINDOW_SOCK
--input-ipc-server=SOCK`, that a media library organizer starts in place of a player. It asks the tiles window for a
new tile answering on SOCK, starts that window when there is none yet, and then just waits until
its tile closes. To a media library organizer it looks like a player: a process, a socket, an exit at the end. So
a media library organizer changes only its launch line.

blik serves each tile's socket itself. mpv's own socket inside a tile's core was the simpler
idea, but mpv 0.41 cannot say whether a picture it draws into someone else's window has the
keyboard (its `vo_libmpv.c` has no focus request), and a media library organizer only counts watch time while
`focused` is true.

## What a tile's socket does
- Everything goes to that tile's mpv (seek, pause, `time-pos`, `playlist-next`, `show-text` ...),
  except what blik answers for the tile:
  - `focused`: true only while the window has the keyboard and this tile the outline;
  - `quit`: closes this tile only;
  - `keybind` / `script-message`: this tile's own; a bound key acts only while the tile has the
    focus;
  - `observe_property`: this tile's own observers;
  - `loadlist` / `loadfile`: this tile's list, through blik's EDL check (D-211).
- A tile's lines wait in its socket until its core starts, in the frame after `blik-tile-open`
  (some 16 ms), so a controller's first `observe_property` / `loadlist` never meets a tile without
  a core.
- A tile closes by q, by `quit` on its socket, by its core quitting, or by its helper's end (its
  connection gone, as when a media library organizer kills it). Its socket sends `shutdown` and its file goes; its
  helper gets `shutdown` on the window's socket and exits 0.
- A window a helper started has no files: it waits, drawing nothing (it does not redraw until a
  line comes), and quits at the close of its last tile.

## Measured (headless rig at DP-1's 3440x1440, desktop, the release build)
- `PARTS=tilesock just video-test`: 17 of 17 PASS in 6 s:
  - the empty window waits, idle;
  - a helper's tile plays a `loadlist` sent over its own socket, with the list's relative paths;
  - a second helper with a file adds tile 2;
  - `focused` is observed true only on the outlined tile and moves with Tab; the window's socket
    keeps the window's own `focused`;
  - a tile's `keybind` fires on its own socket only, and only while the tile has the focus;
  - a URL EDL is refused on a tile's socket and on the window's;
  - `quit` on tile 2's socket closes only it (its `shutdown`, its socket gone, its helper exit 0);
  - a helper killed by its pid closes its tile; q on the focused tile ends its helper;
  - the last tile's `quit` ends the window;
  - a plain viewer refuses (helper exit 1 with its line); `--tile-into` with `--tiles`, `--grid`,
    `--compare-pairs` or `--single` exits 2;
  - six helpers started at once into no window: one window, in a session of its own, six tiles
    playing, each on its own socket; then every helper exits 0 and the window quits.
- The helpers' memory: 14.7 to 15.2 MB each (VmRSS), so six tiles cost about 90 MB of helpers
  beside the window.
- Still PASS: `PARTS=tiles,keys,riffle,end,loadlist,grid` 76 checks (93 with tilesock), `just
  ipc-test` 161 of 161, `just test` 503, `just test-minimal` 432, clippy both ways, fmt.
- 0.6.58's one installed-test FAIL (journal 0229, the grid frame 165 ms under the owner's game)
  on an idle box: the same part on the installed /usr/bin/blik 0.6.58 PASSes, median 102 ms.

## Found while building
- The window's own socket, while tiles play, passed a `loadlist` straight to the focused tile's
  mpv (0.6.58), past blik's EDL check (D-211). It now goes through the same tile list code and
  check. Nobody sent one; whether mpv itself would have followed a URL inside the EDL is
  UNVERIFIED.
- A build with `video` but not `ipc` (`just test-features` builds each feature alone) did not
  compile since 906b173 (0.6.45): `Video::set` and its libmpv symbol were behind `ipc`. It never
  shipped (the package has every feature); the gate is gone.
- The empty tiles window first asked for a new frame each frame (202 frames in 1.5 s for a line
  of text); the test caught it and now checks the window stays idle.

## The owner's package test (H-95, 2026-11-06)
- The installed package 0.6.59-1 (its /usr/bin/blik sha256 48f565b8... is the binary the
  installed-test ran on, D-228), three CC0 1080p clips, each started by its own `blik --tile-into`
  a second apart, as a media library organizer will (h95.log): six CHECK ok (the version, three helpers waiting, two
  after one q, none after the last); one window with three tiles playing, q closed only the
  outlined tile and the other two filled the room, the window closed with its last tile: three
  answers yes; notes "n". Tagged v0.6.59.

## Concepts explained
- **A helper process.** A tiny program whose only job is to stand in for something else: here
  it stands in for a player, so a media library organizer's "a player is a process" stays true while the picture lives
  in another process's window.
- **A session of its own.** The window a helper starts must outlive that helper and its
  terminal; `setsid` puts it in a new session, so neither the helper's exit nor a Ctrl-C in the
  terminal reaches it (the Rust KB's os-services lesson; the test reads its session id).
- **The bind race.** Six helpers that find no window each start one; only the first can bind the
  socket file, the others see a socket that answers and exit, and every helper connects to the
  one that won.

## Key files walked
- `crates/blik/src/tile_into.rs` (NEW) - `run` (connect, `blik-tile-open`, wait for `shutdown`),
  `start_window` (setsid, wait for any window to answer), `window_args`.
- `crates/blik/src/ipc.rs` - `Target` (the window or tile n), `ipc_drain` per socket, `ipc_local`
  (observers, bindings, messages), `prop_value` / `video_ipc` per target, `mpv_line`,
  `Server::close`.
- `crates/blik/src/video_tiles.rs` - `Tile` (pending, closing, its socket, its helper),
  `Tile::ended`, the `socket` module: `tiles_add`, `tile_run`, `tile_load`, `tiles_owner_gone`,
  `tiles_release_owners`.
- `crates/blik/src/main.rs` - `--tile-into`, `--tiles` with a socket and no file.
- `crates/blik-core/src/ipc.rs` - `IpcCommand::TileOpen`.
- `scripts/video-test.py` - `tilesock_part`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the tiles window is drawn when a tile is added (a media library organizer starts or reuses it on the
  screen it is looking at). **Would break if:** the window sits on another workspace: blik runs
  only its socket logic there, a new tile's core starts in a drawn frame, so that tile's socket
  answers once the window shows again; a media library organizer would wait on its first reply. A written limit
  (DESIGN 25).
- **Assumed:** 15 MB per helper is fine beside a window of six 1080p tiles. **Would break if:**
  a machine with little memory runs nine; the helper could shrink (it maps the whole blik
  binary).
- **Assumed:** the helper's flags (config, keys, mpv folder and profile) are the window's. **Would
  break if:** two controllers start helpers with different configs into one window: the first
  one's start wins.
- **Risk:** a helper reads only its own reply and `shutdown`; a window that dies without either
  ends the helper's connection, and the helper exits 1 if its tile was never confirmed, else 0.

## How to verify
- `PARTS=tilesock just video-test` (about 6 s): 17 checks; `PARTS=tiles just video-test` 23.
- `just ipc-test`, `just test`, `just test-minimal`, clippy with the package features and with
  `--no-default-features`, `just fmt-check`.
- On a screen: the owner's H-95 (h95.sh): passed 2026-11-06.
