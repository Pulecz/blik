# 0582 - Eight ways a file was lost or mixed up

- **Date:** 2026-12-29
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-517 (an edit through a link), D-019 (nothing is overwritten)
- **Done when:** each of the entries 1, 2, 3, 5, 6, 7, 28 and 31 of the read of 2026-12-27 has a test that fails on 0.8.3, and
  the same mistake was looked for elsewhere (T-621)

## What + why
A friend of the owner read all of blik and listed 33 faults. These eight are the worst kind: a photo or its RAW goes away, or
the wrong file is changed. Each one got a test first. It was run on the code of 0.8.3 and failed, then the repair was written.

| entry | what went wrong | test | on 0.8.3 | now |
|---|---|---|---|---|
| 1 | `IMG_1.JPG` was renamed for another one at the target, its RAW was not | `a_name_that_is_taken_there_renames_the_picture_and_its_companions_alike` | `IMG_1 (1).CR2` missing | green |
| 2 | undo took another file from an emptied trash, or said that it had one | `tests/trash_emptied.rs`, five situations | "back from the trash" | green |
| 3 | a list over the socket kept the filter and the rename of the one before | `ipc-test.py`, part `outside` | 5 files in a list of 2; the file renamed | green |
| 5 | `pack --pdf` turned a page twice | `a_decoded_page_is_turned_by_its_exif_once` | 4x2 for 2x4 | green |
| 6 | Enter cut the next picture when the framed one was taken away | `ipc-test.py`, part `outside` | cut to 26x26 | green |
| 7 | a mark went to another picture when names moved up | `a_mark_stays_with_its_picture_when_names_move_up_or_swap`; `outside` | the wrong picture trashed | green |
| 28 | `:` and Delete in one frame trashed a picture | `ipc-test.py`, part `outside` | one more in the trash | green |
| 31 | an edit took the link's place | `an_edit_through_a_link_changes_the_file_behind_it` | the link was a file | green |

## The same mistake elsewhere
- **Entry 1:** two pictures of one name share a RAW (`a.jpg`, `a.png`, `a.cr2`). A move took it with the first and reported a
  failure for the second; a rename planned it twice. It goes with the first. Move, copy and rename now ask one function for
  the name.
- **Entry 2:** the undo of a delete, the same check. A file that is gone for good was also offered for "u retries" for ever, in
  front of every older step; now it is said once and dropped. And the `trash` crate's way back leaves an EMPTY file at the
  photo's place when the trash is on another disk; blik moves the file itself now.
- **Entry 5:** the other way round in a turn and a cut of a PNG: they ignored the turn its EXIF asks for, which the viewer
  shows. Another part of the picture was cut than the one under the frame.
- **Entry 28:** F2's waiting plan and the question about wrong extensions were missing in the same list.
- **Entry 31:** an edit of many: two names of one file turned it twice. It is turned once, both names show the new picture.

## Concepts explained (Rust / Wayland / GPU / terminal)
**Which file is it?** A name says where a file is, not which one. blik now keeps a mark beside the name. In the trash that is
the size and time of the file and of the note beside it; each delete writes a note of its own. In an open folder it is the
inode, the number a file keeps when it is renamed. A folder's listing says it for every file at once, so it costs one listing
in the background, not a question per file.

**A rename has two readings.** The system reports "2.jpg is 3.jpg now". Either another program did it and blik's list has to
follow, or blik did it and the list knows. When both names exist afterwards, only the file's number tells which. All renames
of a batch are applied at once, because in a swap each name is the other's new one.

## Key files walked
- `crates/blik-core/src/fileops.rs` - `TrashId`, `group_dests`, `restore_trashed` - the mark, one number for a group, the
  way back.
- `crates/blik-core/src/cull.rs` - `Miss` - what failed and can be tried again, and what is lost.
- `crates/blik-core/src/edit_undo.rs` - `real_file`, `link_words` - the file behind a link, and what is said about it.
- `crates/blik-core/src/watch.rs` - `Files`, `Change::settle` - whose file a name is.
- `crates/blik/src/folder_watch.rs` - `read_files` - the listing on its thread; no change is taken before it is there.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a file keeps its inode when it is renamed. **Would break if:** the folder is on a FAT card, where it may change:
  a mark then goes where it went before.
- **Assumed:** nothing changes a file's time inside the trash. **Would break if:** a tool does: undo refuses, and the file is
  still in the trash.
- **Risk:** a swap that arrives in three batches loses the mark. It never gives it to another picture.
- **Not covered:** a picture without a RAW that lands beside another picture's RAW of the same name keeps its name, and the two
  then belong together. Names pair, there as everywhere.
- An undo record written to disk by an older blik has no mark and is ignored at the first start.

## How to verify
`just test`; `IPC=outside python -I scripts/ipc-test.py` (17 checks in 6 s; `BLIK=/usr/bin/blik` runs it on the installed one,
where 7 of them fail on 0.8.3).
