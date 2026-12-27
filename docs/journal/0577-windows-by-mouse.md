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

## Concepts explained
- **`#[cfg(windows)]`** in front of a function: the compiler leaves it out on Linux. What stands behind it is therefore
  not checked by a build here; `just windows-build` compiles it in a container.
- **`ShellExecuteW`**: the call behind a double click in the Explorer. Rust reaches it through `extern "system"`, and
  the compiler cannot check what is on the other side: hence `unsafe`, with the reason beside it.

## Key files walked
- `crates/blik-core/src/os.rs` - `tool`, `install`, `explorer`: what differs between the two systems.
- `crates/blik-core/src/clipboard.rs` - `pixels`: the picture upright, as the clipboard takes it.
- `crates/blik-core/src/open_with.rs` - `default_apps`: the last entries of the list, one on Linux, two on Windows.
- `crates/blik/src/style.rs` - the test that finds a program started beside `os::tool`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** people on Windows want the pixels, not the file. **Would break if:** somebody pastes into a folder or a
  mail and finds nothing. **DESIGN bet:** D-514.
- **Assumed:** the clipboard keeps the picture after blik has closed; Windows owns it once it is set.

## How to verify
`just windows-test`: the parts `edit` and `words` read the clipboard, `edit` waits for Windows' question.
