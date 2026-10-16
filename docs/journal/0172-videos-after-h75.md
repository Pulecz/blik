# 0172 - videos after H-75: the end moves on, < > everywhere, Left held at the start, grid frames

- **Date:** 2026-10-16
- **Commits:** 874a424 (rulings), (this) the code
- **Tier:** 2
- **Decisions:** D-184, D-185, D-186 (amend D-180), D-187 (amends D-179)
- **Done when:** headless `just video-test`: the hint and "1 marked" draw over a video; the end
  goes to the next file with no key, `at_end = "stay"` holds and Right moves on; `>` / `<` move
  across pictures and videos; Left held 1 s at a video's start goes back, a short press does
  not; the grid shows a real frame for every S22 clip (not the X, not black), median <= 150 ms
  a video, and the grid reads no video's bytes; the owner's H-76 on the package
- **Tag:** v0.6.44 (H-76 passed 2026-10-17)

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner ran H-75 on 0.6.43 (h75.log, 2026-10-16). Videos played smoothly with sound in sync,
mpv's keys and mouse acted like mpv, a media library organizer's uosc bar and thumbfast previews showed with its
flags, and a media library organizer's `osd-overlay` panel drew over videos. Three things did not work as wanted:
- "> in videos works not in images, it's confusing": `<` `>` were blik's file keys only on a
  video (D-180); on a picture they did nothing.
- "I didn't see any hint": the status line - the first video's hint, "1 marked", every alert
  - is drawn at the end of blik's picture drawing, and a video returns before it. The same
  slip as a media library organizer's panels before 67fdcfc.
- "in grid the previews for the video are X". Reading the grid's code showed worse: each video
  cell read the whole video file into memory before failing.

The owner's rulings: a video's end goes on to the next file by itself (D-184; `[video] at_end
= "stay"` keeps 0.6.43's way); `<` `>` are previous / next on pictures too, and Left held for a
second at a video's start goes back, the mirror of Right running into the end (D-185); the
grid shows the keyframe near 10 % of each video, made by libmpv in software (D-186). A quick
keyframe slideshow in thumbnails becomes spike S23 later (T-125).

What changed:
- **The status line over a video.** Its drawing moved into its own function, called by the
  picture path and the video path alike, so the first video's hint ("video: mpv's keys -
  arrows seek, space pause, m mute, 9 / 0 volume, < > next file, ctrl+m mark"), "1 marked"
  and alerts show over a playing video.
- **The end.** blik asks libmpv to tell it when `eof-reached` changes, so the window wakes at
  the end even with nothing else moving; once per video it then runs Next. `[video] at_end =
  "stay"` in config.toml keeps the last frame, and Right moves on, as 0.6.43 did.
- **`<` `>` on pictures.** Two lines in the viewer's key table (`"<" = "prev"`, `">" =
  "next"`), so holding `>` riffles a folder of pictures and videos without a stop.
- **Left held at the start.** On a video, a Left with no modifier while the video is under
  0.5 s starts a clock; the key's repeats keep it going and a whole second goes to the file
  before. A release or any other key resets it. The first Lefts stay mpv's seek back, so a
  Left held in the middle seeks back to the start, then a second later goes back a file.
- **Grid frames.** The grid's thumbnail pool asks the front-end for a video's frame instead of
  reading the file. blik answers with a small libmpv core per grid worker: software render, no
  sound, no config, paused at 10 % (`start=10%`, `hr-seek=no`: the keyframe there, nothing
  decoded up to an exact time), rendered at the 256-pixel thumbnail size. The frame goes into
  the disk thumbnail cache like a picture's; the cell gets a small play mark.

`just video-test` adds the new checks (the hint and "1 marked" by pixels over a video, the end
with `next` and with `stay`, `>` and `<` held across a, b.mkv, c, Left held 0.3 s and 1.6 s at
the start, the grid on the eight S22 clips): see "How to verify" for the count.

## Concepts explained
- **libmpv's 200 ms wait.** The first grid version took about 230 ms a video, against 80 ms for
  the mpv program on the same file. mpv's own log said why: `mpv_render_context_render() not
  being called or stuck`. When libmpv's video output hands a frame to the program, the core
  thread waits (200 ms at most) until the program renders it. blik's thumbnail thread asked
  the core for the video's size (`dwidth`) right then - a call answered BY the core thread - so
  each waited on the other until the 200 ms ran out. render.h's "Threading" section warns of
  exactly this. The fix never asks while a frame is out: the size comes as an event (libmpv
  sends a change of an observed property), the frame is rendered the moment it is there, and
  then drawn again at the right size (re-rendering the frame the renderer holds costs no core
  call). 17-94 ms a video alone; median 119 ms with six workers sharing the CPU.
- **A redraw is not a frame.** libmpv may hand the renderer a "redraw" (the same picture again,
  or a blank one when the size changes). `mpv_render_context_get_info` says which; the grid
  takes only a real new frame, and drops anything left over from the file before when the next
  one starts.
- **Hooks keep blik-core free of libmpv.** blik-core's thumbnail pool takes an optional
  function "make this video's frame" (`Thumbnailer::set_video`); the blik program sets it when
  it plays videos. Without one, a video cell fails at once with no read (unit test
  `a_video_gets_its_frame_from_the_hook_and_is_never_read`).

## Key files walked
- `crates/blik-core/src/thumbs.rs` - `VideoFrameFn`, `Thumbnailer::set_video`, the video branch
  of `decode_thumb`.
- `crates/blik-core/src/config.rs` - `VideoEnd`, `[video] at_end`.
- `crates/blik-core/src/input.rs` - `<` `>` in the viewer's defaults.
- `crates/blik/src/video.rs` - `ThumbCore`, `grid_frame`; `at_end` / `take_end` on `Video`.
- `crates/blik/src/main.rs` - `draw_status_line`; the end and Left held in `video_frame` /
  `video_key`; `set_video` at start.
- `crates/blik/src/grid.rs` - the play mark.
- `scripts/video-test.py` - the new parts (`end`, `riffle`, `grid`); `PARTS=grid,end` runs
  only those.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the frame at 10 % says what a video is. **Would break if:** many of the owner's
  videos open on black (fades) at 10 %; T-125's slideshow spike would cover it. **DESIGN bet:**
  D-186.
- **Assumed:** six software decoders at once stay light enough while the grid fills. **Would
  break if:** a folder of 4K AV1 videos makes the grid stutter; the workers are `[perf]
  thumb_workers`. **DESIGN bet:** D-186.
- **Assumed:** Left's key repeat reaches blik as a held key (the compositor's repeat). **Would
  break if:** the owner's H-76 finds a held Left at the start never goes back.
- **Assumed:** blik's CPU while playing stays within D-187's bar (1.5x mpv's, or at most 2
  points of a core over it). One 12 s run of each swung the ratio 1.2x-1.6x on mpv's own 3-4 %
  of a core, so the check now takes the medians of three alternating pairs. Even so AV1 4K
  read 1.56-1.62x (blik 4.4-4.6 %, mpv 2.8 %), and the installed 0.6.43 read the same in an
  alternating A/B (1.39-1.54x; blik's own CPU equal in both builds): blik's fixed cost per
  frame, about 1.6 points, over a small baseline. The owner ruled the bar (D-187, 2026-10-17)
  and the cut goes to T-126, judged on bench_kit's numbers. **Would break if:** blik's frame
  grows past 2 points over mpv on a low-baseline clip.

## How to verify
`just video-test` (the S22 clips from `sh spikes/libmpv_embed/make-clips.sh`, the public-camera
set), `just test` (the hook's unit test, `[video] at_end`, the `<` `>` keymap test). The owner's
H-76 runs the package on their own folder.

## The owner's H-76 (2026-10-17)
The installed 0.6.44 on the owner's folder: `>` / `<` held riffled pictures and videos alike,
the hint and "1 marked" showed over a playing video, a video's end went on by itself (1), Left
held at a start went back (4), the grid made 168 video frames with none failed, median 84 ms
a frame; all five answers yes. The owner's note: "one line hint needs improvement, perhaps
appear more often or with ? up to a discussion" - a decision, T-128.
