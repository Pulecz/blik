# 0219 - Batch 2 of the CC0 videos, with tayang's media-server variants (T-127, T-131)

- **Date:** 2026-11-05
- **Commits:** (this commit)
- **Tier:** 2 (a new bench set, a subtitle writer, video-test checks)
- **Decisions:** D-189 (CC0 videos from Commons, re-muxes allowed), D-190 (bench_kit runs the
  video bench), D-222 (no PQ / DV while no CC0 source exists)
- **Done when:** T-131: the variants are in batch 2's set with their sha256 in SET.toml and the
  source of each recorded; the PQ / DV search is recorded (query, date) with its clips or "no
  CC0 source"; blik opens each variant headless with no error (`just video-test`); a journal
  line tells tayang (it reads SET.toml). T-127 batch 2: more clips, the same; the run is
  bench_kit's.

> Plain English for an owner who does not read Rust fluently.

## What + why
Batch 1 (journal 0173) has six landscape clips, no chapters, at most one audio track and no
subtitles, so tayang's Jellyfin fork could not test chapter pictures, stream choice or
subtitle burn-in. Batch 2 (`public-videos-2`, 12 files, 530 MB) adds:
- two portrait clips with sound (fireworks, 20 s; a drone pass, 60 s) in batch 1's four forms:
  the source stream (VP9, VP8), H.264, HEVC 10-bit and AV1;
- four re-muxes of one 30 s H.264 cut of a Full HD gull clip: `-chapters.mkv` (Rain 0 s, Wings
  10 s, Dance 20 s), `-2audio.mkv` (the source Vorbis track plus an AAC stereo copy, titled
  "Source" and "AAC stereo"), `-srt.mkv` (a text track) and `-dvdsub.mkv` (a VobSub bitmap
  track). The five cues are the session's own text.

The three sources (CC0, authors and pages in bench/images/SOURCES-videos.toml) were fetched with
`bench/fetch.py`, checked against the Commons SHA-1, and their SHA-256 written next to it; the
set's own SHA-256 are in `bench/images/public-videos-2/SET.toml`, which tayang reads.

**For tayang:** `public-videos-2` holds `vhd-gull-rain-{chapters,2audio,srt,dvdsub}.mkv`; each is
the same H.264 + Vorbis cut, so a difference between them in Jellyfin is the track, not the
picture. No PQ / HDR10 or Dolby Vision clip: there is no CC0 one (below).

## PQ and Dolby Vision: no CC0 source
The Commons search API, 2026-11-05: `filetype:video incategory:"CC-zero" hdr` gave 27 files; the
first 256 KB of each (enough for the header) shows no PQ transfer in any (the first eight are
fractal renders). `filetype:video "HDR10"` gave 5, every one CC BY 4.0 or CC BY-SA. `"Dolby
Vision"` gave 0, with the CC0 category or without. D-189 allows CC0 only, so batch 2 has no PQ
or DV clip; HLG stays batch 1's only HDR. Asked the same day, the owner kept CC0 only, over a
CC BY 4.0 HDR clip or a PQ re-encode of an SDR one (D-222).

## The bitmap subtitle track, without a GUI program
ffmpeg encodes DVD subtitles only from pictures, never from text, so a VobSub track needs a
program that draws the text. The first try ran Subtitle Edit's convert mode, a GUI program,
and it reached the owner's screen (POSTMORTEM 2026-11-05). `bench/make-sets.py` now writes the
pair itself (`vobsub`, about 100 lines):
- **The picture:** Pillow draws each cue in DejaVu Sans Bold, white with a 3-pixel black edge,
  with antialiasing off, so every pixel is one of three values (clear, text, edge). A DVD
  subtitle has only four colours, chosen from a 16-colour palette in the `.idx` file.
- **The packet:** each picture is run-length coded two lines apart (DVD pictures are
  interlaced: the even lines first, then the odd ones), followed by two short command lists,
  "show now, at this place, these colours" and "hide after N", where N counts steps of
  1024/90000 s.
- **The file:** each packet is wrapped in 2048-byte MPEG program-stream packs (a DVD's sector
  size) with its start time; the `.idx` lists each cue's time and byte offset. ffmpeg reads the
  pair and copies it into the MKV as an `S_VOBSUB` track; mkvmerge names it "subtitles
  (VobSub)".
- **Checked by ffmpeg's own decoder:** over a test video the cues draw in their windows (2, 7,
  13 and 28 s) and nothing between them (4.5, 17 s); over the real clip the 13 s cue changes
  38573 pixels, 17 s none.

## Measured
- `VIDEO_SET=public-videos-2 PARTS=cc0 just video-test`, headless on 0.6.55+ (HEAD): 42 / 42
  PASS in 53 s. Each of the 12 clips plays (hardware decode, except the VP8 source), a seek to
  10 s lands (4-233 ms), libmpv sees 3 chapters, 2 audio tracks, a subrip and a dvd_subtitle
  track on the four variants, the grid makes a frame of each (median 84 ms).
- The set builds in about 3 minutes on desktop (niced, under the owner's heal run).

## Key files walked
- `bench/make-sets.py` - `public_videos_2`, `media_variants`, `vobsub`, `spu_packet`, `spu_rle`,
  `ps_packs`, `srt_text`; `video_variants` takes the cut length.
- `bench/images/SOURCES-videos.toml` - the three sources, their SHA-256, the PQ / DV search.
- `scripts/video-test.py` - `cc0_part`: on batch 2 it also checks what libmpv sees (3
  chapters, 2 audio tracks, a subrip and a dvd_subtitle track).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a VobSub that ffmpeg decodes and mkvmerge identifies is one Jellyfin reads.
  **Would break if:** tayang's burn-in shows nothing or garbage on `-dvdsub.mkv`; then the
  packet layout is compared with a DVD rip's, field by field. **DESIGN bet:** D-189.
- **Assumed:** encoder output is stable enough that SET.toml's SHA-256 identify the files a
  box was given, not a rebuild. **Would break if:** a box rebuilds the set with another x264
  or Pillow and compares hashes; the hashes say which bytes the run used, not how to remake them.
- **Assumed:** no CC0 PQ or Dolby Vision video exists on Commons today. **Would break if:** one
  is uploaded or recategorised; the search above is cheap to repeat.

## How to verify
- `python -I bench/make-sets.py --set public-videos-2` (needs the three sources: `python -I
  bench/fetch.py --manifest bench/images/SOURCES-videos.toml`).
- `VIDEO_SET=public-videos-2 PARTS=cc0 just video-test`.
- `mkvmerge -i bench/images/public-videos-2/vhd-gull-rain-dvdsub.mkv`: a VobSub track.
- The fleet run is bench_kit's (its handoff).
