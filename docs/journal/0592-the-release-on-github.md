# 0592 - The release, rehearsed on GitHub

- **Date:** 2026-12-29
- **Commits:** ca93f056, fdc3b4ed, 22368ec8, b75bfcfb, and the one with the second half
- **Tier:** 2
- **Decisions:** none new; D-457, D-459 and D-515 hold
- **Done when:** T-628: the Mac's job and the five packages are green in the private trial repo, on a tag. They are

## What + why
`release.yml` builds the packages people download, on GitHub, from a release's tag. It had never run. In a private repo with
the code alone it showed six faults of ours, none of which this PC could have shown:

- the rpm's recipe was still at 0.8.3, and nothing but the build itself would have said so. `just dist` refuses that now.
- openSUSE keeps its build image for a few weeks only. Ours was named by its digest, and that one is gone. It is taken by its
  name, and the log says which one it was.
- a failed job said "see build.log", a file on a machine that no longer exists. Its last 60 lines are printed now.
- the disk. GitHub promises 14 GB; Debian 13, Debian testing and Fedora filled it after 22 to 30 minutes, all three while the
  tests were compiled. openSUSE got through, and its recipe is the one that keeps nothing for a second build
  (`CARGO_INCREMENTAL=0`). So the others keep nothing either, Debian's tests are compiled without debug information, and
  before each build GitHub's tools for phones, .NET and Haskell go from that machine.

- one test, `many_trashed`, failed on Debian testing alone. It puts 6,000 files into the trash and allowed 3.5 s for it, so it
  measured the disk of a shared machine. What it has to hold is that a file costs the same in a full trash: it now compares
  the usual file of the first thousand with that of the last. At a tenth of a core it takes 13 s and passes; with the old
  fault put back the last files cost 5.8 times the first ones, and it fails. The log of that run did not say why the test
  failed; the limit is the only thing in it that depends on the machine.
- and it did not say so because the log was not printed after all: one of the two folders it is looked for in is never
  there, `find` ends with an error for that, and the script stopped at it. Now it prints what failed, then the end.

| on GitHub, 0.8.4 | time | |
|---|---|---|
| Windows zip | 59 min | builds all its libraries first |
| Debian 13, tried on Ubuntu 26.04 too | 38 min | 30 GB left |
| Fedora | 32 min | with room made on the disk: 34 GB free, not 13 |
| Debian testing | 30 min | at the second try, with the test repaired |
| openSUSE | 22 min | |
| macOS, build and tests side by side | 7 and 11 min | |

## Concepts explained (Rust / Wayland / GPU / terminal)
**Incremental compilation.** Cargo writes down half of its work beside each program, so that the next build after a small
change is quick. A package is built once in a new folder: the notes are written, never read, and take gigabytes.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a public repo's machine has the same disk. **Would break if:** GitHub's free machine shrinks, or our tests grow
  by a few gigabytes. Each job prints what is left at its end.

## How to verify
`~/.cache/blik/github-trial/rehearse.sh push` pushes the code of HEAD to the trial repo; the draft release there gets five
files, each with its sum.

## Rust KB feedback
`CARGO_INCREMENTAL=0` belongs into every package recipe. A test that holds a cost compares two parts of its own run, never a
clock.
