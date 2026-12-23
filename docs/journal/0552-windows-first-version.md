# 0552 - blik on Windows, the first version

- **Date:** 2026-12-23
- **Commits:** 875b040 (the design), this commit
- **Tier:** 2
- **Decisions:** D-451
- **Tasks:** T-541, T-542

## What + why
blik now compiles for Windows from the same source, and `just windows-build` makes `blik.exe` here in about a minute, in a
container. On the Windows PC it opens a folder, steps, shows the grid and the tree, moves a file to a numbered folder, undoes
that, and keeps its settings. DESIGN 47 says what it leaves out. Linux runs the code it ran before.

The spike (S18) had only switched things off. Here each of them has an answer:
- `crates/blik-core/src/os.rs` holds what the two systems do differently: the home folder, a name as bytes, whether two looks
  saw the same file, private files, the drives, the terminal, a small message window.
- The folder watch is in a file of its own, `watch/inotify.rs`, moved and not changed; Windows gets `watch/none.rs`, which says
  once that a folder is not followed.
- Settings are in `%APPDATA%\blik`, the undo log and the rest in `%LOCALAPPDATA%\blik`.
- It draws with DirectX 12.

**The white OpenGL window of S18 is explained:** the PC had no screen at all. exarch gave it a virtual one since, and the same
driver now draws every picture through `renderer = "glow"`. Videos on Windows need no other way of drawing than on Linux.

## Concepts explained
- **`#[cfg(windows)]`**: the compiler leaves the marked code out on every other system. A mistake in it shows only when somebody
  builds for Windows, so a change to files or paths needs `just windows-build` too.
- **`extern "system"`**: how Rust names a function of Windows itself. Three are used; no library was added for them.
- **A move without overwriting**: a hard link under the new name, then the old name goes. The link fails if the name is taken.
  NTFS can do this as well as Linux' file systems.

## Decision ledger
- **Assumed:** the folder with the settings is closed to other users, as Windows sets it up. blik does not check it. Breaks if:
  somebody opened it.
- **Assumed:** a file's birth and size tell whether blik's own event log was moved away by another blik. Breaks if: two logs are
  born in the same 100 ns; the line then goes to the older file.
- **Risk:** no suite of a release runs there. T-547 is the first one.
- **Risk:** the program is not signed. Smart App Control, where it is on, stops it (T-548).
- **Trap:** egui makes a "cut" of Shift+Delete on Windows and sends no key, so "delete for good" did nothing. The GUI lessons KB
  had the sentence; without it nobody would have looked.
- **Trap:** a video opened by name was called a picture of unknown format. It is called a video now, on Linux too, in a build
  without videos.
- **Rejected:** a file number of 0 where Windows gives none (S18's patch): any two files would be the same one.

## How to verify
`just windows-build`, then the program on a Windows PC. Linux: `just test`, `just test-minimal`, `just clippy`, `just
clippy-features`.

## GUI KB feedback
The lesson on egui's clipboard keys held on eframe 0.38.1: `is_cut_command` takes Shift+Delete on Windows. What worked: map the
Cut event back to the chord only while Shift is down in the frame's input, so a missed Shift deletes nothing.

## What this unlocks / next
T-543 videos, T-544 a folder that is followed, T-545 the missing formats, T-546 undo out of the Recycle Bin, T-547 a test a
release can run, T-548 how people get it, T-556 the white flash of a new window.

