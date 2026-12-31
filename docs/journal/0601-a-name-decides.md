# 0601 - A name decides, and nobody looks inside

- **Date:** 2026-12-31
- **Commits:** b220ecf0 (programs), 52c02140 (files), f3348b5b (the Windows test), f971c5e2 (the list), and the one that sets
  the version to 0.8.9
- **Tier:** 2
- **Tasks:** T-640, T-641, T-642
- **Decisions:** D-531, D-532
- **Done when:** each repair has a test that failed on the code before it or was seen at work, and the gate is green

> Plain English. auditer looked at 0.8.8: 28 of 29 repairs hold, and four places needed a little more.

## What + why
**The default app goes by the name on every desktop.** 0.8.8 gave the default app only files with the name of a picture or a
video, because a desktop goes by the name. GNOME and KDE do. On a desktop that `xdg-open` does not know, sway for one, it asks
what is in the file instead, and then the name says nothing about the program that starts. So blik does not leave the question
to `xdg-open` any more. It looks up the kind of file for the ending, asks which program is set for that kind, and starts it.
A side effect: the message names the program now, "opened a.jpg in Loupe".

**The rules for shells are rules now.** The check for `[open_with]` knew the plain spellings: `-c` alone, `cmd /c`. Options
can be written together (`-ce`), others can stand in between (`sh -c -e {path}`), and `env -S` hides a whole command in one
word. The new check reads the words one after the other the way the programs do. 42 of the 45 new examples in its test went
through the old one. It also knows `ssh` and `swaymsg exec`, which paste all words into one line for a shell.

**A copy asks the open file, not the name.** Sidecars that are links were left out by a look at their names, and then the
picture was copied, which takes a while. A name can change in that time. Now the sidecar is opened with "not through a link",
and the system itself says no. The move to another disk had the same gap: it looked, and copied after that.

**The Windows test puts things back without administrator rights.** The shell that reaches the PC has all rights, and it started
the test's script from a folder that normal programs may write. It starts it as a normal user now, waits for its answer and
compares the account as before. The folder is deleted by `rd`, which removes a link to a folder and leaves the folder alone.

**It also left an Edge behind at each run, since 2026-12-29.** When the last window of a browser with a profile of its own goes,
Edge starts itself again without a window, to be quick the next time. That one took its home from the test, so it kept files in
the folder of the test, and the folder could not be deleted. The test never looked whether it was gone. It does now, and fails
if not; that is how this came to light. The profile says that nothing is started for later, and at the end each Edge that names
the folder in its line is ended. The folder has a new name, because in the old one such an Edge is still at work.

**"Open with..." opens at its full height** (T-640). The list took its height from the box around it, and the box from the list
of the frame before: 22 pixels more with each frame, and no more when nothing moved. The collection of GUI lessons had it.

**The Mac version builds without a warning** (T-641): one function that macOS does not need is left out there.

**Seen by hand on the package,** on sway without a screen, with the real `xdg-open` and made programs: a Java archive called
`a.jpg` starts Java from 0.8.8 and the program for JPEG from 0.8.9. A default that no menu shows is started; one that needs a
terminal and a kind without a program are said in words, and nothing starts.

## Concepts explained
- **`O_NOFOLLOW`:** a word to the system when a file is opened: if the last part of the path is a link, refuse. Look and open
  are one step then, so nothing fits in between.
- **Enum with a word for each way (`Reads`):** instead of four yes-or-no values that belong together, one value that can only be
  one of four things. A new interpreter is one line in a table.

## Key files walked
- `crates/blik-core/src/open_with.rs` - `settle`, `default_app_in`, `kind_in`, `text_fault`.
- `crates/blik-core/src/os.rs` - `open_no_link`; `fileops.rs` - `copy_companion`, `copy_then_remove`.
- `crates/blik/src/app/exports.rs` - the worker that asks for the program; `list_box.rs` - one line.
- `scripts/windows-test.py`, `scripts/windows-drive.ps1` - `put_back`, `-Back`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a program that is set for `image/jpeg` shows pictures. **Would break if:** somebody set one that runs them;
  that is the user's own setting. **DESIGN bet:** D-531.
- **Assumed:** `xdg-mime query default` goes by the kind alone. It does in xdg-utils 1.2.1, read in its source for every
  desktop.
- **Assumed:** what a test clears away is gone. It was not for three days, and only a check of the result said so. Every `rm`,
  `rd` or `Remove-Item` of a test needs a look afterwards.
- **Assumed:** the table of interpreters covers what people write into `[open_with]`. **Would break if:** a program that blik
  does not know hands its words to a shell. **DESIGN bet:** D-532.

## How to verify
- `cargo test -p blik-core --lib -- a_shell_never_reads the_default_app xdg_open_is a_companion copy_then_remove`
- `cargo test -p blik -- a_long_list_opens`
- In a folder with a picture: `o`, then "default app". The line below names the program; `xdg-mime query default image/jpeg`
  agrees.
- `just windows-test --cut bin` and `--cut links`: the run breaks off, and the account is as it was.
