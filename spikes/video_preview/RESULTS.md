# S17 - video_preview: RESULTS

**Verdict: PASS for path B** (libav* in process through ffmpeg-next), on the generated clips, by
the criterion written in RUN.md before the run. **FAIL for path A** (the ffmpeg programs as argv
hooks): its 8-frame preview misses the 1 s bar on both 4K clips. Run 2026-10-11 by the LLM,
headless, cmdbench n = 5 round-robin (2 on the truncated clips), box free (marker 0), results in
`results/*.csv` with manifests. **Confirmed on the owner's clips for H.264** (H-55, below);
4K and HEVC rest on the generated clips only.

## Numbers (medians)
| clip | path A first frame (fit / 256 px) | path B first frame, in process (fit / 256 px) | A preview 8 | B preview 8 |
|---|---|---|---|---|
| drone 4K60 H.264 | 99 / 84 ms | 34 / 17 ms (wall 60 / 41) | 1116 ms | 69 ms |
| phone 4K HEVC 10-bit | 159 / 140 ms | 70 / 52 ms (wall 93 / 75) | 2737 ms | 412 ms (1 distinct frame: below) |
| phone 1080p60 H.264 | 67 / 48 ms | 6 / 5 ms (wall 31 / 31) | 555 ms | 20 ms |
| 3 min 1080p30 (the seeks) | 100 / 69 ms | 10 / 8 ms (wall 48 / 46) | 825 ms | 21 ms |

- **50-clip grid, 256 px, 6 workers:** A 711 ms (CPU 778 %, peak RSS 447 MB); B 41 ms in
  process (wall 68 ms, CPU 367 %, 94 MB).
- **Memory:** A's ffmpeg peaks at 296-592 MB per 4K frame (its threads and buffers); B 80-161
  MB for the whole process.
- **Truncated files:**
  - Without its index (`moov atom not found`), both paths fail cleanly (exit != 0, the
    message) in 27-51 ms.
  - With the index in front, the first frame shows in both paths, which is correct: the data
    before the cut is whole. The preview past the cut fails cleanly (B 48 ms, A 364 ms).
  - RUN.md's "a clean error on both truncated files" was worded too narrowly. A first frame
    from the readable part is the better answer, and no path crashed.
- **Bars:**
  - 4K first frame at fit <= 150 ms: B 34 ms, A 99 ms; both meet it.
  - 8-frame preview <= 1 s: B 21-412 ms meets it; A fails on 4K (1116, 2737 ms).
  - Clean errors: both.
  - 50-clip grid <= 15 s: both meet it (B 0.07 s, A 0.7 s).

## The finding that shapes the plugin: linking libav costs every start
The spike binary is 531 KB stripped, but linked to libav* it loads 162 shared libraries (34.9
MB of libav itself). A run that does nothing takes 25.0 ms, against 2.0 ms for `blik --version`
(21 runs each). Linked into blik, every start would pay about 23 ms before a video is ever
opened. That is more than half of blik's 39 ms headless first frame (journal 0128).
`ffmpeg -version` costs the same 24.9 ms, so path A pays it on every frame.

## Recommendation (for the D-row)
Path B in a helper process: a small `blik-video` binary that links libav*. blik starts it the
first time a video is shown or a folder with videos is listed, and talks to it over a pipe:
- **Start:** blik's own start stays free of libav.
- **First use:** pays ~25 ms once.
- **Every frame after:** B's in-process times plus the pipe copy (a 256 px thumbnail is 256 KB,
  a fit frame 14 MB).

The `video` cargo feature builds the helper; `[plugins] video` turns it off (D-128). The
package gets FFmpeg as a dependency of that feature only.

Rejected:
- A as the plugin: one process per frame, ~25 ms each before any decode; 8x-40x slower
  previews, 10x the grid time and 3-6x the memory.
- B linked straight into blik: +23 ms on every start, videos or not.

## The owner's clips (H-55, 2026-10-11)
`survey.py` over `~/tmp/blik_test/VIDEOS`, 3 runs a clip, aggregate output only: 11 clips, all
H.264 8-bit, 408-1280 px tall, none rotated (the owner: representative).

| size class (clips) | B first fit | B preview 8 | A first fit | A preview 8 |
|---|---|---|---|---|
| 408p (1) | 5 ms | 20 ms | 40 ms | 327 ms |
| 480p (2) | 4 | 23 (max 28) | 43 | 351 (354) |
| 640p (2) | 7 (9) | 34 (42) | 42 | 356 (376) |
| 720p (1) | 13 | 67 | 45 | 424 |
| 960p (1) | 7 | 46 | 42 | 401 |
| 1080p (2) | 14 | 132 (172) | 64 (65) | 751 (823) |
| 1280p (2) | 11 | 52 (60) | 49 (51) | 470 (513) |

Medians (max where it differs). Every clip inside the bars on both paths; B is 4-10x faster.

## Looking at the frames (2026-10-12)
The owner's question after H-55, "I should rather see the clips no?", found two things the
timings could not. Run by the LLM, headless, marker free; the box carried 1.5-3 foreign cores
(median, own L3) from another session's unmarked load, so absolute times are high, the ranks
stand.

**Colour: swscale's default matrix shifts HD colours.** ffmpeg-next's scaler converts YUV with
BT.601 coefficients unless told otherwise; HD video is BT.709. On the generated clips, B's first
frame against the `ffmpeg` program's, mean absolute difference per channel (0-255):

| clip | tags | swscale default | the stream's matrix and range |
|---|---|---|---|
| solid, BT.709 limited | BT709 MPEG | 5.0 | 0.0 |
| solid, BT.709 full | BT709 JPEG | 5.3 | 0.0 |
| solid, BT.601 limited | SMPTE170M MPEG | 0.0 | 0.0 |
| testsrc 720p | BT709 MPEG | 5.9 | 0.0 |
| testsrc2 4K HEVC 10-bit | BT709 MPEG | 7.1 | 0.0 |

- The solid 0x3080C0 = (48, 128, 192) BT.709 clip came back as (52, 128, 185) with the default and
  (44, 125, 189) with the stream's matrix, the same as the `ffmpeg` program. The YUV in the file
  is right (114, 164, 90 against 115, 164, 90 computed); the last 1-3 levels are swscale's fast
  rounding in both paths (not tried: SWS_ACCURATE_RND).
- The fix is `sws_setColorspaceDetails` with the frame's colour space and range. The "untagged"
  clip came out tagged BT709 anyway (ffmpeg carried the tag through), so the rule for a truly
  untagged frame (BT.709 from 720 lines up, as players do) is untested.

**Previews: the keyframe before each point repeats frames on a sparse-keyframe clip.** B's
preview decoded the keyframe at or before each of the 8 points. The 4K HEVC clip has one
keyframe in 6 s (x265's default interval), so all 8 frames were frame 0: its 412 ms above is not
a preview. A's `-ss` decodes on to each point, so the A / B preview comparison was unequal work.
`B-preview8-exact` decodes on too. n = 5 medians, ms (`distinct` of 8 in brackets):

| clip (keyframe interval) | A (exact) | B keyframe | B exact, 1 thread | B exact, frame threads |
|---|---|---|---|---|
| drone 4K60 H.264 (1 s) | 1133 | 72 (8) | 926 | 458 (8) |
| phone 4K HEVC 10-bit (6 s, one) | 3002 | 432 (1) | 9803 | 2146 (8) |
| phone 1080p60 H.264 (1 s) | 501 | 18 (8) | 239 | 155 (8) |
| 3 min 1080p30 (2 s) | 531 | 18 (8) | 209 | 157 (8) |

- The verdict's preview bar (8 frames of `long-1080p30-3min` in <= 1 s) still holds: 18 ms with
  8 distinct frames, 157 ms exact.
- On a sparse-keyframe 4K HEVC clip no path makes 1 s with 8 different frames (B threaded 2.1 s,
  A 3.0 s); the keyframe preview is fast but shows one frame.
- B's decoder ran on one thread (CPU 100 %) until the exact mode got frame threads; a single
  keyframe gains nothing from them.

**The frame sheets** (`sheet ... exact`, looked at by the LLM on the generated clips): testsrc's
counter reads 0, 0, 1, 3, 4, 5, 6, 8, 9 across the 9 cells; the 4K HEVC sheet shows 9 different
moments; the colour bars look right. The owner's clips: H-56.

## The owner's frame sheets (H-56, 2026-10-12)
`look.py` over `~/tmp/blik_test/VIDEOS`, aggregate output only; the owner looked at the 11
sheets in blik: "yes" (the clip, natural colours, upright, 9 moments in order).
- Colour difference to the `ffmpeg` program: swscale's default 0.0-3.4 levels (BT.709 clips;
  real footage shifts less than the generated bars), the stream's matrix 0.0 on every clip.
  Tags: 9 BT.709 limited, 2 untagged (the 408p and one 1080p clip: 0.0 either way).
- The keyframe preview: 8 of 8 frames distinct on every clip but one 1280p clip (3 of 8).
- The exact preview (frame threads): 39-320 ms per clip, every one under the 1 s bar.

**Closed 2026-10-12 (the owner):** video in blik is a media library organizer's call. a media library organizer keeps lists with videos
on mpv (a media library organizer D-105); the `blik-video` helper (T-078) is not built. This spike stays the record
if a media library organizer ever asks for it: libav in a helper process, the stream's colour matrix, keyframes at
once then exact frames on threads.

## What the plugin still has to answer (not measured here)
- **Rotation:** phone clips carry a rotation (a display matrix); the frame must be turned like
  a JPEG's EXIF orientation.
- **HDR:** 10-bit HDR (HLG / PQ) shown on an SDR screen needs tone mapping; the spike only
  scaled to 8-bit RGBA.
- **Colour (answered 2026-10-12, above):** take the matrix and range from the stream.
- **Sparse keyframes (found 2026-10-12, above):** show the keyframe frames at once, then fill in
  exact frames on frame threads; how many of the owner's clips need it: H-56.
- **Real footage:** H-55 confirmed H.264 up to 1280 px (above); 4K and HEVC camera footage is
  still unmeasured.
- **Grid order:** a slow first frame must not block the pictures beside it; thumbnails go
  through the pool as JPEGs do.
