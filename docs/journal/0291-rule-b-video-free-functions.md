# 0291 - rule B: a main.rs change runs the video parts only inside a video function

- **Date:** 2026-11-10
- **Commits:** (this) `fn_spans`, `touched_fns`, `main_rs_video`, `SELFTEST=1` in scripts/video-test.py
- **Tier:** 2
- **Decisions:** D-284
- **Done when:** `part_pick` maps main.rs's changed lines since the tag to their functions; a function
  naming no video identifier selects no part; DRY prints each function and its verdict; `SELFTEST=1`
  checks synthetic diffs; DRY on v0.6.82..v0.6.83 picks what it picked (T-233).

> Plain English for an owner who does not read Rust fluently.

## What + why
The release's video suite picks its parts by the files changed since the last tag (D-263). main.rs
is the window's whole program, image and video alike, so any change to it ran every part that
lists it: 0.6.82's suite took 565 s, 0.6.83's 542 s, past the 5 minutes of D-231. The owner ruled
rule B (D-284): a main.rs change counts only inside a function that names video. The script now
reads the diff since the tag line by line, finds the function around each changed line (in the
old file for a removed line, in the new one for an added line), and reads that function's text
for `video`, `tile`, `mpv` or `vframe` (any case). If no touched function names one, main.rs
leaves the changed files and selects no part. A line outside every function (a struct field, a
`use`) counts on its own text.

## Concepts explained
- **A function's body by its braces.** A function runs from its `fn` line to the brace that closes
  it; the script counts `{` and `}` with strings, characters and `//` comments taken out first, so
  `format!("{x}")` does not count. A closure is inside its function, never one of its own.
- **Why not "to the next fn".** The first version ended a function at the next `fn` line; then a
  one-line change in `checker_image` counted the `struct App` that follows it, with its video
  fields, and marked the function video. Matching braces fixed that (v0.6.82..HEAD: 14 -> 10
  video functions).

## Key files walked
- `scripts/video-test.py` - `VIDEO_WORDS`, `fn_spans`, `touched_fns`, `main_rs_video`,
  `rule_b_selftest`; `part_pick` drops main.rs from the changed files when no touched function
  names video and prints the two `main.rs:` lines in DRY.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a function that names no video word cannot change what a video part sees. **Would
  break if:** a video-free helper changes the key loop or the window's frame for videos too; a
  video part would then go unrun until a release that touches a video function.
- **Measured against:** the saving is small while the central functions change. v0.6.80..v0.6.81,
  an image-only release, touched `build`, `execute` and `forget_list`, which name video (every new
  command is an arm of `execute`), so every main.rs part still ran; config.rs and input.rs also sit
  in ten parts' areas on their own. A finer cut (the match arm around a line inside `execute`, the
  same rule for config.rs and input.rs) is the owner's call, asked at 0.6.84's release.

## How to verify
```
SELFTEST=1 python -I scripts/video-test.py
DRY=1 SINCE=v0.6.82 python -I scripts/video-test.py | grep -E '^main.rs|: runs' | head
```
Results (2026-11-10): SELFTEST 4 / 4 PASS (an image function, a video function, a new line naming
tiles in an image function, a field outside every function). DRY on v0.6.82..HEAD: 10 touched
functions name video (`video_info_text`, `content`, `execute`, ...), 9 do not; 36 parts run, as
before the change.
