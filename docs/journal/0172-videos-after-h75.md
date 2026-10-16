# 0172 - videos after H-75: the end moves on, < > everywhere, Left held at the start, grid frames

- **Date:** 2026-10-16
- **Commits:** (this) - rulings first; the code follows in this entry's later commits
- **Tier:** 2
- **Decisions:** D-184, D-185, D-186 (amend D-180)
- **Done when:** headless `just video-test`: the hint and "1 marked" draw over a video; the end
  goes to the next file with no key, `at_end = "stay"` holds and Right moves on; `>` / `<` move
  across pictures and videos; Left held 1 s at a video's start goes back, a short press does
  not; the grid shows a real frame for every S22 clip (not the X, not black), median <= 150 ms
  a video, and the grid reads no video's bytes; the owner's H-76 on the package
- **Tag:** - (0.6.44 after H-76)

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner ran H-75 on 0.6.43 (h75.log, 2026-10-16). Videos played smoothly with sound in sync,
mpv's keys and mouse acted like mpv, a media library organizer's uosc bar and thumbfast previews showed with its
flags, and a media library organizer's `osd-overlay` panel drew over videos. Three things did not work as wanted:
- "> in videos works not in images, it's confusing": `<` `>` were blik's file keys only on a
  video (D-180); on a picture they did nothing.
- "I didn't see any hint": the status line - the first video's hint, "1 marked", every alert
  - is drawn at the end of blik's picture drawing, and a video returns before it. The same
  slip as a media library organizer's panels before 67fdcfc.
- "in grid the previews for the video are X". Reading the grid's code showed worse: each video
  cell read the whole video file into memory before failing.

The owner's rulings: a video's end goes on to the next file by itself (D-184; `[video] at_end
= "stay"` keeps 0.6.43's way); `<` `>` are previous / next on pictures too, and Left held for a
second at a video's start goes back, the mirror of Right running into the end (D-185); the
grid shows the keyframe near 10 % of each video, made by libmpv in software (D-186). A quick
keyframe slideshow in thumbnails becomes spike S23 later (T-125).

(The rest of this entry follows with the code.)
