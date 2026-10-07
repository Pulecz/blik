# 0074 - Resume: bare `blik` reopens where you were (T-012)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-088 (owner ruling 2026-10-07)
- **Done when:** restart restores folder + cursor, opt-out key; tests on the session file, the
  config keys and the refusals; GUI proof by the owner (H-23).

> Plain English for an owner who does not read Rust fluently.

## What + why
Until now `blik` with no argument was a usage error. It now reopens the last folder at the
last image. `blik DIR`, or a folder opened from the tree, returns to the image you last had
there. A file named on the command line always wins.
- blik writes one small file, `session.toml` in the state folder, when you switch folders and
  when the window closes; never on each step.
- `[session] resume = false` turns all of it off: nothing is read or written, and bare `blik`
  is a usage error again.
- `[session] remember` (default 50) caps how many folders keep their last image.

Images are remembered by their name relative to the folder. A folder opened with its
subfolders (`-r`) can then return to an image inside a subfolder; bare `blik` reopens it
with `-r` too. When the remembered image is gone (moved, renamed, trashed), the folder opens
at its first image.

## Concepts explained
- **`on_exit`.** eframe calls this once when the window closes, however it closes (q,
  Escape, the compositor's close button). blik saves the session there.
- **Atomic write.** The file is written under a temporary name and then renamed over the old
  one. A crash mid-write never leaves half a file; a broken file reads as "nothing
  remembered" instead of stopping the viewer.

## Key files walked
- `crates/blik-core/src/session.rs` - `Spot` (folder + relative file), `Session::remember`
  (newest first, capped), `load` / `save`. Modelled on `recent.rs`.
- `crates/blik-core/src/config.rs` - `[session] resume`, `remember` (strict; unknown keys warn).
- `crates/blik/src/main.rs`:
  - `main`: a bare start reads `last`; a folder start looks up its file.
  - `App::load_dir`: remembers the folder being left and opens the new one at its file.
  - `App::note_session`; `on_exit`.
- `crates/blik/tests/cli_session.rs` - the three refusals: nothing to resume, the last folder
  is gone, resume is off.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** writing a few hundred bytes on every folder switch costs nothing measurable.
  **Would break if:** the state directory sits on a slow network home; the write would then
  delay the folder switch. The error path only prints to stderr.
- **Assumed:** remembering by relative name is enough. **Would break if:** a folder holds
  two copies of an image under one relative name - impossible on one filesystem.
- **Assumed:** a playlist of files from several folders is remembered under the shown file's
  own folder. **Would break if:** someone expects bare `blik` to rebuild the playlist - it
  reopens that file's folder instead. **DESIGN bet:** D-088.

## How to verify
- `make test`: `session::tests`, `config::tests::session_section_defaults_parses_and_warns`,
  `tests/cli_session.rs`.
- Owner (H-23): open a folder, move to an image, quit, run bare `blik`; open another folder
  from the tree and come back; `resume = false`.

## Owner test (H-23, 2026-10-07)
Bare `blik` reopened PHOTOS at the image left there; `blik DIR` and a folder reopened from the
tree returned to it; `--config` with `resume = false` printed "no file or directory given
([session] resume = false)". Tagged v0.6.15 -> f235dd5.
