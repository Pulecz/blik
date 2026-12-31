# 0597 - The source goes public, without a release

- **Date:** 2026-12-31
- **Commits:** fd8a089f, 676c24cf, 479616b4, 6ee54e6b, 6294ab65, and this one after the push
- **Tier:** 2
- **Tasks:** T-637
- **Decisions:** D-527 (amends D-449, D-450 and D-508 in when)
- **Done when:** `main` is the same commit in the copy, on the server and on GitHub, a fresh Arch builds blik from the
  README's own lines, no link of README.md, SECURITY.md and CONTRIBUTING.md is dead, and llm_vibecoding_standard has its letter

> Plain English. The four projects that blik waited for are public since yesterday, as source and without a tag. The owner
> decided the same for blik: people can read and build it now, packages come after auditer's read. So the pages must not
> promise what is not there, and from now on nothing that is out can be changed any more.

## What + why
**The README sent people to packages that do not exist.** Its table named the AUR, GitHub's release page and a tag. The AUR
line was the bad one: anybody can register a free name there, and our own page would have sent people to a stranger's recipe.
Until the tag the README says that there is no package, and how to build one. That is a commit of its own, so a `git revert`
brings the table back.

**SECURITY.md said it in two entries of thirty.** "auditer has not read this yet" stood at the link and at the settings
window, and somebody who read only the rest took everything up to 0.8.3 as checked. It stands at the top now, for all that
came after 0.7.0.

**The public copy could still be made anew.** `--anew` writes every commit again under new ids. Before the first push that was
the way to take a line out of the history. After it, it would only make a copy that no longer fits what people have. A comment
said "must never happen"; the option is gone now, and where there is no copy the script asks for a clone of the public one.

**A commit made in the copy would have stopped its growth.** The row in `.release-check` that says up to where the copy was
read names a commit of the copy, so it can only be written after the copy was made. Last night it was committed there, not
here, and the next run would have refused: "1 of the copy's 1981 commits would get another id". The same commit was made
here, with the same text and the same two dates, and the copy came out with the same id. After the push there would have
been no clean way back, had the text differed by one letter. The order is written down: copy, read, row here, copy again.

**A table of the README was one long line** since a tool had wrapped it as text. Nobody had seen the page as GitHub shows it.

**How it went.** The owner made the two places and pushed `main` to each; the session looked at the server's page before the
second push, the last point from which there was a way back. On GitHub it switched on the private reports first, since the link
in SECURITY.md is dead before, then the watch, four labels and six topics. As a stranger, without a login: both places have
the same commit and no tag, a clone with `--depth 1` takes 6 seconds and 64 MB, Nix reads the flake, all 13 links of the pages
answer, the three tables of the README are tables, no build has started, and GitHub names two people: the owner's public
account and "mac user".

## Concepts explained
- **Why the same commit gets the same id:** git computes the id from the files, the parent, the author, both dates with
  their time zone, and the message. If all of them are equal, so is the id, whoever makes the commit and wherever. The
  copy depends on this: it is computed again each time.
- **`url.<base>.insteadOf`:** git replaces the beginning of an address by another one. The trial of the README's lines
  types GitHub's address before GitHub has the repo, and gets the copy on the disk.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nothing private is in the history. It was read three times, and `release-check` searches it each time.
  **Would break if:** a name is private and stands in no list. A commit on top does not remove it, and a clone cannot be
  called back.
- **Assumed:** people read "no release yet" and the warning at the top before they open strangers' files with it. **Would
  break if:** somebody packages it for others before auditer's read. **DESIGN bet:** D-527.
- **Assumed:** a build from `main` works on any day, not only at a release. **Would break if:** a commit that does not
  build goes out: the gate runs before each code commit here, and the copy is pushed after it.

## How to verify
- `python -I scripts/public_copy.py --selftest`: 20 lines, all PASS.
- `git clone https://github.com/Pulecz/blik.git` without a login, then the README's four lines on Arch.
