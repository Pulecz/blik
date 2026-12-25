# 0565 - the fourth read: five repairs, and what strangers read

- **Date:** 2026-12-25
- **Commits:** the commit of T-591 and T-592
- **Tier:** 2
- **Tasks:** T-591, T-592
- **Decisions:** D-487 to D-490 (DESIGN 55)
- **Done when:** each repair has a test that fails without it, and the files for strangers say what is true today

## What + why
auditer read the fixes of journal 0564 at the new copy's ca716d60: all eight hold. Eight findings are left beside them,
none dangerous, and one sentence of SECURITY.md that was wrong. The owner keeps three of the findings as they are, on
auditer's advice (D-487).

**The sentence.** SECURITY.md claimed that a line on the control socket should not run code. A tile's socket hands on
mpv's commands, and mpv's `run` starts any program. The socket is the user's alone, so nothing was open to anybody; the
claim was larger than the code. With it the checks on that socket get their right size: they keep blik's promises about
files and logins against mistakes.

**Five repairs.** A login was kept from servers whose address begins with http; mpv asks `dav://` over http too. A key's
command was searched as it is typed, and mpv reads `\x6c` as a letter later. The folder of the automatic socket was taken
when it was there, whosever it was. Undo's note of a file's folder was made after the file had gone. And libheif was
allowed 256 MB more than was counted.

**Next door.** `lavf://http:host` names a server without the two slashes. `load-input-conf` takes keys from a text in the
request. The log of `blik organize` noted the folder after the move, like `cull`. The tiles of a HEIC had the whole
ceiling between them, where a fraction was counted. And libjxl may take the whole ceiling: that stays, and SECURITY.md
says so.

**Measured, and changed once more.** The first form of the last repair counted 256 MB beside each whole picture. The plan
had promised that a folder of AVIF loads no slower, and it did load slower where the ceiling is 2048 MB, as on a PC with 8
GB: 24 pictures of 25 megapixels took 3.3 s, 2.4 s before. Such room is needed by one kind of picture alone, a photo
cropped without a new encode. So each gets a small room first, and only one that libheif refuses for it is decoded again
with the large one. Measured again, in turns with the program from before the repairs: 1.5 s for both, and 1.7 s for both
with 40 pictures of 12 megapixels.

**What strangers read.** The owner saw that the README names the mirror but not that all reports go there (D-489).
CONTRIBUTING.md sent people to a form on zabagit. Two files were missing: `repo.toml` for zabagit's Issues tab and
`config.yml` for GitHub's form. SECURITY.md was a version behind: it said that auditer had not looked, that only the
pixels are counted, and named a dependency that is gone.

**The pictures** (T-592, D-490). llm_vibecoding_standard tried the push into a zabagit of its own and saw that the
README's seven WebP pictures and its logo do not show there. They are JPEG now, made again with `just demo`, and the logo
is markdown. All points of that letter are taken: T-592, D-489, D-490. Looking at the new pictures I saw that the four
videos in the grid had none: the script took its shot when nothing had been drawn for 0.6 s, and a video's thumbnail takes
longer. The picture of 2026-12-23 had the same gap in three of four. It waits for blik's `grid settled` now.

## Concepts explained
- **A closure that does the work:** `os::noting(dir, || ...)` takes what is to be done as a function. So the order "ask
  first, then act" stands in one place, and a test can put the bad moment into the function itself.

## Assumptions + risks (the postmortem ledger)
- 256 MB beside a whole picture are enough for every photo tried here. One cropped from a much larger photo without a new
  encode needs more, and is then refused with libheif's message. That libheif answers a passed limit with its error 6 is
  read from 1.23, and `a_cropped_picture_gets_the_large_room` fails when that changes.
- The list of what mpv decodes in double quotes is read from mpv 0.42: a later one with another escape would need another
  line.

## Runs of 2026-12-25
The package with all of it: 1,153 tests, 925 in the minimal build, three copies of them on one slow core; the suites on
the test PC, 1,119 checks with the two parts of the video suite that have logins; the zip on Windows, 123 steps. zabagit,
run here on the public copy's files, shows the logo, the six pictures and the film.

## How to verify
`cargo test -p blik-core --lib -- a_held_login a_login_and_a_file a_place_is_noted libheif_takes_no_more
undo_puts_nothing`; `cargo test -p blik --bins the_socket_goes`.
