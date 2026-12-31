# 0600 - What ends, and what a shell never reads

- **Date:** 2026-12-31
- **Commits:** 4e0a1a64, d9ec4c5d (packages and the Windows test), and the one that sets the version to 0.8.8
- **Tier:** 2
- **Tasks:** T-639
- **Decisions:** D-530
- **Done when:** each repair has a test that failed on the code before it or was seen at work, and the gate is green

> Plain English. The second part of what auditer found in what came after 0.7.0: programs, lists, work that went on for ever or
> piled up, and what builds and tests blik.

## What + why
**A shell never reads the name of a file.** `["sh", "-c", "tool {path}"]` in `[open_with]` pasted the name into a command, and a
name can hold one. blik takes such an entry no more and says what to write: `["sh", "-c", "tool \"$1\"", "sh", "{path}"]`. The
settings window, `[links] program` and the entries of other programs go through the same function (`open_with::text_fault`). It
goes further than the finding: `cmd /c` and PowerShell without `-File` put all their words together into one text, so `{path}`
is refused behind them even as a word of its own.

**A list on the command line is a file, or what the user connected.** `--playlist=FILE` and `--clip-screens` read whatever lay
there: a pipe in a folder held blik before its window came, and a file of many gigabytes was read whole. Now both go by the same
rule as every other text, 64 MB at most. `--playlist=<(command)` and `/dev/stdin` still work: there the user made the pipe.

**A picture that is gone was tried.** Sorted by sharpness or by colour, a list with a missing file started one pass over the
folder after the other. The pass now notes that it was there. When a file of that name comes back, it is read.

**Passes do not pile up.** Each time the grid scrolled, four new threads began to read names and sizes, while those of the page
before were still at their file; a video asks ffprobe, which has ten seconds. Now all passes of one kind share sixteen places,
and a pass that nobody wants any more gives up its place in the queue at once. Sixteen and not four, so a server that does not
answer holds up its own files and not those of the next folder. The first test of it was blind: it passed with the
bound taken out, because a pass that is dropped at once never comes to a file. It waits now until every thread is at its file
or in the queue.

**Renames on a Mac.** For each of a thousand renamed files blik looked through all thousand. It looks once now.

**One answer to "is it an address".** libmpv got a file by its bytes, and the login was given by a text made from them. A name
that is no UTF-8 can read like an address in that text. The question is asked once, on the bytes.

**macOS looks for the JPEG XL library beside blik alone.** `/usr/local/lib` belongs to whoever installed Homebrew.

**Tests write where nobody waits.** Some fifty tests made their folder in the shared temp folder under a name with the number of
the program in it. Each test program has one folder of its own now, for its user alone, with a random name (`temp_root.rs`); a
test finds any other use of the temp folder.

**The packages and the Windows test** are in the commit after this one. openSUSE's image is asked for its exact number first,
built from by that number, and named in the release. The Windows test writes down what it changes in the account before it does,
and puts it back when it ends, when it fails and when it was ended from outside; it compares before and after in every run.

## Concepts explained
- **`Condvar::wait_while`:** a thread sleeps until somebody changes what it waits for. Here: until a place is free or its pass
  was dropped. Whoever changes that has to take the lock first, or the sleeper could miss it between its look and its sleep.
- **`OnceLock`:** a value made by the first who asks. All tests of a program run in threads of one program, so one folder is
  enough, and the first test makes it.
- **`atexit`:** the C library calls the function when the program ends, so the empty folder goes. Rust's test runner has no hook
  of its own for that.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the first word names the shell, or `-c`, `-e` and their like say that a text follows. **Would break if:** a
  program reads a command from an option blik does not know (`--exec "tool {path}"`); it is let through as before.
- **Assumed:** nobody needs `{path}` behind `cmd /c`. **Would break if:** somebody copies with it; a script with
  `powershell -File` does the same, and blik says so.

## How to verify
- `cargo test -p blik-core --lib -- a_shell_never_reads a_list_comes_from do_not_pile_up a_file_that_is_gone no_test_writes`
- `IPC=fresh python -I scripts/ipc-test.py`: "one pass is enough for a file that is gone".
- `just windows-test --cut bin` and `--cut links`: the run breaks off, and the account is as it was.

