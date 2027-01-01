# RESEARCH - video players for the bench: what Celluloid, Haruna and VLC can report (T-147)

Last verified: 2026-11-05 (each player run once in bench_kit's headless rig on a CC0 clip of
public-videos-1, scratch config folders; Haruna v1.9.0 and Celluloid v0.30 read from their
repositories, shallow clones deleted after; VLC 3.0.24 from `vlc -H` and its rc help).
Changelog:
- 2026-11-05: created for T-147 (D-183: videos against mpv, celluloid, haruna and vlc).
- 2026-11-05: vlc-plugin-ffmpeg installed on desktop (the owner); T-147's done-when agreed.
- 2026-11-05: VLC refuses a seek while paused (measured), so no VLC seek rows; video-bench.py
  `--players` built (T-147, DESIGN 24): blik line PARTIAL -> HAVE.
- 2026-11-05: the headless dry run (image_viewer_organizator:B-50, journal 0224): VLC's CPU
  1-3 % on H.264, 4K HEVC 10-bit and VP9, 13-78 % on AV1 and 1080p HEVC 10-bit; Celluloid 18-24 %
  at 50-60 frames a second in its main thread, Haruna 2-4 %.

Findings only; the verdict goes to DESIGN and the T-147 done-when once the owner agrees it.
bench/video-bench.py (T-130) reads every number from mpv's JSON IPC: first frame (launch until
`time-pos` > 0), `frame-drop-count` + `vo-delayed-frame-count`, `avsync`, seeks (until
`seeking` turns false), `hwdec-current`, and the process tree's CPU.

## Celluloid 0.30 (GTK 4, libmpv)
- `--mpv-MPVOPTION=VALUE` sets any mpv option on its command line ([man celluloid]).
  `--mpv-input-ipc-server=PATH` opens mpv's JSON IPC: measured headless, the socket was up
  0.6 s after the launch and answered `time-pos`, `frame-drop-count`,
  `vo-delayed-frame-count`, `avsync`, `hwdec-current`, `container-fps`, `seeking`. So every
  number is read exactly as for mpv.
- With an empty settings store (`GSETTINGS_BACKEND=memory`) its `hwdec-current` was `no`
  (software decode, 16 drops in 2 s of 1080p60): the bench passes `--mpv-hwdec=auto-safe`,
  the value mpv and blik get. The memory backend also keeps the owner's own Celluloid
  settings out of a run.
- A GApplication: a second launch on the same D-Bus session hands its file to the running
  Celluloid. The kit's rig has its own bus; on a screen box the bench must check that no
  Celluloid of the owner's runs.

## Haruna 1.9.0 (Qt 6 / KDE, libmpv)
- No mpv option on its command line, no mpv.conf. Its custom commands of type `startup`, in
  `$XDG_CONFIG_HOME/haruna/custom-commands.conf` (KConfig groups `Command=`, `Type=startup`,
  `SetOnStartup=true`), run as mpv commands when its mpv item is made
  ([haruna src/mpv/mpvitem.cpp 122-134, `MpvItem::userCommand` -> `commandBlocking`];
  the path from [haruna src/utilities/pathutils.cpp 31]).
- `set input-ipc-server PATH` there works at run time: measured headless, the socket was up
  0.3 s after the launch, with the same properties as mpv's. `set mute yes` and `set hwdec
  auto-safe` go the same way. Its own `hwdec-current` was `vaapi` (from its playback
  setting; which default gives it: UNVERIFIED).
- Since the startup commands run when the item is made, before the file loads, launch until
  `time-pos` > 0 measures the same span as for mpv (UNVERIFIED for a cold start, where the
  socket could come up after the first frame; the bench would see `time-pos` > 0 at its first
  read and should say so).

## VLC 3.0.24 (Qt 5, its own decoders)
- No mpv IPC. `vlc -I dummy --extraintf oldrc --rc-fake-tty --rc-unix PATH` gives the old
  remote-control interface on a socket. Without `--rc-fake-tty` the module refuses ("fd 0 is
  not a TTY"); `rc` and `cli` map to the Lua console in 3.0, which listens on stdin only.
- `stats` (measured): video decoded / frames displayed / frames lost, audio decoded /
  buffers played / buffers lost, input and demux bitrates. `get_time` gives whole seconds,
  `seek N` returns at once and prints `status change: ( time: Ns )`. No A/V sync figure.
- So, for the bench: first frame = launch until `frames displayed` > 0 (polled every ~20
  ms); drops = `frames lost` over the play window; seek: the screen probe was the plan, but
  rc refuses a seek while paused (measured headless 2026-11-05: `pause`, then `seek 10`
  prints "Press pause to continue." and `get_time` stays at 2 s), and on a playing video the
  probe cannot tell a seek from the next frame, so no seek row; A/V sync: no row (VLC's
  `-vv` log prints late pictures, UNVERIFIED as a number); hardware decode: `--avcodec-hw`
  and the log, UNVERIFIED; the dry run's CPU (1-3 % on H.264, 13-78 % on AV1 and 1080p HEVC
  10-bit, B-50) fits a software decode of those, still UNVERIFIED.
- Package gap: Arch splits VLC into plugins; without `vlc-plugin-ffmpeg` it
  says "Codec `h264' ... is not supported" (HEVC the same, UNVERIFIED); AV1 (dav1d) and VP9
  (vpx) decode. The bench needs `vlc-plugin-ffmpeg` installed on every box that runs it
  (desktop: installed 2026-11-05, 3.0.24-1).
- Its audio output in the rig failed to reach PulseAudio ("Connection refused"); the rig's
  `audio` option (PipeWire) is what a run would use, UNVERIFIED with VLC.

## blik: what this changes
- blik: HAVE - video-bench.py `--players` measures blik against mpv, Celluloid, Haruna and VLC
  (T-147, DESIGN 24); Celluloid and Haruna through mpv's IPC, VLC through rc stats with no
  A/V sync and no seek rows.
