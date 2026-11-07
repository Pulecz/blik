# 0251 - The last item's video ends blik, as mpv does (T-193)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-244 (the last item's end quits; a controller holds); amends D-184; DESIGN 21
- **Done when (TASKS T-193, agreed 2026-11-07):** the rule headless in video-test for a natural end
  and a seek past the end (no socket: blik exits 0; with `--input-ipc-server`: the last frame
  holds); a mid-list video still goes on to the next file; `[video] at_end = "stay"` still holds
  the last frame everywhere; just test / test-minimal / clippy / video-test pass; the owner's look in
  0.6.70's hNN.sh.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner's H-106 note: with about 4 s left in a video, Right in mpv skips to the end and mpv
quits; blik pauses instead. Two things were behind it, and the second was a surprise.

1. **The last item had nowhere to go.** D-184 makes a video's end run Next, and blik's list does
   not wrap, so on the last item Next did nothing and the video sat on its last frame. Now, when
   that Next does not move, blik quits the way q does (a running cull lands first; changed number
   targets ask to save), exit 0. Not when a controller started blik (`--input-ipc-server`, which
   is how a media library organizer drives it: a media library organizer runs mpv itself with `--idle=yes --keep-open=yes`, so it expects the
   last frame to stay), and never with `at_end = "stay"`. The socket blik opens by itself for
   plugins (`[ipc] server = "auto"`) is not a controller.
2. **A seek past the end never reached an end at all.** A headless probe showed it: mpv's Right and
   Up are keyframe seeks, and past the end, under blik's `keep-open`, libmpv lands on the last
   keyframe (27.98 s of a 30.02 s clip), pauses there, and reports `eof-reached` false. It never
   sent a single "end" event, only "paused". So blik did not even go on to the next file in the
   middle of a list: Right with 4 s left stopped the video for good, whatever `at_end` said. An
   exact seek (`relative+exact`) did reach the end, which is why the socket's own checks (exact
   seeks) never caught it. blik now sets libmpv's `keep-open-pause=no` on its viewer core: past the
   end, the last stretch from that keyframe plays to the real end, and the end rule acts there (on
   the next item, or quit on the last). A controller keeps libmpv's default, as mpv itself.

## Concepts explained (libmpv)
- **keep-open:** blik keeps every video "open" at its end (`keep-open=always`) so that libmpv never
  goes on by itself; blik's own rule (D-184, now D-244) decides what follows. `keep-open-pause`
  says whether libmpv pauses when it holds a file at its end. With "no", the player stops on the
  last frame without pausing, and a seek back plays forward again.
- **Keyframe seek:** a video stores a full picture only every so often (here every 2 s); the frames
  between are differences. mpv's arrow keys jump to a keyframe (fast) rather than to the exact time
  (which needs decoding from the keyframe on). Past the end there is no keyframe to land on, and
  libmpv's keep-open handling then pauses on the last one.

## Key files walked
- `crates/blik/src/main.rs` - `controlled` (from the `--input-ipc-server` flag only), the quit in
  `video_frame`'s end branch (`blik: video end, last file, quit` under `--verbose`), the
  `keep-open-pause=no` set when the viewer's core is made (`blik: video keep-open-pause=no`).
- `crates/blik-core/default-config.toml` and `config.rs` - `[video] at_end`'s text.
- `scripts/video-test.py` - `end_last_part` (called from the end part, now with the keyboard).

## Measured
- The probe (a throwaway video-test part, removed after): `keypress UP` and `seek 60` (relative)
  -> time-pos 27.98, pause true, eof-reached false for 4 s, no eof-reached event at all (only
  pause true); `seek 60 relative+exact` -> 29.98, eof-reached true at once; with
  `keep-open-pause=no`, `keypress UP` -> plays 27.98 -> 29.99, eof-reached true at 2.8 s and blik's
  end ran.
- `PARTS=end just video-test` 7/7 (before the keep-open fix 5/6: Up on the last item did not
  quit): a 3 s clip (2 s since the D-231 trim, journal 0253) on the last item plays out and blik
  exits 0; Up on the last item exits 0 within 4 s; Up mid-list goes on to the next picture within
  4 s, blik runs on; `at_end = "stay"` + Up still runs 3 s later; with the socket the last item's
  end holds the clip; the mid-list end goes on. `PARTS=keys,uosc,slideshow,slideshow_video` 55/55. `just test` 534.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** quitting on the last item's end is what the owner wants while culling too (the
  ruling's stated case against: a folder whose last file is a video closes blik once it ends;
  `blik DIR` reopens at that file, D-088). **Would break if:** a cull session ends by surprise
  often; `at_end = "stay"` is the way back. **DESIGN bet:** D-244.
- **Assumed:** playing the last stretch after a seek past the end is close enough to mpv, which
  ends at once. **Would break if:** a clip's keyframes are far apart (a screen recording, 10 s or
  more): that seek then plays up to one keyframe interval before the end acts. A written
  difference, not mpv's way; T-194's comparison lists it.
- **Assumed:** the controller (a media library organizer) wants mpv's defaults. **Would break if:** a media library organizer needs Right past
  the end to end the video; then a media library organizer sees what its own mpv does there (the same keep-open pause).
- **Risk:** `keep-open-pause=no` is set after the core starts, so it overrides the same option in
  blik's own `~/.config/blik/mpv/mpv.conf` (empty by default); a user who sets it there loses it
  without a controller.

## How to verify
- `PARTS=end just video-test` (the seven end checks).
- `blik --verbose CLIP` alone on a clip with no other file in its folder: press Up; blik prints
  `blik: video end, last file, quit` and exits 0 after the last stretch plays.
