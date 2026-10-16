# 0173 - CC0 videos, batch 1: six Commons clips in four codecs for bench_kit's fleet

- **Date:** 2026-10-17
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-189 (new; extends D-114 and D-153 to videos)
- **Done when:** T-127 batch 1: at least 3 Full HD + 3 4K clips, H.264 / HEVC / AV1 among
  them, fetched and verified; the set built here and every clip plays in blik; the run
  handed to bench_kit whole (its numbers into BENCHMARKS.md close the batch, later).

> Plain English. blik's video numbers so far came from three short clips S22 made itself.
> bench_kit can now run overnight on three other machines, so blik needs real, freely
> licensed videos at the sizes and codecs a viewer meets, the same bytes on every box.

## What + why
The owner asked for CC0 videos for the bench: a few Full HD, a few 4K, batch 1, a bench run,
then batch 2 with more. D-189 sets the rules the pictures already follow (D-114, D-153):
CC0 1.0 only, from Wikimedia Commons, the licence read per file from the Commons API, each
file pinned by sha1 and sha256 in a tracked manifest (`bench/images/SOURCES-videos.toml`).
Pexels and Pixabay were ruled out: their licences are their own, not CC0.

Commons serves its videos as WebM (here VP9, VP8 and AV1). A viewer meets H.264 and HEVC
far more often, so `bench/make-sets.py --set public-videos-1` cuts each source to its first 20 s and
writes four files per clip: the source stream copied, H.264 (libx264), HEVC 10-bit (libx265)
and AV1 (SVT-AV1), each with a keyframe every 2 s so seeks land on the same grid in every
codec. A re-encode of a CC0 file stays CC0. Encoders differ by version, so a rebuild on
another box may not give the same bytes; the set's SET.toml therefore carries every file's
sha256, and a copy can be checked against it.

## Concepts explained
- **Keyframes (GOP).** A compressed video stores a full picture only every so often; the
  frames between are differences. A seek has to start decoding at a keyframe before the
  target, so the keyframe spacing sets how much work a seek costs. `-force_key_frames
  expr:gte(t,n_forced*2)` asks x264 / x265 for one every 2 s; SVT-AV1 takes its own
  `keyint=2s` (ffprobe: keyframes at 0, 2.07, 4.07 s on a 59.94 fps cut).
- **10-bit HEVC.** Phone and camera footage is often HEVC Main 10. It decodes on a different
  path (more bits per sample, other GPU formats) than 8-bit, so it is its own row.
- **Stream copy.** `-c copy` keeps the source's compressed frames untouched; the cut ends at
  a packet boundary near 20 s.

## Key files walked
- `scripts/video-test.py` - `cc0_part`: each clip of a public-videos set plays, seeks and
  gets a grid frame; `PARTS=cc0` only (`VIDEO_SET` picks the set).
- `bench/images/SOURCES-videos.toml` - the six sources: name, Commons URL and page, licence,
  author, sha1, sha256.
- `bench/fetch.py` - `--manifest PATH` reads another list of the same shape; the pause
  between downloads (60 s, D-114) and both hash checks are unchanged.
- `bench/make-sets.py` - `video_variants`, `public_videos_1`; the video sets are built only
  by name (`--set public-videos-1`), and `write_set_toml` adds a `[sha256]` table for them.
- `bench/images/public-videos-1/SET.toml` - the set's files and their sha256.

## Results
On this box (Ryzen 9, VAAPI), built in ~10 min: 24 files, 1132 MB; every SET.toml sha256
matches. The sources are more varied than planned, which the bench wants: 4K crewe-train
VP9 59.94 fps, 4K drachenberg VP8 25 fps (no VAAPI decoder for VP8: software, still 0
drops), 4K kalem-boat AV1 24.99 fps, Full HD VP9 at 59.94 and 50 fps. ffprobe: H.264
yuv420p, HEVC yuv420p10le, AV1 yuv420p, each at its source's size and rate, 20.00-20.02 s.

`PARTS=cc0 python -I scripts/video-test.py` against the installed 0.6.44 (NEW part, only by
name): 74/74 PASS. Every clip plays (0 dropped + delayed frames in 3 s, hwdec vaapi except
the VP8), a seek to 10 s lands (20 ms on most, 200-220 ms on five clips; the poll is
coarse, a timing is the kit's run), no render error, and the grid makes a frame of each of
the 24 (median 139 ms, max 398 ms: software decode at 4K, above the 84 ms median of S22's
small clips and of H-76's folder; a note for T-126, not a failure).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the Commons licence field (`LicenseShortName` = "CC0") is the uploader's
  grant. **Would break if:** a file is relicensed or deleted for a copyright claim; the
  manifest keeps the page URL to recheck. **DESIGN bet:** D-189.
- **Assumed:** 20 s cuts are long enough for first frame, seek, CPU and drop counts.
  **Would break if:** a measure needs a minute of playback (thermal, cache); batch 2 can
  add longer cuts. **DESIGN bet:** D-189.
- **Assumed:** copying the built files to the fleet (checked by sha256) beats rebuilding
  there. **Would break if:** the kit's transport cannot carry ~2 GB; then each box builds
  and the kit records its encoder versions. **DESIGN bet:** D-189, bench_kit:D-068.

## How to verify
```
python -I bench/fetch.py --manifest bench/images/SOURCES-videos.toml
python -I ../bench_kit/tools/busy.py -- python -I bench/make-sets.py --set public-videos-1
cd bench/images/public-videos-1 && sha256sum *.webm *.mp4 *.mkv   # against SET.toml
```
