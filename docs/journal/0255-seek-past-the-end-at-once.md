# 0255 - A seek past a video's end acts at once, as mpv (T-197)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-246's difference (2) closed (the owner did not take it in H-107); D-244
  and D-184 unchanged; DESIGN 21
- **Done when (TASKS T-197, agreed 2026-11-07):** without a socket and with `at_end` not
  "stay", Up / Right past the end of a video acts at once: on the last item blik exits
  within 150 ms of the key (mpv's own time measured beside in the same headless check),
  mid-list the next file shows within 150 ms; a natural end, a socket's hold (D-244) and
  "stay" unchanged; `PARTS=end` and `PARTS=parity just video-test` pass; the mechanism
  picked after a probe.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
In H-107 the owner pressed Up near a clip's end in blik and in `mpv --no-config`: mpv closed
at once, blik "took 500ms or so". The probe measured worse: on 0.6.70, Up to exit took 284,
2036 and 2036 ms in blik and 51 ms in mpv every time.

The cause is keep-open. blik's viewer core keeps a file open at its end (D-184), so blik,
not mpv, decides what comes next. When a seek lands past the end under keep-open, mpv "seeks
to the last frame": an exact seek that decodes from the last keyframe to the final frame
before the end is reached. On these clips that decode took up to 2 s. mpv without its config
does not keep the file open, so its seek past the end simply ends the file.

The fix leaves keep-open alone (D-184 and D-192, blik's neighbours in libmpv's playlist,
need it) and catches the key instead. Before blik hands a key to mpv, it asks: does mpv bind
this key to a seek ahead by N seconds, and is the position plus N past the duration? If so,
blik runs its own end rule at once (the next file, or quit on the last), exactly as a
natural end would.

## Concepts explained
- **Reading mpv's own bindings:** mpv's `input-bindings` property lists every key binding it
  holds (its built-in defaults and the user's input.conf) with the command each runs. The
  probe read it from a plain mpv: Up is `seek  60`, Right `seek  5`, Shift+Right `no-osd
  seek  1 exact`. A user's input.conf binding is "strong" and wins over mpv's "weak"
  default, and a negative priority marks a section that is not active (the OSC's).
  `forward_seeks` keeps, per key, the active binding and only a plain relative seek ahead;
  anything else (an absolute seek, a percent, a list of commands) is left to mpv.
- **No wait on the window thread (D-243):** the bindings are read once per core on the
  `blik-mpv-calls` thread and stored in a `OnceLock` (a value set once, then read without a
  lock); the duration arrives as a property event on the event thread, like `time-pos`. The
  key path reads only those stored values.
- **serde_json for `video`:** the bindings come back as a node tree that the existing
  `node_json` turns into JSON; that needed serde_json in a `video` build without `ipc`. It
  was already in the tree (the `ipc` feature's), so no new crate.

## Key files walked
- `crates/blik/src/video.rs` - `forward_seeks` (the binding table), `get_json` (now a free
  function shared with the socket's), `Mirror.duration` / `Mirror.ahead`,
  `Video::seek_past_end`, `Video::end_now`; `load` forgets the last file's position and
  length.
- `crates/blik/src/main.rs` - `video_end` (the end rule, now shared by a natural end and a
  seek key), `video_key` (the check before `v.key`).
- `scripts/video-test.py` - `end_last_part`: Up timed from just before the key in blik and
  in `mpv --no-config`, the mid-list next timed the same way.

## Measured
- 0.6.70 (the probe, headless rig, the 20 s CC0 granvia-snow clip): Up to exit blik 284 /
  2036 / 2036 ms, `mpv --no-config` 51 / 51 / 51 ms.
- This build (`PARTS=end just video-test`, the 30 s h264-1080p60 clip): Up to exit blik 20
  ms, mpv 51 ms; mid-list Up to the next picture 20 ms; 7/7 checks. blik quits on the key's
  press, mpv on its release; the 20 ms is the tap itself.
- `PARTS=parity just video-test`: 25 of 26 rows the same, as before (Up with a socket holds
  the last frame, D-244's controller).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the bindings read at the core's start are the ones in force. **Would break
  if:** a script (uosc, a Lua script in blik's mpv dir) rebinds an arrow later; then that
  key falls back to the old behaviour (the tail), never to a wrong end. **DESIGN bet:**
  D-180.
- **Assumed:** `time-pos` + N past `duration` is what "past the end" means. **Would break
  if:** a forward keyframe seek lands past the last keyframe but before the duration; mpv
  without keep-open ends there too, blik still plays the tail. Not in the done when; a row
  if it shows.
- **Assumed:** a held Up after the end (key repeat) is fine going on into the next file, as
  mpv does in a playlist. **Would break if:** the owner expects a held key to stop at a
  file.

## How to verify
- `PARTS=end just video-test` (the two timed T-197 checks print blik's and mpv's ms).
- `PARTS=parity just video-test` (25 of 26 the same).
- `cargo test -p blik ... forward_seeks` (the binding table).
