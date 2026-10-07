# 0062 - `[edit] crop_aspect_ratios`

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-078 (T-004)
- **Done when:** the Shift-snap list of the crop comes from `[edit] crop_aspect_ratios`
  ("W:H" strings, default 1:1 / 4:3 / 3:2 / 16:9), bad entries warn and are skipped, `[]`
  turns the snap off; parser test; the owner tries a custom ratio in H-19.

> Plain English for an owner who does not read Rust fluently.

## What + why
While dragging a crop, Shift snaps the box to the nearest of a few aspect ratios (each also
turned, 3:2 and 2:3). The four were fixed in the code. Now they come from the config, so
someone printing 5:4 or making 2:1 panoramas adds theirs: `crop_aspect_ratios = ["1:1",
"3:2", "5:4", "2:1"]`. An entry that is not two whole numbers above zero (`"wide"`, `"0:3"`,
a bare number) warns at start and is left out. The rest still works. An empty list makes
Shift do nothing special.

## Key files walked
- `crates/blik-core/src/config.rs` - `crop_aspects_from_toml`, `DEFAULT_CROP_ASPECTS`.
- `crates/blik/src/main.rs` - `drag_rect` takes the list; `App::crop_aspects`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nearest-ratio snapping still feels right with longer lists. **Would break
  if:** two close ratios (5:4 and 4:3) make the box jump while dragging - the owner's test
  will show it.

## How to verify
- `make test` (config.rs `crop_aspect_ratios_parse_skip_bad_and_allow_empty`).
- Owner: H-19 did not try the 2:1 snap; H-20 (2026-10-07): Shift snaps only to 2:1 / 1:2.
