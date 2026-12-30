# 0596 - Names people know, and a list that stays where it is scrolled

- **Date:** 2026-12-30
- **Commits:** this commit (the list); the names follow in this entry; 0.8.7
- **Tier:** 2
- **Decisions:** D-526, D-524
- **Done when:** T-634: a wheel test in the list of programs and in a list of choices fails on 0.8.6 and passes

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

## Trade-offs
- A key that means nothing to the list brings the mark back into sight as well. It is what a text editor does.

## Key files walked
- `crates/blik/src/list_box.rs` - `list`, `goes_to` - the one place that decides about scrolling to the mark.
- `scripts/settings-test.py` - `lists` - sixty programs and sixty themes in a real window, a real wheel.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a list keeps the id of the part it is drawn in from frame to frame. **Would break if:** a caller draws it in
  a part whose id changes with each frame; the list would think it had just opened and be pinned again.
  **DESIGN bet:** D-524.

## How to verify
`SET=lists python -I scripts/settings-test.py`: on 0.8.6 the first line stands at 190 before and after eight notches of
the wheel, and the check fails; now it leaves and stays away until a key is pressed.

## GUI KB feedback
The lesson was there ("scroll once per change", from another project) and was not followed, because it tells each caller
to remember. The addition: put the memory into the list, so that a caller cannot forget it.

