# 0395 - 0.6.118 built, its suites found the watch losing a file; 0.6.119 checked (D-341 batch E)

- **Date:** 2026-11-24
- **Commits:** 74afea6 (the bump), c24fb5e (the fuzz lock), f0b6e92 (the replay's routes, H-163),
  1a9df4a and 938a0ce (the replay's fixes), 2ed69f4 (the fleet ships the template), bf7cca8 (the
  watch's fix), bde8334 (T-352's check), 2a209a0 (0.6.119), this entry's last commit (the results)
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

## Found by the suites: the watch lost a file that came back (0.6.118 -> 0.6.119)
plugin-test on the 0.6.118 package (testpc) failed FD / FE: after `1` moved c.png out and `u`
moved it back, the list held 5 pictures, not 6, with c.png on disk. RN failed the same way after
F2's rename, its undo and its redo.

The cause is T-326's watch (journal 0392). While blik's own file work runs (the cull, the undo),
the watch's batches wait, so the move out and the move back reached the list as one batch: c.png
vanished, c.png appeared. Taken in event order, c.png left the list, and the "appeared" was
skipped because c.png was still listed at that moment. The batch now settles against the folder
as it is when the list takes it (`Change::settle` in blik-core's watch.rs):
- a path that vanished but exists again is dropped, and so is one that appeared and is gone again;
- a rename whose new name is gone again is dropped, and its old name counts as vanished when
  that is gone too;
- a rename whose old name is back counts as the new name appearing.

Two unit tests hold it. `a_file_that_left_and_came_back_in_one_batch_stays_listed` also shows
the same batch losing c.jpg without the settle. `a_rename_undone_and_redone_in_one_batch_ends_as_the_folder_is`
covers the renames. The package had been handed over but not installed (pacman still showed
0.6.113), so 0.6.118 stays untested and untagged, and 0.6.119 carries the fix. chrome-test's one
FAIL on testpc was the fleet's: it shipped no `default-config.toml` for the T-355 case
(2ed69f4).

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
- 0.6.118: `just build`, check() 744 passed. On testpc the suites FAILed plugin-test FD / FE / RN
  (the watch, above) and chrome-test's template read (the fleet); clipsync as below. The replay
  here reached 113 of 113 after two fixes of its own: A7 counts 10 compare rows now (T-331's three
  commands), and A16's scratch config moved under route A's folder, which each run clears.
- 0.6.119: `just build`, check() 746 passed; namcap lists the same dlopened libraries and the
  known ld-linux note. The extraction holds usr/bin/blik (sha256 08786440c18e5e95...) and
  usr/lib/blik/libblik_jxl.so (b7e5630df52fe29a...).
- installed-test on 0.6.119 on testpc through the fleet (`sh scripts/fleet-installed-test.sh
  bench/scratch/pkg-0.6.119/usr/bin/blik testpc "chrome dialog video plugin ipc compare
  collage"`), 412 s by the clock, the suites 382 s of their 437 s:
  - ipc 266 of 266, plugin 151 of 151 plus its 23 timing checks, collage 58 of 58 plus 1,
    dialog 32 of 32, chrome 114 of 114 (31 s of its 35), compare 78 of 78.
  - video: 447 of 448. T-352's right click on a view tile passes (T-352 done). clipsync's h129 2c FAILs as
    on 0.6.117 and 0.6.113, the same signature `(('0', 48, True), 2, [1])`: T-359, not this
    batch. The tag waits on it and on the owner's y.
- `BLIK=bench/scratch/pkg-0.6.119/usr/bin/blik python -I scripts/route-replay.py` here, after
  rig-preflight: 113 of 113 (route A, A1-A16 in h163's order, and the minimal routes B, B2, B3).
- After the owner's install: `sha256sum /usr/bin/blik /usr/lib/blik/libblik_jxl.so` against the
  extraction's hashes above.
