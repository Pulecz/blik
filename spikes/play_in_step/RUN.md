# S38 - play_in_step: RUN

## The risk this answers
T-530: 2 to 6 copies of one video, of other frame rates, sizes and codecs, up to hours long, played in step by time. blik's
clip screens (T-217) step short clips of one rate, by frame number. Before app code:
- How long does an exact jump take in a long file, with 2 and with 6 players at once? A jump is as slow as its slowest copy.
- Do the players show the same moment after it, when the rates differ?
- How far do they drift apart in a minute of playing, each on its own clock?
- What does a copy with uneven frame times do?

## What it runs
`python -I spikes/play_in_step/clips.py` makes the clips (about 2 minutes, 3 GB, `bench/scratch/play-in-step/`), then
`python -I spikes/play_in_step/run.py` (agent; about 4 minutes; headless sway of its own, no display of the owner's):
one mpv per copy, `hwdec=auto-safe`, paused, no sound. Every op goes to all of them at once.
1. Jumps: 8 moments per set, two of them just before the next keyframe (the worst case: 10 s of video decoded).
   Each copy seeks to its own frame nearest to the moment. Then the same moments with mpv's keyframe jump, for how soon
   something can be shown.
2. Play: all at once for 60 s from one moment, the position of each read about 5 times a second.

## PASS criterion (written before the run)
1. after each jump every copy is within half a frame of the slowest copy's rate of the moment asked;
2. after 60 s of play the copies are still that close, the mean over a second of reads;
3. an exact jump takes at most 1.5 s until the last copy is there.
If only 3 fails: blik shows the nearest keyframe first and the exact frame when it is there.
If 2 fails: blik corrects while playing (by speed or a small jump), and how is decided from the drift measured.

