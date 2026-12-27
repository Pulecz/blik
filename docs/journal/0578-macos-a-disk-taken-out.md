# 0578 - macOS: blik says that the open folder's disk was taken out

- **Date:** 2026-12-27
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none; it belongs to 0577, which is the owner's to rule (D-458)
- **Done when:** a disk ejected while one of its folders is open ends the watch with its message, for the disk's top folder
  and for one below it, and the watch does not keep the disk from being ejected

## What + why
On macOS the watch said nothing when the disk of the open folder was ejected: the list stood there and no longer followed
anything. FSEvents tells of an unmount only to who watches the disk's top folder, and blik ignored even that. So the stream
now has two paths, the open folder and the top folder of its disk, and the unmount ends the watch the way a deleted folder
does. The list and its marks stay. The message is the same on all systems and names the disk now.

## Concepts explained (Rust / Wayland / GPU / terminal)
**One stream, two paths.** The second path makes blik hear every change on that disk. What lies outside the open folder is
dropped by its path, and so is "too much happened, look again" when it is about another folder. The system's own disk is
left out: it is `/`, or for a home folder `/System/Volumes/Data`, which is not how that folder's path begins.

**The empty folder.** When the message comes, the folder the disk lay on can still be there, empty. So blik does not ask
whether the folder exists, as it does for a deleted one.

## Key files walked
- `crates/blik-core/src/watch/fsevents.rs` - `Stream::start`, `Watching::take`.
- `crates/blik/src/folder_watch.rs` - `poll_folder_watch` - the message.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** hearing a whole external disk is cheap: 20,000 files made elsewhere on it took about 0.06 s of processor time.
  **Would break if:** a disk is written to without a pause. The other way is a dispatch source for `NOTE_REVOKE` on the open
  folder: silent, but longer, and it does not notice a disk that is renamed.
- **Known, from before, on all systems:** when an overflow and the folder's end are read together, `poll_folder_watch`
  rescans and forgets the end; the rescan of a missing folder empties the list. Read in the code, not seen.

## How to verify
`cargo test -p blik-core a_disk_taken_out`. By hand: open a folder of a disk image, `hdiutil detach` it: the amber message
comes in under a second. Not tried: a stick pulled out by hand, the Finder's eject button.
