# S27 - video_tiles: RUN

**Status (2026-11-06):** written, NOT built and NOT run. The owner, at the plan's approval: "Run
the spikes only when I tell you, pc will be busy, bench_fleet is busy too, worthy point to
benchmark later". The build and the runs below start only on the owner's word.

**Risk (T-160, D-210, D-219):** a media library organizer's tiles (T-161) put several videos in one blik window, each
its own libmpv core and OpenGL render context drawn by blik's one glow window. Does one window
thread rendering six of them keep every frame, at a CPU and VRAM cost near six blik windows',
which a media library organizer already places on sway and which play fine (the owner, 2026-11-06: "the issue is the
organizing of each window in that player")? What one window adds is organising the tiles inside
blik (T-161); this spike checks it costs no playback. No tool found by the searches (DESIGN 1,
2026-11-06; SURVEY "Several videos in one window") does this with libmpv: GridPlayer (the
closest in feature) runs libVLC in worker processes.

**Criterion (D-225, written before the run, the owner's bar of 2026-11-06):** six CC0 1080p
clips with sound (public-videos-1: granvia-snow and supertree-night, each H.264, HEVC 10-bit
and AV1, 59.94 fps, 20 s, looped) as six tiles (3 x 2) in one 3440x1440 glow window, each its
own core and render context, `hwdec=auto-safe`, all six with sound, against the same clips in
six blik windows (/usr/bin/blik 0.6.57, as a media library organizer starts it: its socket, `--mpv-config` with
`loop-file=inf`, `hwdec=auto-safe`, `mute=no`; `--single`, minimal chrome) floated without a
border into the same 3 x 2 grid by pid, as a media library organizer's swayTiler does (six mpv windows,
`--players tiles,bliks,mpv`, are a reference only); headless on bench_kit's rig (its output
copies DP-1's mode; its own PipeWire), 30 s of play after all six have started, 3 runs
alternating the order. PASS needs all of:
- 0 dropped frames in every tile (`frame-drop-count`; `vo-delayed-frame-count` and
  `decoder-frame-drop-count` reported);
- the spike's CPU at most 1.5x, or at most 2 points over, the six blik processes' sum (medians);
- the spike's VRAM (fdinfo, mid-run) at most 1.5x the six blik processes' sum (medians);
- `hwdec-current` set and not "no" on every core;
- six live audio outputs (`current-ao` set, `mute` false on every core).

**What runs** (from the repo root, on the owner's word only):
```
python -I ../bench_kit/tools/marker.py
python -I ../bench_kit/tools/busy.py -- cargo build --release --offline --manifest-path spikes/video_tiles/Cargo.toml
python -I ../bench_kit/tools/busy.py -- python -I spikes/video_tiles/run.py --dry
python -I ../bench_kit/tools/busy.py -- python -I spikes/video_tiles/run.py --runs 3 --secs 30
```
`blik-video-tiles-spike [--sound all|focused] --ipc-dir DIR CLIP...`: one core per clip
(`vo=libmpv`, `hwdec=auto-safe`, `gpu-hwdec-interop=vaapi` as blik on a box without NVIDIA's
driver, D-195, `loop-file=inf`, its socket DIR/tile-<i>.sock), a framebuffer per tile at the
tile's size, libmpv's update callback asking one frame (`request_repaint_after(1 ms)`, journal
0226); `quit` on tile 0's socket closes the window. `--dry` runs 2 tiles once for 8 s: every
core answers over its socket with its hwdec and audio output. run.py stops instead of starting a
run while load1 stays above 2.0 for 120 s (never forced).

Nothing here takes the owner's display, sound or files. Results: results/ and RESULTS.md.
