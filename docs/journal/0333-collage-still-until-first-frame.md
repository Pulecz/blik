# 0333 - a collage cell keeps its still until its core drew a frame (T-277)

- **Date:** 2026-11-13
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** none new (DESIGN 16 "Video cells" amended: D-262's still frame also covers a
  playing cell until its first frame)
- **Done when:** a FAIL's numbers name the cause; it is fixed; three 4-rig runs in a row PASS the
  check (T-241's runs on the package).

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
collagevideo's check "every playing cell at least 90 % lit within 1 s" FAILed 3 of 8 full video
suite runs on the installed 0.6.96 this session (T-241's runs; 1 of 6 in journal 0309 too), always
after Backspace (the page turn back, which starts six new cores). Journal 0332 made the check say,
on a miss, which cells were dark, whether each core started after the key, and when every cell
was lit. The next FAIL (2026-11-13, run 5 of T-241):
- 0.51 s after Backspace every cell was lit;
- a moment later five cells read 0.0, each a core started after the key;
- every cell lit again 1.51 s after the key.

That is the sequence the code predicts. A playing cell drew its core's texture from the moment mpv
reports a position (`time-pos`), and mpv reports a position before it has queued the first frame
(D-312's finding). A new texture holds only black until libmpv draws a frame into it. On a free
box that gap is a few frames and no shot sees it; with three other rigs decoding video the first
frame came a second after the position, so the page turn showed the stills, then black, then the
videos. It shipped with the video collage (0.6.76).

The fix: the core's `Video` keeps whether a render has ever drawn a real video frame into its
texture (`video_drawn`, from libmpv's next-frame info: present, not a redraw, not a repeat, as
the clip ring's D-311). A collage cell shows its still until then, and `--verbose` prints
`blik: collage cell first frame ID` at the switch. Rendering is unchanged: blik still renders the
core each frame and never waits on the core (D-243); only which texture the cell paints changes.

The check: after each key, from the moment every cell is lit until every new core's first-frame
line has come, every shot of the cells must be lit (`a cell whose core starts shows its still
until the core's first frame, never dark`). The 1 s check stays.

On the fixed release build, collagevideo beside tools, arustiles and keys on four rigs: 129 of
129, three runs; the first frames came before the first shot there, so the stress is the full
suite's runs on the package (T-241).

## Concepts explained
- **A position is not a picture.** A player knows where it is in the file before it has decoded
  the frame for that place; "playing" by the clock and "has something to show" are two events,
  and only the second makes a texture worth drawing.

## Key files walked
- `crates/blik/src/video.rs` - `video_drawn`, set in `frame`'s render.
- `crates/blik/src/collage_video.rs` - `Cell::shown`, the first-frame line, `collage_video_cell`.
- `scripts/video-test.py` - `collagevideo_part`'s two lit checks.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** libmpv's next-frame info marks a core's first frame as present and not a redraw.
  **Would break if:** it reports the first frame as a redraw; the cell would keep its still until
  the second frame (16 ms at 60 fps), and the first-frame check would wait on it.
- **Assumed:** a video that never yields a frame (a broken file) is better shown by its still than
  by black. **Would break if:** the owner wants a broken cell told apart; its core's error line
  still reaches the log.

## How to verify
- `BLIK=target/release/blik PARTS=collagevideo,tools,arustiles,keys python -I scripts/video-test.py`:
  both lit checks PASS; the second's detail names each key's new cores and its lowest share.
