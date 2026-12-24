# The public release (T-069)

What is ready, what the rehearsal showed, and the steps of the day. How-to and tools: llm_slop_rules' `release/README.md`.
Nothing here is done without the owner's yes to that step: the history rewrite, the push, the AUR.

## Ready in the files
README (who wrote it, why not the others, licences), `LICENSE`, the built-in fonts' licences, `CONTRIBUTING.md`,
`SECURITY.md`, the issue and pull request forms, no home folder and no mail address in any file.
The README has six pictures and a film (`docs/media`, CC0 material, `just demo` makes them again).
`python -I scripts/aur-pkgbuild.py URL` writes the AUR's PKGBUILD from `dist/PKGBUILD`.

## The copy
`just public-copy` makes or extends `../blik_public` (D-450): a clone of its own, the public name and the noreply address from
the git config of the standard's public repo, the owner's label map with this PC's name and every other spelling of each name
added, the owner's words and phrases for this repo (`blik-words.tsv`), `release-drops.py` and the owner's own drop list
(`blik-drop.tsv`), then `scrub-history`. The three lists are in `~/.config/public_release_standard/`, outside the repo; every id
depends on them, so they belong in the owner's backup. Nobody commits in the copy. Its report, and the
map of old to new ids, are in `bench/scratch/public/`. The names of this PC and the like never go into the owner's own map:
`just names-check` would refuse every commit here.

## The order
1. The copy, then `release-check` on it; what is right and still fails gets its row with a reason in `.release-check`, here.
2. The owner's read-through: the session lists candidates in chat, never in a file. What goes out of the history is a row of
   `~/.config/public_release_standard/blik-drop.tsv`. Then the last copy with `--anew`, the last time that ids may change.
3. Everything that 0.7.0 holds goes in: the version, the changelog, the PKGBUILD, the README, Windows, the
   packages of DESIGN 51 (D-458: this is when they are built and tried). The bump turns the event log's default off by itself
   (T-555); the default config's `# events = true` and MANUAL.md's default follow by hand, and a test fails until they do.
   Then the copy once more: new commits on top, no id changes. Done 2026-12-24 (journal 0561); code that the audit changes needs the
   Arch package and its suites again, the others are built by GitHub from the tag, each with its trial.
4. auditer's large review and its stamp (T-107), on that copy: 118 calls, about 10M tokens, up to 2 hours; the owner starts it
   (auditer:H-33). Its letter gets the new commit and the files where a stranger's input enters on Windows: paths, the recycle bin and
   programs started in `crates/blik-core/src/os.rs`, the folder watch in `watch/windows.rs`; there is no control socket there. Its findings are fixed on top and get a small review.
   After its fixes, before the stamp: `just test-slow`, since GitHub's machines are small and run the tests for every package.
5. The stamp is for one commit: after it only `.auditer-stamp` and `.release-check` may change, a line of the README breaks it, and
   the history is never rewritten again. The signed tag of 0.7.0 goes on the stamped commit or the one that adds the stamp. The
   owner pushes: zabagit first, then the mirror. On the tag GitHub builds the five files people download into a draft release
   (D-459); the owner looks at it and publishes it. Then `updpkgsums` and the AUR.

## The rehearsal (2026-12-23, journal 0541)
On a clone in a scratch folder; blik's own repository was not touched. Three runs of `scrub-history`, 5 minutes each for 1746
commits and 135 tags; every check of its report ok. `release-check` before and after:

| | failures | what is left |
|---|---|---|
| before any work (5560773) | 139,596 | |
| the files done, the map with this PC's name | 2,894 | names that begin with a capital, made-up homes and an address in old versions |
| and `scripts/release-drops.py`, and the capital spellings in the map | 24 | 20 to accept with a reason (other people's text, a font, two texts of tests), the read-through, the audit stamp, 2 sums the AUR recipe gets after the tag |

## The first copy (2026-12-23, a4bede1, journal 0550)
1777 commits and 138 tags in 10 minutes (347 s of it the rewrite, the rest its checks), every check of the report ok; the
program's source in the copy is byte for byte the one here, 910 other files differ. `release-check`: 24 failures, the ones of
the rehearsal; 20 have their row in `.release-check` now. The branch `spike/t256` is not on `main` and stays here.

## The read-through (2026-12-23, journal 0551)
The owner ruled the session's list; what it held stands in no file here. By rule of `release-drops.py`, so for later commits
too: the lists of every installed package beside a benchmark record stay out (the record keeps their count and checksum),
programs a benchmark does not need are numbered in the records, a link to a private page of claude.ai becomes "a private page".

## The last copy (2026-12-23, f92778f, journals 0551 and 0553)
1779 commits and 138 tags, every one of the read-through's points searched again in all lines ever added, all messages, tag
texts and path names: nothing left. All 196 benchmark records load. `release-check`: four failures, the read-through (its row
is f92778f), auditer's stamp and the two sums that exist after the tag. A second run with one commit more kept all 1779 ids and
every tag.

A run takes about 24 minutes since the rules of the read-through (one process per commit and per text); llm_vibecoding_standard
is asked to make it fast. The Windows version (D-451) and the packages come to the copy with a later run, before auditer's large
review: one review then reads all that is pushed (its advice of 2026-12-23).

