# 0441 - blik's time to screen per item: one `shown` line per item of a list (T-418)

- **Date:** 2026-12-18
- **Commits:** `this commit`
- **Tier:** 2
- **Decisions:** none new; row T-418
- **Done when:** the measure's exact form named (an existing line or a new one, built and tested), and the
  run's flags and environment sent back by handoff

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The media library organizer asked (its handoff 2026-11-30) whether blik records when each item of its list
is on screen after `loadlist` and after each `playlist-next`: the index, the kind, the request's time and the
first frame's, on one clock. blik had two near misses:
- the event log's `shown` line (T-399) times a picture from the frame its cursor moved in to its upload, but
  only when the event log is on, with no index, and pictures only;
- its `video` line times a video from libmpv's `START_FILE`, not from the request.

So a new `--verbose` line, one per item, on the window's own list:

    blik: shown index=2 kind=video asked_unix_ms=1766070000123 shown_unix_ms=1766070000301 ms=178

- `index`: the item's place in the list (0 first).
- `kind`: `picture`, `animated` (more than one frame) or `video`.
- `asked_unix_ms`: the start of the frame the cursor moved in. A socket command is taken before that frame
  (`ipc_logic`), so the wait from the command's arrival to it is not in `ms`; B-95 measured it at about 5 ms
  a command. The controller's own send time, on the same clock, gives the whole wait.
- `shown_unix_ms`: a picture's upload, or a video's first frame drawn by the viewer's core. The frame
  that carries it is presented one refresh later, as with `first-paint`.
- `ms`: the difference, never below 0.

A video's first frame is matched to its request by the core's load count (`loads()`, T-217), read right
before blik loads the file: only a first frame counted after it is the file's.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`#[cfg_attr(not(feature = "video"), allow(dead_code))]`:** the field `loads` is read only in code built
  with videos; in a build without them the attribute keeps clippy's `-D warnings` from failing on it.

## Key files walked
- `crates/blik/src/main.rs` - `ShownAsk`, `shown_line`, `note_ask` (at the frame's start and before the
  picture's upload), `note_shown_picture`, `note_shown_video`, the count read in `video_frame`.
- `crates/blik/src/video.rs` - `first_frame`, set in `note_first_frame`.
- `scripts/video-test.py` - `loadlist_part`: the controller's start, its mixed list, one line per step.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a key's move is noted in the frame that took the key. **Would break if:** the move is a
  video's; its ask is noted at the next frame's start, one frame late (the controller moves by socket).
- **Assumed:** a video that uosc's own next moved the core onto is loaded already. **Would break if:** the
  organizer drives uosc's buttons; then no `shown` line comes for that item (the core never loads it again).
- **Assumed:** an abandoned video's first frame does not come between the next file's load and its own
  `START_FILE`. **Would break if:** a riffle of videos faster than mpv starts them; one line may then time
  the earlier file's frame.

## How to verify
`just test` runs `shown_line_names_index_kind_and_both_clocks`; `PARTS=loadlist just video-test` on the
build checks one line per item of a picture, an animated GIF, a video and a picture, in order.
