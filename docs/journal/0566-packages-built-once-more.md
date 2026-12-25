# 0566 - the packages built once more: what each build room lacks, and two causes of slowness

- **Date:** 2026-12-25
- **Commits:** this commit
- **Tier:** 2
- **Tasks:** T-593
- **Decisions:** D-491 (DESIGN 51)
- **Done when:** Fedora, openSUSE and Nix end in PASS, timed before and after

## What + why
The packages for other distributions were last built on 2026-12-24. Before auditer's stamp they were built once more, from
the public copy. Debian 13 and testing passed. Fedora, openSUSE and Nix did not, and nothing in blik itself was wrong:

- **A test asked for HEVC.** `a_cropped_picture_gets_the_large_room`, written that afternoon, also decoded a HEIC. Fedora
  and openSUSE ship no HEVC decoder. That one line stands now in a test which their recipe leaves out for this very
  reason.
- **Three tests make a setuid file.** They came with the repairs of 2026-12-24. A Nix build may not set that bit, so they
  are left out there by name.
- **rpmlint took the icon folder for a brand.** The packages ask for `hicolor-icon-theme` since blik has an icon.
  openSUSE's rpmlint wants a version for every name that ends in `-theme`. An exception in a file satisfied it, and
  Fedora's rpmlint then called the unused exception an error. The line asks for `>= 0.17` now, which both take.
- **The JPEG XL module was not beside the program.** Nix compiled its tests with the release's flags until now, and the
  module lay there. In the test profile the program under test stands in another folder, so the module is copied there
  too, as in the other recipes. And `cargo auditable`, which Nix and openSUSE use, takes `--config key=value`, not a file.
- **A test did not compile.** My own first repair, sent to the test PC before the compiler here had seen it.

**Slow, twice for nothing.** The owner saw ds's rpm take 12 minutes and asked. Two causes, both the distributions'
defaults:

| on the test PC, two builds side by side | before | after |
|---|---|---|
| Fedora: blik compiled | 373 s | 292 s |
| Fedora: tests compiled | 242 s | 118 s |
| Fedora: all, with the trial | 742 s, to the red test | 588 s |
| openSUSE: blik compiled | 276 to 306 s | 212 s |
| openSUSE: tests compiled | 98 to 112 s | 93 s |
| openSUSE: all, with the trial | 540 s, to the red test | 496 s |
| Nix: tests compiled | 288 s | 115 s |
| Nix: all, with the trial | not known | 471 s |

The last build of Fedora ran alone: 167 s for blik, 83 s for the tests, 406 s in all.

Fedora and openSUSE compile every crate with full debug information, for a package that is not released. And Fedora's
`%cargo_test` and Nix compile the tests with the release's own flags.

## Concepts explained
- **Link-time optimisation:** the compiler looks once more at the whole program when it is put together. It makes blik
  faster, and it costs that time again for each program: 19 of them are test programs that run for a second.
- **`install -s`** takes the names of functions out of a program while it is copied. rpm did that itself as long as it
  made a debug package.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a test that needs a decoder, a right or a mount says so in its name or in the recipes' lists. **Would break
  if:** the next test asks for something else. Only a build in each room finds that, and it costs minutes; GitHub makes
  all five at the release, before anything is published.
- **Risk:** the package is what people get, and its tests ran against other programs than before: compiled plainly, not
  with the release's flags. Debian's and Arch's always did.

## How to verify
`bash scripts/release-file.sh fedora TAG`, the same with `opensuse`, and `just nix-check TAG`.
