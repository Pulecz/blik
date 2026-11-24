# 0392 - the list follows its folder (T-326)

- **Date:** 2026-11-24
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-349 (as built), the plan's R9, D-056 (RAW companions), D-107 (file work off
  the window thread)
- **Done when:** unit tests on a generated folder (a file added, removed, renamed, a burst of
  500 added); a headless check that a picture copied into the open folder shows in the grid
  within a second with the shown picture unchanged; a folder on a mount without events is
  named as not watched; `[files] watch` turns it off.

> Plain English for an owner who does not read Rust fluently.

## What + why
Until now blik's list changed only by blik's own keys. When another program added pictures to
the open folder (a camera import, a download, a script), they showed only after the folder was
opened again. When another program deleted one, blik still listed it and said "cannot open"
when you reached it.

Now the list follows the folder:
- A picture another program writes, or moves into the folder, joins the list in its sort
  place.
- A file it deletes or moves away leaves the list, and its mark goes with it.
- A rename inside the folder keeps the picture where it is, with its mark.
- The shown picture never moves. If the shown one is deleted, the next one takes its place,
  as after a trash.

The status line says what happened: `the folder changed: 3 new, 1 gone`.

A folder on sshfs (every FUSE mount), NFS, SMB, 9p, Ceph or AFS is not watched. Changes made
on the server send no event to this machine, so the list would follow only some changes. The
status line says so when the folder opens: `... (not watched: an sshfs or other FUSE mount)`.
`[files] watch = false` turns the watch off everywhere.

Loupe is the closest tool and was read from its own repository. It does the same with GLib's
directory monitor: insert in sort order, remove by path, a rename as remove plus insert. blik
keeps a renamed picture's mark, which Loupe has no marks to keep.

## Concepts explained
- **inotify.** The Linux kernel can tell a program when files in a folder change. blik asks it
  directly through libc, the C library binding blik already uses, so no new crate (the plan's
  R9). A small thread waits on the kernel's events, so the window thread never waits.
- **Why "written and closed", not "created".** A copy is created first and then filled. If
  blik took the file at its creation, it could decode half a picture. It waits for the kernel's
  "closed after writing" event, or for a move into the folder, which arrives whole.
- **Batches.** A camera import of 500 pictures sends 1000 events. The thread waits until the
  folder has been quiet for 100 ms, or at most 500 ms, then sends one batch, so the list
  changes once instead of 500 times. The unit test's 500 copies arrive in a few batches.
- **Not counting twice.** blik's own moves, trash, undo, F2 renames and datefolders run on a
  worker thread, and blik updates its list when the worker ends. The kernel reports those
  files too. While such a run is on, the watch's batches wait. When they are read, the files
  are already where blik put them, so nothing changes.
- **Another list.** The list now counts how often it was replaced. A watch remembers the count
  it started with, and stops when the count moves. That covers every way a new list comes: the
  tree, a book, the socket, a drop.
- **"Not watched".** `statfs` tells which kind of file system a folder is on. blik knows the
  numbers of the kinds that send no events for changes made elsewhere.

## Key files walked
- `crates/blik-core/src/watch.rs` (NEW): `FolderWatch` (the thread), `Change` (a batch),
  `apply` (a batch into the playlist), `eventless_mount`, and nine unit tests.
- `crates/blik-core/src/playlist.rs`: `insert_fresh`, `generation`.
- `crates/blik/src/folder_watch.rs` (NEW): `start_watch`, `poll_folder_watch`, the
  overflow's rescan, the status words.
- `crates/blik/src/list_filter.rs`: `follow`, so the filter's hidden pictures follow too.
- `crates/blik-core/src/config.rs`, `default-config.toml`: `[files] watch`.
- `scripts/chrome-test.py`: the T-326 case, with an sshfs mount made by the test itself
  (`sshfs -o passive` over a local `sftp-server`, no network, no root).
- `docs/unsafe-inventory.md`: twelve new rows for the libc calls, each with its SAFETY note.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a folder being filled is welcome to grow the list while you look. **Would break
  if:** a cull session in a folder a camera is still writing into feels unsteady; then the
  owner may rule the default off. **DESIGN bet:** D-349.
- **Assumed:** the window thread's cost per batch is small. **Would break if:** a burst of
  thousands lands in a list of 100000; each new picture is one insert that moves the list (DESIGN
  38.3). Then a merge in one pass replaces the inserts.
- **Assumed:** a changed picture needs no reload. **Would break if:** someone edits the shown
  picture in another program and expects blik to show the edit; blik's `[open_with]` path
  reloads, an outside editor does not.

## How to verify
- `just test` (735, nine in `watch::tests`: added, removed, renamed and a `.part` download
  renamed, a burst of 500 in at most ten batches, a recursive tree with a new subfolder and a
  dot-folder left out, the folder moved away, the shown picture kept, a rename's mark kept, a
  filter's held pictures and the RAW pairs, the event reader, the mount kinds), `just
  test-minimal` (594), both clippy runs and `just fmt-check` clean, `just unsafe-check` clean.
- `python -I scripts/chrome-test.py`, 111 of 111 in 27.6 s on desktop. The T-326 case:
  - blik starts on c.png of a, c, e. The grid shows 3 cells and `blik: watch ready 1 folder`.
  - b.png copied in: it joins in 99 ms by the line's clock, the grid settles with 4 cells, and
    no other picture is shown.
  - a.png deleted: it leaves, and the grid settles with 3 cells, c.png still shown.
  - `[files] watch = false` starts no watch.
  - A folder on an sshfs mount the test makes: `blik: watch off: not watched: an sshfs or other
    FUSE mount`.
