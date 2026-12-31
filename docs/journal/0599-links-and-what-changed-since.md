# 0599 - Links, and what changed since

- **Date:** 2026-12-31
- **Commits:** 69f7b11d (files and links), and the ones after it that name T-639
- **Tier:** 2
- **Tasks:** T-639
- **Decisions:** D-529 (amends D-517)
- **Done when:** each repair has a test that failed on the code before it, the gate is green, and the window part passes
  headless on the package

> Plain English. The rest of what auditer found in what came after 0.7.0. This first part is about files and links: blik asks
> before it changes a file that lies outside the folder you look at, and it takes nothing back that is no longer what it moved.

## What + why
**An edit through a link asks first.** A folder from somebody else can hold a link that is called `photo.jpg` and leads to a
picture of yours in another folder. Turning it turned yours, and blik said so afterwards. Now the first press says where the
file lies and the second one changes it, as for a JPEG that cannot be turned without loss. The yes is for that one file: when
the link leads elsewhere by then, blik asks again. Many selected pictures get one question with the number of such links, and
`s` does the rest without them. Links inside one folder go on as before.

**Undo of a move looks at what it takes back.** It took whatever lay at the target under that name. A copy already had its size
and time noted; now a move and its companion files have them too, and what was changed since stays where it is.

**A saved copy comes back to its own folder.** Deletes and moves asked that already, the redo of "Save a copy" did not.

**A copy leaves a companion out that is a link.** `photo.txt` can lead to a file that nobody meant to hand on. A picture that is
a link is copied with what it shows, as before; for many the line says how many were links.

**A picked folder is saved as it is.** Its name went through a form for the screen and lost a blank at its end. What the config
file cannot hold (a name that is no UTF-8) is refused now, not changed.

**A `blik://` link shows the place that was looked at.** blik asked where the folder really lies and then gave the file manager
the name it had been given.

**An answer waits.** While the question for many pictures is up, a command from another program can start a write of its own.
The answer started a second one beside it. Now it is refused with a line, and the question stays.

**The kit is 2.43.6.** docs-check reads each long line once, and a line of a document over 10,000 bytes ends its run. No line
here is that long.

## Concepts explained
- **`EditOptions<'_>`:** the options hold a borrowed list of the files the user agreed to. The '_ says that the
  options must not outlive that list; the compiler checks it, so no copy is made.
- **`Option::filter`, then `unwrap_or`:** `answered` takes the waiting question out, keeps it only if it is about the same edit
  of the same picture, and else begins with a fresh one. There is no way for an old yes to stay behind.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a file that was only moved keeps its size and time. **Would break if:** a drive gives another time after a
  while; undo would leave the file where it is and say so, and it can be moved back by hand.
- **Assumed:** a second press is a yes. **Would break if:** somebody presses twice out of habit; undo gives it back.
- **Assumed:** a link into a folder below the shown one is no surprise. It is not asked about.

## How to verify
- `cargo test -p blik-core --lib -- asks_first since links_in_it stays_with_its_folder`
- `IPC=outside python -I scripts/ipc-test.py`: the lines that begin with "asks".

