# 0395 - 0.6.118 built and checked; h162 folded into h163 (D-341 batch E)

- **Date:** 2026-11-24
- **Commits:** 74afea6 (the bump), c24fb5e (the fuzz lock), this entry's commit (the replay's
  routes, H-163)
- **Tier:** 2 (the replay script's new routes; the release itself is tier 1)
- **Decisions:** D-341 R13 (a batch never waits for the previous owner test), D-297, D-348 ..
  D-351
- **Done when:** the package built with its check(); installed-test green on it; h163's routes,
  the scripted one and a minimal one, CHECK ok on it; the owner's h163 and the tag still to come.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
0.6.118 carries batch E, the last viewer rows of the plan:
- blik stats's report on a plate, for the list or the marked (T-339, journal 0391);
- the list follows its folder: a picture copied in joins, a deleted one leaves (T-326, 0392);
- up to four compare panes, a / shift+a / ctrl+tab (T-331, 0393);
- config.toml read strictly, the template split into `##` prose and `# ` settings (T-355,
  0394), and the thumbnail pool's idle wake its suite run found (7ca1e14).

0.6.117 was built but never installed, so its owner test h162 moves into h163 unchanged as
steps 1-11 (R13). h162 already held h161's to h159's steps. h163's steps 12-15 are the four new
features. 0.6.117 stays untagged.

Step 16 reads the owner's own config.toml with the new rules, through `blik --selftest-decode`,
which opens no window. Everything 0.6.118 refuses printed only a warning before, so a config
that held a typo for months would now stop blik. The step finds that before the owner's next
real start does. Only the error count, and each error's line number and key, reach the log; the
file's path is cut off. The step also says whether 0.6.118 wrote config.toml.new beside the
owner's file. Every blik start writes it once after an upgrade that changed the template, and
this one did.

## Key files walked
- `scripts/route-replay.py`:
  - A12-A16 in h163's order: the stats plate on the 4 files, then on the 2 marked; the folder
    watch in the grid, b copied in and a deleted, c kept shown; four compare panes, a fifth
    refused, ctrl+tab, Right past the held three, shift+a; a refused config's window, both lines
    on stderr and exit 2; a config of one's own read by `--selftest-decode`, clean, then with an
    unknown key.
  - B3: the new features once each, in another order. It covers a duplicate key's window, three
    compare panes down to two, the stats plate inside compare, and the watch in the viewer (a
    deleted file first, then one copied in).
- `h163.sh` (gitignored), H-163 in TODO_human.md.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the owner's config holds nothing that 0.6.118 refuses. **Would break if:** it does;
  then step 16 prints CHECK FAIL with each line and key, and the owner's next start shows the
  same lines in a window. **DESIGN bet:** D-340.
- **Assumed:** inotify sees the run folder under ~/tmp (a local disk). **Would break if:**
  ~/tmp is on a network mount; then step 13's plate says "not watched" and its CHECKs FAIL with
  that reason. **DESIGN bet:** D-349.

## How to verify
- (filled when the build and the suites have run)
