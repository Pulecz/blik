# 0195 - RealMedia and the other older video containers; turned copies that kept no turn (T-155)

- **Date:** 2026-10-29
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-208 (the containers, RealMedia's copy refusal, the turned copy's MKV)
- **Done when:** rm, rmvb, asf, divx, vob, ogm, dv and mxf are listed as videos (a scan test);
  a video-test part `containers` with a 3 s clip in each container ffmpeg writes: the grid makes
  a frame of each (not black, no failed cell), the viewer plays each past 1 s, every alt+x tool
  on an rmvb writes a file ffprobe reads or refuses on the plate; a copy the source's container
  cannot take is written as .mkv; the owner's two rmvb files checked headless by counts (the
  plan of 2026-10-29, approved).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner's two `.rmvb` files did not open. blik decides "this is a video" by the file's
extension alone (`scan::VIDEO_EXTS`), and `rm` / `rmvb` were not in the list, so the files
went to the picture decoders, which fail on them. mpv, which plays blik's videos, has played
RealMedia for years (FFmpeg's RealVideo 4 and Cook decoders).

The list now takes RealMedia and the other older containers mpv's desktop file claims as
video and FFmpeg reads: `asf`, `divx`, `dv`, `mxf`, `ogm`, plus DVD's `vob`. Listing a
container also hands it to the alt+x tools, so each tool was run on each container first.

## What the measurements said (2026-10-29, ffmpeg 9.0.2, mpv 0.41)
Per container, a 3 s generated clip, plus the owner's two rmvb files (RealVideo 4 + Cook):
- **mpv plays all of them**, the owner's files included (both carry a broken index at their
  end: "Invalid stream index 2 for index"; playback does not mind).
- **RealMedia cannot be copied.** A stream copy of the owner's files into RealMedia exits 0 and
  writes a file mpv and ffprobe refuse ("sub_packet_size is invalid"); MKV refuses Cook and
  writes RealVideo 4 that does not play; MP4 refuses both. The old RealVideo 1 / 2 that ffmpeg
  can still encode copies fine, but nobody has those files. So fast cut, rotate, remux and drop
  audio refuse RealMedia with a line on the plate; the exact cut, WebP, GIF and sheet decode the
  video and work.
- **`.divx` and `.ogm` need the muxer named**: ffmpeg picks a muxer from the extension and knows
  neither ("Unable to choose an output format"); `-f avi` / `-f ogg` fix it.
- **The turn flag lives in two families only.** After a rotate, ffprobe reads the flag back from
  mp4, m4v, mov, 3gp (the QuickTime family) and mkv, webm (Matroska). From avi, wmv, flv, mpg,
  mpeg, ts, mts, m2ts and ogv - all listed since T-116 - and from the new asf, vob, dv and mxf
  it reads nothing: ffmpeg writes the copy and drops the flag without an error. blik said "made"
  and the copy played unturned. That shipped in 0.6.48 .. 0.6.51 (POSTMORTEM 2026-10-29).
  Turned into an MKV, every one of them keeps the flag and plays; a VOB needs ffmpeg to make its
  missing timestamps (`-fflags +genpts`, else "Can't write packet with unknown timestamp").

## Concepts explained
- **Container vs codec.** The container (`.rmvb`, `.mkv`, `.avi`) is the box; the codecs
  (RealVideo 4, H.264, Cook, AAC) are what is inside. A stream copy moves the codec's packets
  into another box without decoding them, so it works only when the new box knows how to hold
  that codec, and a rotation "flag" is a field of the box, not of the picture.
- **`Tool::copies()`** names the tools that stream-copy, so the RealMedia check is one line in
  `videotools::output`, the function that also picks the output's name; its refusal goes to the
  plate the way a taken name does.

## Key files walked
- `crates/blik-core/src/scan.rs` - `VIDEO_EXTS`: the eight new extensions.
- `crates/blik-core/src/videotools.rs` - `keeps_turn` (which containers hold the flag),
  `muxer_for` (divx, ogm), `REALMEDIA` (the refusal), `output` / `argv`.
- `scripts/video-test.py` - `containers_part`: the clips, the grid, playback, the tools;
  `VIDEO_EXTRA=DIR` adds real files, counted only.

## Results
- `just test`, `just test-minimal`, clippy (both feature sets, `-D warnings`), `just fmt-check`:
  pass; the new unit tests: every new extension is a video, the turned copy's name per
  container, RealMedia refused by each copying tool and taken by the others, `-f avi` / `-f ogg`.
- `PARTS=containers,grid,tools just video-test` (desktop, headless rig): 70 PASS, 0 FAIL. Part
  `containers` (31 s): the grid made a frame of each of the 9 clips (none failed, none black), the
  viewer played each past 1 s; on the rmvb c / r / R / m / a refused with RealMedia's line and
  C / w / g / s made an H.264 MP4, a WebP, a GIF and a sheet; r on the avi, asf and vob made
  `-rot-right.mkv` with ffprobe's -90; a and c on the divx and ogm kept their container. Part
  `tools` (the MKV clips, now with `+genpts` in the rotate) unchanged: PASS.
- The owner's two rmvb files (`VIDEO_EXTRA=~/tmp/blik_bug`, counts only): 2 grid frames of 2,
  none failed, lowest level 91; both played past 1 s.

## The owner's check (H-86, 2026-10-29, package 0.6.52-1)
Both rmvb files played with picture and sound; alt+x then r on one showed RealMedia's refusal
and wrote no file; the grid showed a frame of both. The release is tagged v0.6.52 (a61a74f).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** ffmpeg's RealMedia muxer cannot copy RealVideo 3 / 4 and Cook (two real files and
  the muxer's own error on MKV). **Would break if:** a later FFmpeg learns it; the refusal would
  then hide a working copy (a loud limit, not a broken file). **DESIGN bet:** D-208.
- **Assumed:** a turn flag survives only in the QuickTime family and Matroska (measured with
  ffmpeg 9.0.2's muxers). **Would break if:** ffmpeg adds the flag to another muxer; the turned
  copy would still be a working MKV.
- **Risk:** a container with codecs MKV cannot hold (none found besides RealMedia) would make
  the rotate fail with ffmpeg's error on the plate, not silently.

## How to verify
- `cargo test -p blik-core --lib -- videotools scan`
- `PARTS=containers just video-test`; with the owner's files: `VIDEO_EXTRA=~/tmp/blik_bug
  PARTS=containers just video-test` (counts only).
