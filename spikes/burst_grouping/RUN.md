# S11 - burst_grouping: RUN

## The risk this answers
R-10 (D-058, D-086): grouping a burst by capture-time gap plus a perceptual hash could merge
two different shots, which hides one of them in the cull, or split one burst into many. Before
any app code: is there a gap / hash threshold where different shots never merge and bursts
rarely split? No ML, no hash crate: dHash (a 9x8 grey thumbnail, 64 bits) is about 20 lines.

## How it groups
Images are sorted by capture time. A new group starts when the time gap to the previous frame
exceeds `gap`, or when the hash distance (differing bits) exceeds `thr`. The distance is
measured either to the previous frame (`anchor=0`, follows slow drift) or to the group's first
frame (`anchor=1`, splits drift). The sweep tries gap 0.5 / 1 / 2 / 5 s x thr 4 ... 24 x both
modes.

Capture time comes from EXIF DateTimeOriginal + SubSecTimeOriginal when every file has it.
Otherwise it is the file's position / `--fps`, all frames on one continuous timeline. With
video frames, every neighbour is 33 ms apart, so time can never split two segments and the
hash alone must.

## Agent run: synthetic bursts (2026-10-07)
```
cd spikes/burst_grouping
cargo build --release
./target/release/blik-burst-spike generate ../../bench/scratch/burst-grouping
./target/release/blik-burst-spike run ../../bench/scratch/burst-grouping
```
60 bursts, 300 frames of 480x320 with EXIF times. Frames inside a burst are 0.08-0.35 s
apart, with up to 6 px camera shake, +-5 % exposure and a small moving object. 21 bursts are
re-shoots of the previous subject, 0.15-1.5 s after it, zoomed 15-35 % or panned 40-70 px
with the biggest object moved. Answer key: `truth.txt`.

| gap | thr | anchor | merged groups | extra groups (split %) |
|---|---|---|---|---|
| 0.5 | 10 | 1 | 0 | 8 (13.3 %) |
| 0.5 | 12 | 1 | 0 | 1 (1.7 %) - the only passing pair |
| 0.5 | 14 | 1 | 1 | 2 (3.3 %) |
| 1 | 10 | 1 | 0 | 8 (13.3 %) |
| 1 | 12 | 1 | 1 | 2 (3.3 %) |
| 1 | 16 | 0 | 3 | 0 |

The margin is thin: one threshold step separates "bursts split" from "re-shoots merge". 300
frames hash in 16 ms (32 threads).

## Owner run: drone-video frames (H-23)
The frames and the videos never leave the owner's disk; the output is numbers only.
```
cd ~/playground/claude/image_viewer_organizator/spikes/burst_grouping
cargo build --release
sh extract.sh ~/tmp/blik_test/s11 ~/Videos/drone
./target/release/blik-burst-spike run ~/tmp/blik_test/s11 --fps 30 > ~/tmp/blik_test/s11.txt
grep -cvE '^[a-z_]+( [a-z_]+=[0-9.]+)*$' ~/tmp/blik_test/s11.txt
cat ~/tmp/blik_test/s11.txt
rm -rf ~/tmp/blik_test/s11 ~/tmp/blik_test/s11.txt
```
- `extract.sh` takes the folder's .mp4 / .mov files (any case, by name), at most 5
  (`S11_MAX=8 sh extract.sh ...` for more). It cuts three 10 s segments per video (at 15 /
  50 / 85 % of its length), keeps every other frame of the 60 fps video and scales to 640 px
  wide. Videos under 40 s are skipped. 5 videos = 4500 frames, about 200 MB.
- Each segment is its own "shot": segments of one video over similar ground are the hard
  case.
- The `grep -c` line is the output guard: it must print 0. Any other number means a line
  that is not `label key=number ...`; do not paste the output then.

## PASS criterion (written before the owner run)
PASS needs one pair (thr, anchor) where both hold:
- the synthetic set has 0 merged groups and at most 5 % extra groups (only gap 0.5, thr 12,
  anchor 1 does);
- the drone set at that thr and anchor has 0 merged groups (no group spans two segments).

Otherwise FAIL, with the numbers. Drift splits inside a segment (`splits_per_min`) are
reported, not graded: a drone that turns does change the shot.

Verdict: RESULTS.md after the owner run.
