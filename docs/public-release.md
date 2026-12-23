# The public release (T-069)

What is ready, what the rehearsal showed, and the steps of the day. How-to and tools: llm_slop_rules' `release/README.md`.
Nothing here is done without the owner's yes to that step: the history rewrite, the push, the AUR.

## Ready in the files
README (who wrote it, why not the others, licences), `LICENSE`, the built-in fonts' licences, `CONTRIBUTING.md`,
`SECURITY.md`, the issue and pull request forms, no home folder and no mail address in any file.
`python -I scripts/aur-pkgbuild.py URL` writes the AUR's PKGBUILD from `dist/PKGBUILD`.

## The day
1. The owner adds one row to the label map, for this PC's name: `NAME<TAB>main-pc<TAB>`. It stands in the tables of
   BENCHMARKS.md, in the names of the raw files and in 143 commit messages; nothing in the files needs an edit.
2. The session clones the repo into a folder of its own, sets the public name and the noreply address there, writes the
   list of what must not go out at all (the 24 photographs of `bench/charts/proof-*.jpg`, D-130) and runs `scrub-history`.
3. `release-check` on the new history; what stays is ruled in `.release-check`, each row with its reason.
4. auditer's review and stamp (T-107), the owner's read-through, screenshots, the signed tag.
5. The owner pushes. Then `updpkgsums` and the AUR.
