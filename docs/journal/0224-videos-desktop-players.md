# 0224 - Videos against Celluloid, Haruna and VLC in the bench (T-147)

- **Date:** 2026-11-05
- **Commits:** (this commit)
- **Tier:** 2 (a new bench measurement and a DESIGN section)
- **Decisions:** D-183 (the bench's open questions split), D-190 (the video verdict stays
  blik against mpv), DESIGN 24
- **Done when (agreed by the owner 2026-11-05):** video-bench.py measures celluloid and
  haruna through mpv's JSON IPC exactly as mpv (Celluloid `--mpv-input-ipc-server`, Haruna a
  startup custom command; hwdec auto-safe, muted), and vlc through its rc socket (first
  frame = frames displayed > 0, drops = frames lost, seeks by the screen probe, no A/V sync
  row, the note says why); a headless dry run over public-videos-1, one run per clip and
  player; the fleet run asked of bench_kit.

> Plain English for an owner who does not read Rust fluently.

## What + why
The video bench (T-130) put blik against mpv only. People who would try blik for videos use
Celluloid, Haruna or VLC, so the bench now takes `--players` and runs any of the five on the
same clips, windows and play time. Two of them are mpv inside (libmpv), so they answer the
same questions over the same socket; VLC answers a different, older remote-control socket
and can tell less.

## One part of the done-when did not hold
VLC's seeks were to be timed by the screen probe: pause, seek, and wait for the still
picture to change. VLC's rc refuses a seek while paused: it prints "Press pause to
continue." and its clock stays where it was (measured headless 2026-11-05). On a playing
video every frame changes the screen, so the probe cannot tell a seek from the next frame.
So VLC has no seek rows, and every VLC row's note says why. The owner kept it so on
2026-11-06 (D-223), over a generated seek clip read by the probe and rc's whole-second clock.

## Measured (B-50; the dry run, desktop headless)
`python -I ../bench_kit/tools/busy.py -- python -I bench/video-bench.py --rig headless
--players celluloid,haruna,vlc --pairs 1 --conditions fullscreen --no-grid --tag t147` at
20:55, load1 1.74 at the start (the stuck FUSE thread's 1.0 included), swap full (8191 MB, 3
MB free), Celluloid 0.30-2, Haruna 1.9.0-1, VLC 3.0.24-1 with vlc-plugin-ffmpeg.
public-videos-1: 24 clips, six sources (three 4K, three 1080p), each also re-encoded to
H.264, HEVC 10-bit and AV1 at its own frame rate (three at 60 frames a second, one at 50,
two at 25); fullscreen 3440 x 1440, 12 s of play. 72 runs in 17.1 min, all 72 valid. CSV
`bench/results/2026-11-05-desktop-videos-t147.csv`. Medians over the 24 clips:

| | Celluloid 0.30 | Haruna 1.9 | VLC 3.0.24 |
|---|---|---|---|
| first frame | 990 ms | 607 ms | 319 ms |
| CPU while playing | 20.7 % | 3.1 % | 2.6 % |
| frames dropped or late | 0 in every run | 0 in every run | 0 lost in every run |
| worst A/V sync (16 clips with sound) | 0.0 ms | 0.0 ms | no figure |
| seek 10 s / 2 s | 177 / 235 ms | 150 / 116 ms | no rows |

- **No player drops a frame here;** what differs is the cost.
- **Celluloid spends a fifth of a core at 60 frames a second** (18.2-23.7 % on the clips at
  50-60, 9.5-11.8 % at 25), almost all of it in its main thread (`celluloid/celluloid` 19.6
  % on the first clip): about 3.5 ms of CPU a frame, against Haruna's 0.5 ms (1.8-4.1 %) in
  Qt's render thread. Both decode on the GPU (`hwdec vaapi`) on every clip but one: the 4K
  VP8 source clip, which neither decodes on this GPU (`hwdec no`; 48 / 37 %, VLC 36 %). That
  GTK's frame drawing is the cost is read from the thread names only (UNVERIFIED).
- **VLC starts fastest** (303-348 ms) on every clip but the six H.264 re-encodes (520-551
  ms), and its CPU depends on the codec: H.264 1.1-2.5 %, 4K HEVC 10-bit 1.2-2.8 %, the VP9
  source 1.8 %, but 1080p HEVC 10-bit 21.7-46.7 %, AV1 13.3-77.9 % and VP8 35.7 %. Which
  decoder VLC picked per clip is not read (UNVERIFIED; `vlc -vv` names it); the pattern fits
  a software decode where the libmpv players use VA-API.
- **VLC's frame count is approximate:** 704-737 frames over 12 s of a 60 frames-a-second
  clip (720 expected; up to 2.4 % off), since rc's `stats` counters move in steps. Its zero
  lost frames do not depend on it.
- **Seeks** of the two libmpv players are close per clip (1080p H.264 102 / 98 ms for 10 s);
  the medians differ with the mix (Celluloid's 2 s seeks are slower on the 4K clips, medians
  per codec 79-329 against 50-300 ms). Two 4K source clips (VP9, AV1) take 2.3-2.6 s to seek
  10 s in both; every other clip 0.01-0.50 s.
- blik and mpv were not in this run; the fleet run asks all five on one boot (B-51). The
  default `--players blik,mpv` path still runs: `--quick` headless after the dry run, 4 of 4
  PASS (a check, not filed).

## Concepts explained
- **mpv's JSON IPC.** mpv (and every program built on libmpv that opens the socket) answers
  questions like "how many frames did you drop?" on a local socket. Celluloid takes mpv
  options on its command line; Haruna does not, but runs "startup custom commands" from its
  config file, and one of them can open the socket.
- **VLC's rc interface.** A text console on a socket: `stats` prints frames displayed and
  frames lost. It has no A/V sync figure and reports time in whole seconds.

## Key files walked
- `bench/video-bench.py` - `player_env`, `argv_for`, `Rc`, `vlc_run`, `set_condition` (the
  window conditions, now shared), `judge`'s INFO lines.
- `DESIGN.md` 24 - the method; `RESEARCH_video-players.md` - the findings.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** setting the same mute and hwdec on Celluloid and Haruna as on mpv makes them
  comparable. **Would break if:** a player's own defaults matter to the people it is
  compared for; the run measures the players as configured alike, not as shipped.
- **Assumed:** VLC's `frames lost` counts what mpv's drops + delayed frames count. **Would
  break if:** VLC counts late frames it still shows as displayed; then VLC's drops read low.
- **Assumed:** a full swap (8 GB, 3 MB free) on a box up 7.4 days does not move the players'
  numbers. **Would break if:** a player's pages were swapped in during a run; the fleet run
  on freshly booted boxes is the check.
- **Assumed:** a VLC first frame is the first `frames displayed` > 0 in a poll every ~5 ms
  plus one rc round trip. **Would break if:** rc answers slowly under load; the dry run's
  numbers show the spread.

## How to verify
- `python -I bench/video-bench.py --rig headless --players celluloid,haruna,vlc --pairs 1
  --conditions fullscreen --no-grid --tag t147` (about 20 minutes), then `--judge` on its
  CSV.
