# 0426 - HDR videos tone-mapped with hable by default (T-404, D-384, B-92)

- **Date:** 2026-11-26
- **Commits:** the `feat(video): HDR tone-mapped with hable by default ...` commit
- **Tier:** 2
- **Decisions:** D-384 (hable before the config; the clip screens' curve is the viewer's), D-292, D-326
- **Done when:** blik's libmpv cores start with `tone-mapping=hable` unless the user's mpv config sets
  `tone-mapping`; a video-test check reads the property back with and without a config line

> Plain English for an owner who does not read Rust fluently.

## What + why
B-91 (journal 0424) found that an HDR video in blik looks like `mpv --vo=gpu`, not like your mpv, which
draws with gpu-next. blik cannot use gpu-next: libmpv only offers the older gl_video renderer to a
program that draws mpv's picture itself (D-179, D-306). Of gl_video's settings, one curve came close:
hable. You ruled "go ahead, hable for HDR".

blik now starts every video core (the viewer's, each tile's and each collage cell's) with
`tone-mapping=hable`. The line is set before mpv reads its config folder, so a `tone-mapping=` line
in that folder's mpv.conf still decides, and so does an mpv profile passed with `--mpv-profile`. The
folder is blik's own, `~/.config/blik/mpv` (or the one `--mpv-config=DIR` names, as the media library
organizer passes), never your mpv's `~/.config/mpv`: a line in your mpv's mpv.conf changes your mpv,
not blik. SDR videos do not change: gl_video only tone-maps a video brighter than the screen.

The clip compare used to set `tone-mapping=bt.2390` on each screen itself. bt.2390 was gl_video's own
default, so a clip screen looked like the viewer. To keep that true, the clip screens now leave the
curve alone and show the viewer's: hable, or your mpv.conf's line. They still switch peak detection
off, which is what keeps every screen on one tone-map (D-292). This was ruling R1, accepted with the
plan.

## Concepts explained
- **Tone mapping:** an HDR video holds brighter whites than a normal screen can show. The player
  squeezes the bright range into the screen's with a curve. Different curves give different
  brightness and colour; hable darkens and desaturates a little and keeps highlight detail.
- **Before or after the config:** libmpv takes options in order. An option set before
  `mpv_initialize` is overridden by the config file read during it, and a profile applied after the
  start overrides both. blik already set `ao` this way (D-326), so a user's audio choice wins.

## Key files walked
- `crates/blik/src/video.rs` - `Video::new`: the option list every playing core starts with; the
  hable line sits next to `ao`, before `config-dir` / `config=yes`.
- `crates/blik/src/video_tiles.rs` - the clip screen's start: `hdr-compute-peak=no` stays, its own
  curve is gone.
- `scripts/video-test.py` - `progressbar`: the default start reads `hable`, an mpv.conf with
  `tone-mapping=bt.2390` reads `bt.2390`, a plain video tile reads `hable`; `clipscreens`: the focused
  clip screen reads `hable` and no peak detection.
- `bench/hdr-look.py` - a `bt2390` variant (blik's look before this change) and `--variants`.

## Measured (B-92)
On this PC's headless rig, HEAD's build against mpv 0.42.0 gpu-next and gpu, the clips of B-91:
- blik's default now gives exactly the numbers of its hable profile, and reads `tone-mapping=hable`
  back on every clip;
- against gpu-next the real HLG clips' per-pixel median is 11 / 12 levels, p95 15 / 20; before it
  was 19 / 24 and 59 / 36;
- the synthetic PQ clip's channel gaps fell from 54 / 59 / 83 to 3 / 10 / 56 (its saturated blue stays
  off: gl_video has no perceptual gamut mapping);
- the `bt2390` variant reproduces the old look (1-3 levels from `vo=gpu`);
- SDR: median 0, p95 1, unchanged.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** two real HLG clips and one synthetic PQ clip stand for HDR in general. **Would break
  if:** real PQ (HDR10) footage, which no CC0 source offers (D-222), looks worse with hable than
  without. **DESIGN bet:** D-384.
- **Assumed:** your mpv uses gpu-next's defaults. **Would break if:** your mpv's `~/.config/mpv/mpv.conf`
  sets its own curve: blik does not read that folder, so the two differ until the same line goes into
  `~/.config/blik/mpv/mpv.conf`.
- **Assumed:** nobody relies on blik equalling `mpv --vo=gpu`. **Would break if:** a controller
  (the media library organizer, ffmpegger) compares blik's frames against a vo=gpu mpv; ffmpegger
  is told (informational handoff).
- **Risk:** the exact match needs DESIGN 32's libplacebo build after the release; T-405 places its
  remaining HDR gap first (the owner, 2026-11-26).

## Your test's replay, and a path found on the way
h176-hdr.sh's blik half runs headless first (`ROUTES=h176` in scripts/route-replay.py): the script's start
from its run folder, the curve read over blik's socket, the pause and the seek to 10 s sent as the
script's `socat` sends them. Its first runs never reached 10 s: libmpv looked for `./hlg.mkv` in the repo
folder. mpv turns a relative file name into a full one with `$PWD`, the shell's idea of the current
folder, before the real one (mpv's misc/path_utils.c). A shell's `cd` sets `$PWD`, so your script plays;
the test harness started blik in the run folder with its own old `$PWD`. The replay now starts blik as the
shell would. blik itself still hands mpv the name as given, so a program that starts blik the harness's
way plays nothing from a relative name: T-407 (S), 0.6.131 too.

## Your test (H-176, 2026-11-27)
You installed 0.6.132 (sha256 of /usr/bin/blik checked against the build) and ran h176-hdr.sh once.
Your eye: "image looked same to me, healthy hdr", with your monitor's HDR off. That is the case tone
mapping is for, an HDR video on a screen that shows SDR. The look was not like-for-like, though: blik
played from the start while your mpv sat paused at 10 s.

The script's curve check FAILed (`tone-mapping=none`), and so it never sent the pause. It asks blik
over its socket the way mpv's man page shows, `echo '{...}' | socat - b.sock`: one line, then the
sending side closed. blik dropped the reply of a client that closed its sending side (T-408, fixed in
0.6.133); mpv answers it. The replay had read the curve over a connection it kept open, so it passed
where your run failed. On the package the curve was still read back: the replay got `hable` from
0.6.132's binary, and testpc's video suite passed 520/520.

## How to verify
- `PARTS=progressbar,clipscreens just video-test`: the four `tone-map` checks PASS.
- `python -I bench/hdr-look.py --blik /usr/bin/blik --variants default,hable,bt2390`: default equals
  hable, bt2390 equals mpv `vo=gpu`.
- Your eye: h176-hdr.sh (H-176) shows an HLG clip in blik, then in your mpv.
