# 0559 - The Windows zip

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Tasks:** T-548
- **Decisions:** D-452 (DESIGN 47)
- **Disk:** the zip is 44 MB; `target/windows` with it 4.6G, under the 20 GB cap of target/

## What + why
The owner ruled how people get blik for Windows: GitHub builds a portable zip from the tag, and the README says how to build it
at home. One script makes the zip, here and there, so what is tested here is what GitHub gives out.

## Concepts explained
- **A workflow** is a file GitHub reads from the tag it was pushed with. This one runs only for tags from v0.7 on, may write
  nothing but a release, and uses no ready-made step of a stranger, only git, podman and gh.
- **A draft release** is seen by the owner alone until they publish it. A wrong build is deleted there and nobody had it.
- **The same bytes twice.** A zip holds the time and the order of its files; both come from the commit here. Two builds of
  blik.exe in two folders differed in six bytes, the time the linker writes into a program; it does not write it any more, so
  anybody can check GitHub's blik.exe against their own. libmpv and libarchive still differ from build to build: some of their
  parts write down when they were made. (This entry first said that the whole zip is the same: the two runs behind that had
  shared one build. A fresh clone showed it.)
- **Licences.** Who gives out a program gives out the texts of what is in it. cargo knows the crates; each text is printed once,
  above it the crates that carry it. 42 crates ship no text of their own and are listed with their address.

## Decision ledger
- **Assumed:** the workflow works on GitHub. It cannot be tried before the first push. Its script ran here from a fresh clone.
- **Assumed:** GitHub's machine has podman and 14 GB free; the build needs about 5.
- **Risk:** a source of one of the 24 libraries moves. The build then stops at the checksum or the download, and the zip is
  late.
- **Tried for real:** the README's way for Windows, on the Windows PC with Microsoft's compiler: 3 min 53 s, 34 MB, shows
  pictures, and plays a clip and opens a book with the zip's `lib` beside it.

## How to verify
`just windows-zip` here and in a fresh clone: `blik.exe` has the same checksum. `just windows-test` tests what is in it.

## What this unlocks / next
The first public release (T-069) can name a Windows version. After it: SignPath Foundation, if the owner wants the warning gone.
