# 0603 - One word or two

- **Date:** 2027-01-01
- **Commits:** 007f8b74 (the program), 7f9ce8dd (the Windows test), and the one with the version 0.8.11
- **Tier:** 2
- **Tasks:** T-644
- **Decisions:** D-534 (out before the stamp); D-533 is carried on
- **Done when:** each of auditer's four rows has a test that failed before it or was seen at work, and the gate is green

> Plain English. auditer looked at 0.8.10: all five old rows are closed, and four small ones were open. They are repaired here,
> and with that blik goes out, before auditer has read these repairs.

## What + why
**An option and its value are one thing, in one word or in two.** `flatpak run --command=sh APP -c {path}` was refused, and
the same with `--command sh` was taken. The check knew only the one spelling. `podman run --entrypoint sh` was the same.
Beside that, `env` as the value of an option was read as if its own words came right behind it, and a window title called `sh`
made the check take the real shell after it for a script. Of 160 example lines that have to be refused, 0.8.10 let 14 through.
Of 60 that have to be taken, it refused two. Nobody has such an entry in real life; the check says now what it was meant to
say.

**A PNG copy is deleted only when nothing about it changed.** With `copy = "png"` a program gets a PNG, and when it is closed
without a save, blik deletes that PNG. "Without a save" meant: the file has the time it had. A program can save and set the old
time again, and some do so on purpose. Now the size and the time of the last change of any kind are asked too. When they differ,
the PNG stays and the message says so.

**The time of a moved file is set on the open file.** A move to another disk copies, and the copy gets the time of the original.
blik set it by the name, after the copy was closed. Whoever may write into that folder could put a link there in between, and
another file would have got the time.

**The Windows test believes only its own folder.** It keeps notes there of what it has to put back in the account, in a folder
whose name never changes, so that a run that was broken off can be cleaned up. Another account on that PC could have made that
folder first and written its own notes. Now the folder is made closed to others, one that is not made so is left alone, and the
notes may name only the values that the test changes.

## Why it goes out now
Four times in a row a look found something small in the repairs of the look before. Each was right, and each was smaller than
the last. Waiting until one finds nothing has no end that can be named. So the order is turned round (D-534): this version
goes out, SECURITY.md says what has not been read, and the stamp comes with a later one.

## Concepts explained
- **File handle and file name:** a name is asked anew each time it is used and can lead to another file each time. An open
  handle stays with the file it was opened on.
- **Inode number:** the number a file has on its disk. Two names with one number are one file. A folder that is mounted over the
  network may hand out the numbers itself, and then they need not last.
- **Access list, protected:** on Windows a folder takes the rights of the one above it unless its list is marked as protected.

## Key files walked
- `crates/blik-core/src/open_with/words.rs` - `GIVES`, `text_fault`, `Reader::read`; `in_two_words` in the tests.
- `crates/blik-core/src/open_with.rs` - `after_close`, `Closed`; `os.rs` - `left_alone`; `app/exports.rs` - `PngBack::was`.
- `crates/blik-core/src/fileops.rs` - `copy_opened`.
- `scripts/windows-drive.ps1` - `Ours`, `BinKey`, `PutBack`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a file that nobody touches keeps the time of its last change. **Would break if:** a server sets it later than the
  write: then an unsaved PNG stays with a message, a nuisance and no loss. On a folder mounted over ssh two
  files kept size, both times and number for 3.5 minutes.
- **Assumed:** only `--command` and `--entrypoint` name a program and have something else behind it. **Would break if:**
  another program has such an option by another name: then an entry with it is read as if the words were the shell's. **DESIGN
  bet:** D-533.
- **Assumed:** people who install an early version read what SECURITY.md says at its top. **DESIGN bet:** D-534.

## How to verify
- `cargo test -p blik-core --lib -- words:: a_png_that_was_touched a_move_to_another`
- In `config.toml`: `[open_with]` with `x = ["flatpak", "run", "--command", "sh", "APP", "-c", "{path}"]`. blik says at the
  start that the entry is skipped.
- `just windows-test --cut bin` and `--cut links`: the run breaks off, and the account is as it was.
