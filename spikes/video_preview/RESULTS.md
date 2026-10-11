# S17 - video_preview: RESULTS

**Verdict: PASS for path B** (libav* in process through ffmpeg-next), on the generated clips, by
the criterion written in RUN.md before the run. **FAIL for path A** (the ffmpeg programs as argv
hooks): its 8-frame preview misses the 1 s bar on both 4K clips. Run 2026-10-11 by the LLM,
headless, cmdbench n = 5 round-robin (2 on the truncated clips), box free (marker 0), results in
`results/*.csv` with manifests. **Provisional:** testsrc2 decodes far faster than camera
footage; the owner's clips (H-55) confirm or overturn it before any plugin code.

## Numbers (medians)
| clip | path A first frame (fit / 256 px) | path B first frame, in process (fit / 256 px) | A preview 8 | B preview 8 |
|---|---|---|---|---|
| drone 4K60 H.264 | 99 / 84 ms | 34 / 17 ms (wall 60 / 41) | 1116 ms | 69 ms |
| phone 4K HEVC 10-bit | 159 / 140 ms | 70 / 52 ms (wall 93 / 75) | 2737 ms | 412 ms |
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

## What the plugin still has to answer (not measured here)
- **Rotation:** phone clips carry a rotation (a display matrix); the frame must be turned like
  a JPEG's EXIF orientation.
- **HDR:** 10-bit HDR (HLG / PQ) shown on an SDR screen needs tone mapping; the spike only
  scaled to 8-bit RGBA.
- **Real footage:** camera clips decode much slower than testsrc2. H-55 measures the owner's
  drone and phone clips: per codec and size class, counts and times only.
- **Grid order:** a slow first frame must not block the pictures beside it; thumbnails go
  through the pool as JPEGs do.
