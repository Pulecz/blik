# 0421 - the video suite's slowest parts, read for cost (T-397)

- **Date:** 2026-11-26
- **Commits:** the `test: the video suite's slowest parts cut ...` commit
- **Tier:** 2 (test harness)
- **Decisions:** D-294 (the suites on testpc, a budget per suite and box), D-231
- **Done when:** the slowest parts' waits read for cost (tools 54 s, arustiles 53 s, collagevideo
  38 s, keys 34 s, tilebar 27 s), the costs fixed or the budget re-measured on three green runs, as
  the owner rules (the owner: cut first, re-measure only if nothing cuts)

> Plain English for an owner who does not read Rust fluently.

## What + why
The release's video tests ran 305-311 s on testpc against a 309 s budget. The owner asked to look
for costs to cut before raising the budget.

The test pauses were not the cost. The five slowest parts hold for about 14 s in all, and each
pause is a measured window that its check needs. The time went elsewhere:
- **arustiles** encoded six clips of random noise, up to 1440x2160, afresh on every run. Noise
  cannot be compressed, so each encode is heavy: one pair took 5.5 s here and about 76 seconds of
  CPU. On testpc, which runs two test rigs at once, that is likely half of the part's 52 s.
- **tools** checked the contact sheet with 32 ffmpeg runs per codec: 16 seeks into the source and
  16 crops of the sheet.

## The cuts
- **Clips made once per box:**
  - Every clip a part generates (`lit_clip`, `sound_clip`, 24 callers) is kept in
    `bench/scratch/video-clips` under a hash of its exact ffmpeg arguments.
  - A part gets a hard link to the kept file in its own folder, so its folder wipe never deletes
    the kept copy.
  - Each clip is written under a name of its own process and renamed when done. Two rigs making
    the same clip at once never read half a file, and a failed encode leaves nothing kept.
  - No part writes into a generated clip (checked), so a link cannot change the kept copy.
  - On testpc each fleet run works in a fresh temp folder that is removed afterwards. So
    `scripts/fleet-installed-test.sh` fetches the clips the box made and keeps them here, and ships
    them with the next run instead of encoding them there again (found while planning the runs).
- **The sheet check:**
  - The 16 reference frames run 4 at a time.
  - The sheet is decoded once and the cells cut out in Python: byte-identical to ffmpeg's crops
    on all 16 cells of a real sheet.
- **tilebar:** T-403's new check reuses the hide block's own window, instead of adding a start and
  a 3 s wait.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the first run on a box pays for the clips once, and later releases reuse them.
  **Would break if:** `just clean` runs before every release; then each release pays for them
  again, as before.
- **Assumed:** a kept clip from an older ffmpeg is still a valid test clip (lit everywhere, the
  same size and codec). The checks read its pixels and timing, never its bytes.
- **Assumed:** no part edits a generated clip in place. **Would break if:** a later part writes
  into one; its hard link would change the kept copy. The parts copy CLIPS / PICS to new names
  today.

## Result
Three runs of the video suite on testpc with HEAD's build (2026-11-26): 282 s (the first, filling the
clip cache), then 267 and 272 s, against the 309 s budget; the last release took 307 s. The budget stays.

## How to verify
On testpc, three runs of the release's video pick. The first fills the cache; the second and third
show the budget verdict (this plan's batch). `ls bench/scratch/video-clips` lists the kept clips.
