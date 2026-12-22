# 0393 - compare with up to four panes (T-331)

- **Date:** 2026-11-24
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-350 (as built), the plan's R6, D-136 (compare), D-217 (pairs)
- **Done when:** the pane count and its keys ruled (R6), a DESIGN section (DESIGN 17's "Up to
  four panes"); unit tests for the layout and the link; compare-test cases for 3 and 4 panes;
  the 2-pane cases unchanged.

> Plain English for an owner who does not read Rust fluently.

## What + why
Compare showed two pictures: the active one, which riffles, and the reference. Now it holds up
to four:
- `a` keeps the active picture in a new pane, and the active pane moves on to the next picture.
  Three panes sit in a row (`v` makes a column), four as 2x2. A fifth `a` is refused with a line.
- ctrl+tab makes the next pane the active one, round. The pictures stay where they are. The
  ACTIVE badge moves, and that pane's picture is the one the riffle and the cull keys act on.
- shift+a drops the active pane. The next pane becomes active and the others close up. Two
  panes always stay.

Zoom and pan stay linked: every pane follows the active one, as the reference did. The riffle
skips every held picture. x, shift+x and the blink still act on the active pane and the
reference. The media library organizer's pairs (`--compare-pairs`) refuse the three keys and
keep their two panes.

## Concepts explained
- **A role and a place.** Before, the active picture was always the left pane and the reference
  the right one. ctrl+tab must move the highlight while the pictures stay put, so each role
  (active, reference, each held pane) now has a screen place of its own ("slots"). ctrl+tab
  trades the active role with the role in the next place: that picture becomes the shown one,
  and the old shown picture is kept where it was.
- **Two panes are unchanged.** With two panes the places are the old ones (active left,
  reference right), and the layout and the automatic split come out exactly as before. A unit
  test checks the two-pane layout against the old function. compare-test's 2-pane and pairs
  checks pass unchanged.

## Key files walked
- `crates/blik-core/src/compare.rs`: `layout` (2, 3 or 4 cells), `auto_split_of`, `Pin`,
  `Compare::pins` / `slots`, `pin`, `next_pane`, `drop_active`, `drop_held`, `follow_pin`, and
  four new tests.
- `crates/blik/src/compare.rs`: the three commands, `compare_free_near`, the riffle's skip and
  the fix over every held picture, the cells by place, each pin's texture and strip.
- `crates/blik/src/main.rs`: the held pictures stay decoded; the zoom anchor in the pane under
  the pointer.
- `crates/blik-core/src/input.rs`, `palette.rs`, `default-config.toml`: `compare_pin` (a),
  `compare_unpin` (shift+a), `compare_next_pane` (ctrl+tab).
- `scripts/compare-test.py`: `run_panes`, and the test's own copy of the layout for 3 and 4.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** four panes are big enough to judge. **Would break if:** on a laptop each 2x2
  pane is too small to see focus; then 4 waits for a key that maximises one pane. **DESIGN
  bet:** D-350.
- **Assumed:** a held picture that leaves the list (a cull from another pane, the folder watch)
  should just close its pane. **Would break if:** the reference leaves with no pin left; compare
  then closes with its line, as before.

## How to verify
- `just test` (739; compare's `three_panes_sit_in_a_row_or_a_column_and_four_in_two_by_two`,
  `pins_take_the_next_slots_and_ctrl_tab_moves_the_active_role_not_the_pictures`,
  `shift_a_drops_the_active_pane_and_the_slots_close_up`,
  `a_pin_follows_the_active_view_while_linked`), `just test-minimal` (598), both clippy runs
  and `just fmt-check` clean.
- `python -I scripts/compare-test.py`: 78 of 78 in 9.9 s on desktop (its budget 13 s).
  `run_panes` on the six generated pictures:
  - `d`, then `a`: three in a row, blue (active), red, green.
  - `a` again: 2x2, gray red on top, green blue below.
  - A third `a` is refused (no `panes 5`). ctrl+tab makes red active, and the four colours stay.
  - `l` riffles past the three held pictures to 5-stripes.
  - Linked zoom shows the white centre in every held pane, and `f` goes back to fit.
  - shift+a drops the stripes pane: three in a row, gray green blue, green active.
  - Esc closes, with no panic.
