# 0503 - the menu minimal promised

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-426 (built)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The first-start question and the config file both promised a right-click menu in `minimal`. There was none. T-507 builds
it, gives the tree's menu the same look, and draws the question's four little pictures so that they differ.

**Which click.** A right click already means something in most places: previous on a picture, a mark in the grid. So the
menu takes the right click only where it is free, and ctrl + right click everywhere. blik-core's `picture_click` is the one
place that knows whether a right click has work; the menu asks it instead of repeating the rule. ctrl is read at the press,
because a click is reported at the release, when a fast hand has let ctrl go (the grid's shift click taught that, D-355).

**Whose picture.** Moves and the trash act on the marked pictures when there are any. From a key that is known; from a menu
opened on one picture it is a surprise, so the rows say it: "Move the 3 marked to". And a menu can stand open while a
slideshow or a video's end goes on to the next picture. It remembers the picture it was opened on and closes when
another comes up, so its trash row never takes one nobody clicked.

**On a video** the mouse belongs to mpv: blik hands it every button and every move. While the menu is up it hands over
nothing, or the click that closes the menu would also reach mpv behind it.

**The tree's menu** had fifteen rows of words. The nine targets keep a row each, as the owner asked, but short: the number
and the folder it holds now.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** ctrl + right click is free on every desktop. **Would break if:** a compositor takes it for itself; then
  `click_navigates = false` gives the plain right click.
- **Assumed:** egui's popup keeps the keyboard while it is open. **Would break if:** an egui upgrade changes
  `Popup::is_any_open`; the look test's Esc check would quit blik.

## How to verify
`LOOK=menus python -I scripts/look-test.py`, `PARTS=single python -I scripts/video-test.py`,
`python -I scripts/chrome-test.py` (the four pictures), `python -I scripts/dialog-test.py`.
