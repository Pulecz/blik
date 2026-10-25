# 0180 - video tools after H-82: progress, faster WebP, turn names, a shorter video test

- **Date:** 2026-10-24
- **Commits:** 7c5e44a (the shorter video test, tier 1), this commit (progress, WebP level, names)
- **Tag:** v0.6.49 (2c76184, after the owner's H-83)
- **Tier:** 2
- **Decisions:** D-200 (progress on the status plate; WebP at compression level 4), D-197
  amended (turned copies named by the turn pressed; each key beside its own word), D-199 (the
  video test without `load`, the package's features kept)
- **Done when:** (agreed 2026-10-24, the plan's approval) video-test: `w` over 18 s of the
  1080p60 H.264 clip prints at least 3 rising progress lines, the last >= 90 %, before the file
  is made; `s` says each of its 16 frames, the last at 100 %; `r` writes `<stem>-rot-right`
  (ffprobe -90), `R` `<stem>-rot-left` (90); the chooser reads `r rotate right   R rotate
  left`; unit tests for ffmpeg's progress lines and the names; WebP's level by the measured
  rule (level 4 if at least 1.5x faster with a file at most 15 % larger); video-test prints
  each part's seconds, a full run without `load` timed; just test, test-minimal, clippy x2,
  fmt; the owner's H-83 sees the bar fill.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner's notes from H-82 (journal 0179), each a row:
- **T-133, progress.** "gif and webp take a long time, they could use a progress bar of some
  kind". While a video tool runs, the status line now reads `webp -> clip-clip-2.0-20.0.webp
  62 % ...`, and a thin bar in the accent colour runs along the bottom of the status plate,
  filled to the share done. The share comes from ffmpeg itself; the contact sheet counts its 16
  frames.
- **Why WebP was slow.** The progress bar would only have shown a slow job more politely. A
  measurement found the cause: blik asked libwebp for `compression_level` 6, its slowest
  setting. Level 4 is ffmpeg's default and is now blik's.
- **T-134, turn names.** `R` wrote `clip-rot270.mkv` for a left turn, the absolute angle of the
  new flag, and the chooser's "r / R rotate right / left" read as if `R` turned right. Now `r`
  writes `clip-rot-right.mkv`, `R` `clip-rot-left.mkv` (the turn pressed, relative to how
  blik showed the clip), and the chooser reads `r rotate right   R rotate left`. The config
  comment lost the same slashed pairs (`c / C ... fast / exact`).
- **T-135, a shorter video test** (7c5e44a). The owner ruled: cut the suite, keep the package's
  features in every build (a build without `video` would have saved little, since the feature
  adds no crate, and would have tested wgpu while the package ships glow). The `load` part runs
  only by name now; it was about 5 of the 8 minutes.

**What the test found (the first progress check FAILed).** The plan read the share from
ffmpeg's `-progress` output time. On `w` over 18 s the check saw one line, at 100 %: libwebp's
animation encoder holds every frame and writes the whole file as one packet at the end, so the
output time reads `N/A` until then. The GIF has the same gap for another reason: `palettegen`
must see every frame before it gives out its palette, so nothing reaches the GIF encoder
until the range has been read (on the 4K clip, 5.2 s of 6.1 s). The fix uses ffmpeg's
per-frame encoder statistics (`-stats_enc_pre`, a line per frame as it enters an encoder):
- WebP: frames into the WebP encoder are the share;
- GIF: the filter graph splits three ways, the third branch into a `null` output (no file) whose
  frames are counted as they are read; frames read are the first half of the bar, frames into
  the GIF encoder the second;
- the cuts, the turns, the remux and the copy without sound keep the output time.
WebP and GIF report every frame (271 and 542 messages on the 18 s check), so blik passes on a new
whole percent at most every 150 ms (16 and 10 steps on the same check).

## Measurements
- **WebP level** (18 s of the S22 clips, A = 2 s, B = 20 s, blik's filters, quality 80, this
  box): H.264 1080p60: level 6 55.5 s and 2,451,246 bytes, level 4 2.4 s and 2,526,640 bytes
  (23x faster, +3.1 %); HEVC 2160p60: level 6 56.0 s, level 4 3.3 s (17x, +1.4 %). Decoding
  and filtering alone took 0.4 s and 3.3 s, so level 4's encode is nearly free and level 6's was
  the whole wait. GIF: 2.8 s and 6.1 s. The rule (level 4 if 1.5x faster with at most 15 %
  more bytes) passed by far.
- **video-test seconds per part** (the full run without `load`, 3 min 5 s, 121/121): keys 53,
  tools 79, slideshow_video 16, riffle 13, end 6, slideshow 6, rotated 4, the rest under 3.

## Concepts explained
- **ffmpeg's `-progress pipe:1`:** ffmpeg writes `key=value` lines to its standard output about
  twice a second, ending each block with `progress=continue` (or `end`). `out_time_us` is how
  much of the output it has written, in microseconds; divided by the whole the tool writes (the
  A-B range; the video's length for a remux) it is the share done. `-nostats` stops the older
  one-line status on stderr, so stderr holds only errors.
- **`-stats_enc_pre` (ffmpeg 6.1 and later):** a line per frame as the frame enters an encoder,
  in a format blik sets (`frame_t={t}`: the frame's time in seconds). It goes to the same
  stdout; each line is written whole, and the 18 s checks saw no mixed line. The GIF's extra
  `null` output uses the `wrapped_avframe` encoder, which does no work: it exists so the frames
  read have an encoder to be counted at.
- **Two pipes, two readers:** blik reads ffmpeg's stdout line by line while ffmpeg runs. Its
  stderr goes to a second thread: if nobody read it, a damaged file's error stream could fill
  the pipe (64 KB), ffmpeg would wait to write, and blik would wait for progress that never
  comes.
- **The bar only under its line:** the run keeps the exact line it wrote; the bar draws only
  while the status line still shows that line, so a "1 marked" or a refusal in between gets a
  plain plate.

## Key files walked
- `crates/blik-core/src/videotools.rs` - `argv` (the progress flags, the GIF's third branch,
  WebP level 4), `run` (stdout lines handed on, stderr drained on a thread),
  `output` (the `-rot-right` / `-rot-left` names), `CHOOSER_HINT`, `Progress` (which line
  counts for which tool), `expected_secs`.
- `crates/blik/src/video.rs` - `sheet_cells` / `write_sheet` take a per-frame callback.
- `crates/blik/src/main.rs` - `VideoToolMsg` (progress, done), `start_video_tool` (the share
  sent from the worker, a new whole percent at most every 150 ms), `poll_video_tool` (the
  status line's percent), `draw_status_line` and
  `status_progress` (the bar).
- `scripts/video-test.py` - seconds per part, `load` by name, the progress and name checks.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** ffmpeg keeps `out_time_us=` in `-progress` output, in microseconds, and
  `-stats_enc_pre` / `-stats_enc_pre_fmt` with `{t}`. **Would break if:** either changes; then no
  percent shows (the tool still works) and video-test's progress checks FAIL. **DESIGN bet:**
  D-200.
- **Assumed:** the GIF's two halves (reading, encoding) are worth half the bar each. **Would
  break if:** one phase dominates (4K: reading and the palette 5.2 s of 6.1 s); the bar then
  moves unevenly but never backwards.
- **Assumed:** the share is output time over the expected whole; the fast cut's output starts at
  its keyframe. **Would break if:** the A-B points move during the run (they are read once) or
  ffmpeg pads the output; then the percent ends short of 100 or stops at it early, harmlessly.
- **Assumed:** level 4's 1-3 % larger WebP is worth 17-23x less time on every box. **Would break
  if:** someone wants the smallest WebP; a config key is a later change, none asked for.
- **Risk:** the `load` part no longer runs by default; a change outside video.rs that slows
  playback shows up only in bench_kit's fleet runs (T-123, T-127) or a `PARTS=load` run.
  **DESIGN bet:** D-199.

## How to verify
- `PARTS=tools,rotated just video-test` -> 55/55 PASS: `w` over 18 s 16 rising steps (0 .. 99
  %), `g` 10 (0 .. 92 %), each before the file is made; `s` 16 steps to 100 %; `r` and `R` write
  `clip-rot-right.mkv` (ffprobe -90) and `clip-rot-left.mkv` (90), on H.264, HEVC and AV1;
  `r` on a clip flagged 90 writes `-rot-right` turned to 180.
  The bar itself: accent-blue pixels in the bottom-left strip while `w` runs (132), none after
  its line says made (0); the video is paused, so the frame under the plate is the same.
- `cargo test -p blik-core videotools` (the progress lines, the names, the argv with level 4,
  the ffmpeg run's progress rising to 3 s).
- The owner's H-83 on 0.6.49: alt+x `w` and `g` over a long A-B range: the percent rises and the
  bar fills.

## GUI KB feedback
- Progress (house-style section 4 lists it as open): a job longer than a second or two shows a
  padded percent on the status line and a thin accent bar on the status plate, from the job's
  own measure (ffmpeg's output time, frames done), never a spinner; blik D-200.
- The KB lesson from the turn names: gui_lessons_learned 87e0a46 (`lessons/look-and-style.md`,
  a key pair's hint puts each key beside its own word; a made file is named by what was pressed).

## Standard feedback
- Helped: rule 29 (a choice states its case against): costing the owner's "build without
  video" idea as stated showed it would test another renderer than the package ships.

## The owner's H-83 (2026-10-25, the 0.6.49 package)
Passed: "h83 pass". The percent rose and the bar filled for `w` and `g`, the chooser read `r
rotate right   R rotate left`, and mpv showed `clip-rot-right` turned clockwise and
`clip-rot-left` anticlockwise. The count check read 3 against 4 or more: the owner skipped `r`
("I tested that before"), so it is the run, not blik.

The owner's notes, each a new row:
- "webp took like 3s to generate for 20s clip, why did gif took like 5 minutes?" A shipped bug:
  the GIF decoded from A to the end of the file (T-136).
- "lots of colors are lost for ~/tmp/blik_bug/huba.mkv": explore better GIF colours
  (T-137), after T-136.
