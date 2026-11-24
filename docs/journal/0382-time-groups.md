# 0382 - Time groups: a pause in shooting starts a group, ctrl+arrows jump between them (T-328)

- **Date:** 2026-11-24
- **Commits:** this entry's commit
- **Tier:** 2
- **Decisions:** D-341 R5 (ctrl+right / ctrl+left, `[cull] group_gap_s = 3`, groups only in the
  time order)
- **Done when:** the keys and the gap ruled (R5); unit tests for the grouping (gaps, equal times,
  missing times); the jump keys in both key sets; a headless check on generated pictures that the
  jump lands on each group's first picture and the grid shows the breaks.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A day of shooting comes in bursts: a few frames of one scene, a pause, the next scene. Culling
tools find those scenes with machine learning. RESEARCH_culling-tools.md named a time gap as
"the only cheap proxy". With shift+o's time order (T-327, 0.6.114) blik already knows every
picture's capture time. Now a pause of more than 3 seconds (`[cull] group_gap_s`) between two
neighbours starts a new group. ctrl+right jumps to the next group's first picture, ctrl+left to
the previous group's. The plate says "group 2 of 3, 2 pictures". In the grid, each group's first
cell has a light bar in its left margin.

Groups exist only in the time order. In the name order a 3 s gap between neighbours means
nothing, so the keys say so in amber there. On a video, ctrl+arrows stay mpv's subtitle seek:
blik's video key table binds neither, so the keys go on to mpv.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Seconds from a calendar date.** EXIF stores "2026:05:03 10:00:04", with no time zone. A gap
  needs seconds, so `capture::seconds` counts days from 1970 (the proleptic Gregorian count,
  leap years included) and adds the time of day. Both ends come from the same camera clock, so
  the missing zone cancels out. The tests cross midnight, a year end, 2024's and 2000's leap days
  and 1900's missing one.
- **Recount at reorder, never per frame.** The grid draws 60 frames a second, and a list can hold
  100,000 pictures. The groups are counted once each time the list's order changes: the time
  pass's re-sorts, a filter, a Delete. The grid then only looks each visible cell up in a short
  sorted list (`binary_search`).

## Key files walked
- `crates/blik-core/src/capture.rs`: `seconds`, `group_starts`, `group_of`.
- `crates/blik-core/src/input.rs`: `GroupNext` / `GroupPrev`, bound in the viewer and the grid.
- `crates/blik-core/src/config.rs`, `default-config.toml`: `[cull] group_gap_s`.
- `crates/blik/src/main.rs`: `refresh_groups` (from `after_reorder`), `group_jump`.
- `crates/blik/src/grid.rs`: the bar and its `--verbose` line.
- `scripts/plugin-test.py`: TG.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a gap of more than 3 s separates scenes. **Would break if:** someone shoots a
  slow burst, one frame every 4 s; each frame becomes its own group. `group_gap_s` changes it.
  **DESIGN bet:** D-341 R5.
- **Assumed:** EXIF times are whole seconds. **Would break if:** a camera shoots 10 frames a
  second; all of them share one second and form one group, which is the wanted result. Sub-second
  tags (SubSecTimeOriginal) are not read. **DESIGN bet:** D-341 R4.
- **Assumed:** a file with only a modification time sits where its copy left it. **Would break
  if:** a folder was copied; its pictures carry the copy's times, close together, and form one
  group. The time pass's plate already counts "N by the file's time". **DESIGN bet:** D-341 R4.

## How to verify
- `just test`: 709 passed, among them `seconds_count_across_days_months_and_leap_years`,
  `groups_split_on_gaps_over_the_threshold`, `pictures_without_a_time_are_one_group_of_their_own`,
  `group_of_names_the_number_start_and_size`,
  `group_keys_on_pictures_and_in_the_grid_never_on_a_video` (both key sets).
- A release build, then `CASES=list python -I scripts/plugin-test.py`: 70/70. TG uses seven
  generated JPEGs in three groups (4, 2 and 1 pictures, two of them at one second). It checks:
  - ctrl+right outside the time order says it needs it;
  - each jump lands on its group's first picture, from inside a group too, and stops at both ends;
  - the grid's line says bars before cells 5 and 7;
  - a grim shot of the headless rig shows those two margins lit (luma 235) and the other five
    dark (22).
