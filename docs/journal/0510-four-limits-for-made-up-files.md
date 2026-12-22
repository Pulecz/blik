# 0510 - four limits for made-up files

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-430 (an `.svgz` has a limit)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
auditer read the fixes of 2026-12-19 again (T-467 to T-469): all three hold. Beside them it found four older weaknesses, to
be closed before the next release. Three let a file made for the purpose cost far more than it weighs, one shows too much.

- **T-517, a RAW's tables.** The walk that looks for the preview had a cap on the directories it read, none on those it
  had put aside to read. An offset counts now when it is put aside.
- **T-518, a photo's camera index.** Each preview it names was read, however many and however often the same one. A place is
  read once, a thumbnail looks at 16 at most, and `blik check` stops at previews that lie over each other: pictures side by
  side can never be longer together than their file.
- **T-519, an `.svgz`.** The library unpacks it without a limit. blik unpacks it now, up to 128 MB, and hands over the text;
  a gzip inside the gzip is then no drawing instead of a second unpacking.
- **T-520, a web address with a login.** The window's title could show a part of it. The title follows the rule the waiting
  line has had since T-469: where the host cannot be told from the login, it says "picture from the web".

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no camera names more than 16 previews that matter for a thumbnail. **Would break if:** one lists the fitting
  one later; the thumbnail then comes from the picture itself, slower and right.
- **Assumed:** no drawing anybody keeps has more than 128 MB of text. **Would break if:** one does; it says so, and an
  unpacked `.svg` of that size still opens.

## How to verify
`cargo test -p blik-core --lib -- a_files_tables a_long_camera an_svgz a_urls_label`: the tests check the capped counts and
sizes, not the memory.
