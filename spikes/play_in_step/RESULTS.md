# S38 - play_in_step: RESULTS

2026-12-23, this PC (RX 9070 XT, Mesa 26.3.3, mpv 0.42.0, VA-API in every player), headless, the PC in ordinary use
(load 14). Verdict: **PASS with two conditions**, both answered in T-530's design (DESIGN 27).

| Set | Exact jump, 8 moments (ms) | Keyframe jump (ms) | Furthest from the moment | Apart while playing |
|---|---|---|---|---|
| 1080p25 H.264 + 4K25 HEVC | 49 to 492 | 8 to 14 | 20 ms | 1.0 ms |
| 1080p25 + uneven frame times | 34 to 282 | 8 to 10 | **70 ms** | 4.1 ms |
| six: 25, 25 (4K), 50, 25 (AV1), 29.97, 30 | 184 to 1110 | 21 to 34 | 20 ms | **23.3 ms** |
| six times 4K25 HEVC | 70 to **2440** | 45 to 74 | 20 ms | 4.5 ms |

Allowed: 20 ms (half a frame at 25 a second), 1500 ms a jump. No player dropped a frame. Keyframes were 10 s apart.

## What it means
1. **Place: PASS** for every copy with even frame times. The clock that asks is the reference's, each copy goes to its own
   nearest frame. With uneven times mpv lands on the first frame at or after the moment, never before it, so a copy can be
   one of its own frames ahead (80 ms gaps here).
2. **Drift: none.** The six stay within 1.5 ms of where they were after a minute; each runs on the system's clock. Not
   measured: a player with sound, which follows the sound card's clock.
3. **The 23 ms are the start, not drift.** A player starts from the frame it stands on. At 60.000 s the 29.97 copy has a
   frame at 60.027 only, and stays that much ahead for as long as it plays. So a start must hold each copy back by what its
   frame is ahead of the moment.
4. **Time: PASS but for six 4K copies**, which share one decoder: 2.4 s when the moment lies just before the next
   keyframe. Their keyframe jump takes 74 ms.

## Cost
2.6 GB of clips in `bench/scratch/play-in-step/` (git-ignored), 1.5 minutes to make, about 4 minutes to run.

