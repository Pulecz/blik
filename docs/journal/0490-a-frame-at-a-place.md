# 0490 - A frame at a place in a video, without thumbfast

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 3 (spike S23, its second run)
- **Decisions:** D-415
- **Done when:** the time of a frame at a place is measured on long files, and T-498 knows what to show meanwhile.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
In uosc a small program beside mpv, thumbfast, makes the picture over the timeline. blik's own controls for a single
video need that picture without it. blik already has a way to one frame: the small core that draws a video's grid
cell. The question was whether it is quick enough to follow a pointer.

Spike S23 had measured it on 30 s clips: 8 to 70 ms. That left long files and files without an index open, so the same
tool ran on ten-minute files. With an index the length costs nothing (9 to 10 ms). Without one (a TS recording) a
place takes 43 to 184 ms, and a 4K HDR file's first place 0.3 s.

So the plate shows the time at once, and the picture comes into it when it is there. That is what a picture's strip
does with its thumbnails already, so both behave alike.

## Key files walked
- `spikes/keyframe_slideshow/long.sh` - the run; `results/2026-12-22-long.jsonl` - its lines.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the frame shown is the keyframe before the place, as thumbfast does. **Would break if:** a file with
  a keyframe every 10 s or more: the plate can be that much early.
- **Assumed:** a file on a network mount is slower, by how much is not measured.

## How to verify
`bash spikes/keyframe_slideshow/long.sh` from the repo root (8 s; it leaves 4 GB in TMPDIR).
