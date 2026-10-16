# 0171 - videos inside blik: libmpv on glow, mpv's keys, mouse, OSC and config

- **Date:** 2026-10-16
- **Commits:** (this) - with T-117 (journal 0170)
- **Tier:** 2 (the PASS spike was S22, journal 0167; its code was not promoted)
- **Decisions:** D-180, D-182 (D-164, D-179)
- **Done when:** `just video-test` headless (the S22 clips in a mixed list; next / previous into
  and out of a video; every key of D-180 and a right click read back over libmpv; Right at the
  end goes to the next picture; Ctrl+M marks, digits only when armed; 0 drops at 1080p60 and
  4K60 within 1.5x mpv's CPU; `video = false` hides them; `just ipc-test` passes and IPC seek /
  pause / time-pos reach a video); T-117's check passes or its fallback applies; the owner's
  package test (H-75)
- **Tag:** - (0.6.43, after H-75)

> Plain English for an owner who does not read Rust fluently.

## What + why
A folder of pictures and videos is now one list (D-181). Riffling onto a video plays it in
blik's own window, with sound, through libmpv - the core of the mpv program - so it decodes on
the GPU (VA-API), looks and keeps time like mpv, and answers mpv's keys, mouse, OSC and config.
blik only shows the frames and keeps its file actions: `<` `>` previous / next file, Delete /
Shift+Delete, u / U, Enter grid, t tree, Tab, the digits while the cull is armed, F10 / F11, ?,
q / Esc, c, Ctrl+M mark, Ctrl+O / Ctrl+Shift+O. Every other key and the mouse go to mpv as
they are, so mpv's defaults (arrows seek, space and right click pause, `.` `,` frame steps, m
mute, 9 / 0 volume, l A-B loop ...) and the input.conf in blik's mpv folder apply at once.
Right on a video's last frame goes on to the next file. The first video of a session shows a
one-line hint.

a media library organizer can now use blik as its player for every list, video-only ones too (the owner, 2026-10-16:
"With this working blik can be main player for a media library organizer"): `--mpv-config=DIR --mpv-profile=NAME`
load a media library organizer's mpv folder and its `[a media library organizer]` profile (uosc and thumbfast, the seek-bar previews), and
blik's mpv JSON socket (T-063) hands everything it does not handle itself to libmpv while a
video is on screen.

`just video-test` (51 checks, headless on bench_kit's rig with its private sound):
- the list of a.jpg, b.mkv, c.jpg holds 3; Right opens the video; it plays on VA-API with
  sound; space, right click, arrows, `.` `,`, m, 9 / 0, l read back over IPC; `1` unarmed is
  mpv's (contrast); Ctrl+M marks; the end holds the last frame and Right goes to c.jpg; Left
  goes back into the video; `<` on it goes to a.jpg, `>` to c.jpg; the wheel changes the
  volume (mpv 0.41's default, not a seek); Enter to the grid and back plays it again; armed,
  `1` moves the video, u brings it back; q quits;
- smoothness and load against mpv `--vo=gpu` on the same clips, 12 s each: 0 dropped or late
  frames on HEVC and AV1 2160p60 and H.264 1080p60; CPU 1.19x-1.41x mpv's (4-5 % of a core;
  one of five runs had AV1 at 1.58x, 4.3 against 2.7 %);
- `observe_property time-pos` sends a change per frame while the video plays (61 in a second),
  as a media library organizer's watch progress needs;
- a media library organizer's `osd-overlay` panel draws over a video as over a picture and goes on `none` (the
  first build drew blik's IPC text only on pictures: a video returned before it);
- a media library organizer's flags on a made-up mpv folder: the profile's option, the script the profile adds, the
  folder's input.conf all reach the video;
- `[plugins] video = false` lists the two pictures; `renderer = "vulkan"` says a video needs
  glow and stays up.

## Concepts explained
- **libmpv's own input system.** libmpv starts with mpv's key bindings off; blik switches them
  on and passes each key by mpv's name (`keypress Right`, `keypress Ctrl+a`) and the mouse with
  `mouse X Y`, `keydown MBTN_RIGHT` / `keyup`. mpv then does what it would do in its own window.
  `KeyChord::mpv_name` in blik-core translates egui's keys into those names (mpv's input.conf
  spelling: `SPACE`, `SHARP`, `Shift+` only where the character does not already carry it).
- **Reserved keys first.** `[keys.video]` is a key table like `[keys.grid]`; a key found there
  is blik's, any other goes to mpv. The digits are blik's only while the cull is armed, so an
  unarmed `1` reaches mpv.
- **One core, made late.** The mpv core starts on the first video, never for a picture-only
  start, and stays for the session, so volume and mute carry over; leaving a video sends
  `stop`.
- **Drawing.** Each frame libmpv renders into an OpenGL framebuffer blik owns (the size of the
  video's area in pixels); egui shows that framebuffer's texture. libmpv's update callback only
  sets a flag and asks egui for a repaint; nothing waits on the window thread.
- **Profiles from a flag.** mpv applies a profile's options with `apply-profile`, but scripts a
  profile adds are loaded only at start; blik loads the new ones with `load-script` (found in
  S22's second run, 54db199).
- **Properties in their own type.** Over IPC a property comes back as mpv's own JSON: libmpv
  hands it over as an `mpv_node` (a number, a flag, a string, or a list / map of nodes) and
  `node_json` turns it into JSON, so a title "2001" stays a string and `track-list` is a list,
  as from mpv's socket. (The first version read every property as text and guessed the type;
  the profile check caught it: libmpv writes lists and `user-data` as JSON text.)
- **A NUL from the socket.** A C string cannot hold a NUL byte; a word with one from the IPC
  socket gets libmpv's "invalid parameter" code, never a crash (`a_word_with_a_nul_is_refused`).

## Key files walked
- `crates/blik/src/video.rs` (NEW) - `Video`: the libmpv handle, its event thread, the render
  context and the framebuffer; `load`, `stop`, `key`, `mouse_move`, `button`, `frame`, `close`.
- `crates/blik/src/main.rs` - `video_frame` (start, load, draw, the hint), `video_key` (the
  reserved table, digits, Right at the end), `video_content` (the picture, the mouse).
- `crates/blik/src/ipc.rs` - `video_ipc`, `video_prop`: the passthrough.
- `crates/blik-core/src/input.rs` - `Mode::Video`, `[keys.video]`, `KeyChord::mpv_name`.
- `crates/blik-core/src/scan.rs` - `VIDEO_EXTS`, `is_listed`: videos join the list only when
  the GUI turns them on (the CLI batch commands never see them).
- `scripts/video-test.py` (NEW) - `just video-test`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** picture and sound stay in sync inside blik as in mpv (the same core; blik only
  draws). **Would break if:** the owner's H-75 sees drift; the headless test cannot measure it
  (S22's probe read 0.0). bench_kit measures it with T-123. **DESIGN bet:** D-180.
- **Assumed:** the IPC passthrough is no wider than mpv's own socket: a client may send any mpv
  command, `run` and `load-script` included, as it can to mpv. **Would break if:** blik's socket
  is reachable by another user; it is the owner's flag and path. The security audit (T-107)
  reads it. **DESIGN bet:** D-180.
- **Assumed:** a key profile like `--keys=mpv` (a media library organizer) and `[keys.video]` do not clash.
  **Would break if:** a media library organizer binds a reserved key to something else; a media library organizer's handoff lists them.
- **Assumed:** uosc and thumbfast work inside blik as in S22's window (18/18, journal 0167).
  **Would break if:** H-75 shows no previews with a media library organizer's flags.

- **Assumed:** blik's CPU while playing stays within 1.5x mpv's. **Would break if:** the AV1
  4K ratio (1.40, 1.58, 1.41 over three runs, at 4 % of a core) drifts up; the gap is the
  egui frame on top of mpv's, a fraction of a point of a core.

## How to verify
`sh spikes/libmpv_embed/make-clips.sh` once, then `just bench-build && just video-test` (51
checks) and `just ipc-test` (146). The owner's H-75 runs the package on their own videos.
