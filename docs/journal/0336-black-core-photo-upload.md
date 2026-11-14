# 0336 - T-285's black placed: the shown picture's upload in the page turn's frame (T-286)

- **Date:** 2026-11-14
- **Commits:** (this) the record; the experiment patch was reverted, never committed
- **Tier:** 2 (an experiment on blik's own build; no code kept)
- **Decisions:** D-316 (its heal stays until the owner rules on the fix)
- **Done when:** T-286's next step (journal 0335): an experiment build of blik, heal off, turns off
  one of S34's differences per `blackheal` run; a PASS counts when two runs agree

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
S34 showed that blik's order of opening and closing video cores does not black a core outside
blik. So this session turned blik's own differences off one at a time, in a build that was never
committed, with the heal (D-316) off. Each switch came from a `BLIK_EXP` list read at start.
Each run was one `blackheal` (the owner's H-139 keys, 20 s):
- `noheal` alone: FAIL. Cell 2 stays black after Backspace (lit 0.015), as on 0.6.97: the build
  reproduces it.
- `noheal,preload` (libmpv opened at start, not at the first video): FAIL, the same cell 0.015.
- `noheal,novofirst` (a close without letting the vo go first): FAIL, the same cell 0.015.
- `noheal,nophoto` (no texture upload of the window's current picture while the collage is open):
  PASS, every cell lit 1.00. Again: PASS, 1.00.

At that Backspace, blik also shows the list's current file, a1.jpg, behind the collage. Its log line
is "showing ... a1.jpg 4864x3648 texture 1888x1416". That picture's texture goes to the GPU in the
same frames in which the six new video cores start, and the first of those cores then decodes
black. Without that upload, no core goes black. The collage covers the window, so nobody sees that
picture while it is open.

Why an upload blacks another core's VA-API frames is not known. egui_glow's upload sets
`UNPACK_ALIGNMENT 1` and leaves it (painter.rs:597), but mpv sets its own alignment before each
upload, so that alone is unlikely (UNVERIFIED). The fix is the owner's ruling: what to skip, and
whether the heal stays.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **An experiment build:** blik's own code with a few `if` checks on an environment variable, built
  once and run from the scratchpad, then reverted with `git checkout`. The repo never holds it.
- **Why two runs for a PASS and one for a FAIL:** a FAIL here repeats the baseline, which fails in
  every run. A PASS is the surprise: a second run tells a real lever from a lucky run.

## Key files walked
- `crates/blik/src/main.rs` - the `upload` branch before `texture_of(&ctx, "current", ...)`: the
  shown picture's texture.
- `crates/blik/src/video.rs` - `heal_due`, `Video::close` / `vo_first`, `ffi::load`: the other switches.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the black is triggered by the current picture's upload. **Would break if:** skipping
  that upload only shifts timing, and the black comes back with other timing (a slower box, another
  route). Two agreeing runs, against three FAILs with the upload, say lever, not luck. **DESIGN bet:**
  D-316 (the heal as the net) until the ruling.
- **Assumed:** this covers the owner's route. **Would break if:** the black after `-` on page 2 (the
  owner's h141 run 1, v8 current) has another trigger. It was not reproduced in these runs (the
  space step stayed lit in all five). **DESIGN bet:** none yet.

## How to verify
The experiment patch is not in the repo. The numbers are in this entry; the outputs were in the
session's scratchpad (t286-a.txt, t286-1..4.txt).
