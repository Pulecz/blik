# 0563 - the second read: what the fixes left open

- **Date:** 2026-12-24
- **Commits:** the commits of T-577 to T-584, this entry grows with each
- **Tier:** 2
- **Tasks:** T-577 to T-584
- **Decisions:** D-473 on (DESIGN 53)
- **Done when:** every finding has a test that fails before its fix, or a written reason

## What + why
auditer read the fixes of journal 0562 at c53a7989: 45 findings, 1 high, 14 medium, 30 low. 203 of the 207 answers hold.

**A lossless JPEG** (T-577, D-473). This one came with a fix. For the memory limit blik began to call libjpeg-turbo itself
in place of the turbojpeg crate, and the crate's check for lossless pictures stayed behind. The library takes the scale
1/8, sizes nothing by it, and writes the whole picture into a buffer for an eighth. The first test did not crash:
libjpeg-turbo 3.2.1 refuses rows that are too short. A picture one pixel wide has rows of the right length at every scale;
with it the test ended in a segmentation fault. blik 0.7.0 of this morning, installed at 10:44, has the fault; no package
of it was ever published.

**The public copy in seconds** (T-557). `scrub-history` rewrote every version of every file for each run: 871 MB of text
of which only 35 MB are different lines. The standard's own session made it a program in Rust the same day, with the same
ids, and it can go on from an earlier result. `public_copy.py` keeps its last result for that. A name that joins the list
still means a full run, and one that old text holds is still refused.

**Logins over the socket** (T-578, D-474). blik kept a login well on the way from the command line and not on the way from
the socket. `set_property_string` was a word it did not know, so the request went to libmpv as it came, and the login was
set for every server. New fields took effect at once, while the first list was still being handed over, so the end of that
list was asked with the next server's login. The new part of `tilehttp` has two servers that write down what they are
asked: three of its five new checks fail on this morning's package. The first fix kept one login per server, and the test
found that wrong too: a later file of the same server took the login away from the ones queued before it.

auditer did not name one more way: `prefetch-playlist` opens the next file with the options of the one that plays. With
two servers in the queue the second was asked with the login of the first.

**Memory and time, the rest** (T-579, D-475). The shared limit of this morning held the first claim of a picture and
nothing after it. An animation claims its first frame, and six workers grew past the limit together from there. Refusing
the growth would have called a good file broken, because `blik check` has several workers. So it starts again with the
whole limit for itself. The place next door was worse than the one named: six callers decoded every frame of an animation
and used the first.

Two of the tests did not fail on the old code at first. One was built so that clearing the values destroyed the list of
the values; the other had 70 directories, which the old code refuses, where the finding needs 64 times the same one and
then another. Run on the old code, the block of 200 KB takes more than 20 seconds and 2 GB; now nothing one can measure.
libarchive was asked, not believed: a RAR5 whose header claims 5,000 bytes for 300 MB is refused by the library, a zip
without its end is not.

**Rights, names and links, the rest** (T-580, T-581, D-477, D-478). The mode of a file says what *its* group may do, and
the copy is in another group: a file for four people became one for everybody in the user's own group. Copying the number
was the mistake, so the number is now read together with the group. The folder's setgid bit was the reason to look at the
file again after it is made: there the group is the folder's.

The first version of this fix would have failed on a network share: it narrowed the rights with a chmod and took a refusal
as the end of the export. A share that has no rights of its own refuses exactly that. Found by reading, before any test.

A plan of `blik datefolders` can be minutes old when it is carried out, and a redo's much older. The check at the plan
stays, because its count is what the user sees; the check at the write is the one that holds.

**Old pictures, other programs and single ones, the rest** (T-582, T-583, T-584, D-479). The old search in the XMP took
the first quote or bracket after the name for the picture's. An attribute in the tag has quotes too, so
`rdf:parseType="Resource"` was wiped and the picture stayed. Four of the findings were from the first letter and said to
be fixed: each answer had closed the example in the letter and not the kind. `sh -c "tool %f"` got an absolute path, which
ends a leading dash and nothing else.

auditer proposed the device number to know a mount. A btrfs subvolume has a number of its own, and a home folder with one
would have lost its pictures from the count, so the kernel is asked for the mount itself. None of the 60 programs with a
picture type on this PC has a file code inside an argument.

**My own second look** (step 7 of the plan). Every kind of the letter was searched for in all the code that ships, not
only beside the findings: reads without an end, files made, rights, names with the process id, threads that end, programs
started, words to the clipboard, decodes of a whole animation. Nothing new to fix. One limit is written down instead: a
file with an access list shows in its mode the most that any entry gives, and a copy takes that for its group, as `cp`
does (DESIGN 53).

**What the package showed** (step 8 of the plan). The socket suite had five failures: its list of six addresses names two
servers, and by D-474 such a list gives the login to neither. The rule was right and the test was the old one; I had run the
video suite after that change and not this one. The list is now of one server, the sixth address is added to it, and a
list of two servers has its own check: the request comes without the login and blik says that nobody got it. The suite was
over its time (58 s of 45 s) only because each failure waits to its end; it takes 33 s here again.

## Concepts explained
- **A lossless JPEG** keeps every pixel as it was. It is an old, rare part of the standard, used by scanners and in
  medicine, and shares only its name and its first bytes with the JPEG of a camera.

## How to verify
`cargo test -p blik-core --lib a_lossless_jpeg`.
