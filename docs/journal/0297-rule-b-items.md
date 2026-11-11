# 0297 - rule B by item: a change runs the video parts only inside an item that names video

- **Date:** 2026-11-11
- **Commits:** (this) `Items`, `touched_items`, `file_video`, `ITEM_FILES`, `SELFTEST=1` in
  scripts/video-test.py
- **Tier:** 2
- **Decisions:** D-289 (amends D-284 and, for five files, D-263)
- **Done when:** `part_pick` maps each changed hunk of main.rs, config.rs, prefetch.rs, thumbs.rs
  and scan.rs to its smallest enclosing item; an item naming no video identifier selects no part;
  DRY prints each item and its verdict; `SELFTEST=1` gains an arm, a field and a config
  statement; DRY on v0.6.83..v0.6.84 picks at most the parts whose items name video (T-234).

> Plain English for an owner who does not read Rust fluently.

## What + why
Rule B (journal 0291) judged a main.rs change by the whole function around it. The big functions
(`build` makes the window's state, `content` draws it, `main` reads the command line) name video
somewhere, so 0.6.84's image-only changes still ran 22 parts for 329 s. The owner ruled the
finer cut (D-289): the script now finds the smallest piece of code around each changed line and
reads only that piece, in all five files the video parts list.

The pieces, from the inside out: a match arm (`Key::Next => ...`, with or without braces), a
closure, a whole function when it is under 60 lines, an element of an array (config.rs's table of
known keys), a field of a struct or a `use` list; inside a longer function, the statement that
holds the line. The text read for `video`, `tile`, `mpv`, `vframe` (any case) is that piece plus
the first line of every block around it (`if let Some(v) = &self.video {` counts for what is
inside it). Two kinds of changed lines select nothing at all: a line that is only a comment or
blank, and a line inside a test (`#[cfg(test)]`, `#[test]`), since neither ships in the binary.

On v0.6.83..v0.6.84 the release's video suite now picks one part, `containers`, instead of 22:
scan.rs's `is_listed` (the function that decides which files a folder lists, videos included)
changed for the RAW previews. Everything else touched names no video: 22 items in main.rs, 13 in
config.rs, 17 in prefetch.rs, 4 in thumbs.rs, and 158 changed lines that are comments, blank or
tests.

## Concepts explained
- **Brackets with their column.** The first try keyed each opening bracket by its line, and
  `fn update(&mut self) {` holds two (`(` and `{`): the `(` closed first and hid the function.
  Each bracket is now keyed by line and column, so the function's `{` is found by the line its
  matching `}` sits on.
- **Members of a group.** Inside a `{ }`, `[ ]` the script walks up and down from the changed
  line to the nearest line at the same depth that ends in `;`, `,` or `}`: that run is one
  statement, field, element or arm. A multi-line call or `if` stays whole.
- **A function's signature line.** A changed `fn` line counts as the function when it is short,
  as the line itself when the function is long.

## Key files walked
- `scripts/video-test.py` - `ITEM_FILES`, `LARGE_FN`, the head patterns (`ARM_HEAD`,
  `CLOSURE_HEAD`, `MATCH_HEAD`, ...), `Items` (`item`, `_member`, `_kind`), `touched_items`,
  `file_video`, `rule_b_selftest`; `part_pick` drops each of the five files whose items name no
  video.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a piece of code that names no video word, inside blocks that name none either,
  cannot change what a video part sees. **Would break if:** an image-looking line changes state a
  video path reads (a shared flag, the key loop's timing). D-289 accepts it; the next release that
  touches a video item runs those parts again.
- **Assumed:** rustfmt's layout: a statement ends its last line with `;`, `,` or `}`, `} else {`
  stays on one line. **Would break if:** a hand-formatted file splits otherwise: the piece then
  grows to the next such line, which errs toward running a part, never toward a skip.
- **Assumed:** no raw string or `'"'` character literal holds a bracket in the five files (checked
  2026-11-11: none). **Would break if:** one is added: the depth count drifts and the pieces after
  it are cut wrong.

## How to verify
```
SELFTEST=1 python -I scripts/video-test.py
DRY=1 SINCE=v0.6.83 python -I scripts/video-test.py | grep -E 'touched items|names video|: runs'
```
Results (2026-11-11): SELFTEST 15 / 15 PASS (journal 0291's four, an image and a video arm of a
large function, an image field of a struct literal beside a video one, an image and a video
config arm, a statement under a comment naming video, a doc comment, a test, an image and a
video section's key, an import). DRY on v0.6.83..HEAD: 1 part runs (`containers`, scan.rs's
`is_listed`); journal 0291's function rule picked 21 on the same range.
