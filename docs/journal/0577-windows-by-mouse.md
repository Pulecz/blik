# 0577 - Windows: the clipboard, open with, and a test with a mouse

- **Date:** 2026-12-27
- **Commits:** the commits of T-619 and T-616, each adds its part here
- **Tier:** 2
- **Decisions:** D-514
- **Done when:** a picture and its path are on the clipboard of Windows after ctrl+c and ctrl+shift+c, and open with asks
  Windows (T-619); every part of the list in T-616 has a step that fails when it is broken, on the zip that goes out

## What + why
**The four repairs** (T-619). The Windows version was tested with 123 steps in December and called complete but for four
named things. The steps used what the test could press. Reading the code for a wider test showed three things that could
not have worked there at all, because they start programs that only Linux has, and one that would have looked bad: a black
window for each video whose length is asked. Nobody had pressed ctrl+c.

The clipboard needs no new package: `arboard` is in blik through eframe. It is named in `Cargo.toml` for Windows because
eframe's own way (`ctx.copy_image`) does not say whether the copy worked, and blik's rule is to say so.

Open with starts a file by its name on Windows: `x.bat` is run, whatever is in it. blik opens a file by what is in it, so
a picture could carry such a name. The two entries that ask Windows refuse a name that is not a picture's or a video's.

**The test learned the mouse** (T-616). It was 123 steps of keys in one row, and the first that failed ended it. Now it
has 17 parts that each begin with their own copies of the pictures and with no settings, so one that fails says nothing
about the next. The driver on the PC clicks where blik says its buttons are (`blik: toolbar compare at 733,2,34,22`),
types, holds a button, drags, turns the wheel, reads the colour of the screen, the clipboard and the window's icon, and
runs the commands without a window. What counts is what is on the disk, on the screen or on the clipboard afterwards. A
part that fails leaves a picture of the screen.

Before the PC was free, the steps were played on Linux by a small stand-in in the headless rig. It found several wrong
expectations of mine (what the menu of a picture holds, which side compare shows first, an undo pressed while the rename
was still running), which would have cost the booked time on the PC.

**What the PC said** (Windows 11, build 26300, 2026-12-27). Of the four repairs the clipboard worked at once, with the
pixels and with a path that holds a blank and a letter outside ASCII. "Another app, Windows asks" did not: the verb
`openas`, the one usually named for it, comes back with "no program belongs to this kind of file" there.
`SHOpenWithDialog`, the documented call, shows the question but does not return until it is answered. `rundll32
shell32.dll,OpenAs_RunDLL` asks at once. The default app opened the picture in Photos.

Each of the 17 parts was then run with one step put wrong (`--break`), and each failed there, at that step.

One of the first four whole runs failed at an older step: the undo of a turned picture was refused, "the destination is
in use by another process". Read, not caught in the act: my own test read that file in a loop, with a reader that lets
nobody move it, from the moment the key was pressed. It now waits for blik's word that the undo is done, and shares the
file. Six runs of that part and one of everything passed since. What it showed about blik is good: the picture stayed as
it was, blik said why, and the undo can be pressed again.

The last run, on the zip `blik-0.8.3-windows-x86_64.zip`: 385 steps in 17 parts, 99 seconds with the unpacking, of 120
allowed. Not tried there: the choice of a program in Windows' own question, and a crop or a cut of a video (no ffmpeg on
that PC; its message is checked).

**The other packages.** Their recipes were as old as 0.7.0: no `man blik`, and nothing about `desktop-file-utils`, which
the pick of another icon needs. All five were built from a throwaway repo tagged v0.8.3 on testpc, two at a time, and
each showed a picture and played a clip in a fresh container, on Wayland and on X11: Fedora 630 s, Debian 13 with Ubuntu
26.04 714 s, openSUSE 548 s, Debian testing 695 s, Nix 408 s, 27 minutes for all. That tree was the one before the
repair of "Windows asks", which only Windows compiles.

**The Arch package.** `just build` 309 s with its 1,194 tests, namcap with the seven warnings it always has, and testpc's suites
on it: 1,084 checks, no failure, 233 s by the clock.

## Concepts explained
- **`#[cfg(windows)]`** in front of a function: the compiler leaves it out on Linux. What stands behind it is therefore
  not checked by a build here; `just windows-build` compiles it in a container.
- **`ShellExecuteW`**: the call behind a double click in the Explorer. Rust reaches it through `extern "system"`, and
  the compiler cannot check what is on the other side: hence `unsafe`, with the reason beside it.

## Key files walked
- `crates/blik-core/src/os.rs` - `tool`, `install`, `open_by_kind`, `ask_for_program`: what differs between the two systems.
- `crates/blik-core/src/clipboard.rs` - `pixels`: the picture upright, as the clipboard takes it.
- `crates/blik-core/src/open_with.rs` - `default_apps`: the last entries of the list, one on Linux, two on Windows.
- `crates/blik/src/style.rs` - the test that finds a program started beside `os::tool`.
- `scripts/windows-test.py` - `PARTS`, `BREAKS`; `scripts/windows-drive.ps1` - what each step does on the PC.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** people on Windows want the pixels, not the file. **Would break if:** somebody pastes into a folder or a
  mail and finds nothing. **DESIGN bet:** D-514.
- **Assumed:** the clipboard keeps the picture after blik has closed; Windows owns it once it is set.

## How to verify
`just windows-test`: the parts `edit` and `words` read the clipboard, `edit` waits for Photos, `words` for Windows' question.
