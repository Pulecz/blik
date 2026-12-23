# 0558 - Windows: videos, every format, undo from the bin

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Tasks:** T-543, T-544, T-545, T-546, T-556
- **Decisions:** D-456 (amends D-451; DESIGN 47)
- **Disk:** `~/.cache/blik/windows-libs` 0.3 GB (sources, static libraries, two DLLs), made once per change of the list

## What + why
The Windows version plays videos, opens JPEG XL, HEIC, AVIF and comic books, turns a JPEG without loss, follows its folder and
takes a deleted picture back out of the Recycle Bin. What it still leaves out has no meaning there or nobody asks for it.

One thing was wrong on Linux too and is right now: the window's title never named a video, it kept "blik" or the last picture's
name.

## Concepts explained
- **A static library** is copied into the program when it is made; a DLL lies beside it and is opened while it runs. HEIC, WebP
  and libjpeg-turbo are of the first kind. libmpv is of the second, so a start without it still shows pictures.
- **`ReadDirectoryChangesW`** fills a buffer with what happened in a folder. The buffer belongs to Windows until the answer is
  there, so the thread that asked may not end before it took the question back (`CancelIoEx`, then waiting for the answer).
- **A cloaked window** is there, is drawn into, and is not shown. Hiding it the usual way would not do: a hidden window gets no
  frames.
- **The Recycle Bin's notes.** For each deleted file `$Rxxxxxx.png` Windows keeps a small `$Ixxxxxx.png` with the old path. blik
  looks at the names before and after its delete; the new note that names the file is its entry.

## Decision ledger
- **Assumed:** the notes keep their form. It is known since Windows Vista and not documented by Microsoft. Breaks if: a new
  Windows changes it; blik then asks for the whole list of the bin, slower.
- **Assumed:** a file that can be opened while "nobody may write it" is whole. Breaks if: a program writes, closes and opens
  again to go on; the picture is then decoded twice.
- **Risk:** 24 libraries have no package manager behind them. A security hole in one is found by nobody but us.
- **Trap, the worst one:** without the entry's name a lossless turn put the original into the Recycle Bin, then refused to go
  on, because it could not say where the original was. It never shipped: the turns were off until this commit.
- **Trap:** the first check for a white window could not fail. It looked every 50 ms and asked for pure white; Windows fades a
  new window in, so white shows as a lighter desktop. A program built without the cloak fails the check now, 1 start in 1.
- **Trap:** a window of tiles "froze" when the test closed it. The test had closed a hidden window of winit's, caught as the
  program's main window during the start. Two builds went into that.
- **Rejected:** MSYS2's libraries and ready-made ones (D-456).

## How to verify
`just windows-build`, `just windows-test`; with `--break` it must fail. Linux: `just test`, `just test-minimal`, `just clippy`,
`just clippy-features`.

## GUI KB feedback
Held: "a new window is white, cloak it" (lifecycle). Add to it: under OpenGL and DirectX 12 on Intel no white was seen; only the
processor's slow first frame showed it, about 60 ms, blended by the opening fade. A check must count "lighter than before",
from a thread that reads one spot at screen rate. New: `Process.CloseMainWindow` right after a start may close winit's own
"event target" window, which is visible and comes first; the program then hangs. Wait for the title.

## What this unlocks / next
T-548 the zip and how people get it.
