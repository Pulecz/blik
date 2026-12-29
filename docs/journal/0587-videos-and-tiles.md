# 0587 - Videos that cannot play, very short ones, odd names, and tiles

- **Date:** 2026-12-29
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-519
- **Done when:** each of the entries 11, 24, 25, 26, 27 and 32 of the read of 2026-12-27 has a test that fails on the code
  before and passes now, and it is known whether mpv's dark pixels beside bright edges are on Linux too (T-625)

## What + why
Six places where one video held up everything, or where blik mixed up a name or a tile. "Live" is the new part `videos` of
`ipc-test.py`: 26 checks on testpc, now all pass. 0.8.3 ran the first 22 of them and failed 14.

| entry | what | test | before | now |
|---|---|---|---|---|
| 11 | a slideshow stopped at a video that cannot play | live | waits for ever | goes on after its seconds |
| 11 | such a video took the video's keys, so Right did nothing | live | stays | the next picture |
| 11 | nothing said why the window was black | live | no word | the reason, by name |
| 11 | the list stopped there when a video before it ended | live | stays | goes on |
| 11 | a collage's slideshow waited for it | live | waits for ever | goes on |
| 11 | clip screens waited for a broken clip; a broken reference kept all black | live | 6 s, or never | begin and play without it |
| 24 | a collage waited for ever for a very short video, or one of a single picture | live; `a_cell_has_been_seen_...` | waits for ever | goes on |
| 25 | a video whose name is not UTF-8 did not play | live; `a_name_keeps_its_bytes` | no length | plays |
| 26 | a tile that closed moved the picks of the reorder mode to other tiles | `a_pick_stays_with_its_tile_...` | 5 4 3 2 | 4 3 2 5 |
| 27 | after a new list from a tile's socket, its event told of the old one | live | `video` | `picture` |
| 32 | a quit did not wait for a slow controller once another had left | `a_quit_waits_for_a_slow_client_...` | lost lines | waits |
| D-519 | an enlarged HDR video had black lines beside bright edges | live | grey 40, darkest 0 | none under grey |

The unit tests were seen failing with the repair taken out. The live ones fail in 0.8.3; the one for D-519 failed in this
build before its repair, 0.8.3 was not asked.

**Entry 11.** libmpv says "this file cannot play" in one event only, END_FILE with the reason "error", and blik did not read
it. Now it does, in the viewer, in the collage, in tiles and on clip screens. In the viewer a video that cannot play is a
page with a reason on it: the viewer's keys and the mouse work there, a slideshow stays its seconds and goes on.
A broken file at the end of the list does not close blik, as a played one does: nobody would see why.

**Dark pixels (D-519).** Yes, they are on Linux too. A box of bright white on dark grey, enlarged: the grey beside the box
was black, three to four pixels wide. mpv's scaler, `lanczos`, swings a little below and above at each edge. In a normal
video that is a slightly darker line (22 beside a grey of 39 to 44). HDR stores dark tones so close to zero that the same
swing ends in black. blik now sets mpv's own switch against it, `scale-antiring=1`, while an HDR video plays, and back to 0
for others. The graphics card does not notice: 23.2 to 23.6 % busy with it and without it, no picture dropped (1080p at 60
pictures a second, enlarged to 3440 x 1440 on testpc).

## The same mistake elsewhere
- **Entry 25:** `--tile-into` sent a name that is not UTF-8 with its odd bytes replaced, so the window looked for another
  file; it is refused with a reason now, since the socket's lines are text. "Copy the path" did the same and says so now. An
  audio or subtitle file with such a name was refused, it loads now.
- **Entry 26:** the tile under the pointer is still known by its place for 2 s; that only draws.
- **Entry 27:** `loadfile` on a tile's socket had the same fault as `loadlist`, and is repaired with it.
- A list file (`--playlist`, `loadlist`) that is not UTF-8 is refused with a reason, as before.

## Concepts explained (Rust / Wayland / GPU / terminal)
**An entry's number.** libmpv gives every file of its list a number, and says that number when the file fails. blik asks for
the number when it hands the file over. Going by the name instead goes wrong: by the time blik asks "which file is this?",
libmpv may be at the next one.

**`OsString` and `String`.** On Linux a file's name is a row of bytes, and need not be readable text. Rust's `String` is
always text, so a name that is not has to be changed to fit, and then names no file. `OsString` keeps the bytes. The names go
through as `OsString` all the way now.

**Ringing.** A good scaler does not just mix neighbours, it also subtracts a little to keep edges sharp. Beside a hard edge
the subtracting shows as a line, the "ring".

## Key files walked
- `crates/blik/src/video/threads.rs` - END_FILE, `rings` (D-519).
- `crates/blik/src/video/mirror.rs` - `Broken`, `note_broken`, `take_broken`.
- `crates/blik/src/app/video_view.rs` - `plays_not`, `video_fails`, `CannotPlay`.
- `crates/blik/src/collage_video.rs` - `Round::seen`, `broken_cells`.
- `crates/blik/src/video_tiles/clip_transport.rs` - `clip_reference`.
- `crates/blik-core/src/playable.rs` - `as_given`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a video under one second that stands still for a second has been seen. **Would break if:** a core needs longer
  than that to show the first picture of a short video: the page turns early.
- **Assumed:** a `scale-antiring` of 0 means "nobody set it". **Would break if:** someone writes `scale-antiring=0` into
  blik's mpv.conf on purpose: an HDR video gets 1 all the same. Any other value stays, and so does the 0.6 of mpv's
  `high-quality`.
- **Open:** only brightness was measured. mpv scales colour with the same filter; a coloured fringe there is not looked at.
- **Open:** in a tile, the message can name the next file when libmpv was faster than blik's question for the name.
- **Open:** a broken video in a collage stays a grey cell; the message names it.

## How to verify
`just test`; `IPC=videos python -I scripts/ipc-test.py`.

## Rust KB feedback
A count of "done" signals has to say who is done: one client that left counted for one that was still being written to.
A list of files for another program is `OsString` from end to end.

## GUI KB feedback
A pick or a selection holds the item's number, never its place. libmpv: END_FILE with the reason "error" is the only word of
a file that cannot play; match it by the entry number that `mpv_command_ret` returns for `loadfile`. An HDR video that is
enlarged with `lanczos` needs `scale-antiring`.
