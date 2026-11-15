# 0358 - The UI / UX audit's S rows in 0.6.105 (T-302, T-303, T-304, T-306, T-308, T-311, T-312)

- **Date:** 2026-11-15
- **Commits:** (this) T-302 + T-303
- **Tier:** 2 (each row's done-when ruled at the plan's start, D-323)
- **Decisions:** D-323 (this batch, its done-whens as written); D-150 (alerts amber on a plate);
  D-270 (S rows first)
- **Done when:** each row's TASKS line, as written in T-272 (DESIGN 35.1) and ruled by D-323

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
T-272's audit (DESIGN 35) shot every view of blik at 1280x720 and 3440x1440 and read each
shot against the GUI KB's house style. It found ten things; seven are small and go in
0.6.105 (D-323). This entry grows by one part per row.

## T-302 + T-303, the lines where there is no picture
- **T-302.** A picture that cannot open showed the decoder's own message in grey in the
  middle of the window, e.g. `damaged.jpg: decode error: Format error decoding Jpeg: "Found
  a marker with invalid length:0\n"`. Three problems:
  - it is no alert, though D-150 says a failure goes on the plate in amber;
  - `\n` is an escape the image crate left in its text, not a break;
  - it does not say how to go on.

  The line now goes on the status plate: `cannot open: damaged.jpg - decode error: Format
  error decoding Jpeg: "Found a marker with invalid length:0" - right / left the next /
  previous picture`. The keys are the ones bound now (a rebind shows its own; `--keys=mpv`
  too), and a list of one names none. An alert stays until the next key (H-59). A key that
  is not a move (`i`, say) clears it, so the line is raised again whenever the plate is
  empty while the picture shown is a failed one. Each visit raises it once.
- **T-303.** A filter that hid every picture left "no images in /the/whole/path" in the
  middle. That blames the folder for the filter's choice and says nothing of how out.
  It now reads `the filter (rated) hides all 10 pictures - ctrl+f changes it`. "no images
  in" is left for a folder that has none. The grid says the same.

Both lines come from one small module, `notice.rs` (D-261's advice: a new feature in its own
module, not in main.rs).

## Measured
- chrome-test's new case on the dev build: the plate's line found in `--verbose`
  (`blik: alert cannot open: damaged.jpg - ...`) with no `\n` in it and the keys named. Right
  moves on and raises nothing there; Left back raises it again. 38/38 checks; 34 launches in
  14.6 s (budget 19 s). On 0.6.104's binary the same three checks FAIL (no alert line).
- Unit tests: the reason folded to one line (the image crate's escaped break, real breaks
  and tabs, escaped quotes); the way on with both keys, one, none and a list of one; the
  emptied list's line for 10 hidden, 1 hidden, no key, and a folder with no pictures.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`Option::then_some`:** `(hidden > 0).then_some((rule, hidden))` is "the filter's facts
  if it hid any, else nothing". The line's function then has one `match` for every case.
- **Why the escape was there:** the image crate builds its message with `{:?}`, Rust's
  debug format. It quotes a string and writes a line break as the two characters `\` `n`.
  `one_line` folds those two, a real break and a tab into one space.

## Key files walked
- `crates/blik/src/notice.rs`: `one_line`, `cannot_open`, `empty_list`, and the two `App`
  methods that fill them from the key table and the filter.
- `crates/blik/src/main.rs`: `content`'s branch for a picture not decoded (or failed), and
  the `alerted_fail` field.
- `scripts/chrome-test.py`: the T-302 case.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a decoder's reason fits the plate's one line. **Would break if:** a long reason
  on a small window runs past its edge; the plate does not wrap (as before, where the centre
  text did not either).
- **Assumed:** the failed picture's id stays the same while it is shown. **Would break if:**
  a reload gives it a new id; the line is then raised once more, which is harmless.

## How to verify
- `cargo test -p blik --features heif,libwebp,wasm --bins notice`
- `just chrome-test` (the T-302 case); `BLIK=/usr/bin/blik python -I scripts/chrome-test.py`
  on 0.6.104 FAILs those three checks.
