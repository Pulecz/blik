# 0564 - the third read: nine places beside the fixes

- **Date:** 2026-12-25
- **Commits:** the commits of T-585 to T-588, this entry grows with each
- **Tier:** 2
- **Tasks:** T-585 to T-588
- **Decisions:** D-480 on (DESIGN 54)
- **Done when:** every finding has a test that fails before its fix, or a written reason

## What + why
auditer read the fixes of journal 0563 at 425f80a2: all 44 hold. Nine new findings, 3 medium and 6 low. Seven of them
break a rule that I had written into the security lessons the same day, in a place next door. So each fix here begins with
the search for every place of its kind, and the found ones are fixed with it.

**Which login the player holds** (T-585, D-480). The check of yesterday asked the queue: is there a server in it with a
login that is not this one? The queue is the wrong witness. A file of this computer after an address left the login in the
player, because `before_opening` had nothing to do for a file; a new list emptied the queue while the old file still
played. In both cases a subtitle from another server was asked with the login of the first. Now the value the player holds
stands under a lock beside the queue, and a request that names an address is compared with it where it runs, on the thread
that makes the call, with the lock held until the call has ended. The window thread never takes that lock: it would wait
for a server.

The search found four more ways. mpv's lists put several files into one word, `a.srt:http\://other/x`, and only a word
that began with an address was looked at. An option like `sub-files` can be set while no login is there, and is used with
the next file and its login: such options are emptied before the login is put in, and blik says so. A queue of files of
this computer and one server was no mixed one, so mpv might open the server's file ahead without its login. And a request
that waited in the line was judged by the login of the moment it was sent.

## Concepts explained
- **A lock held over a call:** `Mutex::lock` gives a guard, and the value is locked as long as the guard lives. Here the
  guard lives until libmpv has added the track, so the login cannot change between the comparison and the request.

## Assumptions + risks (the postmortem ledger)
- libmpv answers calls from other threads while it waits in the `on_load` hook. If a later libmpv does not, a track added
  while a file changes would hang the video. The suite's `tilehttp` part would then not end.

## How to verify
`cargo test -p blik-core --lib a_held_login`, and `PARTS=tilehttp,tilesock` of the video suite.
