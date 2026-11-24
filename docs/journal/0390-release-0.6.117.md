# 0390 - 0.6.117 built and checked; h161 folded into h162 (D-341 batch D)

- **Date:** 2026-11-24
- **Commits:** 59f19d2 (the bump), a44506d (the fuzz lock), cb53ca9 (the "+ N more" line's
  reveal), b440d04 (H-162), this entry's commit (the replay's routes)
- **Tier:** 2 (the replay script's new routes; the release itself is tier 1)
- **Decisions:** D-341 R13 (a batch never waits for the previous owner test), D-297, D-344 ..
  D-347
- **Done when:** the package built with its check(); installed-test green on it; h162's routes,
  the scripted one and a minimal one, CHECK ok on it; the owner's h162 and the tag still to come.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
0.6.117 carries batch D, the palette's follow-ups:
- colour management and the tiles' sound as commands for the session (T-340, journal 0386);
- the marked moved into date folders (T-338, 0387);
- optimize, strip, orient and recompress copies of the marked (T-337, 0388);
- going to a file by its name (T-336, 0389, B-85).

0.6.116 was built but never installed, so its owner test h161 moves into h162 unchanged as
steps 1-7 (R13). h161 already held h160's and h159's steps. h162's steps 8-11 are the four new
features. 0.6.116 stays untagged.

Writing step 11 found a flaw before the package went out. Page Down to the last of 50 file rows
scrolled only that row into view, so the "+ 11 more file names" line the step promises stayed
below the box's edge. The last row selected by a key now brings that line into view too.
`--verbose` says so once (`blik: palette '+ 11 more' line in view`), and chrome-test and the
replay wait for that line. The package was rebuilt from that commit. The first build never left
the session.

Step 8 asks about the words only: the plate's "off (this session)" and the row's "- on". The
colour change on the P3 card is 15 levels of red, which the eye may miss (POSTMORTEM
2026-11-11). chrome-test measures it on the rig's screen: (215, 93, 0) managed, (200, 100, 0)
not.

## Key files walked
- `scripts/route-replay.py`:
  - A8-A11 in h162's order: colour management off and on; date folders with the count line,
    the move and u; strip with its confirm line and u; recompress's two JPEG XL copies; `zeb`
    and `beach` by name, with the "+ 11 more" line in view.
  - B2: the four features once each, in another order.
  - A7 reads the palette's row count from blik's opening line (208 now, not 200).
- `h162.sh` (gitignored), H-162 in TODO_human.md.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the owner's machine has cjxl for step 10's recompress (libjxl's tools, as on this
  PC). **Would break if:** it is missing; then the row names the missing tool and step 10's
  last CHECK FAILs with a reason. **DESIGN bet:** D-100, D-346.

## How to verify
- `just build`: check() 725 passed; namcap on the package lists the same dlopened libraries
  and the known ld-linux note (journal 0040). The extraction holds usr/bin/blik (sha256
  32143549728abdcd...) and usr/lib/blik/libblik_jxl.so (58e54b6a5949db9c...).
- installed-test on testpc through the fleet, and the replay: the next commit files them.
- After the owner's install: `sha256sum /usr/bin/blik /usr/lib/blik/libblik_jxl.so` against the
  extraction's hashes above.
