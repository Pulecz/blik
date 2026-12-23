# 0554 - The tree counts along, HDR videos have a right thumbnail, the event log ends with 0.7.0

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Tasks:** T-538, T-539, T-555

## What + why
Three things a stranger would meet in the first hour of the public release.

- **The tree's number** (T-539) stood still after a digit, Delete and `u`: only a drop onto the tree read the folders again.
  Now every run says which folders it changed (`CullDone::folders`), and so do a rename and its undo and a file that another
  program adds or removes. The old number stays until the new one is counted, so a row never blinks empty.
- **The thumbnail of an HDR video** (T-538) was blown out: a blue sky came out white. The grid, the preview over the strip and
  `blik sheet` have the frame from now on as the window shows it.
- **The event log** (T-555) is on for versions 0.0 to 0.6 and off from 0.7 on, by the version's number, so no one has to
  remember it. `[log] events = true` turns it on as before.

## Concepts explained
- **Two renderers in libmpv.** The window's draws with the graphics card and bends HDR's light into what a normal screen
  can show ("tone mapping"). The one that makes a small frame in memory does not: it converts the light and cuts off all that is
  brighter than white. What is cut cannot be brought back.
- **The codes instead of the light.** blik loads an HDR file a second time with its two tags set to SDR's
  (`format:gamma=bt.1886:primaries=bt.709`). libmpv then has nothing to convert and hands out the file's own numbers, and
  blik bends the light itself, by the curve that the window uses (`hable`, D-384), with the frame's own peak and average as
  mpv measures them. An SDR file is loaded once, as before.

## Measured
The cell of `blik sheet` against the paused window at the same second, mean difference per channel in levels of 255:

| clip | second | before | now |
|---|---|---|---|
| v4k-kalem-boat (HLG) | 11.9 | 79, 68, 53 | 6, 6, 6 |
| v4k-kalem-boat (HLG) | 4.4 | not taken | 5, 4, 5 |
| v4k-crewe-train (HLG) | 11.9 | 50, 54, 62 | 11, 10, 11 |
| v4k-crewe-train (HLG) | 4.4 | not taken | 7, 6, 8 |
| v4k-drachenberg-morning (SDR) | 4.4 | 3, 2, 3 | 3, 2, 3; the sheet is the same byte for byte |

About 3 of these levels are the two scalers' difference, as the SDR clip shows.

## Decision ledger
- **Assumed:** an HDR video says so in its tags (`video-params/gamma` is `pq` or `hlg`). One without tags stays pale, here and
  in the window.
- **Risk:** no PQ clip was compared, only HLG ones; PQ has a unit test. The second load doubles the time of an HDR
  thumbnail's start.
- **Risk:** with `[perf] thumb_cache` on, a thumbnail that is in the cache already stays pale until its file changes.
- **Rejected:** bending the frame that libmpv had converted. That was built first and measured: the light above white was gone,
  and the difference stayed at 50 to 79.
- **Rejected:** a frame from the window's renderer. It needs an OpenGL context for each worker of the grid.

## How to verify
`LOOK=tree python -I scripts/look-test.py`: six new checks compare the rows with what the folders hold after a digit, Delete,
`u` and another program's copy; three of them fail on 0.6.155. The unit tests `an_hdr_frame_becomes_sdr_and_any_other_stays`,
`a_run_names_the_folders_it_changed` and the one of `log_events_in`.

