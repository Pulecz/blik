# 0394 - config.toml read strictly, the template's `##` / `# ` split (T-355)

- **Date:** 2026-11-24
- **Commits:** (this); 7ca1e14 (the thumbnail pool's idle wake, found by this row's suite run)
- **Tier:** 2
- **Decisions:** D-340 (the ruling, the plan's R11), D-351 (the window of a refused config)
- **Done when:** unit tests for each stop (unknown, type, duplicate, with file:line:key in the
  message) and for a retired key's warning; the all-on test; the template-id advanced so
  config.toml.new is written once; `blik init` writes the new template; chrome-test's start
  with the owner-shaped config unchanged.

> Plain English for an owner who does not read Rust fluently.

## What + why
Standard rule 32 (2.18.0) says a config file people edit is read strictly, and its template
shows every setting at its default with prose and settings told apart. blik's config did half
of that: an unknown key or table only printed a warning, a value of the wrong kind printed a
warning and used the default, and a syntax error dropped the whole file with a warning. A
warning on stderr is invisible when blik starts from a launcher, so a typo did nothing and
nobody saw why.

Now blik stops the start on any of these, naming the file, the line and the key:
- a table or a key blik does not read (`[view] sortt`);
- a value of the wrong kind (`recursive = "yes"` where true / false belongs);
- a key written twice, or broken TOML.

From a terminal the lines are on stderr and blik exits 2. Started as a window, blik also shows
them in a small window of its own (D-351), and q or Esc closes it. `blik --config /dev/null`
starts with the built-in defaults whatever the file holds.

What still only warns:
- a value of the right kind blik cannot use, such as a sort name it does not know or a number
  out of range;
- a chord or a command name it does not know;
- a key an older blik read and this one no longer does. An upgrade must never stop a file that
  worked (the media library organizer fell back to mpv when blik did not start, POSTMORTEM
  2026-11-20).

## Concepts explained
- **The kind of each key.** Every key blik reads is listed with what it takes: true / false, a
  whole number, a number, a string, or a list of strings. The test that turns every setting
  on checks these kinds against the template's own values, so the list cannot drift from the
  file.
- **Retired keys.** A key that leaves blik goes into a `RETIRED` list with the version that
  dropped it. Today the list is empty: the history of config.rs since v0.4.1 shows no key ever
  taken out. A test holds the list of every key blik reads today. A key that disappears without
  a `RETIRED` row fails it, and so does a new key nobody added to that list.
- **The template.** Its first lines explain the split: `##` explains, `# ` is a setting at its
  default, and deleting those two characters turns it on. The old template had the whole keymap
  live (345 lines), so every config written from it repeated the defaults. Now the keymap is
  commented out like everything else. Examples that are not defaults (target folders, open-with
  programs) are prose. Three settings have no literal default (unset means "the accent colour"
  or "the sheet theme's own"), so they are told in prose too.
- **"Turn everything on".** A test takes the `# ` off every setting line and parses the result.
  It must give no error and no warning, and exactly the built-in configuration. chrome-test
  starts blik with that file: it opens and shows a picture with nothing on stderr.

## Found on the way
chrome-test came in at 32.7 s against this PC's 30 s budget, twice. The two new launches took
0.06 s each. The extra 5 s was in the folder-watch case, where the grid's "settled" line waited
for the status line's 5 s fade. The thumbnail pool skipped thumbnails it already had without
waking the window, so a frame that checked "is the pool idle" a moment too early never got a
second look. The fix wakes the window when the skip leaves the pool idle (7ca1e14). Its unit
test fails without the fix. The suite took 27.7 and 27.9 s after it.

## Key files walked
- `crates/blik-core/src/config.rs`: `Kind`, `KNOWN_TABLES` with kinds, `RETIRED`,
  `strict_check`, `check_keys`, `check_open_with`, `line_in`, `LoadedConfig::errors` and
  `stop_report`, and the tests (four stops, the retired warning, the all-on test, the frozen
  list).
- `crates/blik-core/default-config.toml`: the split, the new head, the keymap commented out.
- `crates/blik/src/config_stop.rs` (NEW): `refused` (stderr, exit 2) and `stop_in_window`.
- `crates/blik/src/main.rs`, `cli.rs`: every config load stops on errors.
- `scripts/chrome-test.py`: a refused config's window and exit 2; the all-on start.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** everything now refused printed a warning before, so a working config stays
  working. **Would break if:** someone's config held an unknown key for months and they never
  saw the warning (a launcher start). Then 0.6.118 stops on it, and the window says which line.
  **DESIGN bet:** D-340.
- **Assumed:** blik's own line scan finds every key the template writes. **Would break if:** a
  user writes dotted keys (`view.sort = ...`) or inline tables; the error then names no line,
  but it still names the key.

## How to verify
- `just test` 744, `just test-minimal` 603, both clippy runs and `just fmt-check` clean.
  `config::tests` holds the new tests:
  - `an_unknown_key_or_table_stops_the_start_with_its_line`;
  - `a_syntax_error_or_a_duplicate_key_stops_the_start_with_its_line`;
  - `a_value_of_the_wrong_kind_stops_the_start_with_its_line`;
  - `a_key_an_older_blik_read_warns_and_starts`;
  - `every_setting_turned_on_gives_exactly_the_defaults`;
  - `a_key_blik_read_once_is_read_or_retired_never_unknown`.
- `python -I scripts/chrome-test.py`: 115 of 115 in 27.7 s on desktop (budget 30 s).
  - The refused config's window opens with no picture, stderr names `FILE:2: [view] sortt` and
    `FILE:3: [view] recursive`, and q exits 2.
  - The all-on template starts clean.
  - The first-run cases pass unchanged: the written config is the template with `[ui] chrome`
    live.
- `blik init` on scratch XDG dirs writes the new template; its only live lines are `[perf]`
  and this machine's `decode_max_mb`. The template-id is a hash of the template, so it moved
  with the new text, and the marker is advanced before `config.toml.new` is written: one
  `.new` per upgrade.
- `blik --config BAD sheet -o OUT IN` and `blik --config BAD shrink A.png`: both exit 2, the
  line on stderr, nothing written.
