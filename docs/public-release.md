# The public release (T-069)

What is ready, what the rehearsal showed, and the steps of the day. How-to and tools: llm_slop_rules' `release/README.md`.
Nothing here is done without the owner's yes to that step: the first push, the tag, the packages, the AUR.

**Two parts since 2026-12-31 (D-527): the source first, the release later.** `main` went out without a tag and before auditer's
stamp, as with the four projects before it. **Since 2027-01-01 the release does not wait for the stamp either (D-534):** 0.8.11
goes out, SECURITY.md says at its top what auditer has not read, and a later version gets the stamp. 0.8.12 is meant to be that
one: its source is public first, and its tag comes with the stamp. A LOW may wait for the version after it (D-537).

**The release is 0.8 (D-508), and 0.8.11 is what goes out** (names people know, D-526; the owner has read those that
no program has). What stands below as done for 0.7.0 stays done. Since then came the Mac version (D-515, T-618),
the repairs of a read by a friend of the owner (T-621 to T-626), the link that shows a file (D-516) and the settings
window (D-518, D-524). The rehearsal on GitHub is done (T-628, 0.8.4).

**The copy was made anew on 2026-12-30,** for the last time: the friend's ten commits say "mac user" at
`mac-user@blik.invalid`, an address that is nobody's (D-523). 6b3614f6, up to which auditer has read, keeps its id. Every line
that is new since the last read-through was gone over for names, private paths and swear words: the documents and the messages
were read, of the code each word that the repo did not have before was looked at. One swear word, in a message, went out by
the owner's list of words. The owner's yes to new lines is of 2026-12-25 (H-205). From here on the copy only grows.

`release-check` fails on auditer's stamp alone. The two sums of the AUR's recipe come after the tag.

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
id depends on them, so they belong in the owner's backup. Nobody commits in the copy, not even the read-through row: that
names a commit of the copy, so the copy is made, read, the row is committed here, and the copy is made again. Since the first
push it only grows, and there is no way left to make it anew (D-527). The session pushes each update itself, `main` alone and
never with force, once the new lines are read and `release-check` has nothing against it but the stamp. Its report, and the
map of old to new ids, are in `bench/scratch/public/`. The names of this PC and the like never go into the owner's own map:
`just names-check` would refuse every commit here.

## The order
1. The copy, then `release-check` on it; what is right and still fails gets its row with a reason in `.release-check`, here.
2. The owner's read-through: the session lists candidates in chat, never in a file. What goes out of the history is a row of
   `~/.config/public_release_standard/blik-drop.tsv`. Then the last copy, the last time that ids may change (done; `--anew` is
   gone).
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
5. The source: `main` alone goes to both places, before the stamp (D-527; "The source" below).
6. The stamp is for one commit: after it only `.auditer-stamp` and `.release-check` may change, a line of the README breaks
   it, and so does SECURITY.md. So both say before auditer's last look what is true after it: SECURITY.md names the file
   `.auditer-stamp` and no result, and the README gets its table of packages back in the last commit (`git revert` of the
   commit that took it out), which is not pushed before the tag: it sends people to what is not there. The signed tag of 0.8
   goes on the stamped commit or the one that adds the stamp, signed with the SSH key that signs for all public projects and
   does nothing else (llm_vibecoding_standard:D-065).
   The owner pushes the tag, the own server first, then GitHub (every public link names GitHub, D-525). On the tag GitHub builds
   the five files people download into a draft release (D-459); the owner looks at it and publishes it. Then `updpkgsums` and
   the AUR.
7. How GitHub's first run went goes to `../llm_vibecoding_standard` as a handoff: what broke, what the owner did by hand, how
   long it took, what a stranger would need to know. Its T-072 waits for that.

## The source (D-527), done 2026-12-31
The owner typed 1 to 3, the session did the rest in five minutes; nothing broke (journal 0597). The steps, for another project:
the owner types 1 to 3, the session does the rest. No tag goes with it, the old `v0.6.*` ones neither, so nothing is built.
1. An empty place on the own server.
2. `main` there. A look at the page: up to here it can be taken back.
3. An empty public repo on GitHub, and `main` there.
4. On GitHub: private vulnerability reporting (the link in SECURITY.md leads nowhere before), the owner watches the repo, the
   four labels of CONTRIBUTING.md, topics.
5. A clone as a stranger, every link, both pages looked at, and a letter to `../llm_vibecoding_standard`.

## The release
Each step on the owner's own yes; for 0.8.11 they gave it for all of them on 2027-01-01.
1. The signed tag `v0.8.11` in `../blik_public`, on the commit of the release; the owner's passphrase. Made with `TZ=UTC` in
   front, and `release-check` once more before the push: the tag of 0.8.11 has the owner's time zone in it, and stays so.
2. `main` and the tag to the own server, then to GitHub. The tag starts `release.yml` (about an hour, five files as a draft)
   and `macos.yml`. A public repo pays nothing for them.
   A job that fails with `HTTP 500` is GitHub's own fault: `gh run rerun RUN --failed`. Never the tag again.
3. The draft: the session loads the five files down, holds their sums and tries them, then it is published as a pre-release.
4. The AUR: `scripts/aur-pkgbuild.py`, `updpkgsums`, `.SRCINFO`, `release-check` once more, then the push there.
5. The answer to `../llm_vibecoding_standard` (its T-072): what broke, how long it took.
6. The lessons that had to wait until the repairs are public: the list in HANDOFF.md.
The commands with the addresses are in `bench/local/release-day.md`, which git does not track.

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
