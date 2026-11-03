# 0208 - Delete and undo look only at the file's two trash places; a dead mount elsewhere no longer hangs them (T-162)

- **Date:** 2026-11-03
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-218, D-107
- **Done when:** T-162's, as ruled 2026-11-03 (the owner: "Two places only (Recommended)"): a test
  with a FUSE mount that never answers (stdlib, as ds's `scripts/nas_smoke.py`) shows which calls
  hang; blik's trash and restore touch only the home trash and the trash of the file's own mount,
  never another mount; the two real-trash tests pass with the dead mount present.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
On 2026-11-02 a ds test rig left three FUSE mounts on this machine whose server was gone, and
blik's two tests of the real trash hung for good (journal 0198). The same hits a user with an
sshfs whose server went away: the first Delete of a session, or an undo that has to search the
trash by name, never ends. The window stays up (file work runs off it, D-107), but that Delete
and every file job after it wait.

The new test (`just dead-mount-test`) mounts a filesystem that answers the kernel's first
message and nothing after it, so anything that looks at that mountpoint waits for good. It ran
each trash call alone with a 5 s limit:
- the `trash` crate's `trash_folders()` and `list()`: hang. Both look for a trash folder on
  every mount of the machine, which means a stat of every mount point;
- the crate's `delete()`: returns. It works out the file's own mount from the mount table as
  text and touches nothing else; its `restore_all()` touches only the item's own paths (read in
  its source, and it returns inside blik's probes after the fix);
- blik's trash with its item id, blik's undo by name, and both real-trash tests: hung, because
  blik called the two hanging functions.

Now blik works out the places itself, as the XDG trash spec gives them: the home trash, and on
the file's own mount `.Trash/<uid>` and `.Trash-<uid>`. The file's mount is the longest mount
point in /proc/self/mounts (read as text) that the file's path starts with, so no other mount
is touched. With the dead mount present all five blik checks pass. A file that is itself on
the dead mount still waits; that is the written limit (D-218).

The first run of the test hung for ten minutes: a probe killed at its limit could not die (see
the concepts below), and the dead mount stayed up until the session aborted the connection by
hand (POSTMORTEM 2026-11-03). Each probe now gets its own mount, aborted at its limit.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Why a dead network mount hangs a program:** asking the kernel about a file on a FUSE mount
  sends the question to the filesystem's server and waits for the answer. A server that is gone
  but whose connection is still open never answers, and the wait has no time limit.
- **Why SIGKILL did not end the probe:** once the server has read a request, the kernel waits
  for its answer without letting a signal cut in, to keep the filesystem consistent. Only an
  answer or ending the connection (writing to `/sys/fs/fuse/connections/N/abort`, allowed for
  the user who mounted) releases it.
- **Reading the mount table as text:** /proc/self/mounts lists every mount, one per line, with
  spaces in paths written as `\040`. Reading this file asks no filesystem anything, so it never
  waits on a dead mount; `stat` of a mount point does.

## Key files walked
- `crates/blik-core/src/fileops.rs` - `trash_places`, `mount_of`, `canonical_or_parents`,
  `untrash` reading the `.trashinfo` files named like the file in those places, a unit test.
- `crates/blik-core/tests/trash_dead_mount_probes.rs` - the five probes, `#[ignore]`d.
- `scripts/dead-mount-test.py`, `just dead-mount-test` - the dead mount and the runs.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the trash crate's `delete()` keeps using only the file's mount and the home trash.
  **Would break if:** a crate update walks the mounts on delete; `just dead-mount-test`'s
  `crate_delete` probe then hangs and fails.
- **Assumed:** a trashed file's info names its absolute path (the crate writes it so). A relative
  one (another program's trash on a removable drive) is read relative to the file's mount.
- **Risk:** a file on the dead mount itself still hangs its Delete; written in D-218.
- **Risk:** while the test runs, a dead mount is on the machine for up to 15 s at a time, and any
  program that stats every mount (another session's) waits that long.

## The test run (2026-11-03)
`just dead-mount-test` before the fix: the crate's `trash_folders()` and `list()` hang, `delete()`
returns, blik's trash + restore and undo by name hang, both real-trash tests hang (2/6). After:
6/6 (the crate's two calls still hang, noted; blik no longer calls them). `just test` 471, `just
test-minimal` 414, clippy 0 on both builds, `just fmt-check` clean.

## How to verify
- `just dead-mount-test` - 6/6, the mount gone at the end.

## Python KB feedback
- The FUSE lesson ("unmount before closing fusermount3's control socket") gained a case, written
  in python_lesson_learned (its own commit): a time limit around a stalled request aborts the
  connection before it kills the client.

## Rust KB feedback
- Lesson written in rust_lesson_learned (its own commit): the `trash` crate's `trash_folders()` /
  `os_limited::list()` stat every mount and hang on a dead one; compute the file's trash places.
