# The public release (T-069)

What is ready, what the rehearsal showed, and the steps of the day. How-to and tools: llm_slop_rules' `release/README.md`.
Nothing here is done without the owner's yes to that step: the history rewrite, the push, the AUR.

## Ready in the files
README (who wrote it, why not the others, licences), `LICENSE`, the built-in fonts' licences, `CONTRIBUTING.md`,
`SECURITY.md`, the issue and pull request forms, no home folder and no mail address in any file.
The README has six pictures and a film (`docs/media`, CC0 material, `just demo` makes them again).
`python -I scripts/aur-pkgbuild.py URL` writes the AUR's PKGBUILD from `dist/PKGBUILD`.

## The day
1. The addresses (D-446): the source at https://git.pulec.foo/blik, a mirror at https://github.com/Pulecz/blik. The public name
   and the account's noreply address are public_release_standard's (its STANDARD.md, section 2): never in a file, only in the
   release clone's git config.
2. The session clones the repo into a folder of its own, sets that name and address there, copies the
   label map beside it and adds one row to the copy, for this PC's name: `NAME<TAB>main-pc<TAB>`. The name stands in the
   tables of BENCHMARKS.md, in 882 file names of the history and in 144 commit messages. The row goes into the owner's own
   map only after that day: `just names-check` reads it and would refuse every commit here until then. The session writes the
   list of what must not go out at all (the 24 photographs of `bench/charts/proof-*.jpg`, D-130) and runs `scrub-history`.
3. `release-check` on the new history; what stays is ruled in `.release-check`, each row with its reason.
4. auditer's review and stamp (T-107), the owner's read-through, the signed tag.
5. The owner pushes: zabagit first, then the mirror. Then `updpkgsums` and the AUR.

## The rehearsal (2026-12-23, journal 0541)
On a clone in a scratch folder; blik's own repository was not touched. Three runs of `scrub-history`, 5 minutes each for 1746
commits and 135 tags; every check of its report ok. `release-check` before and after:

| | failures | what is left |
|---|---|---|
| before any work (5560773) | 139,596 | |
| the files done, the map with this PC's name | 2,894 | names that begin with a capital, made-up homes and an address in old versions |
| and `scripts/release-drops.py`, and the capital spellings in the map | 24 | 20 to accept with a reason (other people's text, a font, two texts of tests), the read-through, the audit stamp, 2 sums the AUR recipe gets after the tag |

For step 2 this means: the copy of the map also gets each name's capital spelling as a row of its own, until `scrub-history`
matches without case (asked of its makers, 2026-12-23), and `python -I scripts/release-drops.py > drop.tsv` writes the drop
list.
