# 0604 - The first release

- **Date:** 2027-01-01
- **Commits:** this commit
- **Tier:** 2
- **Tasks:** T-069, T-644
- **Decisions:** D-534
- **Done when:** a stranger can load every file down that README.md names, and each was tried from the tag

> Plain English. blik 0.8.11 is public, with packages for Debian, Ubuntu, Fedora, openSUSE, Windows and Nix. From the signature
> to the published page it took 38 minutes, 33 of them GitHub's builds.

## What was done
The owner signed the tag, the session pushed it to both servers. GitHub built five files into a draft that nobody sees. Each
was loaded down and held against its checksum. The zip ran through all 21 parts of the Windows test. Nix and the AUR's recipe
built from the public tag in fresh containers on the test PC, and both showed a picture and played a clip. Then the draft was
published.

## What went wrong
- **The tag tells the owner's time zone.** The command that the session gave had no `TZ=UTC` in front, though the standard's
  own steps have it. `release-check` says so, and it ran on the tag only after the push. A public tag is not made again, so it
  stays. The step in docs/public-release.md names both now.
- **GitHub answered `HTTP 500`** when the draft was made, and skipped all five builds. Its second try worked. T-646 lets the
  step try again by itself.
- **59 GB of blik lay on the test PC,** whose disk was 97 % full, and another project found it. The session had kept its build
  folders there so that the next run is short, had named a part of it in the last line of a report, and the images and the
  store of Nix not at all. All of it is gone. The scripts for that PC delete what they made at their end, also when they fail.
  A full check builds everything anew that way, 6 to 9 minutes.
- **Two checks of the window suite failed on the package** and were right to be looked at, and both were the test's fault
  (0603).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a pre-release is enough of a sign that this is an early version. **Would break if:** people take the packages for
  finished: then the first reports say so. **DESIGN bet:** D-508.
- **Assumed:** the next version goes the same way, with the tag as its only step by hand beside the AUR.

## How to verify
- https://github.com/Pulecz/blik/releases/tag/v0.8.11 without a login: five files, five checksums.
- `nix run github:Pulecz/blik/v0.8.11 -- --version`
