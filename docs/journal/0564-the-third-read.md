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

**Comic books** (T-586, D-482). libarchive's reader for zips without a list at the end believes the size an entry claims.
Yesterday's fix read an entry to its end when it claimed no size; an entry that claims a small one was stepped over, and
libarchive unpacked all of it to find the next. Now blik chooses the way itself: the reader with the list first, and in
the other one every entry is read and counted. A limit of time was missing for all formats, and the library can be busy
for long inside one call. Such a call can only be ended from below, so blik now hands libarchive the bytes itself and
stops handing them out after 60 s.

**Memory** (T-587, D-483). auditer named one place: a PNG with 16 bits a colour was counted with 4 bytes a pixel and takes
12. Rather than look for more by reading, I measured: a test starts itself again for each kind of picture, decodes it and
compares the process's peak with the count. That found what nobody had looked for. The TIFF reader holds two copies. And
in the other direction, an AVIF with 10 bits and full colour planes was refused from about 30 megapixels on: the budget
for libheif, there since T-536, was worked out for quarter colour planes. The package installed today at 13:42 has that
fault. The number for a kind is now the measured one: 9.4 bytes a pixel for the usual AVIF, 27.5 for the largest kind.

**Links on the way back** (T-588, D-484). Yesterday every move learned to refuse a link below the folder the user named,
and undo did not: it makes the missing folders again and moves the file into them. auditer proposed to write the base
folder into the log. That knows only one side: undo moves *out of* the date folders, and the folder a picture came from
may lie anywhere, also behind a link of the user's own. So the log now has the real place of each folder, and undo
compares. The same gap was in the window's own undo, for sorted and for trashed pictures. And `--out` with a tree of
folders, `pack` and `sheet` made folders without any look; now one function makes them all.

**https** (T-588, D-484). A server could send a picture's address on to one without encryption, and blik followed. Now it
says so and stops.

**The same test in the package's build.** The first build of the package stopped on the new memory test. It compared the
process's peak with nothing before it, so the program itself was in the number. Now a small picture of the same kind goes
first, and the peak after it is where the count begins. Built with optimizing, count and memory agree to the megabyte; in
the packages' test build, without it, every kind takes 2 to 3 MB more. That is the same for 1 and for 1.5 megapixels, on
one core and with huge pages off. What it is I did not find; the test allows 4 MB.

**The icon** (T-540, D-486). Of six drawings the owner kept the three cats and could not choose. All three are in the
packages; the one with two open eyes is the default, since the wink is hard to see at 16 pixels. The packages' menu entry
named an icon of the theme until now, and blik's window on Windows and X11 showed the one of the toolkit.

## Concepts explained
- **A lock held over a call:** `Mutex::lock` gives a guard, and the value is locked as long as the guard lives. Here the
  guard lives until libmpv has added the track, so the login cannot change between the comparison and the request.

## Assumptions + risks (the postmortem ledger)
- The bytes a pixel of libheif are measured with 1.23 and dav1d, libde265 of this day. A later version that takes more
  makes the count too small again; nothing breaks at once, the sum of many decodes gets over the limit.
- `real_place` compares paths as text. A disk that is mounted somewhere else at the time of the undo is another place for
  it; the file then stays where it is and the message names the folder.
- libmpv answers calls from other threads while it waits in the `on_load` hook. If a later libmpv does not, a track added
  while a file changes would hang the video. The suite's `tilehttp` part would then not end.

## How to verify
`cargo test -p blik-core --all-features --lib -- a_decode_takes a_deep_picture a_pass_through an_entry_that`; `cargo test
-p blik-core --lib a_held_login`, and `PARTS=tilehttp,tilesock` of the video suite.
