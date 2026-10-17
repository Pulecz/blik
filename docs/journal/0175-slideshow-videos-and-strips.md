# 0175 - A slideshow plays the video it reaches, walks a strip; uosc; shake risk

- **Date:** 2026-10-17
- **Commits:** (this) and the ones after it, listed at the end
- **Tier:** 2
- **Tag:** v0.6.46
- **Decisions:** D-191 (new: the slideshow walks a strip), D-192 (new: libmpv holds blik's
  neighbours)
- **Done when:** a media library organizer's three items each have a regression check that fails on 0.6.45 and
  passes on the build (a media library organizer's handoff 2026-10-17); T-129 and T-100 per their rows.

> Plain English. a media library organizer opens blik with a slideshow interval and a mixed list of pictures and
> videos. The owner found three slideshow problems in a media library organizer's H-56 with 0.6.45. This entry
> fixes them and adds two small tasks.

## What + why
### 1 + 2: a video the slideshow reaches draws at once and plays
- **What the owner saw:** the blue "starting the video" stayed until a mouse move or a key,
  and the video then sat paused.
- **Item 1, cause (reproduced):** blik draws a frame in two halves.
  - First half: `video_frame` loads the video on screen, if any.
  - Second half: the slideshow's tick moves the cursor.
  When the tick moves onto a video, this frame's first half has already run, so the video
  loads in the next frame. The tick asked for that next frame only after a whole interval.
  - Before 0.6.45 the progress bar's 33 ms repaints covered the gap. 0.6.45 hid the bar on
    videos (be9c69e), so this regression is ours (likely; 0.6.44 was not re-run).
  - The new check measured the load 3.95 s after the picture on 0.6.45, with the interval at
    2 s. a media library organizer uses 5 s, so the window sat for 5 s or until the owner moved the mouse.
  - Fix: while "starting the video" shows, blik asks for the next frame at once.
- **Item 2, cause:** not reproduced here. These cases all play on 0.6.45:
  - a single video;
  - a video after one that played to its end (mpv's keep-open pauses at the end; that pause
    does not carry over).
  The owner's mpv profile adds only uosc and thumbfast. The remaining lead is UNVERIFIED:
  the key or click that woke the stuck window went to mpv, and space toggles mpv's pause.
- **Item 2, fix (whatever the cause):** a slideshow has one pause, as mpv has.
  - Each video the slideshow reaches gets libmpv's `pause` set from the slideshow's state:
    it plays unless the slideshow is paused.
  - A pause made on the video (space, a click, IPC `pause`) becomes the slideshow's pause.
  - Not at a video's end: keep-open's own pause there would otherwise stop the slideshow.

### 3: a slideshow walks a strip (D-191)
- **The owner's ask:** a tall strip opened at its top and stayed there until the next
  picture. The owner tried a step in a media library organizer's lightbox: "90% is too much lower it to 75%".
- **Each interval** now scrolls the strip three quarters of the window down, from where it
  stands, so a manual scroll in between is kept.
  - PgDn keeps its own 90 % step (D-177).
  - Once the strip sits at its bottom, the next interval moves on, so the bottom gets a
    whole interval like every screen above it.
- **A picture still decoding holds the slideshow.** blik learns a strip's height only from
  the decode. When the strip opens, its top screen gets a whole interval.
- **No flash of the old strip.** In a media library organizer the flash came from resetting the view before the
  next picture was decoded. blik draws a texture only for the current picture's decoded
  entry, uploaded in the same frame as the move. The old strip is never drawn under the
  reset view, so nothing was added for it; the check below holds it.
- **The hover pause and the collage stay as they were.** `slideshow_hover_pause` holds the
  walk the way it holds the timer. The collage has no strip view, so it moves on as before.

### T-129: uosc's buttons inside blik (D-192)
- **What they did:** prev / next were not dead, they were worse.
  - With one file in libmpv's playlist, uosc decides there is no playlist. Its prev / next
    then load the file's neighbour in its folder straight into the core.
  - video-test's new `uosc` part on 0.6.45: after `next`, blik still showed the clip at
    playlist-pos 1, while the core had loaded `c-photo.jpg`.
  - Each button runs `script-binding uosc/<name>`. The check sends exactly that over the
    socket, which is the click minus the pointer.
- **The fix:** libmpv's playlist now holds blik's previous and next items around the video.
  - uosc sees a playlist and moves inside it. When the core's position changes, blik runs
    Next or Prev, and its next load replaces the playlist.
  - The neighbours join only once the file plays. Inserted earlier, the core sometimes
    played index 0, a race seen in one run out of three.
  - `keep-open` went from `yes` to `always`. With `yes`, mpv runs on into the next playlist
    entry at a video's end. With `always` the end still holds, so D-184 decides.
- **The other buttons,** read from uosc's source (not run):
  - `items` opens uosc's playlist menu with those three entries; a pick of prev or next
    moves blik's list.
  - `shuffle` is uosc's own state: its next picks prev or next at random.
  - `loop-playlist` is libmpv's property. At blik's last item, next wraps to the previous
    item.
  - The bar shows on videos only. On a picture there are no uosc buttons, only blik's keys.
- **Checks:** 5 runs of the uosc part, each 4/4. The full `just video-test` passes, 76/76.

### T-100: shake risk, the second built-in plugin
- **What it does:** a metadata plugin (D-163 K), built and embedded like the histogram
  (`plugins/shake/`, build.rs `PLUGINS`, plugin.rs `BUILT_IN`).
  - blik reads three EXIF fields: the shutter, the 35 mm focal length and the lens's own
    focal length.
  - The plugin answers with one line, "shake risk: 1/30 s at 50 mm", when the shutter was
    slower than 1 / focal length (the hand-held rule). Otherwise it answers with nothing.
  - Without the 35 mm field it uses the lens's own focal length and says "(no 35 mm focal
    length)", since a phone's 4.2 mm would hide every risk.
- **Where it shows:** a line in the `i` overlay. `[plugins] shake = false` turns it off.
- **The edge** is compared exactly (shutter x focal > 1), not in floats: 1/50 s at 50 mm
  passes, and 1/40 s flags.
- **Tests:**
  - unit tests through the real wasm module: the edge, 10/300 written for 1/30, a 2.5 s
    exposure, missing fields;
  - `stats` reads the fields from a synthetic EXIF;
  - plugin-test D / E (a JPEG made at 1/8 s at 50 mm; then with `shake = false`): 18/18.

## Concepts explained
- **A repaint that nobody asks for never comes.** egui draws only when asked: input, a timer
  (`request_repaint_after`), or a callback (`request_repaint`). Any "show this, then do that"
  across two frames has to ask for the second frame itself.
- **libmpv keeps `pause` across `loadfile`.** A paused core loads the next file paused. mpv
  the program does the same, so blik has to set the property itself on each load.

## Key files walked
- `crates/blik/src/main.rs`:
  - `video_frame` - the load sets `pause` in a slideshow; a pause on the video becomes the
    slideshow's;
  - `video_content` - the "starting the video" plate asks for the next frame.
- `crates/blik/src/video.rs` - `load` says whether it loaded a new file.
- `scripts/video-test.py` - `slideshow_video_part` (`PARTS=slideshow_video`). It sends no
  input and opens no socket until its checks, because every IPC request wakes the window.
  The older `slideshow` part polled, which is why it passed on 0.6.45 with the bug in.
  - On 0.6.45: 2 FAILs (the load at 3.95 s; the paused slideshow's video played).
  - On the build: 5/5 PASS (the load at 1.97 s).

- `crates/blik-core/src/view.rs` - `strip_slide_step` (0.75 of the window) and its unit test
  (12 steps down a 10 000 px strip in a 1 000 px window; an uneven height ends on the bottom).
- `crates/blik/src/main.rs` - `strip_slide`, `current_decoding`, and the tick that calls
  them.
- `scripts/strip-test.py` - `run_slideshow`: public-strips under `--image-display-duration=1`,
  with no input.
  - On the build: 34/34 PASS. Steps are 0.75 of the window, about 1 s apart, and the last
    stops at the bottom. The next picture comes about 1 s later, with no line of the old
    strip in between.
  - On 0.6.45: FAIL, 0 steps.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a pause on the video means "pause the slideshow" while a slideshow runs.
  **Would break if:** the owner wants to pause one video and have the slideshow go on after
  it; then the sync goes. **DESIGN bet:** none (a media library organizer's item 2, the owner's words).
- **Assumed:** the owner's paused video came from the window's state, not from a media library organizer.
  **Would break if:** the owner sees a paused video again on 0.6.46; then the cause lives in
  a media library organizer's IPC or the mpv profile, and the next check runs with `--mpv-profile=a media library organizer`.

- **Assumed:** 75 % per interval suits strips of every height. **Would break if:** the
  owner wants the share as a setting (a media library organizer T-382 may); then a `[slideshow]` key with 0.75 as
  its default. **DESIGN bet:** D-191.

- **Assumed:** uosc's playlist menu with three entries is acceptable inside blik. **Would
  break if:** the owner wants blik's whole list there; then libmpv gets the whole list, and
  pictures in it need care. **DESIGN bet:** D-192.

## Release 0.6.46
- `just test-package` 874 passed.
- `installed-test` on the release build: chrome 32/32, dialog 29/29. The video suite read
  75/76 on the first run: av1-2160p60's CPU read blik 4.7 % against mpv's 2.4 % of a core,
  1.93x and +2.2 points over the 2-point margin. A rerun with the same binary read 3.6 %
  against 2.3 % and passed. The load part plays one file, so D-192's neighbours are not in
  it; the second full run passed 32/32, 29/29, 76/76 and is the record.
- The owner's H-79 (h79.sh) is the GUI part; the tag waits on it, then a media library organizer's report-back.

## GUI KB feedback
Written to the KB directly (gui_lessons_learned dd0efd2): "What a frame shows while it waits
asks for the frame it waits for" in lessons/frame-pacing.md, with its index row.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- just bench-build
PARTS=slideshow_video python -I scripts/video-test.py
BLIK=/usr/bin/blik PARTS=slideshow_video python -I scripts/video-test.py   # 0.6.45: 2 FAIL
just bench-build-knobs && just strip-test   # 34/34; 0.6.45 fails the walk
PARTS=uosc python -I scripts/video-test.py   # 4/4; 0.6.45: next desyncs
just plugin-test   # 18/18 (D, E: the shake line)
```

## The owner's H-79 (2026-10-17)
On the installed 0.6.46 (h79.log): version ok; in a 3 s slideshow the video started by itself
and played ("video starts: y"); the strip walked a three-quarter screen every 3 s and held
its bottom ("strip walk: y"), then the next photo came with no flash ("no flash: y"); uosc's
next and previous inside blik with the owner's own mpv folder ("uosc buttons: y"); `i` showed
"shake risk: 1/8 s at 50 mm" ("shake line: y"). 0.6.46 is tagged; a media library organizer has the report-back.
