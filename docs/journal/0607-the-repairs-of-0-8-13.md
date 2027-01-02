# 0607 - The repairs of 0.8.13, and fuzzing again

- **Date:** 2027-01-01
- **Commits:** 76f29537 (fuzzing), 6397b699 (undo, open_with), cbdca2c0 (Shift+W), da1a4f05 (the draft on GitHub), ddf361ea (the
  README), 655efa23 (the bench), 06428ceb (the version), 89d9e1ba (the suites), 2c9e03f0 (Nix), and the ones after it up to the
  release
- **Tier:** 2
- **Tasks:** T-646, T-648, T-649, T-650, T-651, T-652, T-653
- **Decisions:** D-541 (the comparison with everybody), D-542 (fuzzing comes back with releases), D-543 (Shift+W on a video),
  D-544 (the bytes decide where no time does)
- **Done when:** each repair has a test that failed before it, and the 28 fuzz targets ran their time on this code

> Plain English. Somebody read the public repo and said, rightly, that the fuzzing it speaks of is old. So it runs again on the
> code of today, and from now on before each release that changes how blik reads files. Beside it the small repairs that waited
> for this version.

## Fuzzing again (T-653)
**What:** a fuzz target feeds one reader of blik with broken files, millions of them, and keeps those that reach new code. Kept
ones are the corpus: the next run starts from them. `scripts/fleet-fuzz.sh` sends the crates, the corpus and cargo-fuzz to a box
of the fleet, runs all 28 targets there, brings back what the corpus gained and deletes the rest there.

**Why the SVG target has an hour:** in November it did not find a crash that was planted for it within 15 minutes, so a quiet
run of 15 minutes says little there. `fuzz-run.py --long image_svg=3600` starts it first, beside the others, and the whole run
is no longer for it.

**The run:** 2027-01-02, on testpc, 65 minutes with the build: 28 of 28 ran their time, 298 million inputs, no crash, and
nothing stayed on the box.

**Why not on GitHub:** its logs are public. A crash is a fault somebody could use, and would stand there before its repair.

## An undo on a card, over ssh and on Windows (T-649)
**What:** the undo of a copy deletes the copy. It must not delete somebody's work, so it asks whether the file is still what
blik wrote. Until now it asked the disk's times. A disk such as ext4 keeps two: when the file was written, and when anything
about it changed. A program can set back the first and not the second. A camera's card, a network folder and Windows show only
one.

**Now** `written.rs` holds what blik knows of a file it made, and `Written::now` has three answers: as written, changed,
unknown. Where the disk is known to keep two times they answer at once, as before. Everywhere else the bytes do. For a copy no
checksum is needed: the original is still there, and as long as both are equal, nothing is lost with the copy.

**Why a list of known disks and not a trial:** a trial would write a file of its own into the user's folder. A disk that is
missing on the list costs the reading of one file, nothing else.

**How it was tried:** the tests write a file of the same size under the old time, once on the disk of this PC and once in a
folder that counts as a card. With the old rule put back, seven of them fail.

## A program written onto its option (T-649)
`[open_with]` knew `--command=sh` and `--command sh`, and not `-esh` or `-e/usr/bin/sh`, where nothing stands between the two.
`named` takes that apart now. `-I` and `-L` name folders, so `perl -I/usr/lib/perl tool.pl {path}` is taken as before.

## Shift+W on a video (T-648)
The key was mpv's there. It does the same as on a picture now, and again goes back to the video.

## The scripts that write the public copy (T-649)
- `release-drops.py` reads a diff and counts the lines of each part, so a line of a file is never taken for the head of the next
  one. The rows it makes for the whole history are the same 1345 as before; every id of the copy depends on them.
- `public_copy.py` keeps a tag that only the copy has when it is signed by a key in `scripts/signers`, under the name it is
  signed for, and without a private name in its text. Anybody can check a release the same way: `git -c
  gpg.ssh.allowedSignersFile=scripts/signers verify-tag v0.8.12`.

## GitHub makes the draft on a second try (T-646)
The step tries five times over two minutes and looks for the draft before each try, for GitHub can answer with an error and have
made it all the same. Tried in the private trial repo behind a `gh` that fails at its first call, once without making the draft
and once after making it: each left one draft.

## Nix builds blik without its tests (T-650)
`nix run` built the tests as well, with a compiler for each core of about 1 GB, so a PC with 16 cores and 16 GB ran out of
memory. Who runs the line of the README gets the program alone now. The tests are a second build of the same recipe, `checks` in
`flake.nix`, which `pkg/nix/check.sh` runs with 8 compilers at a time. Tried on testpc, 2027-01-02, with 16 cores and 12 GB:
built, a picture shown, a clip played on Wayland and on X11, then the tests, all in 11 minutes.

## The suites side by side on a box (bench_kit:D-186)
A rig refuses to start beside other programs' load, and our own suites in the other lanes looked like that. They were started
again up to eight times. bench_kit 0.4.20 takes the id of the program that starts them all, `BENCH_KIT_OURS`, and the second
tries are gone.

## What the README says now
Somebody read it as a stranger. What was wrong: "no" for Windows and macOS, which are there to try; that nobody outside has
reviewed blik stood nowhere on the front page; the work lists looked like something to read before using it. The comparison of
encodes has a paragraph, a picture and a link to the program that does more of it, and the manual has its zoom, its loop and the
key that shows the original.

## Measured again, against more of them (T-652, D-541)
The speed numbers are of 0.6.122, the last look at all viewers is of 0.4.1. bench_kit measures 0.8.13 against twelve other
viewers and four players on two boxes. qimgv is new among them, for it plays videos too; the bench starts it, sees its picture
and its next one.

## Key files walked
- `crates/blik-core/src/written.rs` - `Written`, `Look`, `keeps_two_times`; its callers `run_uncopy`, `undo_export`,
  `after_close`.
- `crates/blik-core/src/open_with/words.rs` - `named`, `program`.
- `scripts/public_copy.py` - `why_not`; `scripts/release-drops.py` - `HUNK` and the two counters in `main`.
- `scripts/fleet-fuzz.sh` - the run on a box; `scripts/fuzz-run.py` - `longer`, and `slots` in `main`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the libraries of the box (libheif, libjxl and the others) are the ones blik meets on Arch, for the box is an Arch
  of the same week. **DESIGN bet:** D-542.
- **Assumed:** a disk of the list keeps the second time and never makes it up. **Would break if:** a program could set that one
  too; on these only the clock of the system does. **DESIGN bet:** D-544.
- **Seen:** the front-end asked for the PNG's state on the window's thread. Reading a large PNG there would stop the window, so
  the question and the deletion went to the worker that writes the way back.
- **Seen, not pinned:** on the Windows PC the first run showed fewer than 175 of the 180 frames of a clip, and the clip played
  to its end. Its part `edit` took 8.0 s there, and 3.8 s in the next run. The same zip showed all 180 frames in a second run,
  and a third in the order of the first passed. Nothing in how blik plays videos changed since 0.8.12. Likely the PC was busy
  with the files it had just got. A part that fails says now how many frames came, and its whole log comes back
  (`fail-clips.txt`).

## How to verify
`just fuzz-fleet testpc` ends with `CHECK ok: no crash, no stuck run`.
