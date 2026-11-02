# 0198 - an mpv EDL plays as one video (T-157)

- **Date:** 2026-11-02
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-211 (amends D-210's release split), D-210, D-134 (the network rule an EDL must
  not get around)
- **Done when:** T-157's, agreed 2026-11-02 with the plan: an `.edl` plays as one video from the
  command line, a folder and the socket; `time-pos` / `duration` on the EDL's timeline; blik reads
  the file first and refuses one without the header or with `://` in it (plate, grid, never a
  libmpv neighbour); the file tools and `blik sheet` refuse an EDL; unit tests and a video-test part
  `edl`.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
a media library organizer keeps "marker sessions": ranges cut from several videos, played back to back. mpv plays
those from an EDL file ("edit decision list"): a text file whose first line is `# mpv EDL v0`
and whose other lines name a file, a start and a length. mpv treats the whole list as one video
with one timeline, so `time-pos` 2.0 means two seconds into the session, not into one of its
files. a media library organizer kept these sessions on mpv because blik had no way to play a part of a file. libmpv,
which plays blik's videos, already understands EDL files; blik only had to call `.edl` a video.

The catch is what an EDL may name. mpv opens anything in it: a local file, but also an
`http://` address, which libmpv would fetch itself, past blik's own network rules (D-134 covers
pictures blik fetches, with its own limits). So blik reads the EDL before libmpv does: at most
1 MiB, the header must be there, and any `://` in the text refuses the file. A refused EDL never
reaches libmpv: the viewer shows "cannot open: <reason>" on the plate and on the canvas, the
grid's cell fails with the reason, and it is left out of libmpv's own playlist, where uosc's next
button could otherwise play it (T-129 puts blik's neighbours there).

The file tools (alt+x: cut, rotate, remux ...) and `blik sheet` run ffmpeg on one file; an EDL
is ranges of other files, so they refuse it with a line instead of failing in ffmpeg.
`edl://` (the same ranges written into one string instead of a file) is not taken (the owner:
"perhaps later if needed"): blik's list holds paths, and a string that is not a path would need
its own branch in every part that assumes one.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`Read::take`**: wraps a file so reading stops after N bytes. Reading `MAX_BYTES + 1` and
  checking the length tells "too big" apart from "exactly at the limit" without reading a huge
  file to its end.
- **`windows(3)`**: walks a byte slice as overlapping 3-byte views; `any(|w| w == b"://")` finds
  the pattern anywhere, including inside mpv's `%N%` escaped names, because the bytes are there
  either way. One rule, no EDL parser to get wrong.
- **Checked once per file shown**: the viewer runs `video_frame` every frame. The refusal is
  remembered as `(path, reason)` so the file is read once, the alert shows once, and the canvas
  stops asking for repaints while the refusal stands.

## Key files walked
- `crates/blik-core/src/edl.rs` (NEW) - `is_edl`, `check`, `check_text`, the limit and the
  tools' line.
- `crates/blik-core/src/scan.rs` - `VIDEO_EXTS` gains `edl`.
- `crates/blik/src/main.rs` - `video_frame` checks before libmpv loads, checks neighbours only
  on a new load; `video_content` shows the reason; `open_video_tools` refuses an EDL.
- `crates/blik/src/video.rs` - `grid_frame` checks first; `Video::is_current`.
- `crates/blik/src/cli.rs` - `blik sheet` refuses an EDL.
- `crates/blik-core/src/videotools.rs` - `output` refuses an EDL (the rule under the key).
- `scripts/video-test.py` - the `edl` part.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** libmpv resolves an EDL's relative names from the EDL's own folder (the test's
  `parts/b.mkv` line checks it). **Would break if:** a later mpv changes that; the part fails.
  **DESIGN bet:** D-211.
- **Assumed:** `://` anywhere is the whole network surface of an EDL. **Would break if:** mpv
  learns a protocol written without `://` (today `edl://`, `http://`, `file://`, `av://` all carry
  it); then the check needs a list. **DESIGN bet:** D-211.
- **Risk:** a local file whose name holds `://` is refused with the URLs (one rule over a parser).
- **Risk:** an EDL of many ranges over a slow disk (sshfs) opens every file before it plays;
  measured only on local clips.

## The test run (2026-11-02)
`cargo test` with the package features: 465 passed, 0 failed (the `--no-default-features`
build: 409); clippy zero warnings on both; the `edl::tests` four pass. Skipped: blik-core's two
tests through the real XDG trash (`trash_then_one_undo_brings_image_and_json_sidecar_back_fast`,
`crop_undo_round_trips_through_the_system_trash`). Each blocked for good in a FUSE request:
three `fuse.dsnas` mounts a ds test rig left stalled on 2026-10-31 answer nothing, and the trash
crate looks at every mount. About 75 minutes went on it before the cause was clear. ds has a
handoff to remove them and fix its teardown; blik's own exposure (a Delete or an undo on a box
with a dead network mount never ends) is T-162. ds removed the three mounts the same day (its
TASK 0687: the debug drivers' `timeout` skipped Python's cleanup and a forked child kept the FUSE
fd open; its teardown now holds); the two tests then passed in 0.04 s and 0.02 s.

`PARTS=edl,containers,tools,grid just video-test` (release build): 76 of 77 at first, the grid
check failing because a refused EDL's cell returned before the grid's log line; the refusal now
goes through the same result as any failed cell. The rerun `PARTS=edl,grid`: 11 of 11.

## The owner's package test (H-88, 2026-11-02)
Both steps passed: the 9 s EDL played as one video, picture and tone changing at 3 s and 6 s; the
URL EDL said "cannot open" and played nothing. The owner heard "an audible 'snap'" at each join.
Measured with standalone mpv (`--ao=pcm` into a WAV, the same EDL code libmpv runs in blik): an
EDL of one clip's consecutive ranges joins with no step above the tone's own (240 against 248)
and no silence, so the joins themselves are seamless; H-88's EDL cuts a 440 Hz tone into an
880 Hz one at an arbitrary point of the wave (steps 554 and 713, no gap), the click any straight
cut makes on a pure tone. Real footage masks it far more; a smooth join would need a crossfade,
which EDL v0 has no per-range option for. No change; v0.6.53 tagged on ed7fce4.

## How to verify
- `cargo test -p blik-core edl` - the unit tests.
- `PARTS=edl just video-test` - the part (headless, the kit's rig).
- The owner's H-88 step: a generated EDL plays as one video with sound.
