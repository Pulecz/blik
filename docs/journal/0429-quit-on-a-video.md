# 0429 - A quit on a video keeps its last frame; the exit's 2 s, measured but not placed

- **Date:** 2026-12-14
- **Commits:** `this commit`
- **Tier:** 2
- **Decisions:** D-328 (the close's wait it touches), D-380 (the event it extends)
- **Done when:** a video-test part plays a folder of videos and quits three ways (q mid-play, the
  list's last video ending, q on a video held at its end), each exits 0 within 1 s and draws no
  "starting the video" after the quit; where the owner's seconds went is placed, or its cause is
  a row of its own (T-432)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
bug.md (the owner, 2026-12-04): "play bunch of videos in folder hit q, blik stuck at 'starting
video' for few seconds before quitting". Two things in that line.

The text is placed. `q` on a video is mpv's own quit (D-180). When mpv shuts its core down, blik
followed by clearing its video texture and asking the window to close; every frame until the
window went then drew the empty-video text, "starting the video", over black. blik now keeps
the last frame up instead: the texture is blik's own framebuffer and lives until the core's
close.

The seconds are measured but not placed. The owner's event log (D-380, read through its digest,
D-381) holds four quits of 2002 to 2007 ms that day, each a second or two after a video ended,
following a dozen videos loaded in ten seconds. 2000 ms is `CLOSE_WAIT`, the most a core's close
waits for its video output before it counts as stuck (D-328), and the `quit` event's ms ends
before the exit's last wait. So the viewer core's close waited out all of it. In the rig, all four
ways of quitting exit in 0.01 to 0.04 s, on 0.6.133 and on this build alike; the fourth is the
owner's riffle, twelve 2160p videos each stepped to the moment the last one's load line is out,
then q while the twelfth still starts. Ruled out there:
hardware decoding (the rig decodes in hardware too), and blik's mpv folder (the owner has none, so
both run on mpv's defaults). Left: the owner's real files (h264 up to 8K, by the log), the real
audio output, and the timing. The cause stays open as T-432.

Two changes make the next one say where it went:
- the `quit` event carries `close_ms` (the viewer core's close) and `ipc_ms` (the socket's
  shutdown), and the digest prints their maximum per day;
- `--verbose` prints `blik: quit N ms, the viewer core's close N ms, the socket N ms`.

One change from reading the code: the close's wait (`vo_first`) stops at once when the core has
shut down. The core's event thread ends at mpv's shutdown event, so no later change of
`vo-configured` reaches blik, and a wait on it could only run out its 2 s. While the core waits
for its clients to leave, it still serves its dispatch queue (mpv `player/client.c`
`mp_shutdown_clients`, which runs `mp_wait_events`). So the render context's free takes the
video output down itself (`vo_libmpv.c` `mpv_render_context_free`, `kill_video_async`). That
this was the owner's 2 s is UNVERIFIED: in the rig the output was gone in 1 to 26 ms before the
wait began.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A once-per-stretch flag:** `video_text_said` is set when a frame draws the start text and
  cleared when a frame draws a picture, so `--verbose` prints one line per stretch of text
  frames instead of one per frame.
- **pidfd:** the part times the exit with `os.pidfd_open` and `select`: the kernel wakes the
  test when the process ends, no polling and no fixed sleep.

## Key files walked
- `crates/blik/src/main.rs` - the shutdown branch keeps `video_tex`; `video_content` prints
  `blik: video text starting` once per stretch; `on_exit` times the viewer close and the socket.
- `crates/blik/src/video.rs` - `vo_first` breaks on `shut_down()`; the event thread nudges the
  mirror at the shutdown event, so a waiting close hears it.
- `scripts/video-test.py` - `quitlist`: four videos, `>` twice, `q`; a list whose last video ends;
  `q` on a video held at its end (`at_end = "stay"`, `eof-reached` read on the socket).
- `scripts/events-digest.py` - the `quit` event's two new fields, in its guard and its summary.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the owner's 2 s is the viewer close's `CLOSE_WAIT` (the quit event ends inside
  `on_exit`, before `wait_closes`). **Would break if:** the next slow quit's `close_ms` is small;
  then the time is in the cells, the tiles or the socket. **DESIGN bet:** D-328.
- **Assumed:** a core that shut down by itself frees its render context without blik waiting on
  its vo (mpv serves its dispatch while it waits for clients). **Would break if:** an mpv release
  stops processing the dispatch queue in `mp_shutdown_clients`; then the free waits on the vo, as
  the T-267 free did. **DESIGN bet:** D-328.
- **Assumed:** keeping the last frame through the exit draws nothing wrong. **Would break if:**
  eframe drew the texture after the core's close freed it; the close runs in `on_exit`, after the
  last frame.

## How to verify
`PARTS=quitlist just video-test` (5 checks): each quit exits 0 within 1 s, no start text after it.
On the owner's machine: h179-quit.sh (TODO_human.md H-179) plays their own way with 0.6.134, and
`python -I scripts/events-digest.py --day <that day>` prints the quit's `close_ms`.

H-179 (the owner, 2026-12-14, 0.6.134): two riffles of 14 and 22 of their own videos, then q: the
quit took 14 and 201 ms (the viewer close 8 and 199 ms, its vo gone in 7 and 0 ms), no stuck core,
no start text after q ("seems fixed"). The 2 s hit 4 of 292 quits on 2026-12-04, so two runs do
not show it gone; T-432 reads the digest of the week after.

## Open questions (optional)
T-432: where the owner's 2 s goes.
