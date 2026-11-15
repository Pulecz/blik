# 0367 - Brainstorm round 1 as rows, the command palette designed and ruled

- **Date:** 2026-11-15
- **Commits:** `bf755cb` (a media library organizer's round 0363), `4eaeef3` (T-326 .. T-335), `79e81a4` (DESIGN
  36), this entry's commit (the rulings, T-336 .. T-340)
- **Tier:** decide-session (docs only; no code, no build, no suite)
- **Decisions:** D-330, D-331, D-332, D-333
- **Done when:** TASKS holds the nine ideas as rows with a done-when each; DESIGN 36 exists
  with its `Searches:` line and SURVEY rows; the palette's four rulings are ledger rows and
  T-332's done-when is written from them.

> Plain English for an owner who does not read Rust fluently.

## What + why
After 0.6.111 the owner chose new ideas before the open rows and asked for a brainstorm. Of
thirteen ideas the owner took nine ("all 1-9 as tasks, great ideas ... 12-13 can wait") and
asked for a design of the sixth, the command palette: "what all commands could we have under
`: / ctrl+p` today? what makes more sense to add? no code work this session".

Three things came out of it.

1. a media library organizer's round 0363 (a report back, no ask): a media library organizer now starts every video list as a view
   tile (a media library organizer 6371e6cd), all 31 socket commands answered on 0.6.111, and the strip pages are
   in use (6856 strips read, 3192 with pages). T-255 waits on a media library organizer's own owner test; T-113's
   row has the numbers.
2. The nine ideas are T-326 .. T-335. Idea 2 was two results and became two rows (sort by
   capture time, time-gap groups). Two ideas turned out mostly built when their code was read:
   ratings (the `i` panel and ctrl+f's `rated` state exist; left are a threshold and the stars
   on grid cells, T-330) and annotate-a-copy (`[open_with]` has `copy = true`; left is the
   shipped satty example, T-335). Three citations in the first draft of the rows pointed at
   the wrong RESEARCH file and were corrected before the commit.
3. The palette: DESIGN 36, then four rulings.

## The owner's question, answered
**What a palette can hold today, with nothing new:** all 141 commands blik has, 176 rows when
the numbered ones (targets 1-9, open with 1-9, the chrome modes) are spelled out. Every
command already has a name for the config, a phrase in words (what `?` shows) and its keys,
and one function, `execute`, runs whichever arrives. So the palette is a searchable list
over what exists, and each row shows its key.

**What is worth adding, in order:** a direct pick where a key only cycles (the order, the
filter, the layouts, the theme); a number that goes to picture N; a file by its name; the
command line's batch verbs on the marked files; a few session settings. The owner wants all
of them (D-331); by the size rule they are six rows, T-332 first.

**How it will work (ruled):** `:` opens it everywhere; ctrl+p too, but not on a video or in
the tiles, because mpv has its own menu on ctrl+p and mpv's keys stay mpv's there (D-330,
D-180). Typed words match the start of words in a row's phrase or config name (D-332; no
fuzzy matcher, so no new dependency and no tolerance for a typo). A command that cannot act
right now is listed last, dimmed, and Enter prints why (D-333).

## Concepts explained
- **Command enum, one sink.** Every action in blik is one value of a Rust `enum` named
  `Command`. Keys, menus and the socket all turn into such a value and hand it to one
  function. A palette is one more thing that produces the value; it adds no second way to
  act. That is the 2026-08-27 ruling (O-1, journal 0007) paying off.
- **Guards.** `execute` starts with checks like "compare is open, so crop is refused". For
  D-333 these checks move into a function that only answers "can this act, and if not, why",
  so the palette can dim a row with the very same rule that would refuse it.
- **Word-prefix match.** `so sh` finds "order: sharpest" because each typed word starts a
  word of the row. A fuzzy match would also accept letters scattered through the row
  (`fscr` for fullscreen); Rerun's palette does that with the nucleo-matcher crate.

## Key files walked (read, not changed)
- `crates/blik-core/src/input.rs` - `Command`, `name`, `phrase`, `group`, `GROUPS`, the
  default key tables, `Mode` (its reserved palette line).
- `crates/blik/src/main.rs` - `execute` and its refusal lines.
- `crates/blik/src/chrome.rs` - `entry_label`, `key_of`, `command_on`: what a menu row shows.
- Rerun's `re_ui` `command_palette.rs` and `fuzzy.rs` (commit b2cc69cb2f): the closest tool,
  read for patterns (SURVEY "Command palettes").

## Assumptions + risks (the postmortem ledger)
- **Assumed:** every command is safe to send to `execute` in every mode (the menus already
  send the ones they hold). **Would break if:** a command outside the menus assumes its mode
  and panics or acts on the wrong thing. T-332's done-when has the test: every command in
  every mode acts or gives a reason. **DESIGN bet:** D-333.
- **Assumed:** word prefixes are enough on 176 rows written in plain words. **Would break
  if:** the owner types abbreviations that skip letters; then D-332 is ruled again.
  **DESIGN bet:** D-332.
- **Assumed:** mpv's menu on ctrl+p matters on a video. Whether blik's cores load mpv's
  select script at all is UNVERIFIED; if they do not, ctrl+p does nothing there and D-330 can
  give it to blik. **DESIGN bet:** D-330.
- **Assumed:** "eveyrthing a+b+c, d, e and f" means every part is wanted, not one release
  with all of it. **Would break if:** the owner meant one release; the releases are ruled at
  the build plan's start either way (D-270). **DESIGN bet:** D-331.
- **Assumed:** the direct picks (about 15 commands) do not crowd `?`. `?` lists the live
  keymap, so an unbound pick adds no line there (UNVERIFIED, checked in T-332).

## How to verify
`just docs-check` and `just ascii-check` pass. `grep -cE '^[|] T-(32[6-9]|33[0-9]|340) ' TASKS.md`
prints 15, the rows T-326 .. T-340; DESIGN 36.9 and the ledger hold D-330 .. D-333.

## Standard feedback
- Helped: rule 31, the search named Rerun's palette, whose blocked rows and "+ N more" cut
  went into DESIGN 36.
- Helped: rule 29, two brainstorm ideas marked UNVERIFIED were read in the code before they
  became rows and turned out mostly built.
