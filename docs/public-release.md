# The public release (T-069)

What is ready, what the rehearsal showed, and the steps of the day. How-to and tools: llm_slop_rules' `release/README.md`.
Nothing here is done without the owner's yes to that step: the history rewrite, the push, the AUR.

**Since 2026-12-27 the release is 0.8 (D-508).** What stands below as done for 0.7.0 stays done; step 3 came once more for 0.8
and is done: 0.8.3, all packages and the Windows zip built and tried (T-616, journal 0577). Then the copy grows by the new
commits, and auditer reads what 0.8 changed together with its last look at 0.7.0's fixes. The copy was extended on 2026-12-27
by the 46 commits up to 0.8.3; the ids that auditer has read are the same (6b3614f6 is in it). `release-check` with the AUR's
recipe named fails on two things: the read-through row, which is written once the owner has answered what the pass over the
new lines found, and auditer's stamp. The letter to auditer waits for the standard's version after the owner's walk; what
comes with that version goes into the copy first.

**Since 2026-12-28 0.8 got more before auditer reads it:** the Mac version (D-515, T-618), the repairs of a read by a friend
of the owner (T-621 to T-626), the link that shows a file (D-516) and a settings window (D-518). All of it is in 0.8.5. So
step 3 comes once more; the rehearsal on GitHub is done (T-628, 0.8.4).

**The copy was tried on 2026-12-29** in a scratch folder, at 9c83d3d9, with the first merge in the history:
- It has to be made with `--anew` once more. The row that the owner took out on 2026-12-28 had been in the copy for a day, so
  23 commits get other ids. All of them are newer than 6b3614f6, and that one keeps its id: what auditer has read stays.
- `release-check` has three new failures, all about the friend. His answer came on 2026-12-29: no name and no address, he is
  "mac user" (D-523), so the second case below counts:
  - He agrees: a row `contributor<TAB>COMMIT<TAB>why` in `.release-check`, his name in the README's first block. The ids do
    not depend on it, so the copy can be made before.
  - He wants the name alone or none: `scrub-history` changes the owner's name and nobody else's, so its kit needs a new kind
    of row first. The letter lies in llm_vibecoding_standard since 2026-12-29; the row changes the ids of his ten commits and
    of all after them, so the last copy waits for that version. blik would write "mac user" at `mac-user@blik.invalid`, an
    address that is nobody's. The README's first block says then that a Mac user made the Mac version.
- One file of code differed from here, a test in `link.rs` with a made-up home folder. It has another folder now.

## Ready in the files
README (who wrote it, why not the others, licences), `LICENSE`, the built-in fonts' licences, `CONTRIBUTING.md`,
`SECURITY.md`, the issue and pull request forms, no home folder and no mail address in any file.
The README has six pictures and a film (`docs/media`, CC0 material, `just demo` makes them again).
`python -I scripts/aur-pkgbuild.py URL` writes the AUR's PKGBUILD from `dist/PKGBUILD`.

## The copy
`just public-copy` makes or extends `../blik_public` (D-450): a clone of its own, the public name and the noreply address from
the git config of the standard's public repo, the owner's label map with this PC's name and every other spelling of each name
added, the owner's words and phrases for this repo (`blik-words.tsv`), `release-drops.py` and the owner's own drop list
(`blik-drop.tsv`), then `scrub-history`. The three lists are in `~/.config/public_release_standard/`, outside the repo; every
id depends on them, so they belong in the owner's backup. Nobody commits in the copy. Its report, and the map of old to new
ids, are in `bench/scratch/public/`. The names of this PC and the like never go into the owner's own map: `just names-check`
would refuse every commit here.

## The order
1. The copy, then `release-check` on it; what is right and still fails gets its row with a reason in `.release-check`, here.
2. The owner's read-through: the session lists candidates in chat, never in a file. What goes out of the history is a row of
   `~/.config/public_release_standard/blik-drop.tsv`. Then the last copy with `--anew`, the last time that ids may change.
3. Everything that 0.7.0 holds goes in: the version, the changelog, the PKGBUILD, the README, Windows, the packages of DESIGN
   51 (D-458: this is when they are built and tried). The bump turns the event log's default off by itself (T-555); the
   default config's `# events = true` and MANUAL.md's default follow by hand, and a test fails until they do. Then the copy
   once more: new commits on top, no id changes. Done 2026-12-24 (journal 0561); code that the audit changes needs the Arch
   package and its suites again, the others are built by GitHub from the tag, each with its trial.
4. auditer's large review (T-107), done 2026-12-24 on 92798805: 207 findings of 14 kinds, all fixed on top the same day (T-563
   to T-576, journal 0562, DESIGN 52). Its small review of the fixes left 45 open, fixed the same day too (T-577 to T-584,
   journal 0563, DESIGN 53; one stays, D-476). Its look at those on 2026-12-25 closed them and found nine more next door,
   fixed the same day (T-585 to T-588, journal 0564, DESIGN 54; one stays, D-485). Its look at those closed them too and left
   five small repairs and three things that stay (T-591, journal 0565, DESIGN 55, D-487). Its look at those closed them, found
   one more (T-594, journal 0567, D-492), and named ten faults in the checking scripts that come from llm_vibecoding_standard.
   Those are out with the kit 2.42.0 (T-595). Left: the version that the standard makes after the owner's walk on the laptop
   (its T-085), one sentence in SECURITY.md about the ten, then the copy, `release-check` and one letter to auditer, for one
   look at all of it, and the stamp. The whole copy was made anew on 2026-12-25, with the name of the Windows test PC
   replaced: every id in it changed, so 92798805, c53a7989 and 425f80a2 of the letters and journals are others now
   (`bench/scratch/public/commit-map` has this repo's id for each). It was the last time. The owner said yes on 2026-12-25 to
   publishing every line that came after the read-through (H-205). After the review the code does not change; if it has to,
   `just test-slow` runs again, since GitHub's machines are small and run the tests for every package.
5. The stamp is for one commit: after it only `.auditer-stamp` and `.release-check` may change, a line of the README breaks
   it, and the history is never rewritten again. The signed tag of 0.8 goes on the stamped commit or the one that adds the
   stamp, signed with the SSH key that signs for all public projects and does nothing else (llm_vibecoding_standard:D-065).
   The owner pushes: zabagit first, then the mirror, after llm_slop_rules, auditer, bench_kit and llm_lessons_learned are out
   (llm_vibecoding_standard:D-061). The commands with the addresses are in the standard's private notes for the day of the
   push, tried there; the session prints them with blik's name. Right after it the owner switches on private reports on GitHub
   (Settings, Advanced Security, Private vulnerability reporting) and watches the repo: the link in SECURITY.md leads nowhere
   before. On the tag GitHub builds the five files people download into a draft release (D-459); the owner looks at it and
   publishes it. Then `updpkgsums` and the AUR.
6. How GitHub's first run went goes to `../llm_vibecoding_standard` as a handoff: what broke, what the owner did by hand, how
   long it took, what a stranger would need to know. Its T-072 waits for that.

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
programs a benchmark does not need are numbered in the records, a link to a private page of claude.ai becomes "a private
page".

## The last copy (2026-12-23, f92778f, journals 0551 and 0553)
1779 commits and 138 tags, every one of the read-through's points searched again in all lines ever added, all messages, tag
texts and path names: nothing left. All 196 benchmark records load. `release-check`: four failures, the read-through (its row
is f92778f), auditer's stamp and the two sums that exist after the tag. A second run with one commit more kept all 1779 ids
and every tag.

A run took about 24 minutes then (one process per commit and per text). Since 2026-12-24 `scrub-history` is a program in Rust:
a full run takes a minute and a half, and one that adds a few commits seconds, from `bench/scratch/public/last` (T-557). The
Windows version (D-451) and the packages come to the copy with a later run, before auditer's large review: one review then
reads all that is pushed (its advice of 2026-12-23).

## After the audit (2026-12-24, journal 0562)
The Arch package is built and tried again with all its suites; the Windows zip is made by `scripts/release-file.sh` from a
trial tag in a clone, as GitHub will make it, and tried on the Windows PC. The debs and rpms are not built again here (D-458):
GitHub builds them from the tag, each with its trial.
