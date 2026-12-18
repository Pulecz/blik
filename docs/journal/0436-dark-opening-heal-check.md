# 0436 - A video that opens on black keeps its hardware decoder: the heal checks before it keeps software

- **Date:** 2026-12-18
- **Commits:** `this commit`
- **Tier:** 2
- **Decisions:** D-391 (amends D-316); row T-438
- **Done when:** `heal_step`'s tests cover every path; video-test `darkopen` passes on the rig (two clips opening on
  4 s and 8 s of black, each back on hardware, the lit part on screen, no keep-software line) and `blackheal`
  still passes

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner opened a film and blik printed `frames read black on hwdec vaapi, this video decodes in software
(T-285)`. That line came from the heal of 0.6.98 (D-316): on radeonsi, VA-API once gave black frames in the first
video core started after another closed (T-265), so every core reads three rows of its picture a second after it
starts, and two black reads in a row on a hardware decoder switched it to software for its whole life. The film
opens on 2.52 s of black (ffmpeg's blackdetect over its first 15 s, timings only), both reads fell in that black,
and a working decoder was switched off for the window's life. D-316 had named the risk ("a video that starts on
black also falls to software") and taken it; the owner's first black-opening film found it.

The fix compares the two decoders on the same core instead of trusting one reading:
- **Hardware black twice:** switch to software for a check, not for good.
- **Software black too:** the black is the video's own; back to the core's own `hwdec` setting, and no new check
  until the next file.
- **Software lit:** that could be the decoder, or the video turning lit just then. Hardware gets one more read:
  lit means the video's black again; black means hardware drew black where software drew the picture, and only
  then does the core stay on software, with a plain line on stderr that names no task.
- **Each leg** counts a read only half a second after its switch and only on its own decoder, so a frame the old
  decoder drew before the switch took hold decides nothing.

For the owner's film: hardware reads black at about 1 s, software reads black at about 2 s, the core goes back to
VA-API, and nothing is printed unless `--verbose`.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A state machine as an enum:** `Heal` lists where the check stands (watching, in software, back in hardware,
  the video's dark, healed); `heal_step` is a pure function from the state and one reading to the next step, so a
  unit test walks every path without a GPU or a video.
- **`std::mem::take`:** moves the state out of the struct and leaves the default (`Watch`) in its place, so the
  match can own the old state's strings while the new state is built.

## Key files walked
- `crates/blik/src/video.rs` - `Heal`, `HealStep`, `heal_step`, `watch_black` (each sample's way in: `note_lit`
  after a size change, `note_file` after a file's first frame).
- `scripts/video-test.py` - `dark_open_clip`, `darkopen_part`; `blackheal` and `info` read the check's first line.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a broken decoder reads black on both hardware reads around a lit software read. **Would break if:**
  the broken core of T-265 drew its first frames black and then lit within 2 s; it stayed black in every run
  (h140, 10 of 10).
- **Assumed:** a `hwdec` change mid-play costs a decoder restart and no visible glitch. **Would break if:** the
  owner sees a stall at about 1 s and 2 s into a black-opening video; h180 shows it on the owner's film.
- **Assumed:** `get("hwdec")` reads the option at the switch. **Would break if:** it fails; then no check runs, a
  line says so, and the core stays on its decoder for that file.

## How to verify
`just test` runs `heal_check_starts_on_two_black_samples_in_hardware` and
`heal_check_tells_a_dark_video_from_a_black_decoder`; `PARTS=darkopen,blackheal` in the video suite on the build.
On the package, h180-dark-open.sh plays the owner's film and reads `hwdec-current` over the socket.

H-180 (the owner, 2026-12-18, 0.6.135): Lalka from its start on this PC's radeonsi. One check began
on the black opening and ended as the video's own black, `hwdec-current` read vaapi once the picture
had played, no keep-software line, rc 0; no stall reported at the two switches. The first of the
two runs stopped at its first prompt, before blik started.
