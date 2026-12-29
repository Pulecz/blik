# 0578 - blik runs on macOS: a version to try, built by hand

- **Date:** 2026-12-27
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none. D-458 and DESIGN 1 rule macOS out; this is a branch, and whether it is taken is the owner's to
  rule. Ruled since: taken, D-515 (2026-12-28); the number was 0577 on the branch
- **Done when:** pictures, videos, comic books, the folder watch, the trash with undo and the control socket work in a window
  on macOS, and the tests on Linux give the numbers they gave before

## What + why
blik did not compile on macOS: 25 errors, all in blik-core, from inotify and from a part of the `trash` crate that only Linux
has. Behind them stood places that compile and then do the wrong thing, many of them reads of `/proc`. Each has an arm for
macOS now. Linux keeps its own behaviour; the user's and group's numbers come from `geteuid` and `getegid` there now, in
place of the owner of `/proc/self`. On Windows one thing changed: a folder renamed to a name with a dot leaves the list.

A review of the diff found what the tests had not, each shown to happen before it was repaired: names with an accent never
matched the list's, `a.jpg` renamed to `A.jpg` stood there twice, ctrl+c on a picture failed always, a swipe over a video
was forty steps of the volume, and Quit from the Dock ended a move when the window was hidden.

No package, no recipe and no check on GitHub comes with it.

## Concepts explained (Rust / Wayland / GPU / terminal)
**FSEvents** is macOS' folder watch. inotify tells one event for each thing that happened, FSEvents one for each file with
everything that happened to it lately, and it does not say which of two names of a rename is the new one. So blik asks the
disk what is there, and knows a rename by the file's number, which both names share.

**The Trash.** The `trash` crate asks the Finder by AppleScript, which needs a permission, and does not say where the file
went. macOS' own call does say it, so undo takes back that very file. No program may list the Trash, so a file whose place
was not told cannot be taken back.

**The SVG helper's memory.** Linux holds the helper to its memory with `RLIMIT_AS`. On macOS that counts hundreds of gigabytes
of reserved addresses. There a second thread of the helper looks every 5 ms at how much the process takes and ends it when
it is too much; behind it stands the kernel's own limit, set by `taskpolicy -m`, which macOS has from version 26 on.

**Quit.** Cmd+Q ends a program built on winit at once, in the middle of a file that is being written. winit's own class for
the application gets one more method at run time, which says no and closes the window instead: the way its button goes.
A window out of sight runs `App::logic` alone, never `ui`, so on macOS the close is looked at in `logic`. On Linux a hidden
window has the same gap, from before; it is left as it is.

**Names.** macOS' disks find `A.jpg` under `a.jpg`, and a letter with its accent under two spellings. The list compares
letters, so the watch asks what a file is really called.

## Key files walked
- `crates/blik-core/src/watch/fsevents.rs` - `FolderWatch` - the watch; `news.rs` still decides what the list hears.
- `crates/blik-core/src/os.rs` - `mounts`, `on_this_mac`, `footprint`, `memory` - what `/proc` tells on Linux.
- `crates/blik-core/src/fileops.rs` - `trash_with_id`, `restore_trashed`, `rename_if_free`.
- `crates/blik-core/src/module.rs` - `system` - libraries of Homebrew and MacPorts, which macOS does not look for.
- `crates/blik/src/mac.rs` - `install` - quit, and the window's colour space.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a rename's two events come in one call. **Would break if:** macOS splits them: the file then leaves the list and
  joins it again, its mark and view are lost.
- **Assumed:** before macOS 26, a drawing takes no dangerous amount of memory within 5 ms. **Would break if:** one asks for
  gigabytes at once.
- **Assumed:** winit's delegate has no `applicationShouldTerminate:` of its own. **Would break if:** a new winit brings one: it
  is kept, and Cmd+Q does what winit says.

## How to verify
README.md, macOS. Then `cargo test --workspace --features blik/heif,blik/libwebp`: 0 failed. The plugins (`wasm`) need Rust's
wasm32 target, which MacPorts' rust does not have; they are not tried.

Not tried either: keys pressed by hand, a screen with other colours, an Intel Mac, Homebrew.
