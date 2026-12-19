# 0450 - An HDR video's screenshot says it is not tone-mapped (T-409)

- **Date:** 2026-12-19
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-387 (the limit now, blik's own tone-mapped screenshot later: T-410), D-394 (T-409 ships
  in 0.6.137, ahead of T-369)
- **Done when:** a screenshot on an HDR video puts "screenshot: HDR is not tone-mapped (mpv's software path)" on
  the status plate with a `--verbose` line, a video-test check reads it on the HLG clip and not on an SDR clip,
  and README says the limit.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Inside blik, mpv cannot render a screenshot through its GPU path (blik draws through libmpv's render API), so it
falls back to software, which has no HDR tone mapping: an HDR video's screenshot comes out washed out and
overblown while blik's window looks right (measured 2026-11-27, RESEARCH_libmpv section 2). D-387 ruled: say so
now, build blik's own tone-mapped screenshot later (T-410).

The question was how blik learns that a screenshot happened. A screenshot can come from mpv's `s`, from uosc's
menu, or from a socket's `screenshot` command, and only the first passes through blik's key handling. What all
three share is mpv's own log line, written once the file is on disk. A probe (mpv 0.42.0, a client asking for
info-level logs, the HLG clip) showed it exactly: prefix `cplayer`, level info, text `Screenshot: '<path>'`; a
failed one is `Taking screenshot failed.` at level error. So each blik core now asks libmpv for its info-level
log lines, counts the screenshot lines on its event thread, and the window, on its next frame, puts the warning
on the plate when the video's transfer is pq or hlg. Every screenshot also gets a `--verbose` line (`blik: video
screenshot, transfer hlg, not tone-mapped`, or with `bt.709` and nothing after), which gives the SDR case an
event a test can wait on.

## Concepts explained (Rust / Wayland / GPU / terminal)
- `mpv_request_log_messages(handle, "info")`: libmpv sends this client every log line at that level or above as
  an event. It changes nothing on mpv's terminal; the lines are a score or so a file (the decoder, audio and
  video output), and the event thread leaves the window asleep for all of them but the screenshot's.
- A new libmpv function means a new entry in blik's table of functions loaded at the first video (D-214), and
  four new `unsafe` sites, each with its SAFETY note; `docs/unsafe-inventory.md` was rewritten (289 sites).
- `std::mem::replace(&mut seen, n) != n`: stores the new count and says whether it moved, in one step.

## Key files walked
- `crates/blik/src/video.rs` - `mpv_event_log_message`, `is_screenshot`, the `screenshots` count,
  `take_screenshot`, `transfer`.
- `crates/blik/src/main.rs` - the plate line and the verbose line, next to the video's frame.
- `scripts/video-test.py` - `info_part`: a screenshot on each clip (s on blik's keys, the socket on mpv's).
- `README.md` - the limit.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** mpv keeps writing `Screenshot: '` under `cplayer` for a written screenshot. **Would break if:** a
  later mpv rewords it; the video-test check fails then (no verbose line), and the unit test names the text.
- **Assumed:** the info lines cost nothing worth measuring (a score a file, the window not woken). **Would break
  if:** a user's script logs at info level many times a second; each line is one event on the event thread,
  still no window wake.
- **Not covered:** a screenshot with `--keys=mpv` through the key was not run (the socket covers that profile);
  `s` is mpv's on a video in both key sets (input.rs `a_video_keeps_only_blik_file_actions`).

## How to verify
- `just test` (`a_screenshot_is_mpv_s_written_line_only`), `just test-minimal`, both clippy runs, `just
  clippy-features`, `just unsafe-check`.
- `PARTS=info` of the video suite on testpc: on the HLG clip the plate's alert and `, not tone-mapped`; on the
  SDR clips neither; one file written each time.

## The owner test (H-181)
`h181-hdr-shot.sh` starts `blik --verbose --config shot.toml hlg.mkv sdr.mkv` in its run folder, the two
links to the CC0 crewe-train HEVC clip (HLG) and the drachenberg-morning HEVC clip (bt709; the H.264 crewe
clip is HLG too). Four keys: s, >, s, q, then one y/n on whether the line could be read. Its route is in
`scripts/route-replay.py` (`route_h181_shot`, ROUTES=h181), replayed on 0.6.137's package: 9 of 9, the
script's order and > first. What the owner adds to the rig: their own `~/.config/blik/mpv/` deciding what s
does, and the line on their screen.
- The owner's run (H-181, 2026-12-19, run 1, blik 0.6.137-1): every CHECK ok; the screenshot of the train
  said `transfer hlg, not tone-mapped`, the morning video's `transfer bt.1886` (mpv's name for the SDR
  curve) said nothing; two files in the run folder; the words were there to read. 0.6.137 tagged.
