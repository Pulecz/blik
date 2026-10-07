# S11 - burst_grouping: RESULTS

**Verdict: PASS** (2026-10-07; narrow - by the criterion written in RUN.md before the owner
run: at thr 12 / anchor 1 the synthetic set has 0 merged groups and 1.7 % extra groups, and
the drone set has 0 groups spanning two segments.)

Machine: the dev box (synthetic) and the owner's box (drone). image 0.25.10, kamadak-exif
0.5.5, ffmpeg n9.0.2. The spike stays in the repo as a tool (owner 2026-10-07).

## Runs
- **Synthetic** (agent): 60 bursts, 300 frames, 21 near re-shoots 0.15-1.5 s after the
  previous burst. Numbers in RUN.md.
  - Only gap 0.5 s / thr 12 / anchor 1 passes (0 merged, 1 extra group).
  - thr 14 merges one re-shoot; thr 10 splits 13 % of the bursts.
  - Chain mode (anchor 0) at thr 12: 0 merged, 10 % extra.
- **Drone** (owner, H-23): 1 video (`videos=1`), 3 segments of 10 s, 900 frames at 30 per
  second, guard 0.

| thr | anchor 0 (chain): groups / merged / extra | anchor 1 (group's first frame) |
|---|---|---|
| 4 | 76 / 0 / 73 | 221 / 0 / 218 |
| 8 | 4 / 0 / 1 | 121 / 0 / 118 |
| 10 | 3 / 0 / 0 | 97 / 0 / 94 |
| 12 | 3 / 0 / 0 | 82 / 0 / 79 |
| 24 | 3 / 0 / 0 | 32 / 0 / 29 |

The time gap does not matter here (every neighbour is 33 ms apart); all four gaps give the
same rows.

## Findings
1. **No merge anywhere on real footage.** At every threshold up to 24, in both modes, no group
   held frames of two segments. Segments of one flight at 15 / 50 / 85 % of its length differ
   by far more than 24 bits of dHash.
2. **Chain mode fits continuous motion.** Comparing each frame with the previous one follows
   a drone's slow drift: thr >= 10 gives exactly the 3 segments. Comparing with the group's
   first frame (anchor) splits a moving shot every ~0.4 s (158 extra groups per minute at
   thr 12).
3. **The two data sets pull apart.** Synthetic bursts (camera shake, a moving object, 0.1-0.35 s
   apart) pass only in anchor mode; the drone frames are cleanest in chain mode. A camera
   burst sits between the two. The app's mode choice is therefore open: chain at thr 12 with a
   0.5 s gap is the candidate (0 merges in both sets, 10 % extra splits on the synthetic
   bursts).
4. **Thin sample.** One video gives 2 segment boundaries. More videos (`S11_MAX`) or real
   camera bursts would firm up finding 1.
5. **Cost:** dHash of 900 frames at 640 px (decode + 9x8 thumbnail) takes well under a second
   on 32 threads; 300 synthetic frames take 16 ms.

## What this means for blik (D-090)
- Burst / similar grouping can be built (D-058 gate passed) as time gap + dHash, with the
  mode and threshold as settings, starting from chain / thr 12 / gap 0.5 s.
- The duplicate finder (T-035) uses the same dHash; near DUPLICATES (re-encodes, resizes) sit
  far below burst distances, and T-035 measures its own default.
