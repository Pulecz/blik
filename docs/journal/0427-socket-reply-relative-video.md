# 0427 - A socket client that closed its sending side gets its reply; 0.6.133's batch (T-408, T-407, T-406)

- **Date:** 2026-11-27
- **Commits:** `d029ce1` (the fix), the `test: one-shot socket clients ...` commit (the checks)
- **Tier:** 2
- **Tag:** v0.6.133
- **Decisions:** D-385 (PWD follows the cwd), D-307 (mpv's protocol on every video path), D-310 (a client's turns)
- **Done when:** T-408: a client that writes its lines and closes its sending side gets every reply,
  both blik's own and libmpv's; an ipc-test check, a video-test check and h176's route read their
  answers that way

> Plain English for an owner who does not read Rust fluently.

## What + why
H-176's script asked blik for its HDR curve the way mpv's manual shows:
`echo '{ "command": ["get_property", ...] }' | socat - SOCKET`. socat sends the one line, closes its
sending side ("I have nothing more to say") and waits a moment for the answer. mpv answers. blik did
not: the curve read came back empty, so the script never sent its pause.

blik reads each socket client on its own thread. That thread saw the client's end right after its
line and removed the client from blik's list of clients at once. The line itself was still waiting
for the window thread, which runs every line. When it ran and wrote the reply, the client was gone
from the list, so the reply went nowhere. The reader thread now only reports the end. The window
thread forgets the client when it reaches that end. Since the end is reported after the line, every
earlier reply is already queued by then, including a libmpv answer: blik's turn keeping (D-310) already
holds a client's end behind an answer libmpv has not given yet.

## A relative video under an old PWD (T-407, D-385)
blik started by a program that sets its working folder but leaves an old `PWD` behind (a launcher, a
test harness) played nothing from a relative name such as `hlg.mkv`: libmpv turns a relative name into
a full one with `$PWD`, the shell's idea of the current folder, before the real one. A shell keeps
`PWD` only while it names the current folder. blik now does the same, first thing at its start, before
any thread runs: a `PWD` that is the current folder by another name (through a symlink) stays, any
other is replaced with the real folder.

The row first said blik would hand libmpv full names instead. That would have broken another check:
blik compares the names libmpv reports back with its own list (T-353, when uosc's own next moves to
another file), and a relative list would no longer match a full name. Correcting `PWD` once keeps
every name as given, and the programs blik starts (an editor, the open-with list) see a correct `PWD`
too.

## A tile's row in a build without the icon font (T-406)
video-test's `tilebuttons` failed its too-wide row and its more list's click 4 of 4 on `just
bench-build`'s binary, and passed on the package; the two builds differ only by `chrome-icons`, the
Phosphor icon font. blik counted a tile row's room in squares, one button side each. Without the font
each button shows a word instead ("...", "pause", the first word of a controller's label), wider than
its square, so the row ran past the tile's left edge: the more button, first in the row, sat outside
the tile, clipped, and the test's click on it hit the tile beside. blik now measures each button's face
as egui lays it out and fits as many as the tile holds (`fitted_in`); with the icon font every face is
still one square, so the package's rows are unchanged. The bench build with the fix: 16 / 16 on testpc.

## Your test (H-177, 2026-11-27)
You installed 0.6.133 (sha256 of /usr/bin/blik = the build's 5c97df5b...a20c) and ran h177-hdr.sh twice.
Both runs: every CHECK ok, the curve read `hable` through the script's own socat question (T-408), blik
paused at 10 s, and you answered y. Your words: blik's window "looks like" your mpv's screenshot.

Two notes of yours became work. The script made you quit blik before mpv opened, so you could not see
them side by side: from now on an owner test that compares a look opens both at once, paused on the
same frame (D-386). And blik's own `s` screenshot of the clip came out overblown, unlike blik's window:
T-409, placed next.

## Concepts explained
- **Closing one side of a socket:** a Unix socket carries data both ways. A client may close only
  its sending side (`shutdown(Write)`); it can still read. The server reads "end of input" but may
  still write.
- **A channel's sender:** blik's writer thread sends whatever arrives on its channel. It ends once
  every sender of that channel is dropped, after writing what was queued. Keeping the sender in the
  client list until the window thread drops it is what keeps the reply's way open.

## Key files walked
- `crates/blik/src/video_tiles/buttons.rs` - `fitted_in`: the row's places by the widths its faces draw;
  `tile_row` measures each face once a frame while the row shows.
- `crates/blik/src/main.rs` - `pwd_follows_cwd`: the `PWD` correction, first in `main`.
- `crates/blik/src/ipc.rs` - `spawn_reader`: reads lines, reports the close, no longer touches the
  client list; `Server::forget`: drops a client's sender; `App::ipc_drain`'s `Incoming::Closed` arm
  calls it.

- `bench/mpv_ipc.py` - `one_shot`: `echo LINES | socat - SOCK` in Python, read until blik closes.
- `scripts/ipc-test.py` (window A: `path` one-shot), `scripts/video-test.py` (`loadlist`: libmpv's
  `duration` one-shot), `scripts/route-replay.py` (`route_h176_hdr`: the curve as the script's socat
  and grep read it).

## Why your test FAILed and its replay did not (POSTMORTEM 2026-11-27)
The replay of h176 read the curve over a connection it kept open, and sent the script's socat lines
only for the pause and the seek, whose replies it ignored. So it passed on the package while your
run read nothing. The route now reads the curve exactly as the script does, and FAILs on 0.6.132.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a face's width as egui lays it out is the width its button draws (padding on both
  sides, at least a square). **Would break if:** a button style adds a frame or margin the measure
  leaves out; the row would again reach past the tile. **DESIGN bet:** D-374.
- **Assumed:** nothing in blik reads `PWD` before `main`'s first line, and no thread runs yet
  (setting the environment while another thread reads it is unsafe in glibc). **Would break if:** a
  static constructor of a linked library starts a thread. **DESIGN bet:** D-385.
- **Assumed:** the window thread reaches a client's close soon (it runs every frame, hidden or not,
  and a line wakes it). **Would break if:** a socket's lines are never drained, such as a tile's own
  socket whose core never starts: its closed clients then keep a writer thread and a file each
  until the tile closes. **DESIGN bet:** D-310.

## How to verify
- `cargo test --bin blik -- video_tiles::buttons`: `a_row_fits_by_the_width_its_faces_draw`.
- `just bench-build`, then `PARTS=tilebuttons just video-test`: 16 / 16 without the icon font.
- `cargo test --bin blik -- ipc::tests`: `a_client_that_closed_its_sending_side_still_gets_its_reply`.
- `echo '{"command":["get_property","path"]}' | socat - SOCK` against a running blik prints the reply.
- `PARTS=loadlist just video-test`: the relative video under an old PWD reads its duration.
- `just ipc-test`, `PARTS=loadlist just video-test`, `ROUTES=h176` in scripts/route-replay.py: the
  one-shot checks PASS.
