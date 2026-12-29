# 0583 - Files cut off or wrongly reported

- **Date:** 2026-12-29
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-019 (nothing is overwritten)
- **Done when:** each of the entries 8, 9, 12, 13, 14, 17 and 21 of the read of 2026-12-27 has a test that fails on 0.8.3,
  and the same mistake was looked for elsewhere (T-622)

## What + why
The second seven of the 33 faults. Here blik leaves half a file under the name of a whole one, or says something about a file
that is not so.

| entry | what went wrong | test | before | now |
|---|---|---|---|---|
| 8 | a quit ended an export in the middle | `a_stopped_run_finishes_what_it_has_begun`; `ipc-test.py`, part `quitting` | 2 to 6 of 8 files (the friend's count) | green; `quitting` not run yet |
| 9 | a copy that could not be written whole stayed | `tests/disk_full.rs` | `b.jpg` and `config.toml`, cut | green |
| 12 | `blik check` called whole pictures damaged | `a_picture_over_the_limit_is_not_called_damaged`, `a_video_is_not_checked` | "1 damaged", exit 1 | green |
| 13 | `blik -r check DIR` looked at DIR alone | `a_flag_before_a_command_is_refused_with_where_it_goes` | exit 0 | green |
| 14 | `~/keep` was a folder named `~` where `HOME` is not set | `tests/no_home.rs` | no home folder found | green |
| 17 | one folder that cannot be made ended `datefolders` | `a_folder_that_cannot_be_made_fails_its_picture_alone` | `mkdir ...: Not a directory` | green |
| 21 | one disk with an odd name broke Delete everywhere | `parse_mountinfo`'s test; `--selftest-cull` beside such a disk | blik crashed, exit 101 | the disk is named |

## The same mistake elsewhere
- **Entry 8:** a PNG written for another program, and its way back, were cut off as well. Both are waited for.
- **Entry 9:** the config file, by `blik init` and by the first start. Half of one was taken for the user's own at the next
  start. Archives, contact sheets, thumbnails and edits cleaned up already; the test holds the archive to it.
- **Entry 12:** a missing JPEG XL module, a build without a format, an SVG that takes too long or too much memory, and an MP4,
  which is built like a HEIC. All of them are "not checked" now, with the reason. The exit code stays 0: nothing is damaged.
- **Entry 13:** `--config=FILE` was an unknown flag, `--config FILE` was not. Both work.
- **Entry 14:** the list of folders last opened in the tree uses the same function now.
- **Entry 17:** the undo log. When it could not be written, the run ended with an error after the file had moved, and half a
  line made the whole log unreadable: nothing could be undone. Now half a line is cut off again, that one file goes back, and
  the run says what it has moved. The test does it with a full disk.
- **Entry 21:** two decoders of mount tables became one that reads bytes. The folder tree lost all its disks to one odd name.

**A test that failed in every fourth run.** Two tests of the JPEG XL module used one scratch folder, and one emptied it under
the other. The helper that makes such folders puts a number into each name now.

## Concepts explained (Rust / Wayland / GPU / terminal)
**A full disk without a full disk.** The kernel can hold a process to a size for each file it writes (`RLIMIT_FSIZE`). Over it
a write fails just as on a full disk. The limit is the whole process's, so such a test lives in a file of its own under
`tests/`: each of those is a program.

**Stopping by asking.** A thread cannot be ended from outside without leaving what it holds. The workers of an export look at
one shared `AtomicBool` before they take the next picture. The one they are at is finished.

**A panic that is caught.** The `trash` crate stops with a panic at a name it cannot read. `catch_unwind` turns that into an
error. The crate's lock stays broken after it, so Delete works again only after a new start, and blik says that.

## Key files walked
- `crates/blik-core/src/batch.rs` - `run_until` - the stop.
- `crates/blik/src/app/quit.rs` - `wait_before_quit` - what a quit waits for, what a second one ends.
- `crates/blik-core/src/decode.rs` - `DecodeError::Unable` - not tried, and why.
- `crates/blik-core/src/organize.rs` - `apply` - each failure stays with its file.
- `crates/blik-core/src/os.rs` - `below_home`, `mount_field`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a write to a dead network disk ends at some time. **Would break if:** it hangs: a quit then waits with it, for
  a copy as it did for a move.
- **Assumed:** a user without `HOME` has an entry in the password file. **Would break if:** not: `~/x` is taken as written.
- **Open:** part `quitting` of `ipc-test.py` needs a box with a free graphics card; both were busy on the day.
- **Not covered:** the trash itself beside such a disk. Repairing it belongs into the `trash` crate.
- A script that called `blik -r check DIR` gets exit code 2 now and the reason. It never did what it said.

## How to verify
`just test`; `IPC=quitting python -I scripts/ipc-test.py`; `blik -r check .` in any folder.
