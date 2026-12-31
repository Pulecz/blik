# 0596 - Names people know, and a list that stays where it is scrolled

- **Date:** 2026-12-30
- **Commits:** d8a3faa3 (the list), a2f93911 (Windows), this commit (the names); 0.8.7
- **Tier:** 2
- **Decisions:** D-526, D-524
- **Done when:** T-634: a wheel test in the list of programs and in a list of choices fails on 0.8.6 and passes.
  T-633, T-635, T-636: a test fails for a thing without a line in the table or with another name; no word is cut

## What + why
The owner opened the list of programs in the settings window, turned the wheel, and the list jumped back. It is one
fault in one line: the window told the list "the marked line has to be in sight" in every frame, so whatever the wheel did
was undone in the next one. Every list of that window had it once it was longer than the window: the themes, the
programs, the folders.

The other lists of blik (recent folders, the menu of a tile, the presets of an export) did it right, each with a
switch of its own that said "the mark has just moved". The settings window was new and had no such switch. So the
repair is not a fifth switch. The list itself knows now when it has to go to the mark, and the callers only say which
line is marked.

## 0.8.6 on Windows, from GitHub's own zip
GitHub gave machines at 21:43, after more than three hours: five packages and the Mac, all ten jobs green. The Windows
zip it built is the one tested: 490 steps in 21 parts, 86 s, no fail. Two faults first, both in the test. The part
`settings` waited for the text editor after Enter on the row of the keys, which since 0.8.6 opens blik's own editor; it
clicks the button for the file now. And it saved "backwards" into the config that the parts behind it read, so three of
them met the folder in the wrong order; it has a file of its own.

## The names
blik said "take it out", "none of your own", "behind the picture". They were invented here, one by one, each to be plain
English, and nobody had read them anywhere before. The owner had asked for the opposite in two other projects. So every
name was looked up: in the texts of XnView MP, nomacs, Geeqie, gThumb, Loupe, qView and qimgv, in VLC, mpv and Haruna for
videos, in KDE's own words for buttons. A script checks that each quoted word stands in the program it is quoted from;
410 claims, and the wrong ones showed at once.

The table has 672 lines. 464 have a program that says it so, 208 have none, most of them because the thing itself is
blik's (keys 1 to 9 that move, tiles, clip screens). 373 things have a new name.

**Two kinds of old names hid behind the table.** First the messages: "CULL ARMED", "3 marked", "order: by time", some 200
texts in 42 files, which no table holds. They were read through once, all of them, and follow the names now. Then the
files around the program: the comments of the config template, `--help`, the man page, the manual, and the test scripts
that read a word off the screen.

**0.8.7 goes to the owner before the 208 are read** (161 rows on a page, families as one). A name is easier to judge in its
menu than in a list, and what they change is 0.8.7-2. GitHub, the Mac and the public copy wait for their answer, so those
builds run once.

**One reading was not enough.** The package's suite found "compare is off" where the rest says "closed", and behind it
stood more: "CULL ARMED" over the picture (only the grid's plate had been changed), "read again", "a spread". The quick
build used for the first check had no JPEG XL library beside it, so that suite had stopped before it came to the line; two
failures "only because of the build" were taken as harmless. A script now lists every text of the window, 2,238, and they were
read again: about 20 leftovers. The largest was no word but a habit: a refusal began with the command's id from the config
("compare_swap: compare is closed"). The plate says the name now, the log keeps the id.

**The owner read the 161 rows the same evening:** "I don't see anything wrong, good changes". None changed, "picture" stays.
So 0.8.7-2 has the leftovers repaired and nothing else.

**The README's pictures say the same words now.** The film did not start at first: its script waited until the recording had
a byte, and a screen that stands still gives the recorder so little that it keeps it in its buffer for more than ten
seconds. It waits for the recorder's own word now.

**A suite that never ran looked like a broken program.** In the first round on 0.8.7-2 chrome-test ended after one second,
rc 1, without a check. Its log was gone with the next run, so the cause is measured, not read: a test rig refuses to start
above 1.5 busy cores that are not its own, and beside two other suites 5 of 43 readings are above that. suite-lanes.py starts
such a suite again (eight times at most) and says so. The whole round after it: ten suites, 1,416 checks, 171 s, all pass; the
video suite 232 of 232.

## Concepts explained (Rust / Wayland / GPU / terminal)
**In immediate mode "do it once" has to be remembered.** The code that draws a list runs in every frame. A wish such as
"scroll there" is right in one frame and wrong in all others, so something has to remember that it was done. egui keeps
small values between frames under the id of a part of the window; the list keeps three there: the marked line, the number
of lines, and the frame it was last drawn in.

**Four reasons to go to the mark:** the list was not there in the frame before (it has just opened), another line is
marked, the number of lines changed (somebody typed into its search), or a key was pressed. The last one is for the user
who scrolled away and presses an arrow: the mark may stay where it is, at the end of the list, and still wants to be seen.

**A sizing pass draws without showing.** egui sometimes runs a window once only to learn its size. That pass is not
counted, or the first real frame would think it was the second.

**`include_str!` makes a document part of a test.** The table is compiled into the test program, so a changed table and an
unchanged program cannot both pass. The price: whoever builds the tests needs the file.

## Trade-offs
- "Picture" stays, where most programs say "image": it is blik's word in every sentence, and XnView, darktable and KDE have
  it beside "image". The owner read it so and keeps it.
- The messages are not in the table. A line for each of some 900 texts would be read by nobody; the rule for them is that
  they use the table's names.
- A key that means nothing to the list brings the mark back into sight as well. It is what a text editor does.

## Key files walked
- `docs/names.md`, `crates/blik-core/src/names.rs` - the table and the tests that hold it and the program together.
- `crates/blik/src/settings/words.rs` - every button and field of the settings window in one list.
- `crates/blik/src/list_box.rs` - `list`, `goes_to` - the one place that decides about scrolling to the mark.
- `scripts/settings-test.py` - `lists` - sixty programs and sixty themes in a real window, a real wheel.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a list keeps the id of the part it is drawn in from frame to frame. **Would break if:** a caller draws it in
  a part whose id changes with each frame; the list would think it had just opened and be pinned again.
  **DESIGN bet:** D-524.
- **Assumed:** a word two programs share is one people know. **Would break if:** users of a phone or a Mac come with other
  words; the table has none of their programs. **DESIGN bet:** D-526.
- **Assumed:** nobody reads the changed lines of `--verbose` (double pages, magnifying lens, tile toolbar, alerts) in a
  script of their own. **Would break if:** the media library organizer does; its letter says which changed.

## How to verify
`SET=lists python -I scripts/settings-test.py`: on 0.8.6 the first line stands at 190 before and after eight notches of
the wheel, and the check fails; now it leaves and stays away until a key is pressed.

## GUI KB feedback
The lesson was there ("scroll once per change", from another project) and was not followed, because it tells each caller
to remember. The addition: put the memory into the list, so that a caller cannot forget it.

