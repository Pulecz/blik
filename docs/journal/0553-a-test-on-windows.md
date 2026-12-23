# 0553 - A test of blik on Windows in one command

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Tasks:** T-547

## What + why
`just windows-test` sends the program of `just windows-build` to the Windows PC and uses it there: open a folder, step, grid,
move to a numbered folder, undo, the Recycle Bin, delete for good, a setting after a restart, and one start each with DirectX
12, OpenGL and the processor. 49 steps in 9 seconds. The steps were written for the first try of the port (journal 0552); kept,
they are what a release can run, since none of the 14 screen suites works without sway.

The tree's header said "in /" for a folder at the top of a drive; it says `S:\` now.

## Concepts explained
- **Two halves:** a program started over ssh has no desktop on Windows. `windows-test.py` here books the PC, sends the files
  and reads the result; `windows-drive.ps1` runs on the desktop, sends the keys and waits.
- **What it waits for:** a title, a file on the disk, or a line that blik prints. No step waits for a time to pass. The one
  pause is the 80 ms that Shift is held, as a finger does.

## Decision ledger
- **Assumed:** nobody uses the PC's desktop meanwhile; it is booked for the run, and keys go out only while blik has the focus.
- **Risk:** the test does not look at the picture. A window that stays white would pass if blik says that it drew, which is
  what S18 saw. A screenshot by hand belongs to a change of the drawing.
- **Rejected:** driving blik through its control socket, as the suites on Linux do. It is not built there, and the keys are
  what has to be tested.

## How to verify
`just windows-test` passes; `just windows-test --break` points key 1 at another folder and must fail at the first moved file.

## What this unlocks / next
T-543 to T-546 have a place for their steps. The run belongs into a release once people get the Windows version (T-548).


## GUI KB feedback
Two citations of the KB point at lines of `main.rs` that T-109's split moved, and `make citations` fails on them:
- lessons/egui.md:234, `main.rs:11472`: now `crates/blik/src/main.rs:1049`.
- lessons/frame-pacing.md:233, `main.rs:2047`: now `crates/blik/src/app/video_view.rs:761`.

