# 0592 - The release, rehearsed on GitHub

- **Date:** 2026-12-29
- **Commits:** ca93f056, fdc3b4ed, 22368ec8, this one
- **Tier:** 2
- **Decisions:** none new; D-457, D-459 and D-515 hold
- **Done when:** T-628: the Mac's job and the five packages are green in the private trial repo, on a tag

## What + why
`release.yml` builds the packages people download, on GitHub, from a release's tag. It had never run. In a private repo with
the code alone it showed four faults of ours, none of which this PC could have shown:

- the rpm's recipe was still at 0.8.3, and nothing but the build itself would have said so. `just dist` refuses that now.
- openSUSE keeps its build image for a few weeks only. Ours was named by its digest, and that one is gone. It is taken by its
  name, and the log says which one it was.
- a failed job said "see build.log", a file on a machine that no longer exists. Its last 60 lines are printed now.
- the disk. GitHub promises 14 GB; Debian 13, Debian testing and Fedora filled it after 22 to 30 minutes, all three while the
  tests were compiled. openSUSE got through, and its recipe is the one that keeps nothing for a second build
  (`CARGO_INCREMENTAL=0`). So the others keep nothing either, Debian's tests are compiled without debug information, and
  before each build GitHub's tools for phones, .NET and Haskell go from that machine.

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
`CARGO_INCREMENTAL=0` belongs into every package recipe.
