# 0606 - The stamp, and a shorter root

- **Date:** 2027-01-01
- **Commits:** 1f497632 (the stamp), 76a844e8 (the moves), and the one with the records
- **Tier:** 2
- **Tasks:** T-107, T-069; T-649 is new
- **Decisions:** D-539 (where the tag lies), D-540 (what the root holds)
- **Done when:** the tag `v0.8.12`, five packages and the AUR are out, and GitHub lists 34 entries above the README

> Plain English. auditer has read blik 0.8.12 and given its stamp. So the version got its signed tag and went out with all its
> packages and with the AUR. After that the pages that nobody looks for in the root went to folders of their own.

## What + why
**The release** went the way of 0.8.11 (journal 0604), this time with the stamp first: auditer's file as a commit of its own,
the signed tag on the commit below it, the push to both places, GitHub's five files, the AUR's recipe in a fresh system, the
zip on the Windows PC, then the page. From the signature to the page it took 26 minutes, 22 of them GitHub's builds. Nothing
broke there. The trial of Nix came after it and died once: see below.

**The root.** GitHub shows the list of files first and the README below it. blik had 72 entries there, 35 of them pages about
other viewers, measurements and plans. They lie in `docs/` and `docs/research/` now, and the two pages for people from outside
in `.github/`, where GitHub finds them as well. 34 entries are left. Seven of those belong to the standard, whose check looks
for them in the root; it is asked whether `docs/` would do.

The moves came after the tag. The stamp speaks of one commit and allows no change after it but its own file and the rulings.

## Why no page has a new name
The pages are named in about 60 files and in 53 journal entries, by name and never by path. A name that stays can be searched
for. So the journal, HISTORY and the comments in the code are as they were; changed are the places that say where something
lies.

## A trap in moving files
The public copy leaves out what the lists of the owner name, and the lists name it **by its path**. A file that moves is a new
path, so it would have gone out with the next copy. Before the moves were copied, each path in the lists that still has a file
here was looked up, and the new one added. Afterwards the copy was searched for it. For lines that the copy shows in other
words, the file here has those words itself now, so there is nothing left to hide.

## Concepts explained
- **A stamp and a tag:** the tag is the name of a commit, signed by the owner. The stamp is a file that says which commit was
  read. It can not lie in the commit it speaks of, so it is in the one above.

## Key files walked
- `scripts/windows-image.sh`, `scripts/windows-libs.sh` - where the container file of the Windows build is read.
- `justfile` - `import`; `scripts/public_copy.py` - the drop list.

## Assumptions + risks (the postmortem ledger)
- **Seen:** `nix run` of the tag on testpc was killed at a cap of 12 GB. Nix compiles the tests too, one compiler for each of
  16 cores, about 1 GB each. At noon the same cap had been enough for 0.8.11, by luck. With 8 cores it passed. A PC with 16 GB
  can meet it (T-650).
- **Assumed:** nobody outside links to a page on `main` yet, one day after it went public. **Would break if:** somebody does;
  a link with a tag in it holds. **DESIGN bet:** D-540.
- **Assumed:** whoever looks at the source of the tag and misses the stamp reads SECURITY.md on `main` or the release page,
  which link it. **DESIGN bet:** D-539.
- **Assumed:** the libraries of the Windows build are made anew once here, since their folder is named after the script too.

## How to verify
`git ls-files | cut -d/ -f1 | sort -u | wc -l` says 35 here: one file is not in the public copy.
https://github.com/Pulecz/blik shows the README after 34 lines.

