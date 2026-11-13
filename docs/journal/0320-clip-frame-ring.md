# 0320 - the clip compare's frame ring (T-266)

- **Date:** 2026-11-13
- **Commits:** (this) the ring, its keys, the transport's use of it, the socket's `time-pos` on clip
  screens, the `clipback` part
- **Tier:** 2
- **Decisions:** D-311 (the ring's keys and its showing); D-308 (the ring, its budget), D-296 (the
  barrier), D-310 (a socket's requests to a core off the window thread)
- **Done when:** the key parsed strictly (an unknown value warns) and the written config.toml's
  comment gives the sizing (frames = MiB / (window pixels x 4 bytes)); blik-core unit tests for the
  slot and budget math; a video-test part `clipback` passes: a step back to a kept frame within
  1.25x of the forward step (median and slowest), every tile on one frame, the ring's bytes never
  over the budget, and a step past the ring landing on its frame as on 0.6.92.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
On clip screens (ffmpegger's encodes side by side, DESIGN 27) a step back was an exact seek in
every tile's mpv: mpv decodes from the keyframe before the frame, 50 ms to 1.1 s a step (S31).
D-308 ruled a ring of the frames each tile already drew, kept on the GPU, so a step back to one of
them shows it again without asking mpv. The budget is `[video] clip_back_frames_mib` (default 512,
0 off, any larger value allowed), shared by the screen's clip tiles; the config.toml blik writes
explains the sizing: 512 MiB is 16 frames at a 4K window and 64 at 1080p, 2048 or more suits a GPU
with 8 GB or more of its own.

**Naming a kept frame (D-311).** A copy is useless unless blik knows which frame it is. mpv's
`time-pos` cannot say: mpv sets it from the frame it queues, before that frame is drawn
(player/video.c:1264), so at times it already names the next one. Two sources are sure. The frame
a barrier meets (every tile has drawn the target frame, D-296) is on screen by construction, so it
is kept under that number. While playing, every new frame the core renders counts on from that
number; libmpv's next-frame info tells a new frame from a redraw or a repeat. The count is
checked at every frame: `time-pos` must be the counted frame or the next one, and the core must
have dropped no frame since the barrier. At the first miss the count stops until the next barrier,
so a wrong number is never filed.

**Showing one.** A step (`,`, `.`, the socket's `frame-step` / `frame-back-step`) whose frame
every tile has kept, or shows live, is done at once: each tile's kept copy is copied into the
texture the core draws into, and the core is held from drawing over it until the transport moves
again. Nothing goes to mpv; the cores stay where they were. Any other op (play, a seek, a step
past the ring) first gives each core its own frame back, then runs the barrier as before. The
ring empties when the tile's size, the clip view's zoom or pan, or the screen's file changes;
a tile that lost the frame shown that way walks there through the barrier. A seek keeps the ring:
its frames are named by number, which a seek does not change (the plan had "clears on a seek";
nothing about a seek makes a kept frame wrong).

**What the check found on the way.** `clipsync`'s socket check failed once the ring worked: after
a `frame-back-step` from the ring, `get_property time-pos` answered frame 49 while every tile
showed 48. With tiles open, the window socket forwarded a get to the focused tile's core, and the
core was still at 49; blik's own screen position (`clip_time_pos`) was only ever read by
`observe_property`. Before the ring the two agreed after every barrier, so nobody saw it. Now a
clip screen answers `time-pos` itself, both `get_property` (a number) and `get_property_string`
(six decimals, as mpv prints it).

**The check.** `PARTS=clipback just video-test` opens one screen of two band clips (each frame
paints its number as a barcode, T-217) under a 64 MiB budget: 5 frames a tile at the rig's
1718x966 tiles, the ring's size checked against the budget's arithmetic. Five `.` go through the
barrier; four `,` come from the ring on both tiles, every band on blik's frame; key to screen 47
ms by the median (slowest 51) against 87 ms forward (slowest 89); the fifth `,`, past the ring,
lands through the exact seek. After playing 24 frames and a pause, four `,` step back over the
frames counted while playing, from the ring, every band right, 0 count stops. A zoom over a frame
from the ring walks every tile to it through the barrier. The rings' bytes stayed within the
budget in all 19 lines. 8 checks, 3 s. `clipsync` (21 checks, its five `,` now from the ring) and
`clipzoom` pass with it: 28 of 28.

## Concepts explained
- **A framebuffer blit.** OpenGL can copy one picture into another on the GPU in one call
  (`glBlitFramebuffer`), without the pixels passing through the CPU. Keeping a frame is one blit
  from the core's texture into a slot; showing it is one blit back.
- **Textures blik owns.** eframe 0.36.2 cannot free a texture once it is registered with it, so
  the slots are plain OpenGL textures blik creates and deletes itself; only the core's own
  texture is eframe's, and the kept frame is copied into it.
- **A count with a check.** Counting frames from a known one is exact only while nothing is
  skipped. Each new frame is checked against two things mpv reports independently (its position
  and its drop counter); the first disagreement ends the count instead of guessing past it.

## Key files walked
- `crates/blik/src/video/ring.rs` (NEW) - `Ring`: the slots, `keep`, `show`, `free`.
- `crates/blik/src/video.rs` - `ring_fit`, `keep`, `kept`, `show_kept`, `show_live`, `ring_clear`;
  `frame()` tells a new video frame by libmpv's next-frame flags and draws nothing over a kept one.
- `crates/blik/src/video_tiles/clip_transport.rs` - `clip_show_kept`, the count in
  `clip_transport_frame`, the barrier's keep, `clip_time_pos` and the socket's `time-pos`.
- `crates/blik-core/src/clip_screens.rs` - `ring_frames`, `count_holds`, `RingKeys` and their tests.
- `crates/blik-core/src/config.rs`, `default-config.toml` - the key and its comment.
- `scripts/video-test.py` - `clipback_part`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** libmpv's next-frame info marks every redraw and repeat, so a render without those
  flags is a new frame. **Would break if:** mpv renders a frame twice unmarked: the count runs one
  ahead, and `time-pos`'s check stops it only if it falls two behind. The bands in `clipback`
  read every kept frame shown; a wrong key FAILs there. **DESIGN bet:** D-311.
- **Assumed:** a copy per new frame per tile is cheap: the slots are the tile's size on screen,
  not the video's, so all tiles together copy about one window of pixels a frame. **Would break
  if:** an integrated GPU at a 4K window loses frames to it (about 2 GB/s of copies at 60 fps;
  UNVERIFIED there). `clipsync`'s drops stayed 0 in all 21 ops with four tiles on desktop.
- **Assumed:** a core held from drawing loses nothing a user needs: mpv's OSD on a clip tile is
  not used. **Would break if:** a later feature draws mpv's OSD on clip tiles: it shows only once
  the transport moves.
- **Assumed:** the socket's `time-pos` on a clip screen is the screen's, as `observe_property` already
  gave it. **Would break if:** a client wanted one tile's own core position through the window
  socket; a tile's own socket (T-169) still gives that.

## How to verify
- `PARTS=clipback,clipsync,clipzoom just video-test`: 28 of 28; clipback's NOTE line gives the
  key-to-screen times.
- `cargo test -p blik-core clip_screens`: the ring's budget, count and slot tests.
