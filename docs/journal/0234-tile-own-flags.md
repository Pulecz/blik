# 0234 - Each tile its own HTTP header fields and picture duration (T-178)

- **Date:** 2026-11-06
- **Commits:** (this commit); the ruling 0d22677
- **Tier:** 2
- **Decisions:** D-232 (each tile its own flags), D-227 (the helper and `blik-tile-open`),
  D-134 (blik's own URLs and their header fields)
- **Done when (TASKS T-178, agreed 2026-11-06, D-232):** the helper `blik --tile-into`
  sends its own `--http-header-fields` and `--image-display-duration` with `blik-tile-open`
  as option words before the files, any other option word refused with a line; a tile's
  core gets its own header fields before its list loads, a tile whose helper passed none
  sends none, the window's own first tiles take the window's flags; checked headless in
  video-test's new `tilehttp` part (two tokens, a revoked token, no header, the duration,
  a looped GIF); then release 0.6.62 and an a media library organizer handoff with the version.

> Plain English for an owner who does not read Rust fluently.

## What + why
a media library organizer now sends a selection, or a home page's ticked saved searches, as one tile each (a media library organizer
T-689). A video list is local files, so its tile plays. A picture list is a media library organizer's
`/blob/<hash>` URLs, and a media library organizer answers those only with an `Authorization` header. A tile's
mpv core never sent one: the window's header went to the tile's socket only, which mpv's
own fetch of the URL never reads. So a media library organizer kept any selection with pictures as separate
blik windows (a media library organizer:D-311).

The fix carries each player's flags with its tile. a media library organizer mints one login per player and
revokes it when that player ends (a media library organizer:D-166). With one header per window, tile 2's
pictures would ride tile 1's login and be refused once tile 1 closed. So a tile takes only
what its own helper was started with, and never the window's.

The same gap hid a second one, which a media library organizer asked about (its ask 3, UNVERIFIED there). The
helper's `--image-display-duration` never reached a tile either: it set only blik's own
slideshow. A tile's pictures changed at mpv's default, which is 5 s in mpv 0.41 (not the
1 s this session first assumed; the check below caught it).

## How it works
1. The helper (`blik --tile-into=W --input-ipc-server=S --http-header-fields=... FILES`)
   has its flags parsed as before. It now sends them inside its request:
   `["blik-tile-open", S, "--http-header-fields=Authorization: Bearer x",
   "--image-display-duration=inf", "--", FILE, ...]`. With no flags it sends exactly what
   0.6.61 sent.
2. The window reads the words after S. A word that starts with `--` is an option until a
   bare `--` ends them. Only the two names are known; any other is refused with "unknown
   option", never opened as a file. The values go through the same parsers as the command
   line (`parse_header_fields`, the new `parse_display_duration`), so a typo fails the
   same way.
3. The tile keeps them (`OwnFlags`). When its core starts, in the next drawn frame, blik
   sets the mute first, then one `http-header-fields` entry per field (mpv's `change-list
   ... append`, which takes the entry whole, so a comma inside a value stays in it), then
   the duration, and only then loads the list. The first URL already carries the header.
4. A tile from the window's own command line (`blik --tiles --http-header-fields=... FILES`)
   takes the window's flags, so one window started by hand behaves like one mpv.
5. The tile's own socket keeps the tile's header fields too, not the window's.

A side fix: the helper made every file absolute for the window's folder, URLs included, so
a URL given to the helper became `/folder/http:/host/...`. URLs now pass as they are.

## Measured (headless rig at DP-1's 3440x1440, desktop, the release build)
- `PARTS=tilehttp just video-test`: 6 of 6 PASS. A local HTTP server answers a picture
  only to a token it holds and logs each request's token:
  - two helpers on tokens a and b: every request for tile 1's URLs carried token a, every
    one for tile 2's carried token b, and both tiles showed their pictures;
  - tile 1 (`--image-display-duration=inf`) stayed on picture 1 over 3 s while tile 2
    (`=1`) moved on to its third;
  - helper 1 quit and its token was revoked; tile 2 then loaded a new URL, and every request
    after the revoke carried token b;
  - a helper with no header sent none: both requests 401, nothing shown;
  - a tile with no duration flag reports mpv's own 5;
  - `set_property loop-file inf` on a tile's socket kept a 1 s GIF on entry 1 over 2.5 s,
    and `loop-file no` let it move on (a media library organizer's ask 3).
- `PARTS=tilesock just video-test` 20 of 20, `PARTS=tiles` 31 of 31 (the core's start order
  changed for every tile), `just ipc-test` 161 of 161.
- `just test` 511, `just test-minimal` 438, clippy with the package features and with
  `--no-default-features` (0 warnings), `just fmt-check`.
- The package (dist/blik-0.6.62-1, makepkg's check() 511 passed; binary sha256 3b667ea4...):
  `just installed-test` on its extracted binary, chrome 33 of 33, dialog 29 of 29, video 215
  of 215 (the new `tilehttp` part among them); the three suites ran in about 5 minutes
  together, so the video part is inside D-231's 5 minutes.

## Concepts explained
- **Option words and `--`.** A list of words where some are options and some are file names
  needs a rule for where the options end. The rule here is the shell's: options first, a
  bare `--` ends them. The helper always sends absolute paths or URLs, which never start
  with `--`; a controller writing its own request can put `--` before a file named
  `--odd.png` (the Rust KB lesson "a file name in a command line is an option until --").
- **Why before the list.** A tile's core loads its list in the frame it starts. A header
  set after that would miss the first request. That is why setting it later over the
  tile's socket was not taken (D-232).

## Key files walked
- `crates/blik-core/src/ipc.rs`: `TileFlags` (`words`, `parse`), `IpcCommand::TileOpen`.
- `crates/blik-core/src/source.rs`: `parse_display_duration`.
- `crates/blik/src/tile_into.rs`: `open_words`, the request the helper sends.
- `crates/blik/src/video_tiles.rs`: `OwnFlags` (`apply`), `tiles_add`, the core start in
  `tiles_frame`, `tiles_open` giving the window's flags.
- `crates/blik/src/main.rs`: `tiles_flags` from the command line, the helper's flags.
- `scripts/video-test.py`: `tilehttp_part`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a media library organizer passes the header and the duration on every helper. **Would break
  if:** a helper starts without them; its tile then sends no header and is refused. That is
  the rule a media library organizer asked for, so the handoff says it.
- **Assumed:** mpv sends `http-header-fields` on every request of a picture URL, as the
  local server saw. **Would break if:** a demuxer or a script (ytdl_hook on a failed load)
  makes its own request without them; the 401 then shows as a picture that does not open.
- **Risk:** a window started by an older helper and a newer helper's request: an older
  window reads the option words as files. Both come from the same installed blik, so only
  a window left running across an upgrade meets it.

## The owner's package test (H-99, 2026-11-06)
- The installed package 0.6.62-1: `blik --version` CHECK ok; /usr/bin/blik sha256
  3b667ea4... is the binary the installed-test ran on (D-228). No GUI step (a media library organizer tests the
  tiles with its own pictures). The owner: "h99 done". Tagged v0.6.62.

## How to verify
- `PARTS=tilehttp just video-test` (6 checks), `PARTS=tilesock just video-test` (20).
- `cargo test -p blik-core ipc::`, `cargo test -p blik tile_into`.
- With a media library organizer: a selection of a picture search and a video search plays as tiles in one
  window (a media library organizer T-690, after the version gate).
