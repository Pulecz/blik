# 0542 - The big files split, by moves alone (T-531, D-445)

- **Date:** 2026-12-23
- **Commits:** the proof script and the suites' picker first, then one a file
- **Tier:** 2
- **Decisions:** D-445

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Five files held 31,700 lines. A reader who opens `main.rs` met 12,600 lines and no hint where anything is. This half of the
split only moves whole functions into files named after what they do. No function's text changes, so nothing can behave
otherwise.

That claim is checked, not believed. `scripts/moved-only.py BASE` compares every function before and after: spaces, line ends
and `pub(crate)` apart, the text has to be the same. It names every function that is changed, new or gone, and every line
outside functions that got lost.

**Why `pub(crate)` appears.** In Rust a function without `pub` is seen only in its own file and the files below it. A
function that moved out and is called from elsewhere needs the word; it is still invisible outside the program.

**The suites' picker.** A release runs only the test suites whose files changed. The picker knows the old names, so it now
counts a file that came out of a big one as that one.

**`input.rs`** (3,987 lines): `input/command.rs` 1,694 (what can be done), `input/key.rs` 380 (how a key is written),
`input/keymap.rs` 1,927 (which key does what). `input.rs` keeps 23 lines that name them, so every old path holds.

**`config.rs`** (5,648 lines): `config/theme.rs` 753 (colours), `config/settings.rs` 994 (what can be set), `config/strict.rs`
822 (which keys exist), `config/read.rs` 2,572 (text to settings; half of it tests), `config/write.rs` 480 (what blik writes
there). `config.rs` keeps the search for the folders. The theme files are read into the program by a path relative to the
source file, so those four paths went one folder deeper: the only lines that changed.

**`video.rs`** (5,604 lines) keeps the player's state (234 lines); around it `video/ffi.rs` (the libmpv calls), `mirror.rs`
(what libmpv last said), `calls.rs` (asking it), `start.rs`, `player.rs` (a player in use), `frame.rs` (drawing), `close.rs` and
`stills.rs` (pictures without playing). The struct stays in the parent file on purpose: a private field is seen in its own file
and the files below it, so nothing had to be opened up. One test reads the source text for a rule about OpenGL (T-529); it
reads the four files that draw now.

**`video_tiles.rs`** (3,879 lines) to 2,633: out came `video_tiles/socket.rs` (what a tile answers on its own socket),
`screens.rs` (clip screens) and `pointer.rs` (what a press landed on, when a row wakes). What is left is the tiles themselves
and `tiles_content`, which T-532 cuts.

**`main.rs`** (12,608 lines) to 1,892: the state (`App`), `main` and their few helpers. Everything done with the state is in
`app/`, eighteen files of 162 to 1,512 lines: `args`, `start`, `quit`, `frame` (one pass of the window), `picture_view`,
`video_view`, `strip_view`, `shown` (what stands on the screen), `commands`, `culling`, `edits`, `exports`, `order`, `previews`,
`books`, `folder`, `help`, `selftests`. Each says at its top what it owns.

Two things a plain build did not show. With only the `video` feature on, blik did not compile any more after the video commit:
an import that only the socket code uses was asked for without the socket. `just clippy-features` builds each feature alone and
named it; the imports now carry the feature that uses them. And three new files had the name of another file; the event log
names a panic by file name alone, so `video/frame.rs`, `video/start.rs` and `app/cull.rs` became `render.rs`, `setup.rs` and
`culling.rs`.

## Decision ledger
- **Assumed:** a function whose text is the same behaves the same. Two things could break that: a name that means another item
  in the new file (the compiler finds a missing one, not a different one of the same name), and code that reads its own place
  (`file!()`, `#[track_caller]`): only the log's file names change.
- **Not done:** `git mv` for the history: git follows moved lines with `git blame -C -C`.
- **Kept in one piece:** `struct App` with its 323 fields, `struct Video`, `struct Tiles`: a private field is seen by the files
  below its own.
