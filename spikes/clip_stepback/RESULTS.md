# S31 - clip_stepback: RESULTS

Verdict: FAIL

**Date:** 2026-11-13. **Box:** laptop (i5-1345U, Iris Xe, i915, vaapi; kernel 6.18.60-lts; mpv
1:0.41.0-7, ffmpeg 9.0.2; load 0.00 at the start), through exarch's fleet (`fleet.py run laptop`,
the spike binary and the four clips shipped), because testpc was off the network and desktop busy
(its load check FAILed). The dry run also ran on desktop under that load, for correctness only.
Raw results: `results/2026-11-13-laptop-{dry,screen,full}.json`, `results/2026-11-13-desktop-dry.json`.

**Answer:** on libmpv a step back is as fast as a step forward only over frames blik has already
drawn and kept. Any other frame costs an exact seek: a decode from the keyframe before it. No arm
meets the bar (RUN.md), so the best arm's numbers are the caveat that ships (the owner: "if not
possible then it's acceptable caveat").

## Against the criterion (RUN.md, fixed before the run)
1. Every barrier met: yes for every arm but `backward` at 4K (16 of 16 unmet, the 8 s cap).
2. Every step on its frame: yes for every arm but `backward` at 4K (16 wrong). `seekdrop` and
   `ringseek` skip non-reference frames (`hr-seek-framedrop=yes`) and landed on 0 wrong frames in
   every run, B-frames included (x264 fast, x265 ultrafast).
3. One frame on every tile after each step (spread 0): yes in every multi-tile run but `backward`
   at 4K with 4 tiles (190 frames apart).
4. The step back within 1.25x of the step forward, median and slowest: no arm in any run. Fastest:
   - `ring` / `ringseek`: the median passes in every run (10.1-10.5 ms back against 15.7-81.6 ms
     forward), the slowest fails (frames outside the ring: 104-1683 ms against 33.5-95 ms).
   - `backward`: 1.3-1.9x by the median at 1080p, 2.1-2.3x the slowest; FAIL at 4K.
   - all others: 3x to 20x by the median.

So no arm went to the full set on merit. `ringseek` (added after the screen set: `ring` sent a
step to a neighbour frame outside the ring to the slow native step) and `seekdrop` (the shipped
compare's way, DESIGN 27) ran the full matrix for the caveat's numbers.

## The screen set (laptop; ms, median / slowest; 1 and 4 tiles)
Forward step 13.6-77.7 / 29.7-75.5 in every arm (`backward` excepted, up to 8009 at 4K).
- `native` (`frame-back-step`): 1080p 2 s keyframes 164 / 176 and 331 / 359; 4K 10 s 604 / 919
  and 1292 / 1725.
- `cache` (`native` + `cache=yes`, 1 GiB back buffer): the same within 3 % (161-1274): the
  demuxer's back cache saves nothing on local files; the cost is the decode.
- `seek` (exact, no frame drop): 85 / 229 and 178 / 325; 607 / 839 and 1286 / 1738.
- `seekdrop` (exact, non-reference frames skipped): 80 / 117 and 106 / 183; 326 / 463 and
  701 / 938.
- `backward` (`play-direction=backward`, `hwdec=no`): 1080p 32 / 294 and 56 / 735 at 68-196 %
  CPU and 666-2013 MiB RSS; 4K 8007 / 8016 and 8020 / 8044 (unmet), 942-1104 % CPU, 1818-6616
  MiB RSS, 4 drops.
- `ring` (60 drawn frames kept, a neighbour by `frame-back-step`, further by a seek): 10.4 / 153,
  10.1 / 314, 10.4 / 813, 10.4 / 1683.

## The full set: the caveat that ships (laptop; ms, median / slowest step back)
`ringseek`, the frames blik drew kept, every other frame by `seekdrop`'s seek:

| clip | keyframes | 1 tile | 4 tiles | 6 tiles |
|---|---|---|---|---|
| 1080p60 H.264 | 2 s | 10.3 / 104 | 10.1 / 181 | 10.1 / 263 |
| 1080p60 H.264 | 10 s | 10.3 / 378 | 10.3 / 741 | 10.4 / 1108 |
| 4K30 HEVC | 2 s | 10.4 / 126 | 10.4 / 248 | 10.3 / 399 |
| 4K30 HEVC | 10 s | 10.5 / 450 | 10.4 / 911 | 10.4 / 1373 |

- A step back over the last 60 drawn frames: 10.1-10.5 ms median in every run, inside one or two
  window frames, faster than the step forward (15.7-81.6 ms).
- A step back to a frame not drawn: one exact seek, median 87-1369 ms (the `beyond` column of
  the JSON), growing with the distance to the keyframe before and with the tile count (six seeks
  share one vaapi decoder: 6 tiles about 3x one).
- `seekdrop` alone (the shipped way) steps back in 50-1064 ms median, slowest 93-1478 ms.
- The kept frames cost 852-1134 MiB of video memory at the rig's window size: 60 copies of the
  window's pixels (4 bytes each), whatever the tile count. CPU 15-47 % of one core, RSS 263-853
  MiB; 0 drops, 0 unmet, 0 wrong in all 24 runs.

## Read
- mpv's back-step is a very exact seek at least 0.5 s back, every frame decoded (RESEARCH_libmpv
  section 8). The numbers follow: the cost is the decode from the keyframe, not the reading
  (`cache` equals `native`). Skipping non-reference frames halves it (`seekdrop` against `seek`)
  without landing on a wrong frame here.
- Backward playback is no way out on libmpv for 4K: in software it decodes 4K HEVC at 9-11
  cores and still misses 8 s barriers; with hwdec the manual warns of GPU memory.
- The ring is the only libmpv-side way to the bar, and only for frames already shown. The common
  compare moves (step forward a few frames, then back; play, pause, step back over what just
  played) stay inside it. A first step back after a seek, or past 60 frames, does not.

## Patterns to lift (never the code)
- A kept frame is a copy of the core's target at the tile's size: a framebuffer blit per new
  frame, read by the band of the target, never a read back to the CPU.
- A slot made at an earlier size is made again at the current one before it is written; a slot
  that returns early on a size mismatch stops the ring for good once it wraps (the dry run's bug,
  3c5a1bb).
- A step served from the ring sends mpv nothing; mpv's own position stays where it was, and the
  next move outside the ring starts from there.
- The video memory is per window, not per tile: a budget in MiB sets the frame count (at 4K, a
  60-frame ring of the full window is about 1.9 GiB; 512 MiB holds 16 frames).
