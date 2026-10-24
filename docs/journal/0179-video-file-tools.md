# 0179 - video file tools: cut, WebP / GIF, rotate, remux, no audio, contact sheet

- **Date:** 2026-10-24
- **Commits:** 0a4158b (the tools), 3915d55 (release 0.6.48)
- **Tag:** v0.6.48 (3915d55, after the owner's H-82)
- **Tier:** 2
- **GUI KB lessons:** committed in gui_lessons_learned 760674e (`lessons/images-and-video.md`:
  test media carries camera metadata; a stream-copy cut is checked by its frame count)
- **Decisions:** D-197 (the keys, the names, the fast cut's keyframe), D-198 (the grid's
  core turns frames itself: the crash fix), D-182 (ffmpeg as an argv vector, beside the file,
  never over one), D-145 (u trashes what a tool made)
- **Done when:** unit tests (each tool's argv, the names, a taken name refused, A-B unset
  refused; `blik sheet` on pictures unchanged); `just video-test` part `tools` on the S22
  clips with A at 2 s and B at 5 s: `c` 3 s or a little more by ffprobe, `C` within 0.1 s of
  3.0 s, `w` / `g` 45 frames (+-1) and a long side at most 640, `r` the rotation turned by 90,
  `m` the other container with the same video and audio streams, `a` no audio stream, `s` 16
  cells each close to ffmpeg's frame at the same time, a second `c` refused, `u` trashes the
  last file, `c` without A-B refused, Esc closes; a CLI test of `blik sheet VIDEO`; just
  test, test-minimal, clippy x2, fmt, the full video-test; the owner's H-82.

> Plain English for an owner who does not read Rust fluently.

## What + why
T-118, T-120, T-121 and T-122 in one release (the owner's pick, 2026-10-24). On a video,
alt+x opens a chooser instead of the picture's convert chooser:
- `c` cuts mpv's A-B range without re-encoding, `C` re-encodes it exactly (H.264 + AAC, MP4);
- `w` / `g` save the range as an animated WebP / GIF (15 fps, long side at most 640 px);
- `r` / `R` turn the rotation flag 90 degrees right / left (no re-encode);
- `m` turns an MKV into an MP4 and back, `a` makes a copy without sound;
- `s` draws a contact sheet of 16 frames labelled with their times.

Each writes a new file beside the video (`clip-clip-2.0-5.0.mkv`, `clip-rot90.mkv`,
`clip.mp4`, `clip-noaudio.mkv`, `clip-sheet.jpg`); a taken name refuses before ffmpeg starts,
and `u` trashes the file just made, as for Save a copy. The A-B tools refuse with "set A and B
with l first" until mpv's `l` has set both points. `blik sheet VIDEO -o DIR [--every
SECONDS]` draws the same sheet from the command line.

**What the test found (the fast cut).** The plan's cut was LosslessCut's `ffmpeg -ss A -i
FILE -t B-A -c copy`. On the H.264 and HEVC clips it came out 5.1 s long for A = 2 s, B = 5 s,
although the clips have a keyframe at exactly 2 s. Measured: `-ss 2.12` started the copy at
0 s, `-ss 2.14` at 2 s; the AV1 clip (no B-frames) started at 2 s. ffmpeg moves an input seek
3/23 s (0.13 s) earlier whenever a video stream has B-frames, so an A up to 0.13 s after a
keyframe falls before it, and the copy starts a whole keyframe interval early (2 s here,
often 5-10 s in phone or OBS recordings). The session's first guess (Matroska's index holding
one entry per cluster) died when a one-cluster fixture cut fine at A = 2.5.

The fix (D-197, `videotools::fast_cut_start`):
- ffprobe (ffmpeg's package) lists the packets of the two minutes before A; the last
  keyframe at or before A is where the copy starts.
- ffmpeg seeks to just before that keyframe's decode time; a second `-ss 0` after the input
  drops whatever the seek read before it, so the first packet is the keyframe.
- `-t` is B minus the keyframe's display time: `-t` counts decode times, which run the
  reorder delay behind (x265's is about 0.1 s; with `B - seek` the HEVC copy ran 6 frames
  long).

Now all three clips cut to exactly 180 frames (3 s at 60 fps), and an MP4 source the same.

**What the sheet found (a shipped crash, D-198).** A contact sheet of the copy `r` had just
turned killed blik: `mp_image_crop: Assertion 'x1 <= img->w && y1 <= img->h' failed`, inside
libmpv's software renderer. That renderer is also the grid's (D-186, since 0.6.43), and a new
video-test part `rotated` confirmed it: the installed 0.6.47 aborted (exit -6) on opening the
grid of a folder holding clips flagged 90 / 180 / 270 degrees. Phones write exactly that flag
for every portrait video, so any such folder in the grid took blik down. The GPU player blik
plays videos with handles the flag; only the software path asserts. The fix: the grid's core
runs with `video-rotate=no` (frames come unturned, nothing asserts), observes the file's flag
(`current-tracks/video/demux-rotation`) and turns the pixels with the EXIF orientation code
pictures already use (90 / 180 / 270 = orientations 6 / 3 / 8). The turned frame matches mpv's
own (checked by eye on the synthetic clip). `r` reads the same flag, so a clip already flagged
90 becomes `-rot180`, not the sum of the file's flag and an mpv.conf `video-rotate`.
POSTMORTEM 2026-10-24.

## Concepts explained
- **Keyframe / stream copy:** a compressed video stores a full picture only now and then (a
  keyframe); the frames between store changes. A copy without re-encoding must start on a
  keyframe, so a "fast cut" starts at the keyframe at or before A and may begin a little early.
- **B-frames, decode time and display time:** a B-frame refers to a later picture, so the
  file stores frames out of order: each packet has a decode time (dts) and a display time
  (pts), and the dts runs a few frames behind. ffmpeg's seek heuristic and `-t` work on the
  decode side, which is why the cut needs both numbers.
- **ffmpeg `-n`:** "never overwrite". In ffmpeg n9 a refused name prints "File 'x' already
  exists. Exiting." and exits with status 0, as if it had worked. `videotools::run` reads that
  line and reports the refusal; otherwise `u` would have trashed a file blik never made.
- **Contact sheet frames:** they come from libmpv's software render (the grid's core), not
  ffmpeg's scaler, which takes an untagged HD stream as BT.601 (S17). The boxes are only as
  tall as the frames (a 16:9 sheet has no band above the labels), and the labels carry tenths
  when frames are under a second apart (an 8 s clip read "0:00 0:00 0:01 ...").

## Key files walked
- `crates/blik-core/src/videotools.rs` (NEW) - `Tool`, `chooser_pick`, `Range` (A-B from
  libmpv, refused unset), `output` (the names, a taken one refused), `argv` (one ffmpeg
  argument list per tool), `fast_cut_start` + `CutStart` (the keyframe probe), `run` (ffmpeg,
  its refusal line, a failed run's half file removed), `sheet_times`, `time_labels`.
- `crates/blik-core/src/sheet.rs` - `render_labelled`: frames already in memory, each under
  its own label, boxes as tall as the tallest frame.
- `crates/blik-core/src/config.rs` - `SheetConfig::resolve`: the sheet's colours for the CLI
  flags and for the GUI's alt+x `s`.
- `crates/blik/src/video.rs` - `ThumbCore::frame(path, Some(t))` loads a file at a time
  (libmpv's per-file `start=`, exact seek) and turns the frame by the file's flag;
  `sheet_cells` / `write_sheet`.
- `crates/blik/src/main.rs` - `open_video_tools`, `video_chooser_key`, `start_video_tool`
  (A-B and the rotation read from libmpv, the name checked, the work on a thread),
  `poll_video_tool` (an `Action::Saved` history entry), `show_video_chooser`.
- `crates/blik/src/cli.rs` - `run_sheet` splits video inputs off to `video_sheets`.
- `scripts/video-test.py` - parts `tools` and `rotated`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** ffmpeg keeps the 3/23 s seek heuristic and drops packets before an output
  `-ss` by decode time. **Would break if:** a later ffmpeg changes either; then the cut starts
  late (a keyframe after A) or early. video-test's frame count (180, +3) catches both on this
  box after an ffmpeg update. **DESIGN bet:** D-197.
- **Assumed:** ffmpeg's refusal line stays "already exists. Exiting". **Would break if:** the
  wording changes; then a refused run reads as success. blik's own taken-name check runs first,
  so only a file made in the second between the check and ffmpeg's start is exposed; the unit
  test `every_tool_runs_when_ffmpeg_is_installed` asserts the refusal on the installed ffmpeg.
- **Assumed:** libmpv's `current-tracks/video/demux-rotation` is the file's own flag, in
  degrees clockwise (mpv 0.41: 90 for ffmpeg's `-display_rotation 270`). **Would break if:** a
  later mpv renames the field; then `r` writes from 0 and the grid shows portrait clips on
  their side (no crash: `video-rotate=no` stays). Part `rotated` catches both. **DESIGN
  bet:** D-198.
- **Assumed:** `video-rotate=no` keeps libmpv's software renderer away from its rotation
  path. **Would break if:** a later mpv ignores it there; part `rotated` aborts again.
- **Risk:** `m` drops subtitles and attachments (said on the status line), and `a` keeps
  every other stream; an MKV with chapters keeps them in `a` and loses them in `m`.
- **Risk:** the sheet seeks 16 times through a software decoder; a 4K HEVC file of an hour
  takes seconds per frame on a slow CPU. The status line says "sheet -> name ..." meanwhile.

## How to verify
- `PARTS=tools just video-test` -> 46/46 PASS: per clip (H.264, HEVC, AV1) the refusal
  without A-B, Esc, A-B over IPC, `c` 180 frames from the keyframe at A, `C` 3.0 s, `w` / `g`
  45 frames at 640x360, `r` -90 / `R` 90, `m` the same codecs in an MP4, `a` video only, `s`
  every cell nearest ffmpeg's frame at its time (worst mean difference 5.2 of 255), a second
  `c` refused, `u` trashes the sheet; then `blik sheet VIDEO -o DIR` (1104x760, 16 frames),
  again refused (exit 1), `--every 5` on a 30 s clip 6 frames.
- `PARTS=rotated just video-test` -> 4/4 PASS: the grid stays up on clips flagged 90 / 180 /
  270 with upright frames for 90 / 270, `r` on the 90 clip writes `-rot180`, `blik sheet` on
  the three gives taller pages for 90 / 270. With `BLIK=/usr/bin/blik` (0.6.47) the grid
  check FAILs with exit -6 and the assertion line.
- `cargo test -p blik-core -- videotools sheet` (the fast-cut fixture shows ffmpeg's own
  seek starting at 0 and the probed one at 2 s).
- The owner's H-82 on 0.6.48: a clip of their own, the cut plays, the sheet looks right, mpv
  shows the turned copy turned.

## The owner's H-82 (2026-10-24, the 0.6.48 package)
Passed: "H-82 correct". On a clip of the owner's own (MKV) the cut played from about A to B
with picture and sound in step, and the sheet showed 16 frames in time order with their times
and right colours. Two of the script's checks were wrong, not blik:
- "files made beside the copy" FAILed with 7 against an exact 3: the owner tried every tool,
  which the steps did not forbid. A count the owner may repeat is checked with `>=` (CLAUDE.md,
  owner tests); h82.sh compared with `=`. POSTMORTEM 2026-10-24.
- "turned 90 clockwise?" got "This was 90 degree anticlockwise, plays well": `mpv clip-rot*`
  matched both turned copies, and `clip-rot270` (the `R` copy) sorts before `clip-rot90`, so
  mpv played the left turn first. The owner's own reading confirms both directions: `r` turns
  clockwise, `R` anticlockwise.

The owner's notes, each a new row:
- GIF and WebP take a long time and want a progress bar of some kind (T-133).
- `R` writing `-rot270` for a left turn is confusing; the chooser's "r / R rotate right / left"
  reads as if `R` turns right (T-134: `-rot-right` / `-rot-left`, each key beside its word).
- 8 minutes for the video test is rough (T-135; the owner ruled: cut the suite, keep the
  package's features in every build).

## Standard feedback
- Helped: rule 31 (searches first): LosslessCut's argv was read from its repository before
  code, and the test against it found where that argv is not enough.
