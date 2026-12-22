# 0494 - the lists of a single video's strip (T-496)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-415 (the second of its four build rows)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
What uosc gives a single video and blik's strip lacked: its menus. Four buttons came to the strip's right side, each with
a list that stands over it, the button amber while it is open:

- **audio** and **subtitles**: off, the file's tracks, "load a file ..." (blik's file dialog in the video's folder, showing
  only files of that kind; mpv adds the file and shows it, and one it cannot read is said);
- **the files** of blik's list, the shown one amber, with a filter as you type;
- **more**: the chapters (their own list, with the filter), and every button the strip has no room for.

**The keys.** Up, Down, Page Up, Page Down, Enter and Esc are the open list's. In the two lists with a filter every letter
is the filter's; in the others the rest stays mpv's, so space still pauses while the subtitle list is open. A press outside
an open list closes it and does nothing else: mpv does not see it.

**A list never leaves the video.** It is at most as high as the video over the strip and scrolls past that, only the lines
in view are laid out (`show_rows`), and in a view tile it stays inside the tile, because a press outside the tile belongs
to another player.

## Key files walked
- `strip_lists.rs` (new): the lines of each list as plain data (`Row`), what a line does (`Do`), one drawing for all.
- `single_strip.rs`: the four parts, who leaves a narrow strip first, `takes` (any press while a list is open).
- `dialog.rs`: the picker for a track, a third purpose beside open and save.
- `video.rs`: `Call::AddTrack` runs on the calls thread, since reading a big audio file would hold the window; a refusal
  waits in the mirror for the window to say it.

## Evidence
The part `single` 18 of 18 in 18 s: each list changes what mpv reports (`aid`, `sid`, `chapter`, `path`), a bound mouse
button and `sub-visibility` prove that neither a press nor a letter reached mpv. Read by eye on a public clip.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** filtering the names on the window's thread is cheap: a contains per name, once per letter. **Would break
  if:** a list of several 100,000 videos: `:` has a worker thread for that and this list could use it.
- The names are drawn, never logged: the `--verbose` lines give a line's number.
- mpv's answer to a first question takes a moment, so the strip asks for the tracks and the chapter as it shows; a list
  opened within that moment starts on its first line.

## How to verify
`PARTS=single python -I scripts/video-test.py`; by hand: a video with two audio tracks, `single_ui = "blik"`.
