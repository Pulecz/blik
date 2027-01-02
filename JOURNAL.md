# blik - JOURNAL

Index and charter for the per-entry design journal in docs/journal/. Newest first.

## Why this exists (two jobs)
1. Understand the code. Plain-English teaching for an owner who does not read Rust fluently:
   WHAT a change does, WHY, and the language/toolkit idioms it uses.
2. Recover / postmortem. Every entry carries an assumptions + risks ledger. When a direction
   goes bad, POSTMORTEM.md reads these ledgers to find which assumption broke.

## Rules
- One entry per tier 2 / 3 change, spike result or decide-session (tiers: CLAUDE.md;
  may span several commits). Copy
  docs/journal/TEMPLATE.md. Commit it WITH the code it describes. Cite commit hashes +
  DESIGN section. Never restate the diff.
- Small fixes and pure research-inventory tasks get no entry (the commit / RESEARCH file
  covers them).
- Entry 0000 is always the spike-phase recap: what each throwaway spike proved and the
  idioms it introduced. It is written once the blocking spikes pass, before app code.

## Index
| #    | date       | title                    | commits | decisions / DESIGN refs |
|------|------------|--------------------------|---------|-------------------------|
| 0608 | 2027-01-02 | blik 0.8.13 against twelve viewers and four players | (this) | T-652, T-654, T-655; D-545; B-104, B-105 |
| 0607 | 2027-01-01 | The repairs of 0.8.13, and fuzzing again | (this) | T-646, T-648 .. T-653; D-541 .. D-544 |
| 0606 | 2027-01-01 | The stamp, and a shorter root | 1f497632, 76a844e8 | T-107, T-069; D-539, D-540 |
| 0605 | 2027-01-01 | No word is passed over | 665c1338, 20349d4e, ca58e481 | T-645, T-647; D-535 to D-538 |
| 0604 | 2027-01-01 | The first release | 8333f526 | T-069; D-534 |
| 0603 | 2027-01-01 | One word or two | 007f8b74, 7f9ce8dd | T-644; D-534 |
| 0602 | 2027-01-01 | Only what is known | a2976a3e, e475c485, faaf700a, fa17c2c0 | T-643; D-533 |
| 0601 | 2026-12-31 | A name decides, and nobody looks inside | b220ecf0, 52c02140, f3348b5b, f971c5e2 | T-640, T-641, T-642; D-531, D-532 |
| 0600 | 2026-12-31 | What ends, and what a shell never reads | 4e0a1a64, d9ec4c5d | T-639; D-530 |
| 0599 | 2026-12-31 | Links, and what changed since | 69f7b11d and later | T-639; D-529, D-517 |
| 0598 | 2026-12-31 | An edit changes the file it read | 9387d2e5 and this commit | T-638; D-528, D-514 |
| 0597 | 2026-12-31 | The source goes public, without a release | this commit | T-637; D-527, D-450 |
| 0596 | 2026-12-30 | Names people know, and a list that stays where it is scrolled | this commit | T-633, T-634, T-635, T-636; D-526, D-524 |
| 0595 | 2026-12-30 | What is behind the doors | ff44ec0a, b8308b8b | T-632; D-524, D-521 |
| 0594 | 2026-12-29 | The window with every setting | this commit | T-627; D-523, D-518, D-521 |
| 0593 | 2026-12-29 | The Recycle Bin that deletes for good | this commit | T-630; D-522 |
| 0592 | 2026-12-29 | The release, rehearsed on GitHub | this commit | T-628; D-457, D-459, D-515 |
| 0591 | 2026-12-29 | Two suites for one, and what 0.8.4 was tested with | this commit | T-631; D-258, D-290, D-314 |
| 0590 | 2026-12-29 | The settings window: what writes your config.toml, one value at a time | this commit | D-518, D-521; T-627 |
| 0589 | 2026-12-29 | A link in a web page shows a file | this commit | D-520; T-620 |
| 0588 | 2026-12-29 | Keys that never fired, a right drag that moved files, and the parts nobody had read | this commit | T-626 |
| 0587 | 2026-12-29 | Videos that cannot play, very short ones, odd names, and tiles | this commit | D-519; T-625 |
| 0586 | 2026-12-29 | GitHub builds and tests the Mac version | this commit | D-515; T-628 |
| 0585 | 2026-12-29 | Wrong or old pictures, lost stars | this commit | T-624 |
| 0584 | 2026-12-29 | A frozen or restless window | this commit | T-623 |
| 0583 | 2026-12-29 | Files cut off or wrongly reported | this commit | D-019; T-622 |
| 0582 | 2026-12-29 | Eight ways a file was lost or mixed up | this commit | D-517, D-019; T-621 |
| 0581 | 2026-12-28 | macOS: an HDR video has its real brightness | this commit | as D-439; goes with 0578 |
| 0580 | 2026-12-27 | macOS: a photo's wide colours on a Display P3 screen | this commit | as D-436, D-438; goes with 0578 |
| 0579 | 2026-12-27 | macOS: blik says that the open folder's disk was taken out | this commit | goes with 0578 |
| 0578 | 2026-12-27 | blik runs on macOS: a version to try, built by hand | this commit | D-515 (it was against D-458), DESIGN 61 |
| 0577 | 2026-12-27 | Windows: the clipboard, open with, and a test with a mouse | the commits of T-619 and T-616 | D-514, DESIGN 60 |
| 0576 | 2026-12-27 | Everything by mouse: the menus, the selector, the details | the commits of T-611 to T-614 and T-589 | D-509, D-510, D-511, D-513, DESIGN 59 |
| 0575 | 2026-12-27 | The help from one table: one screen, everything, and a man page | the commits of T-615 and T-590 | D-512, DESIGN 59.6 |
| 0574 | 2026-12-27 | A tile says it is out of sight, and a video's own repeat | the commit of T-609 and T-610 | D-506, D-507, DESIGN 58 |
| 0573 | 2026-12-27 | Fewer tiles at a time, and a layout without black between them | the commit of T-604 | D-497, DESIGN 56.1 |
| 0572 | 2026-12-27 | The bar on pages that are read down and on double pages, and a comic's two lines | the commit of T-603 | D-502, DESIGN 56.5 |
| 0571 | 2026-12-27 | The tiles' bar opens at its edge only and at any edge, videos have their thin line back | the commits of T-606 to T-608 | D-502 to D-505, DESIGN 57 |
| 0570 | 2026-12-26 | Four wishes on the branch `next`: tiles by zoom, a double click, keys that answer, a slideshow that reads | the commits of T-600 to T-604 | D-496 to D-501, DESIGN 56 |
| 0567 | 2026-12-26 | auditer's fifth read: one finding, and what a log leaves out; the standard's kit 2.42.0 | 448214da, and the kit's commit | T-594, T-595, D-492, DESIGN 55 |
| 0566 | 2026-12-25 | The rpms and the Nix package build again, and what made them slow | (this) | T-593, D-491 |
| 0565 | 2026-12-25 | auditer's fourth read: five repairs, and what strangers read | the commit of T-591 and T-592 | D-487 to D-490, T-591, T-592, DESIGN 55 |
| 0564 | 2026-12-25 | auditer's third read: nine findings beside the fixes, and what measuring found | the commits of T-585 to T-588 | D-480 on, T-585 to T-588, DESIGN 54 |
| 0563 | 2026-12-24 | auditer's second read: 45 findings beside the fixes, one of them made by a fix | the commits of T-577 to T-584 | D-473 on, T-577 to T-584, DESIGN 53 |
| 0562 | 2026-12-24 | auditer's whole read: 207 findings of 14 kinds, a fix for each kind | the commits of T-563 to T-576 | D-462 on, T-563 to T-576, DESIGN 52 |
| 0561 | 2026-12-24 | 0.7.0: videos on X11, Ubuntu, a menu entry, and GitHub builds the packages people download | this commit | D-459, D-460, D-461, T-558 to T-562, DESIGN 51 |
| 0560 | 2026-12-23 | Packages for Fedora, openSUSE, Debian and Nix: built from a tag in containers, tried in fresh ones | this commit | D-457, T-549, T-550, T-551, DESIGN 51 |
| 0559 | 2026-12-23 | The Windows zip: `just windows-zip`, the same script on GitHub, and how to build it at home | this commit | D-452, T-548, DESIGN 47 |
| 0558 | 2026-12-23 | Windows: videos, every format, a folder that is followed, undo out of the Recycle Bin, no white window | this commit | D-456, T-543 to T-546, T-556, DESIGN 47 |
| 0557 | 2026-12-23 | Brightness and contrast on screen: alt+1 to alt+4, alt+0 back | this commit | D-455, T-554, DESIGN 50 |
| 0556 | 2026-12-23 | A controller opens a menu with a search line on a tile: `menu_open ID TITLE FILE` | this commit | D-454, T-552, DESIGN 49 |
| 0555 | 2026-12-23 | A list says how its pictures are shown: `#BLIK-VIEW turn=90 mirror=1`, and `--playlist=FILE` | this commit | D-453, T-553, DESIGN 48 |
| 0554 | 2026-12-23 | The tree counts along, HDR videos have a right thumbnail, the event log ends with 0.7.0 | this commit | T-538, T-539, T-555 |
| 0553 | 2026-12-23 | A test of blik on Windows in one command, `just windows-test` | this commit | T-547 |
| 0552 | 2026-12-23 | blik on Windows, the first version: pictures, grid, tree, sorting, undo; `just windows-build` | 875b040, this commit | D-451, T-541, T-542 |
| 0551 | 2026-12-23 | The owner's read-through becomes rules of the public copy; README says what inspired blik | this commit | D-450, T-069 |
| 0550 | 2026-12-23 | The copy that goes public, one command | this commit | D-450, T-069 |
| 0549 | 2026-12-23 | The first public release is 0.7, and what it needs | this commit | D-449, T-541 to T-555 |
| 0548 | 2026-12-23 | blik starts on Windows (S18) | this commit | T-071, T-541, H-204 |
| 0547 | 2026-12-23 | Six pictures and a film for the README | this commit | T-069, T-538, T-539, T-540 |
| 0546 | 2026-12-23 | A map of the code | this commit | T-109, T-532, D-445 |
| 0545 | 2026-12-23 | Four limits more | (this and the next three) | T-534 to T-537, D-447, D-448 |
| 0544 | 2026-12-23 | The window's long functions cut | (this and the next ones) | T-532, D-445 |
| 0543 | 2026-12-23 | The core's long functions cut | (this) | T-532, D-445 |
| 0542 | 2026-12-23 | The big files split, by moves alone | (this and the moves) | T-531, D-445 |
| 0541 | 2026-12-23 | The history rewrite, rehearsed | (this) | T-069 |
| 0540 | 2026-12-23 | Standard 2.38.0 | (this) | - |
| 0539 | 2026-12-23 | The files a public repository needs | (this) | T-069, D-444 |
| 0538 | 2026-12-23 | The filter knows a video's languages | (this) | T-528, D-443 |
| 0537 | 2026-12-23 | Whole videos play in step, by time | (this) | T-530, D-442 |
| 0536 | 2026-12-23 | Trial S38: copies of one video on one moment | (this) | T-530, S38 |
| 0535 | 2026-12-23 | The black videos: shown, and the workarounds are out | (this) | T-529, T-265, T-279, T-290, D-441 |
| 0534 | 2026-12-23 | Your HDR answer, and no sorting in the collage | (this) | T-526, T-072, D-440 |
| 0533 | 2026-12-23 | 0.6.152, and the organizer's two requests | (this) | T-530 |
| 0532 | 2026-12-23 | HDR videos and photos with their real brightness | (this) | T-526, D-439, S37 |
| 0531 | 2026-12-23 | The black videos were blik's own fault: libmpv drew with blending on | (this) | T-529, D-305, D-316, D-317, D-391 |
| 0530 | 2026-12-23 | HDR brightness tried: S37 PASS, and 33 GB it should not have taken | (this) | T-526, S37 |
| 0529 | 2026-12-23 | wide colours in compare, and a hint that says what `b` does | (this) | T-527, D-438 |
| 0528 | 2026-12-23 | three handoffs, and the first look at an HDR screen: H-198 .. H-200 | (this) | T-460, T-108, T-528, D-435, D-436 |
| 0527 | 2026-12-22 | A P3 photo in its own colours on an HDR screen (T-460; S36) | (this) | T-460, D-436, D-437 |
| 0526 | 2026-12-22 | The tiles keep their places when the tiles bar hides (T-525) | (this) | T-525, D-376 |
| 0525 | 2026-12-22 | Two unexplained test failures (T-485, T-381) read from testpc's core dumps: libXau's race of T-522; T-460's wait was none | (this) | T-485, T-381, T-490, D-436 |
| 0524 | 2026-12-22 | The saved package lists carry labels, their checksums worked out again; `just names-check` finds a private name before a commit | (this) | D-388, T-413 |
| 0523 | 2026-12-22 | The private projects' names leave the code: comments say "the controller", test data says `ctl` and `player`; the log digest asks for its folder | (this) | D-388, T-413 |
| 0522 | 2026-12-22 | A wheel turn or `9` / `0` over a video raises the volume's slider for 2 s, on a tile, a view tile and a single video | (this) | D-435, T-524 |
| 0521 | 2026-12-22 | Standard 2.35.0 -> 2.36.0 | (this) | - |
| 0520 | 2026-12-22 | The owner's scripts for 0.6.149; an icon's click leaves the keyboard in the filter's line, a plain copy is no burst; the grid's drawing time | (this) | D-434 |
| 0519 | 2026-12-22 | Bursts: a line joins pictures taken right after each other, a click, Enter or alt+g folds them, ctrl+g swaps their marks | (this) | D-433, T-463 |
| 0518 | 2026-12-22 | The filter's bar: stars, dots, kinds and typed words are one filter, over the grid and a picture | (this) | D-432, T-462 |
| 0517 | 2026-12-22 | The filter's words: `rating:>=3 -kind:video date:2024..2026`, with "not known yet" as a third answer | (this) | D-423, T-516 |
| 0516 | 2026-12-22 | The tree starts at your places; arrows, numbers and target digits only where they say something | (this) | D-420, T-515 |
| 0515 | 2026-12-22 | Names under the grid's pictures, a line below them, a toolbar of the grid's own | (this) | D-422, T-514 |
| 0514 | 2026-12-22 | Grid rows filled to the edge; the sizes of a large folder read in a third of the time | (this) | D-421, T-513 |
| 0513 | 2026-12-22 | The grid's cells take the folder's shape; one layout answers drawing, clicks and keys | (this) | D-421, T-512 |
| 0512 | 2026-12-22 | A crash with several videos starting their sound at once: libXau's one unlocked buffer | (this) | D-431, T-522 |
| 0511 | 2026-12-22 | Icons on the rows at the Open dialog's side, each row on one line | (this) | D-427, T-521 |
| 0510 | 2026-12-22 | Four limits for files made to cost much, and a web address's login stays out of the title (auditer's four findings) | (this) | D-430, T-517, T-518, T-519, T-520 |
| 0509 | 2026-12-22 | h189, the owner's scripts for 0.6.148, replayed; the Open dialog listed the open folder as a recent one when blik was started with a short path | (this) | D-353, D-427, T-510 |
| 0508 | 2026-12-22 | The video suite paid 39 s for waits that never saw their line and passed; a wait that runs out says so now | (this) | D-290, T-503 |
| 0507 | 2026-12-22 | Compare's active strip under an accent line, a plus on what is larger; every line over a picture in the text font | (this) | D-428, T-511 |
| 0506 | 2026-12-22 | The Open dialog shows the highlighted picture with its size and date, and the last three folders at its side | (this) | D-427, T-510 |
| 0505 | 2026-12-22 | The export formats, the recent folders and Open with... on one list; F2 shows the old name over the new one | (this) | D-427, T-509 |
| 0504 | 2026-12-22 | The crop waits for its picture; its line says size, shape and place; thirds; the frame goes from press to release | (this) | D-427, T-508 |
| 0503 | 2026-12-22 | The right-click menu, the tree's nine targets without a submenu, four little pictures that differ | (this) | D-426, T-507 |
| 0502 | 2026-12-22 | The i panel says what each value is; one plate for the words, the histogram, the colours and the loupe | (this) | D-425, T-506 |
| 0501 | 2026-12-22 | blik's strip is a video's default and says which mpv scripts that leaves out; its height is a setting | (this) | D-419, D-429, T-504, T-505 |
| 0500 | 2026-12-22 | H-192 picked: the screens and the grid, D-420 to D-429; how a burst is judged | (this) | D-420 .. D-429, T-506 .. T-516 |
| 0499 | 2026-12-22 | The owner's answers on 0.6.147; blik's strip becomes a video's default | (this) | D-419, T-504, T-505, H-195 |
| 0498 | 2026-12-22 | Two checks that held only on the bench build and this PC; the video suite's split measured anew | (this) | T-502, T-503 |
| 0497 | 2026-12-22 | One video in two designs side by side: h188 and its replay; a window is placed before the next one starts | (this) | D-386, D-415 |
| 0496 | 2026-12-22 | The video's frame under the pointer on its strip, by a small core of blik's own | (this) | T-498, D-415, B-102 |
| 0495 | 2026-12-22 | Speed, loops, shuffle, video tracks, editions and audio devices on a single video's strip | (this) | T-497, D-415 |
| 0494 | 2026-12-22 | The lists of a single video's strip: audio, subtitles, the files with a filter, more with the chapters | (this) | T-496, D-415 |
| 0493 | 2026-12-22 | blik's strip on a single video under `[video] single_ui = "blik"`; the end card over a video | (this) | T-495, D-415 |
| 0492 | 2026-12-22 | The bench record is bench_kit's alone; blik keeps the DPM level's line | (this) | bench_kit T-001, T-020 |
| 0491 | 2026-12-22 | One set of controls on a video tile: uosc's tile mode and `tile_ui` are gone | (this) | D-396, DESIGN 40.10 |
| 0490 | 2026-12-22 | How long a frame at a place in a video takes without thumbfast (S23 again, on long files) | (this) | D-415, B-102 |
| 0489 | 2026-12-22 | The loupe keeps the full picture, no endless decode; the look suite in two halves | (this) | D-414, D-258 |
| 0488 | 2026-12-22 | The manual: every part, setting and command, held to the code by three tests; README is short | (this) | D-418 |
| 0487 | 2026-12-22 | The end of a folder: a card, and the next folder on a second press | (this) | D-413 |
| 0486 | 2026-12-22 | The loupe: the pixel under the pointer 16 times, as a panel or a lens | (this) | D-414 |
| 0485 | 2026-12-22 | A picture's strip: previous, the slideshow, next, its place in the folder with a thumbnail, the seconds | (this) | D-412 |
| 0484 | 2026-12-22 | The grey theme at #606060; own themes in the command list, a shipped one printed | (this) | D-417 |
| 0483 | 2026-12-22 | A sign typed with shift answers every press, shift+1 copies to target 1 | (this) | T-492 |
| 0482 | 2026-12-22 | Canvas rounds 4 and 5: the grid with the tree in the four modes, and every part never drawn | (this) | D-401, D-418 |
| 0481 | 2026-12-22 | The shot set gets the grid with the tree in the four chrome modes, a menu, crop, the format chooser | (this) | D-418 |
| 0480 | 2026-12-22 | The picks of round 3: the strip on pictures, a folder's end, the loupe, the single video; the plan of 0.6.146 and 0.6.147 | (this) | D-412 to D-418 |
| 0479 | 2026-12-22 | A failed screen capture costs its run, not the batch; own stamps on a screen read high | (this) | - |
| 0478 | 2026-12-22 | The look measured on a real window, before and after (T-442 to T-459) | (this) | D-407 to D-411 |
| 0477 | 2026-12-22 | A + typed with shift is the + the keys name (T-491) | (this) | - |
| 0476 | 2026-12-22 | Tests that take their folders with them (T-489) | (this) | - |
| 0475 | 2026-12-22 | Zoom in real steps, with limits that give a little (T-452) | (this) | D-411 |
| 0474 | 2026-12-22 | The late loading line, Reload and More information, shadows by level (T-450, T-459, T-443) | (this) | D-410 |
| 0473 | 2026-12-22 | One form for sizes, times and counts; a status line stays by its length (T-446, T-451, T-453) | (this) | D-409 |
| 0472 | 2026-12-22 | The grid: even margins, a gradient while a cell waits, a hover (T-442, T-444, T-454) | (this) | D-407 |
| 0471 | 2026-12-22 | A grey theme for judging colour; every line on a plate (T-455) | (this) | D-408 |
| 0470 | 2026-12-22 | States by one rule; what deletes is drawn in the alert colour (T-441, T-445) | (this) | D-407 |
| 0469 | 2026-12-22 | A colour made from numbers is refused outside style.rs (T-470) | (this) | - |
| 0468 | 2026-12-22 | Canvas round 3: pictures, the single view, tools (H-190) | (this) | - |
| 0467 | 2026-12-22 | The click bench reads the strip; the suite sends a motion that moves no pixel (T-487) | (this) | - |
| 0466 | 2026-12-22 | Standard 2.34.0 -> 2.35.0 | (this) | - |
| 0465 | 2026-12-22 | Video tiles default to blik's own strip (T-476) | (this) | D-396 |
| 0464 | 2026-12-22 | A tile's sound button mutes the tile you hear (T-488) | (this) | D-406 |
| 0463 | 2026-12-21 | A motion that moved no pixel wakes nothing (T-448) | (this) | - |
| 0462 | 2026-12-21 | A tile's `shown` line reaches the helper that opened it (T-486) | (this) | D-405 |
| 0461 | 2026-12-21 | Tile buttons press amber; a controller's buttons ring and answer (T-472, T-481) | (this) | D-403, D-404 |
| 0460 | 2026-12-21 | Each video tile's own strip: buttons, band, sound and its slider (T-479, T-473, T-480) | (this) | D-403 |
| 0459 | 2026-12-19 | A tile's row waits for the icon font, so it is laid out once (T-478) | (this) | - |
| 0458 | 2026-12-19 | The tile's own controls: round 1 picked, round 2 drawn, the organizer asked (T-475) | (this) | D-400 |
| 0457 | 2026-12-19 | ui-shots: both UIs' tile controls under the pointer, for the /design round (T-475) | (this) | D-396 |
| 0456 | 2026-12-19 | Where a press in a tiles window lands, said; the rowclick part (T-471) | (this) | D-396 |
| 0455 | 2026-12-19 | bench_kit 0.4.0: the 16 pins raised to "0.4", benches on testpc asked of the kit | (this) | bench_kit:D-014, D-036, D-082 |
| 0454 | 2026-12-19 | A video tile's own controls: blik's timeline and volume (`tile_ui = "blik"`), or uosc's line | (this) | D-394, DESIGN 40.10 |
| 0453 | 2026-12-19 | B-97: the tile stress test on the owner's DP-1 at 175 Hz, SMOOTH to 30 tiles; f1vrooom's 8 tiles at 30 and 50 fps | (this) | D-389 |
| 0452 | 2026-12-19 | T-466: `just pkg-extract` unpacks the release's package and keeps the newest two in bench/scratch | (this) | D-188, D-297 |
| 0451 | 2026-12-19 | T-467, T-468, T-469: a RAW's offset past its end no panic, the workers' per-item decode guarded, a URL's authority ended at `/ ? #` (auditer's review of 404f1cd) | (this) | T-107, T-374, T-375 |
| 0450 | 2026-12-19 | T-409: an HDR video's screenshot says on the plate that it is not tone-mapped (mpv's log line) | (this) | D-387, D-394 |
| 0449 | 2026-12-19 | T-314: the toolbar's Phosphor icons from egui-phosphor 0.15.0 again, the carried font dropped | (this) | D-144, D-322 |
| 0448 | 2026-12-19 | bench_kit's reply: B-96 on testpc's and laptop's screens, six testpc columns stand, 0.3.2's scoped fit and CPU check taken (T-417, T-434) | (this) | - |
| 0447 | 2026-12-19 | T-464: eframe and egui 0.38.1, egui-file-dialog 0.17.0; idle-test 14 of 14 | (this) | D-212 |
| 0446 | 2026-12-19 | T-465: a core's own load that starts after blik's neighbours went in is caught, blik loads afresh | (this) | D-352 |
| 0445 | 2026-12-18 | T-283 closed: the quit order with the collage open read, 31 runs clean under vaapi-copy on testpc | (this) | D-328 |
| 0444 | 2026-12-18 | The 59th tile took the tiles window down (open files at 1024): blik raises its soft limit to 8192, a tile short of room is refused (T-417) | (this) | D-393 |
| 0443 | 2026-12-18 | The GUI lessons routed: a handoff to the framework survey, a Rust KB section; the Rust KB intake never read blik | (this) | - |
| 0442 | 2026-12-18 | bench/tile-stress.py: how many video tiles one window plays smoothly, 4 .. 99 tiles, H.264 and HEVC (T-417) | (this) | D-389 |
| 0441 | 2026-12-18 | blik prints one `shown` line per item of a list: index, kind, asked and shown unix ms (T-418) | (this) | - |
| 0440 | 2026-12-18 | bench.py sends each timed key once per viewer before timing it (bench_kit.reach): a key the viewer ignores is a MISSING row (T-435) | (this) | - |
| 0439 | 2026-12-18 | The GUI polish tips picked (H-175): 23 rows T-441 .. T-463, the takes first; four takes found done in code (T-382) | (this) | - |
| 0438 | 2026-12-18 | The media library organizer two asks: blik start to map split and measured on testpc (T-439), the socket before the map declined (D-392) | (this) | D-392 |
| 0437 | 2026-12-18 | wasmtime 48.0.12 for RUSTSEC-2026-0691, 0692, 0693: a patch on the long-term line, no source change (T-440) | (this) | D-167 |
| 0436 | 2026-12-18 | A video that opens on black keeps its hardware decoder: the heal checks software against hardware before it keeps software, no task id in its line (T-438) | (this) | D-391 |
| 0435 | 2026-12-18 | auditer 27 answered: a RAW preview scan bounded in work, the fuzz folder 0700, fuzz/Cargo.lock follows the main lock (T-436, T-437) | (this) | - |
| 0434 | 2026-12-18 | The benches on bench_kit 0.3: pins, the fit line, the contender network read back (T-434, T-435) | (this) | - |
| 0433 | 2026-12-18 | Standard 2.30.0 -> 2.34.0: handoffs removed by their sha256, rule 43, a scratchpad over 1 GB at the close | (this) | - |
| 0432 | 2026-12-14 | wasmtime 48.0.11, its long-term line, and serde_json 1.0.157 for seventeen advisories; yanked serde and pin-project-lite moved (T-433) | (this) | D-167 |
| 0431 | 2026-12-14 | auditer's 11 answered: six fixes (SVG pictures share the ceiling, JPEG transforms held to it, libheif's budget per tile worker, books in five formats with no filter, the bench's cull key and argv), the fuzz book target runs on any runner, libjxl's growth read, three accepted (T-420 .. T-430) | (this) | D-202, D-171 |
| 0430 | 2026-12-14 | A tiles window takes up to 99 tiles; a refused button says why (T-416, T-419) | (this) | D-389, D-390 |
| 0429 | 2026-12-14 | A quit on a video keeps its last frame; the exit's 2 s measured, not placed (T-415, T-432) | (this) | D-328, D-380 |
| 0428 | 2026-12-14 | Standard 2.18.0 -> 2.30.0: CLAUDE.md cut to 11 KB, the rules in their own docs | (this) | D-388 |
| 0421 | 2026-11-26 | The video suite's slowest parts read for cost: clips kept per box, the sheet check cut (T-397) | (this) | D-294, D-231 |
| 0427 | 2026-11-27 | A socket client that closed its sending side gets its reply; 0.6.133's batch (T-408, T-407, T-406) | (this) | D-307, D-310 |
| 0426 | 2026-11-26 | HDR videos tone-mapped with hable by default, an mpv.conf line wins; the clip screens show the viewer's curve; H-176 (T-404, B-92) | (this) | D-384, D-292, D-326 |
| 0425 | 2026-11-26 | Spike S32b FAIL: mpv's own render parameters in libplacebo leave SDR 3 and HDR 30-58 levels off (T-398) | (this) | D-378, D-306 |
| 0424 | 2026-11-26 | blik's HDR look against mpv: `vo=gpu`'s exactly, `tone-mapping=hable` closest to gpu-next (T-401, B-91) | (this) | D-179, D-306 |
| 0423 | 2026-11-26 | The media library organizer's round 0374's two: `button_state` greys a tile's button, `--tiles-bar-hidden` (T-402, T-403) | (this) | D-382, D-383, DESIGN 40.2, 40.5 |
| 0420 | 2026-11-26 | blik's event log of daily use: numbers and fixed words, on in a 0.x build (T-399) | (this) | D-380, D-381, DESIGN 43 |
| 0419 | 2026-11-26 | S33 PASS: six 4K clips on one clock, a ring of drawn frames; the dmabuf map on the decoder's thread (T-263) | (this) | D-378, DESIGN 32 |
| 0418 | 2026-11-26 | S32 FAIL: libplacebo on eframe's glow context, vaapi by dmabuf; colour 3 levels from mpv (T-262) | (this) | D-378, DESIGN 32 |
| 0417 | 2026-11-26 | The media library organizer's stars, the bar shrinks the tiles, a kept tile button, trash 5.4 (T-392, T-393, T-395, T-380) | (this) | D-376, D-377, D-379, DESIGN 40 |
| 0416 | 2026-11-25 | The media library organizer's buttons: seek, the big place, close every tile, a more menu, a bar that hides (T-387 .. T-391) | (this) | D-371 .. D-375, DESIGN 40 |
| 0415 | 2026-11-25 | One progress bar for pictures and videos: a white fill over a dark track (T-370) | (this) | D-369, DESIGN 41 |
| 0414 | 2026-11-25 | The shown file read from main(): the NAS open 22 ms sooner (T-386) | (this) | D-370, DESIGN 42 |
| 0413 | 2026-11-25 | blik's loss on the NAS placed: the shown file's whole read before its decode (T-371) | (this) | - |
| 0412 | 2026-11-25 | H-168's notes: the reorder mode keeps the pointer from every tile's mpv, the close is an X (T-384, T-385) | (this) | D-368 |
| 0411 | 2026-11-25 | auditer's review fixed: grids, previews, SVGs, redirects, the login, the body, the fuzz file, lone features (T-373 .. T-379, T-383) | (this) | D-365, D-366, D-367 |
| 0410 | 2026-11-24 | a controller's own buttons and the tiles' order on the socket (T-367) | (this) | D-361, D-362 |
| 0409 | 2026-11-24 | the buttons inside each tile (T-366) | (this) | D-360 |
| 0408 | 2026-11-24 | the tiles' reorder mode (T-365) | (this) | D-359, D-363 |
| 0407 | 2026-11-24 | the tiles window's bar (T-364) | (this) | D-358, D-363 |
| 0406 | 2026-11-24 | a clip tile's stopped frame count is anchored again at the next op (T-372) | (this) | D-364 |
| 0405 | 2026-11-24 | open, next and the grid from the NAS (T-067 part 4, B-87) | (this) | D-357 |
| 0404 | 2026-11-24 | satty's edit comes back in the original's format (T-362) | (this) | D-356 |
| 0403 | 2026-11-24 | alt+enter's fill holds the view tiles too (T-363) | (this) | D-276 |
| 0402 | 2026-11-24 | clipsync's "frame 1 on the way back" was the check's own read (T-359) | (this) | D-296 |
| 0401 | 2026-11-24 | A PNG edit copy for PNG-only editors: `copy = "png"` (T-356) | (this) | D-354 |
| 0400 | 2026-11-24 | The grid's shift+click reads shift at the press (T-360) | (this) | D-355 |
| 0399 | 2026-11-24 | h164 on 0.6.120: two misreads, the watch's relative-path bug (T-361), owner tests split | (this) | D-353 |
| 0398 | 2026-11-24 | 0.6.120 built and checked; h163 folded into h164 (D-341 batch F) | (this) | D-341 |
| 0397 | 2026-11-24 | A tile helper's cold start: 0.12 s to its socket, the hangs not the shader cache (T-354, B-86) | (this) | D-341 |
| 0396 | 2026-11-24 | uosc's next before blik's neighbours are in: blik's list follows the core (T-353) | (this) | D-352 |
| 0395 | 2026-11-24 | 0.6.118 built, its suites found the watch losing a file; 0.6.119 checked (D-341 batch E) | (this) | D-341 |
| 0394 | 2026-11-24 | config.toml read strictly, the template's `##` / `# ` split (T-355) | (this) | D-340, D-351 |
| 0393 | 2026-11-24 | Compare with up to four panes: a, shift+a, ctrl+tab (T-331) | (this) | D-350 |
| 0392 | 2026-11-24 | The list follows its folder: pictures that appear join, files that go away leave (T-326) | (this) | D-349 |
| 0391 | 2026-11-24 | `blik stats` on a plate in the GUI; dupes stays alt+d (T-339) | (this) | D-348 |
| 0390 | 2026-11-24 | 0.6.117 built and checked; h161 folded into h162 (D-341 batch D) | (this) | D-341 |
| 0389 | 2026-11-24 | the palette goes to a file by its name (T-336) | (this) | D-347 |
| 0388 | 2026-11-24 | optimize, strip, orient and recompress on the marked from the palette (T-337) | (this) | D-346 |
| 0387 | 2026-11-24 | datefolders on the marked files from the palette (T-338) | (this) | D-345 |
| 0386 | 2026-11-24 | Colour management and the tiles' sound as commands for the session (T-340) | (this) | D-344 |
| 0385 | 2026-11-24 | 0.6.116 built and checked; h160 folded into h161 (D-341 batch C) | (this) | D-341 R13, D-343 |
| 0384 | 2026-11-24 | The command palette: every command by name on `:` / ctrl+p (T-332) | (this) | D-330 .. D-333, D-343 |
| 0383 | 2026-11-24 | 0.6.115 built and checked; h159 folded into h160 (D-341 batch B) | (this) | D-341 R13, D-342 |
| 0382 | 2026-11-24 | Time groups: a pause in shooting starts a group, ctrl+arrows jump between them (T-328) | (this) | D-341 R5 |
| 0381 | 2026-11-24 | JPEG XL from a module opened at the first JPEG XL; blik links no libjxl (T-347, D-342) | (this) | D-338, D-342 |
| 0380 | 2026-11-24 | The owner test's routes replayed by a kept script; it found `+` unbound on a US layout (T-357) | (this) | D-096, D-297 |
| 0379 | 2026-11-24 | The shipped satty and swappy examples edit a copy (`copy = true`), checked with a stand-in editor (T-335) | (this) | D-089, D-341 |
| 0378 | 2026-11-24 | Each picture's zoom, pan and view rotation kept for the session, `[view] remember = "session"` (T-333) | (this) | D-341 |
| 0377 | 2026-11-24 | The rating threshold (alt+f, rated 1+ .. 5+) and the stars on grid cells (`[grid] stars`) (T-330) | (this) | D-341 |
| 0376 | 2026-11-24 | A range of marks (alt+shift+m, shift+click in the grid) and the marks inverted (ctrl+shift+m) (T-329) | (this) | D-341 |
| 0375 | 2026-11-24 | shift+o sorts by capture time: EXIF, else the file's time, its own pass, no plugin needed (T-327, B-83) | (this) | D-341 |
| 0374 | 2026-11-24 | Spike S35 PASS: libjxl in a module opened at the first JPEG XL (byte-equal, within 2.2 %, the paused line, a start 0.51 against 1.40 ms; T-349) | (this) | D-338 |
| 0373 | 2026-11-24 | B-82 filed (T-322: the OSC carries 3.5 of blik's 6.6 extra points on laptop's screen); the plan of 2026-11-24 | (this) | D-339, D-341 |
| 0372 | 2026-11-24 | standard 2.17.1 -> 2.18.0 (rules 26, 29, 31, 32, 33; "land" reworded); config.toml under rule 32 in blik's form (D-340, T-355); the media library organizer's report on 0.6.113 (T-354) | (this) | D-340 |
| 0371 | 2026-11-20 | wasmtime 49.0.7 for RUSTSEC-2026-0566 .. 0573 (T-350); the soname watcher before upgrades (T-348) | (this) | D-338 |
| 0370 | 2026-11-20 | The right click after mpv 0.42: mpv's menu in normal mode; `--keys=mpv` pauses (video, tile, slideshow) and the middle click goes back (T-346) | (this) | D-337 |
| 0369 | 2026-11-20 | libjxl 0.13 stopped blik's start (0.6.112-2, T-345); mpv 0.42 checked; the right click (D-337) and the pause of a missing libjxl (D-338) ruled | 69e0a89 | 37, D-337, D-338 |
| 0368 | 2026-11-16 | A tile is windowed for its progress lines, the focus outline outside the tile, the tile the mouse left hears it, `[video] tile_outline_secs` (T-341 .. T-344, the media library organizer's round 0363) | (this) | 25, D-334 .. D-336 |
| 0367 | 2026-11-15 | Brainstorm round 1 as rows (T-326 .. T-340), the command palette designed and ruled (DESIGN 36, D-330 .. D-333); the media library organizer's round 0363 | (this) | 36, D-330 .. D-333 |
| 0366 | 2026-11-15 | The no-server audio hang placed: PipeWire's thread-loop race, fixed upstream (issue 5581), and mpv's ao_sdl race; openal and sdl out of the no-server list (T-324, D-329) | (this) | D-329, D-326 |
| 0365 | 2026-11-15 | A video core stuck inside libmpv no longer holds blik's quit (T-323, D-328) | (this) | D-328 |
| 0364 | 2026-11-15 | `just test` reads its RAW files from a local copy, never the NAS (T-325, D-327) | (this) | D-327 |
| 0363 | 2026-11-15 | A tile's core that never drew: libmpv's pipewire audio start with no PipeWire server (T-318, D-326); T-323 .. T-325 opened | (this) | D-326 |
| 0362 | 2026-11-15 | B-71 filed: libmpv's OSC script 2.3 % in blik on laptop's screen again (T-201), T-322 opened | (this) | - |
| 0361 | 2026-11-15 | The help at its size from its first frame (T-321) and the tree's colours as theme roles (T-320), D-325 | (this) | D-325, D-324 |
| 0360 | 2026-11-15 | The palette and type scale named (D-324): style.rs holds every size, alpha and fixed colour, the palette grows text / dim_text / ok / armed, a test fails on a colour or size typed elsewhere, the ui-shots set pixel-equal (T-309 part 1); the sizes collapsed to 11 / 13 / 18 and every plate to alpha 235, read side by side (part 2); `[ui] theme` dark / black / high-contrast or a user's file, `[colors]` over it, egui's panels from the palette (T-310, T-320 opened) | fa2a4e7, d6a2176, (this) | D-324, D-150 |
| 0359 | 2026-11-15 | `?` in words and the grid's cell size (D-324): each command's phrase with its config id dimmed after it, one key column for every group, a scroll bar seen at rest (T-305) | (this) | D-324 |
| 0358 | 2026-11-15 | The UI / UX audit's S rows (D-323): a picture that cannot open on the amber plate with the keys on (T-302), a filter that hides every picture says so (T-303), the `i` panel as wide as its lines at the plates' alpha (T-304), F10's floating bar as wide as its menus (T-306), the tree's cut names end in ... and show whole on hover (T-308), the clip screens' black is a core that never draws (T-311, T-318 opened), the open dialog without raw devices (T-312) | 21aba78, 9bfa978, 709d223, e295af2, 49c7701, (this) | D-323, D-150 |
| 0357 | 2026-11-14 | T-295 fuzz targets per format: check / image / libheif split into 13 targets plus lut (26), the magic in front, SVG / HEIF skip other formats, GIF under a 4 MB ceiling (150 -> 1,700+ inputs a second); each 900 s with no open crash, 25 of 26 found the planted crash (image_svg not, T-317); found T-316 | (this) | D-319, D-171 |
| 0356 | 2026-11-14 | T-313 a picture over http says "fetching N of M from HOST ..." until its bytes are in, then "decoding": the prefetch worker marks a URL's bytes read and wakes the window; no password reaches the line | (this) | D-134 |
| 0355 | 2026-11-14 | T-292's first half: blik carries the Phosphor regular font (the same 488,636 bytes) and its 18 code points, egui-phosphor dropped (D-322); a test reads each code point from the font's character map; the chrome views pixel-identical | (this) | D-322, D-144 |
| 0354 | 2026-11-14 | T-110 closed (B-81): on DP-1 the next picture is 33.1 / 29.5 / 34.5 ms on 0.6.37 / 0.6.39 / 0.6.102, T-081's step not there; 0.6.102's refresh behind matches B-52's glow cost (UNVERIFIED on DP-1) | (this) | D-162, D-179 |
| 0353 | 2026-11-14 | T-292 eframe 0.37 ported (on main for 0.6.103 after the owner's option c, journal 0355; blik-core's default fonts on 0.37 too, one egui) on branch t292-egui037: tests, clippy, fmt and idle-test 14/14 pass, the vulkan hidden socket answers; not released: egui-phosphor 0.14.0 needs egui ^0.36 (two eguis, +1.35 MB stripped); the owner's choice: wait, two eguis, or carry the font | (this) | D-212, D-144, D-215 |
| 0352 | 2026-11-14 | T-272 the UI / UX audit: scripts/ui-shots.py shoots 25 views at two sizes; eleven findings (a failed picture not on D-150's alert plate, the filter's empty line, the `i` panel's width, help in config ids, a fixed grid cell, no palette); DESIGN 35's proposal, palette before themes; rows T-302 .. T-312 | (this) | D-150, D-270 |
| 0351 | 2026-11-14 | T-300 an SVG reads no outside file and its embedded pictures are held to the ceiling (a 160-byte SVG ran `blik check` into a 512 MB cap); T-301 `blik check`'s JPEG decode and the lossy rotate under the ceiling | (this) | D-320, D-202, D-171 |
| 0350 | 2026-11-14 | T-067 part 3, the cull loop measured (B-80): bench.py `--cull`; blik moves the file 25 ms after the key and shows the next picture at 27 ms, headless | (this) | D-131, D-107 |
| 0349 | 2026-11-14 | T-299 libjpeg-turbo and libwebp under blik's ceiling at their own allocation: the fuzzer's 23 KB JPEG asked 13 GB, a 34-byte WebP read 16142 x 0 by the image crate and 16142 x 16384 by libwebp | (this) | D-202, D-171 |
| 0348 | 2026-11-14 | T-291 libjpeg-turbo's fast DCT measured (B-79): 0.8-1.6 % faster, pixels up to 10-19 levels off; keep the accurate one (the owner's ruling) | (this) | D-162 |
| 0347 | 2026-11-14 | T-298 animated GIF / WebP under blik's decode ceiling: the fuzzer's 72-byte GIF asked 2.2 GB (`GifDecoder::new` has no limits in image 0.25; kept frames summed past the ceiling) | (this) | D-202, D-171 |
| 0346 | 2026-11-14 | T-297 an https picture is fetched once per open: its bytes stay with the read-ahead entry for the refit and the zoom (0.6.101: 3 GETs, now 1) | (this) | D-134, D-030 |
| 0345 | 2026-11-14 | T-294 the unsafe inventory: 214 sites with their SAFETY notes (docs/unsafe-inventory.md, `just unsafe-check`, clippy's `undocumented_unsafe_blocks`); the software render's offset no longer leans on `align_offset` | (this) | D-171 |
| 0344 | 2026-11-14 | T-293 cargo-deny's first run: 0.6.40 .. 0.6.100 shipped rustls / rustls-webpki / webpki-root-certs / wasmtime advisories; T-296 updates them for 0.6.101; `just deny` before every release | (this) | D-319, D-171 |
| 0343 | 2026-11-14 | T-089 slice 2: viewer research round 2 for sixteen viewers (fourteen clones, two vendors' pages); SURVEY's licence table complete; T-291 the fast DCT; D-236 checked against four readers, stands | (this) | D-159, D-236 |
| 0342 | 2026-11-14 | T-287: S34 with the picture's upload (arms E, F) stays lit on testpc and desktop, 297 core opens; the upload alone blacks nothing outside blik, the bisect moves into blik (T-290); no 0.6.101 | (this) | D-316, D-317 |
| 0341 | 2026-11-14 | The hunt on testpc: T-280 / T-282 / T-284 not reproduced in 10 full video suite runs (2 rigs); T-254's overlay check FAILed 4 of 10 on a stale paused frame, T-289 waits for two equal grabs | (this) | D-290, D-294 |
| 0340 | 2026-11-14 | T-288: the plugin, ipc, compare and collage suites also run when a changed main.rs item names their word (rule B by item); v0.6.98..v0.6.99 picks collage and plugin | (this) | D-258, D-289 |
| 0339 | 2026-11-14 | T-245, D-318: eframe's dithering off; an exact level never moved, in-between values now round to nearest at every place; clipsync's HDR pair byte-identical, chrome-test's 100 % picture byte for byte | (this) | D-318 |
| 0338 | 2026-11-14 | T-283: q with the collage open closes its cores before blik exits (a decode thread still in `vaGetImage` died on SIGSEGV under vaapi-copy); collagevideo counts the six stops | (this) | D-262 |
| 0337 | 2026-11-14 | T-286, D-317: while the collage covers the window, the list's current picture is not uploaded (it goes up at close or full size); the heal stays as the net; blackheal needs 0 cores switched | (this) | D-317, DESIGN 16 |
| 0336 | 2026-11-14 | T-286: T-285's black placed in blik's build: no core goes black without the texture upload of the window's current picture while the collage is open (2 of 2 lit, against 3 FAILs: heal off, preload, no vo first); the mechanism and the fix are the owner's ruling | (this) | T-286 |
| 0335 | 2026-11-14 | T-286, spike S34 FAIL: blik's collage cell open / close order alone, outside blik, blacks no core (27 of 27 lit); the next step bisects from blik's side | (this) | spikes/vaapi_black, T-286 |
| 0334 | 2026-11-14 | T-285: libmpv's VA-API decoder gives black frames in the first core started after a close (h140 on the owner's display, the owner's route headless 10 of 10); order, delay and vaapi-copy FAIL; a core that reads black twice on a hardware decoder switches to software for its life (D-316), `blackheal` FAILs on 0.6.97 and PASSes | 918c7ba, f8fca9a, f05df98, 61dd490 | DESIGN 16, D-316 |
| 0333 | 2026-11-13 | T-277: a collage cell whose core starts keeps its still until the core drew a video frame (`video_drawn`, libmpv's next-frame info); 0.6.96 showed black from mpv's position to the first frame, a second beside other rigs (3 of 8 runs); `blik: collage cell first frame ID`, a check that no shot is dark meanwhile | (this) | DESIGN 16 |
| 0332 | 2026-11-13 | T-241: the video suite's split from measured part seconds (rigs 74-93 -> 84-85 s), `tiles` split (its timing launch alone, seven settings launches as `tilesettings` beside the others): 142 -> 133 s; collagevideo's lit check FAILed once (a cell dark over 1 s), T-277 opened, the check names the dark cell | (this) | D-314 |
| 0331 | 2026-11-13 | T-276: chrome, dialog, plugin, ipc, compare and collage side by side after the video suite (`scripts/suite-lanes.py`, one lane per 8 threads, longest budget first, each suite's lines printed whole at its exit), the timing checks alone after (`SUITE_TIMED`); 55 s against 152, 564 checks the same | (this) | D-314 |
| 0330 | 2026-11-13 | T-275: containers' plays and tool runs on one viewer (`loadfile ... replace`, its own time-pos seen under then past the mark), 16 -> 2 launches, 14 of 14; viewtile, tilehttp, collagevideo and ctltiles kept: their launches are what they test | (this) | D-314 |
| 0329 | 2026-11-13 | T-274: the suites' 786 check sites read for overlaps (same text, near text per suite, shared terms; `scripts/check-overlaps.py`): every candidate another input, mode or path, so no drop; the per-launch guards go only with merged launches | (this) | D-314 |
| 0328 | 2026-11-13 | T-273: plugin-test's 19 one-picture cases share two launches (`info_walk`: every plugin kind's line before the next picture; the switched-off group checked over the whole output); 32 -> 15 launches, 65 -> 34 s, 147 -> 115 checks (the merged cases' own start checks); chrome-test's 12 launches all start-time cases, kept | (this) | D-314 |
| 0327 | 2026-11-13 | T-241 preparation: the launch ledger, each suite's launches with their part, seconds and checks, `launches PART: N, S s, C checks` and `launches.json`; the inventory from 0.6.96's installed-test | (this) | D-290, D-300 |
| 0326 | 2026-11-13 | T-268: B-76's "waits after a seek" came 1-2 ms before the core's `quit` each, the close's free (T-267) after the bench's last seek; 0.6.95 6 of 12 AV1 / HEVC 10-bit runs, the fix 0 of 12, B-76's command 0 of 24 (B-77) | (this) | B-77 |
| 0325 | 2026-11-13 | T-267: a close froze the render context while vo_libmpv waited in `flip_page` for a render only the closing thread could do (0.6.95: 6 of 10 quits 259 ms, mpv 31); now `vid=no` first, the vo's frames taken undrawn until `vo-configured` is false, then the free: 0 of 10, median 55 ms | (this) | D-243 |
| 0324 | 2026-11-13 | T-270: a tile's 50000-file list held the window thread 0.55 s at each start (one `loadfile` call per file); the files after the first now go to the tile's calls thread in order, a list number drops a replaced list's leftovers; no start gap, the first picture's median 0.173 s against a 3-line list's 0.166 | (this) | D-243, D-310 |
| 0323 | 2026-11-13 | T-271: a tile's focus follows the pointer by default (`[video] tile_focus = "pointer"`, `"click"` the old way); only a move inside the window counts, not its enter, a layout moving under a still pointer, or a held button; clipzoom's flash step now tabs to its tile from any focus | (this) | D-313, 25 |
| 0322 | 2026-11-13 | T-269: the media library organizer's tile shows rectangles on black after next / previous on 0.6.94; the tile logs sampled only after a size change, so each file's first frame now gets its 1 s and 5 s samples (the digest names its decoder and VO state) and a stalled render a `render gap` line; the headless repro `codecswitch` lit 270 of 270 switches on 0.6.94 (not reproduced); a 50000-file list holds a start 0.5-0.6 s (T-270) | 2df4732, (this) | T-221, D-243 |
| 0321 | 2026-11-13 | T-266: the clip barrier met on a redraw of the frame before (mpv sets `time-pos` before it queues the frame), and 0.6.93's ring kept it under the next number, seen only in the release's parallel suite; the frame number now known by construction (a seek's target, then counted), the ring kept at the render; 404/404 twice | (this) | D-312, D-311, D-296, 27 |
| 0320 | 2026-11-13 | T-266: the clip compare's frame ring: frames named by the barrier and counted while playing (D-311), a step every tile kept shown at once, nothing sent to mpv; key to screen 47 ms back against 87 forward; the socket's `time-pos` on clip screens is the screen's | (this) | D-311, D-308, D-296, 27 |
| 0319 | 2026-11-13 | T-264: a socket's `get_property time-pos` waited on the window thread for mpv's core, which waited for that thread's render (vo_libmpv's 200 ms, 1-3 times a start); the core's answers now come from its calls thread in each client's order (D-310): first frame 118 / mpv 142 ms (B-76, was 503); `PARTS=firstframe`; T-267, T-268 opened | (this) | D-310, D-243 |
| 0318 | 2026-11-13 | The targeted mpv analysis (T-257): three libmpv limits in mpv's source, six embedders read; blik 0.6.92 against mpv / Celluloid / Haruna (B-74): seeks equal, the first frame 503 against 137 ms in 200 ms steps, vo_libmpv waiting for blik's render 1-3 times a start (B-75, T-264); T-258's black needs the vaapi interop on radeonsi (15 of 15 lit without vaapi or on Iris Xe; the driver's state T-265); DESIGN 32 | (this) | D-306, D-307, D-305 |
| 0317 | 2026-11-13 | Spike S31 FAIL (laptop): no libmpv way steps back as fast as forward; the last 60 drawn frames come back in 10 ms from a ring of textures, any other frame is an exact seek, 50 ms to 1.1 s by keyframe distance and tiles: the written limit in DESIGN 27; the ring in the shipped compare is the owner's ruling (T-259) | (this) | D-306, D-296 |
| 0316 | 2026-11-13 | The mpv investigation (T-256): the 200 ms start is mpv's core waiting for its first frame shown while blik waited for the shape, ended by taking the frame undrawn (0.077 s against 0.278 s); the black tiles are a plain tile's texture resized in place before libmpv's first frame, now a new texture (D-305); the rest is T-258; = 0.6.92 TAGGED (h135 4 of 4) | 42d1571 | D-305, D-243 |
| 0315 | 2026-11-13 | Video lists as view tiles, measured against plain tiles: 30 of 30 lit, 0 drops, the first frame 32 ms against 270 ms, CPU 1.06x; F8 / Shift+Enter open and close the grid, Esc keeps D-247; `view-tile-videos` in `--version` (T-255); the grid part alone on rig 1 (T-250) | (this) | D-304, D-303, D-260, D-259, D-247 |
| 0314 | 2026-11-13 | A plain tile draws no frame before mpv reports its video's shape: the media library organizer's broken tiles ("only few bottom lines of video show"), 20 of 20 black on 0.6.89 in `onetile`, 20 of 20 lit; a check on the render lines' order in `ctltiles` and `tilechurn` (T-221, T-253); 0.6.90 TAGGED on H-133, 4 of 4; the cause and the ~200 ms start wait T-256, a better way to play T-257 | (this) | D-226, D-268, D-260 |
| 0313 | 2026-11-13 | The video suite on desktop: three runs in a row inside 160 s (T-249, T-243); the fleet's fetch had nothing to bring from a passing run, the grabs listed at any depth (T-248); the grid frame's median FAILs only beside another rig's videos, 2 of 10, alone 10 of 10 (T-250 waits on the owner's ruling) | (this) | D-300, D-294, D-295, D-186 |
| 0312 | 2026-11-13 | A view tile's own key binds win over the tiles' keys: the media library organizer's Tab shows its info panel on a picture tile, ctrl+Tab still cycles; the organizer's overlay draws inside its tile; `--version` words `view-tile-binds`, `socket-header-fields` (T-254) | (this) | D-277, D-278, D-260 |
| 0311 | 2026-11-13 | The video batch, release 1 (0.6.89): a tiles window whose helper dies before its tile opens quits (T-251); `http-header-fields` over a plain window's and a view tile's socket (T-252); `ctltiles` replays the media library organizer's real launch (T-221 waits on H-131); a dark sample names its GL state and is read again (T-253 not reproduced, 0 of 20) | (this) | D-301, D-302, D-227, D-232 |
| 0310 | 2026-11-12 | The media library organizer's round 0351 applied: a SIGKILLed tile helper's tile closes, one killed before its tile opens leaves an empty tiles window (T-251), the header over a socket only on a bare tile (T-252); desktop's video budget 160 s until T-241 (two runs inside it, one past it under load: T-250); a reshaped tile logged black once (T-253) | c3a67bb, (this) | D-300, D-227, D-232, D-290 |
| 0309 | 2026-11-12 | The video suite's fleet rows: the collage's six-cell load phase alone on its rig (`collageload`), uosc and thumbfast shipped to the fleet box, a missing tool's skip a NOTE line; clipzoom's 2x check on desktop | (this) | D-299, D-290, D-294 |
| 0308 | 2026-11-11 | The bench's image sets on the NAS behind a `bench/images` symlink; set tomls and SOURCES lists tracked in `bench/sets/`; the suites read a local copy of a set (`scripts/bench_sets.py`) | (this) | D-298 |
| 0307 | 2026-11-11 | Clip screens' one view: mpv's zoom keys, Ctrl+wheel about the pointer and a Ctrl+drag zoom and pan every tile alike at the reference's pixel scale; holding b flashes the reference in the focused tile | (this) | D-265, D-136 |
| 0306 | 2026-11-11 | Clip screens' one transport: mpv's transport keys and the socket act on every tile through a barrier on drawn frames, blik's own A-B loop, a screen resumes as left, HDR in software, drops reported per op | (this) | D-296, D-292 |
| 0305 | 2026-11-11 | Clip screens' pick: `y` the focused tile's clip, `=` no visible difference; `blik-clip-pick` / `blik-clip-picks` on the socket, `--clip-picks FILE`; blik's own properties one list in blik-core | (this) | D-265, D-019 |
| 0304 | 2026-11-11 | Spike S29c FAIL: no config at 0 drops a core; the shown-frame barrier drops only at the start (4K HDR in software, 1080p) and 1-2 at 4K SDR wraps; T-217 built with `framedrop=no`, drops reported | (this) | D-296 |
| 0303 | 2026-11-11 | Clip screens for ffmpegger: `--clip-screens FILE` / `loadlist FILE clip-screens`, labelled tiles a screen, PageDown / PageUp, `blik-clip-screen`; 14/14 on testpc | 0730bf9 | D-291, D-265 |
| 0302 | 2026-11-11 | The suites on testpc while this PC is busy (fleet-installed-test.sh), a time budget per suite and box (suite-budgets.txt); testpc 432 s, one speed bar its own (H-127) | ab555bb | D-294, D-290 |
| 0301 | 2026-11-11 | Every suite waits on events (one shared suite_waits.py, a guard per suite); the video suite on 4 rigs at once (RIGS=N): 362 -> 118 s, the others 282 -> 242 s | c92e10a | D-290 |
| 0300 | 2026-11-11 | The video suite waits on events, not fixed sleeps: 340/340 twice, parts 536 -> 362 s; a bare sleep refuses the run | (this) | D-290 |
| 0299 | 2026-11-11 | S29b FAIL on drops: blik's barrier holds every op on one frame (spread 0, exact steps, the loop within 1); 1-2 drops a core at a resume at 4-6 x 4K; mpv refuses the GPU stack | (this) | D-266 |
| 0298 | 2026-11-11 | T-112: 170 dropped values with a destructor reviewed; 28 now print, a redo's undo save shows, 19 sends by one rule, 8 kept with a reason | (this) | - |
| 0297 | 2026-11-11 | T-234: rule B by item (arm, closure, field, element, statement) in the five area files; v0.6.83..v0.6.84 picks 1 video part, not 22 | (this) | D-289 |
| 0296 | 2026-11-11 | S30 PASS: a strip's pages by a lattice of one page height, 22 of 22 boundaries on the T-084 strips; gutter rows alone fail on flat page content | (this) | - |
| 0295 | 2026-11-11 | T-199: the brisque plugin, OpenCV's BRISQUE (LIVE model) in `i`, within 0.0234 points of cv2 on ten CC0 photos | (this) | D-287 |
| 0294 | 2026-11-11 | T-053: a camera RAW without a same-named picture opens by its largest embedded JPEG, turned by its orientation; culled with its sidecars | (this) | D-286, D-288 |
| 0293 | 2026-11-10 | S7 PASS: a RAW's largest embedded JPEG and its orientation by blik's own walk (9 of 9 formats; LibRaw 8, rawler 5) | (this) | D-288 |
| 0292 | 2026-11-10 | T-052: a picture whose profile is not sRGB (ICC in seven formats, the HEIF / AVIF colour tag) is converted to sRGB in the viewer and the grid; `[view] colour_management`, `i`'s colour line | (this) | D-285 |
| 0291 | 2026-11-10 | T-233: rule B, a main.rs change runs the video parts only inside a function that names video | (this) | D-284 |
| 0290 | 2026-11-10 | T-106: i on a picture steps short -> full (EXIF, XMP, the plugins) -> off, in the viewer and the grid; `[info] full_fields` | (this) | D-282 |
| 0289 | 2026-11-10 | T-227: F2 renames the marked pictures by `[organize] rename_pattern`: plan on the status line, Enter, u / U | (this) | D-281 |
| 0288 | 2026-11-10 | T-232: shift+o steps own -> sharpest -> by colour (the largest swatch's hue, greys last) | (this) | D-280 |
| 0287 | 2026-11-10 | T-200: ctrl+f filters the list (rated, labelled, no screenshots); hidden pictures wait aside and come back in order | (this) | D-279 |
| 0286 | 2026-11-10 | T-229: a video's info names an MP4 as MP4 (the demuxer list cut to the extension's entry), single video and tiles | (this) | none |
| 0285 | 2026-11-10 | T-231: i on a tile shows blik's info panel for the focused tile, shift+i mpv's stats there, in both key sets; `PARTS=tileinfo` | (this) | D-278 |
| 0284 | 2026-11-10 | T-230: ctrl+Tab / ctrl+shift+Tab cycle the tiles beside Tab, in both key sets (the media library organizer binds Tab on a tile) | (this) | D-277 |
| 0283 | 2026-11-10 | T-201 + T-206 measured: blik's AV1 extra on desktop is its egui frame (+0.3 points), the OSC equal (B-70); HDR peak detection runs (GL 4.6 core, the PeakDetect shader) | (this) | D-273 |
| 0282 | 2026-11-10 | T-226: alt+] / alt+[ step the focused tile's share of the width (50 .. 80 %) beside a column of the rest; a fill pauses and mutes the others and gives each its own state back (`[video] tile_fill`); `PARTS=tilesize` | (this) | D-276 |
| 0281 | 2026-11-10 | T-225: alt+b gives the focused tile the layout's big place, alt+shift+arrows swap it with a neighbour; `["blik", "tile_big"]` on a tile's own socket; `PARTS=tileorder` | (this) | D-275 |
| 0280 | 2026-11-10 | T-211: `i` on a video shows blik's own info overlay (twelve fields from libmpv's OSD strings, `[info] video_fields`), shift+i mpv's stats page, in both key sets; `PARTS=info` | (this) | D-274 |
| 0279 | 2026-11-10 | T-204: SIGTERM, SIGINT and SIGHUP quit as q does (a pipe the handler writes to, a thread that wakes the window), so libmpv's cores shut down and their scripts' `shutdown` runs; `PARTS=signal` | (this) | D-273 |
| 0278 | 2026-11-10 | T-094: `blik rename` tokens `{make}` `{model}` `{lens}` `{n}` and `{genre}` from a `genre` WASM plugin (Luminary's classify); a second run finds `{n}` names already named; `[plugins] genre = false` refuses | (this) | D-272, 14 |
| 0277 | 2026-11-10 | T-101: alt+d marks every picture of a near-duplicate group but its sharpest; the shift+o pass also hashes its decode, `dupes::near_groups` shared with `blik dupes`; plugin-test case D | (this) | D-271, 14 |
| 0276 | 2026-11-10 | T-223: a tile's own mute holds across focus moves (the owner: "per-tile mute must work"); blik follows each core's `mute` while the tile has the sound and gives it back when the focus returns; `PARTS=mute` 4 FAIL on 0.6.79, 8/8 on the fix; the single-video unmute of H-119's run c not reproduced | (this) | D-269, 25 |
| 0275 | 2026-11-10 | T-222: H-116's render lines show a tile whose video restarts swinging every tile's size between 4:3 and 16:9, and it draws dark; `scripts/tile-log-digest.py` reads the tile logs for the owner, numbers only (selftest 14/14); a tile keeps its last shape between files, 0.6.78 reshaped 28 / 18 / 18 / 18 times for 6 shape changes, the fix 0 / 0 / 0 / 6 (`tilechurn`); the dark tile not reproduced headless | (this) | D-268, 25 |
| 0274 | 2026-11-10 | T-210: the `i` overlay's plugins on two worker lanes (tilt alone, the rest by speed), each line when ready, late results dropped; the frame that shows a picture 99 -> 3 ms with `i` on (B-69) (D-267) | (this) | 14 |
| 0273 | 2026-11-10 | T-221: the media library organizer's tiles replayed with the owner's portrait clips (helpers, `.pl` of http URLs, `best`, a window beside, vaapi, a view tile reshaped later): 9/9 lit, not reproduced; each tile's render sizes and lit shares go into its libmpv log (`print-text`) for the owner's next organizer play | (this) | 25 |
| 0272 | 2026-11-10 | Spike S29 FAIL both ways: clips in lockstep (T-215). Tiles hold 6 x 4K at 0 drops and play within 1 frame, but pause / step / loop drift and one vaapi 4K HDR tile differs; the `xstack` stack is in step but drops 46 at 4 x 4K; 4K back-steps ~1.8 s (D-265) | (this) | 27 |
| 0271 | 2026-11-08 | T-214: the media library organizer's "tile bug" on plain video tiles not reproduced headless in five variants (the organizer's launch and order, http, the owner's mpv config, 4K, a retile); the owner's digest asked (H-115); closed, no defect: the owner saw none; 0.6.77 TAGGED | (this) | 16 |
| 0270 | 2026-11-08 | T-209: the video collage, up to six cells play their videos (sound by `tile_sound`, the wheel to a cell, loop, the slideshow waits; Enter / w / Esc on a full-size cell stay the collage's) (D-262) | (this) | 16 |
| 0269 | 2026-11-08 | T-212: the release's video suite by part, each part's files since the last tag (`PART_AREAS`, `SINCE`), its seconds in installed-test's summary (D-263) | (this) | tests |
| 0268 | 2026-11-08 | POSTMORTEM read against a rewrite: no entry caused by the code's shape; the order image side -> all tasks -> video side -> polish -> a possible readability rewrite (D-261) | (this) | 1, 9 |
| 0267 | 2026-11-08 | T-208 view tiles: `--tile-view`, one blik view per tile drawn in a child Ui, its own socket, keys after `[keys.tiles]`; B-67 four views 1.01-1.03x one window's memory (D-260) | (this) | 25 |
| 0266 | 2026-11-08 | T-207: Esc never quits the tiles window (both key sets; the profile over an old config), F8 / Shift+Enter the grid on a video under `--keys=mpv`, Shift+Enter the grid with blik's keys (D-259) | (this) | 25, 15 |
| 0265 | 2026-11-08 | standard 2.16.6 -> 2.17.1: `waits on` status, size an appetite, the TASKS grep, rule 26's clause, rule 30 pauses, "land" reworded, calibration 0.15; the hook's interpreter merged by hand | (this) | - |
| 0264 | 2026-11-08 | One run per suite in a release: no `just test-package`, installed-test picks the suites whose files changed since the last tag (`DRY=1`, `SUITES=`) | (this) | D-258 |
| 0263 | 2026-11-08 | Sort by sharpness and mark below (T-164): shift+o measures the list on `thumb_workers` threads and orders it sharpest first, alt+m marks the less sharp; plugin-test X, Y, Z; B-66 16 ms a photo | (this) | D-253, D-257, B-66 |
| 0262 | 2026-11-08 | `--log-file=PATH` (T-203): libmpv's own log, one file per core (the viewer PATH, the window's tiles PATH-tileN, a helper's tile its own path, the grid none), `log-file` in `--version`; the 10th tile refused (checked) | (this) | D-255 |
| 0261 | 2026-11-08 | Each libmpv core its own thumbfast names (T-202): the tiles' helpers shared one socket and one thumbnail file (shown headless, then one each); a SIGTERM leaves the helpers behind, a `quit` none (T-204) | (this) | D-254 |
| 0260 | 2026-11-08 | B-65 filed: without the frame lines blik's AV1 CPU is still 1.75x mpv's on laptop (T-198 done), the growth in blik's main thread and libmpv's OSC script (T-201); the media library organizer's crashes read: the tiles' SIGBUS likely thumbfast's pid-named file shared by every core (D-254, T-202), `--log-file` (D-255, T-203), the 2026-10-24 aborts D-198's | (this) | D-254, D-255 |
| 0259 | 2026-11-07 | The assess plugin (T-091): Luminary's sharpness, exposure and noise on the 512 px area copy in the `i` overlay, bit-for-bit Luminary's numbers on generated frames (its grey is image's f32 `to_luma8`, not the integer formula); on the CC0 set blik's copy within 2.4 % of the full picture's | (this) | D-251, D-252, D-161 |
| 0258 | 2026-11-07 | B-60 / B-61 filed: z20 riffles to the end at 13.1 a second (T-185 done); laptop's AV1 0 drops (T-184 done, not repeated); a held key's repeats reach blik one per three refreshes, winit's repeat timer counting from its late service (T-187 placed); AV1 CPU 1.82x with the frame lines on (T-198) | (this) | D-240, D-243 |
| 0257 | 2026-11-07 | The release's video suite only on video changes (D-249): `just installed-test` takes `VIDEO` auto, 1 or 0; auto runs the video part when a video file changed since the last tag; a skip prints a NOTE (chrome + dialog in ~40 s) | (this) | D-249 |
| 0256 | 2026-11-07 | `--keys=mpv` on a video (T-195): the mpv key profile edits `[keys.video]` too, Esc leaves fullscreen (never quits), Enter is the next file, Delete reaches mpv; `PARTS=mpvkeys` 3/3 | (this) | D-247 |
| 0255 | 2026-11-07 | A seek past a video's end acts at once, as mpv (T-197): keep-open made blik decode to the last frame first (0.6.70: Up to exit 284-2036 ms, mpv 51); blik reads mpv's own key bindings and runs its end rule at once for a seek key past the duration (20 ms) | (this) | D-246 |
| 0254 | 2026-11-07 | Spike S28 (T-171): the collage's cells over one list against D-226's tiles; bar 1 FAIL (its first cells run at load1 21.8 dropped 4-5 frames in all six cells), bar 2 PASS after one warm-up per mode (0 drops, CPU 1.02x, RSS 1.01x, VRAM 1.02x, the switch 59 ms median in both); the cells not built, the tiles alone (D-248) | (this) | D-248 |
| 0253 | 2026-11-07 | blik's video keys against `mpv --no-config` (T-194): `PARTS=parity` presses 25 keys in both, 25 of 26 rows the same, the differences written (D-246); mpv's f set only libmpv's fullscreen, now the window follows (T-196); `--keys=mpv` on a video is T-195 | (this) | D-246 |
| 0252 | 2026-11-07 | The video hint once per list, mpv's keys in `?` (T-128): the hint on the first video of each list ends "? lists them"; `?` in a list that holds a video ends with mpv's keys as blik hands them over (`Keymap::video_takes`, one rule for routing and help); `[video] hint = "help"` keeps the line off | (this) | D-245 |
| 0251 | 2026-11-07 | The last item's video ends blik, as mpv does (T-193): the end on the list's last item quits (not with a controller, not with stay); a keyframe seek past the end under keep-open never reached an end at all (paused on the last keyframe, eof-reached false), so the viewer's core plays with `keep-open-pause=no` | (this) | D-244 |
| 0250 | 2026-11-07 | The window thread never waits on libmpv's core (T-192, B-64): the cause, 200 ms calls into the core on the window thread (libmpv's render thread) during each seek; the per-frame values from libmpv's events, commands on a `blik-mpv-calls` thread, a socket's `seeking` from the seek count's own event; seeks 314 -> 107 ms (mpv 104) | (this) | D-243 |
| 0249 | 2026-11-07 | Where blik's seek time goes (T-191, B-63): libmpv's vo waits out its 200 ms for a render once or twice in every blik seek while blik's frame loop runs no pass; libmpv's seek and the render call are fast; video-bench.py `--mpv-log`; fix row T-192 | (this) | D-190 |
| 0248 | 2026-11-07 | A manga book reads right to left (T-181): ComicInfo.xml's `Manga` Yes / YesAndRightToLeft read in the page list's pass, Left goes on and a pair's first page sits on the right; `alt+b` flips it; a damaged file reads left to right | (this) | D-234, D-242 |
| 0247 | 2026-11-07 | Two-page spreads on a key (T-180): `b` for the session in a book or a folder, D-233's pairing in blik-core `spread`, `shift+b` moves it by a page, the spreads seen come back as seen, "5-6/24", a pair refuses the cull keys; View > Pages | (this) | D-233, D-241 |
| 0246 | 2026-11-07 | blik's own video frame times per run (T-184, the lines): `--verbose` prints a vframe line per video frame drawn; video-bench.py `--frame-lines` keeps them per blik run in `<csv>.frames.jsonl`; B-61 asked | (this) | D-190 |
| 0245 | 2026-11-07 | A short seek's `seeking` true / false reaches the socket (T-188): libmpv's own seek starts counted, a seek between two reads sends both lines; B-62 headless 18 / 18 seek rows valid; blik's seek 3x mpv's opens T-191; T-190 closed as z20's box | (this) | D-135, D-190 |
| 0244 | 2026-11-07 | The sizes next goes to another scene (T-186): public-sizes' next a-1mp -> c-24mp (60.3 of 255 apart at 64x48, the old pair 3.1); `make-sets.py --check-next`; the five earlier rows marked | (this) | - |
| 0243 | 2026-11-07 | A held key waits for the picture (T-185): a repeat of next / prev is dropped while the picture under the cursor is not on screen; `just ipc-test` 226/226 with a slow loopback route, the control on 0.6.67 skipped pictures 7-29 | (this) | D-240 |
| 0242 | 2026-11-07 | The way back from a comic book shown (T-189): the opened book's line "NAME: N pages - alt+up goes back" and Go > Leave the comic book with its key, greyed outside a book; `just ipc-test` 218/218 | (this) | D-239 |
| 0241 | 2026-11-07 | B-59 filed: z20's 1080p H.264 fullscreen at 1.11-1.26x mpv's on 0.6.66, T-172's FAIL gone; mpv fell by up to 30 % since B-54 too (the box); leningradskaya-aerial window 1.53x opens T-190 | (this) | D-190 |
| 0240 | 2026-11-07 | A comic book marked on screen (T-183): a dark plate with a book icon and the page count in the cover's corner, in the grid and the viewer; the book line was drawn and faded after 5 s (H-102's miss); `just ipc-test` 216/216 with pixel checks | (this) | D-238 |
| 0239 | 2026-11-07 | The fleet's runs of 2026-11-07 filed (B-55 .. B-58, B-51): laptop's AV1 drops are blik's, not the order (T-184); the held-key riffle one picture per three refreshes on testpc / laptop (T-187) and nothing shown on z20 once the cursor outruns the decode (T-185); public-sizes' next is invisible (T-186); blik's socket misses a short `seeking` (T-188); z20's CPU waits on B-59 | (this) | D-183, D-190 |
| 0238 | 2026-11-07 | Comic books in a folder's list (T-182): each book beside the pictures, shown by its first page with its page count; Enter opens it (Open too), alt+Up back at the book; the cull keys, Delete and undo move the book file, the picture tools refuse it; `just ipc-test` `shelf:` checks | (this) | D-237 |
| 0237 | 2026-11-07 | Comic archives on the command line (T-086): `blik BOOK.cbz` (.cbr / .cbt / .cb7, the format from the content) shows the pictures in natural order, view-only, read from the book into memory; libarchive opened at the first book; encrypted / damaged books refused in blik's words; `just ipc-test` 183/183 | (this) | D-157, D-235, D-236 |
| 0236 | 2026-11-06 | A tile or the viewer's video area that changes size is cleared to black and drawn again at once (T-179): before, its new texture showed the GPU's leftovers until mpv's next frame, a picture under the media library organizer's 5 s duration for all 5 s; `PARTS=redraw just video-test` 2/8 before, 8/8 after | (this) | D-179, D-226 |
| 0235 | 2026-11-06 | bench.py: a probe grab that times out twice ends only that run, one invalid row "run lost", the batch goes on (T-174); each riffle's per-picture record in `<csv>.riffle.jsonl`: the probe's change times for every viewer, blik's landed decodes and shown pictures (T-175's bench part) | (this) | D-183, D-190 |
| 0234 | 2026-11-06 | Each tile its own HTTP header fields and picture duration (T-178, D-232): the helper sends its `--http-header-fields` / `--image-display-duration` with `blik-tile-open`, the tile's core gets them before its list; mpv 0.41's default duration is 5 s; 6 headless checks (`tilehttp`) | (this) | D-232, D-227, D-134 |
| 0233 | 2026-11-06 | The tiles' sound as a flag (T-176, D-230): `--tile-sound=all|focused` on `blik --tiles` and `blik --tile-into` over `[video] tile_sound`, the helper passes it to the window; alt+l's layout name on blik's status plate (T-177; the tile's OSD text went unseen in H-97); 51 headless checks | (this), 86c503f | D-230, D-229, D-210, D-150 |
| 0232 | 2026-11-06 | The tiles' layouts centre and best (T-170, D-229), the media library organizer's templates on 16:9 cells: `--tiles=LAYOUT`, `[video] tiles_layout`, alt+l cycles grid -> centre -> best, `blik-tiles-layout` on the window's and every tile's socket; table tests on the organizer's numbers; 47 headless checks | (this) | D-229, D-226, D-219 |
| 0231 | 2026-11-06 | The fleet's runs B-54, B-47, B-46, B-48 (bench_kit, blik 0.6.58): T-126 done, its bar met on testpc and laptop, z20 no 4K verdict; new FAILs T-172 (z20 H.264 Full HD fullscreen 1.53-1.63x) and T-173 (laptop AV1 drops when blik plays first); bench.py's preflight without blik fixed; T-174 a grim timeout ends a batch; T-175 the riffle on the screens | (this) | D-187, D-183 |
| 0230 | 2026-11-06 | A socket per video tile (T-169, D-227): `blik --tile-into=WINDOW --input-ipc-server=OWN` asks the tiles window for a tile (`blik-tile-open`), starts it when none answers, waits until its tile closes; each tile's socket is one mpv with blik's `focused`, `quit`, bindings, observers and checked lists; 17 headless checks, helpers 15 MB each; the window socket's `loadlist` now through the EDL check | (this) | D-227, D-226, D-211 |
| 0229 | 2026-11-06 | Video tiles (T-161, D-226): `blik --tiles FILES` or shift+w, each tile an mpv with its own list (files dealt as the media library organizer deals), the collage's grid, Tab / alt+arrows / click focus, double click fills, q closes, `[video] tile_sound`, the window socket answers for the focused tile; 23 headless checks; the viewer's core no longer starts on the way out | (this) | D-226, D-210, D-219 |
| 0228 | 2026-11-06 | Spike S27 PASS (T-160, D-225): six 1080p clips with sound as six libmpv tiles in one glow window, 0 dropped frames in 3 x 30 s, 0.74x the CPU and 0.86x the VRAM of six blik windows placed as the media library organizer does; a first run looped inside the window and hid drops (mpv resets its counters), rerun on 60 s copies | (this) | D-225, D-210, D-219 |
| 0227 | 2026-11-06 | T-139: the selected video cell in the grid flips through six keyframes every 0.7 s (`[grid] video_slideshow`, D-224); a worker with its own software core per cell, gone when the cursor leaves; 4K HEVC: keyframes in 0.41 s, first change 0.13 s; egui wakes a delayed repaint a frame early, the switch timer adds it back | (this) | D-201, D-224 |
| 0226 | 2026-11-06 | T-126 (B-53): blik drew every video frame twice (egui's settle frame after `request_repaint()`); libmpv's update asks `request_repaint_after(1 ms)`; `--verbose` counts frames and passes; desktop headless: frames halved, video-test load passes, video-bench's single pairs within the spread; the fleet's B-54 asked | (this) | D-179, D-187 |
| 0225 | 2026-11-06 | T-168 (B-52): HEAD's next picture one probe sample later than 0.6.39 is the glow renderer of a `video` build (D-179), not a release: HEAD on vulkan 22.2 ms, on glow 27.0; journal 0222's claim superseded | (this) | D-179 |
| 0224 | 2026-11-05 | T-147 (B-50): video-bench.py `--players` adds Celluloid, Haruna (both through mpv's IPC) and VLC (rc stats); headless none drops a frame, Celluloid costs 20.7 % CPU in its main thread, Haruna 3.1 %, VLC 2.6 % but up to 78 % on AV1; VLC has no seek rows (rc refuses a seek while paused) | (this) | D-183, D-190 |
| 0223 | 2026-11-05 | T-145 (B-49): the owner's cold-start run, the page cache dropped before each open; the picture on screen 187 / 248 / 235 ms for blik / swayimg / qView (+97 / +99 / +59 over the first-run open), blik's lead over qView 86 -> 48 ms | (this) | D-183 |
| 0222 | 2026-11-05 | T-110 (B-45): 0.6.37 and 0.6.39 rebuilt from their tags give the same camera next headless (22.2 / 21.7 ms), so DP-1's one-frame step needs DP-1; HEAD is one probe sample later (25.9 ms), a new row T-168 | (this) | D-162 |
| 0221 | 2026-11-05 | T-146 (B-44): Right held 10 s on a 300-picture CC0 set; blik, swayimg and qView all keep up at 25 repeats a second headless (23.4-23.5 a second), swayimg at 1.5 cores, blik 0.5; the first 200-picture batch measured the folder's end | (this) | D-183 |
| 0220 | 2026-11-05 | T-167 (B-43): one shift+l costs 106 ms key to screen on public-camera's fit copy (the plugin 92 ms, about 34 ns a pixel); zoomed, the fit copy first (96 ms), the full decode's LUT at 518 ms; 0.6.55 the same there (T-166 is the one-photo case) | (this) | D-167, D-221 |
| 0219 | 2026-11-05 | T-127 batch 2 + T-131: `public-videos-2` (two portrait CC0 clips x four codecs; a 30 s H.264 gull cut with chapters, two audio tracks, SRT and a VobSub track written by make-sets itself); no CC0 PQ / DV source; `PARTS=cc0` video-test 42/42 | (this) | D-189 |
| 0218 | 2026-11-05 | T-092: shift+f marks in-focus edges green (a 3 x 3 Laplacian of the luma), blown highlights red and crushed shadows blue over the shown picture; a pixel plugin, a preview never saved | (this) | D-160 |
| 0217 | 2026-11-05 | T-166: a grown window gets a bigger fit copy, not the full photo; the draw path asks for the full decode only past the window's fit copy, and `set_limits` makes the re-fit happen at once (one-photo folder headless: LUT 579 -> 95 ms, radius stays 8) | (this) | D-162, D-010 |
| 0216 | 2026-11-05 | T-153 on desktop headless (B-42): picture 2 is read ahead 1.5 s before the key in every run, on both sets; the read-ahead past it waited for the first key, because the fit copy's publish woke nothing (T-165, fixed: picture 3 starts 1.42 s before the key) | (this) | D-162, D-010 |
| 0215 | 2026-11-05 | LUT preview (T-093): shift+l walks the `.cube` files in `luts/`, applied by a pixel plugin that reads the table through the new `data_get` import; identity and invert give the expected pixels; never saved | (this) | D-221, D-160 |
| 0214 | 2026-11-05 | XMP sidecars (T-096): Luminary's `read_sidecar` built in, "XMP: rated 4 of 5, label Blue" in the `i` overlay; the copy reads only a small regular file (a FIFO hung it) and decodes entities; the Luminary handoff rewritten with four defects | (this) | D-161, D-160, D-220 |
| 0213 | 2026-11-05 | screenshot or photo (T-102): flat pixels times sharp edges past 0.006 and no camera EXIF; either share alone misread a dark JPEG photo or a JPEG'd screen; ten CC0 fixtures and generated screens classed right | (this) | D-163, D-220 |
| 0212 | 2026-11-05 | the dominant colours (T-103): five swatches under the `i` overlay's histogram from a k-means WASM plugin with histogram seeds, the same swatches every run; plugin-test reads each box's pixels | (this) | D-163, D-220 |
| 0211 | 2026-11-05 | the phone-processing line (T-095): Luminary's `detect` as a metadata plugin, "phone processing: Google (HDR+ multi-frame merge)" in the `i` overlay; Luminary's eight tests ported; a Sony camera is no phone (Luminary's list said so of every Sony) | (this) | D-161, D-160 |
| 0210 | 2026-11-05 | the tilt hint (T-099): "tilted 2.3 degrees clockwise" in the `i` overlay from a WASM measure plugin, within 0.03 degrees on generated frames; on real photos right at confidence 0.2+, short horizons and turns under a degree read level; its copy 1024 px and averaged | (this) | D-163, D-160 |
| 0209 | 2026-11-05 | B-40: on testpc's screen 0.6.54's formats open peak is one mode (307.9 MiB median), every run with a read-ahead landed before the read; the race lead is ruled out, T-156 done | (this) | B-36, B-40, D-214 |
| 0208 | 2026-11-03 | Delete and undo look only at the file's two XDG trash places, found from the mount table as text; a dead mount elsewhere hung them (the trash crate's `trash_folders()` / `list()` stat every mount); `just dead-mount-test` (T-162) | (this) | D-218 |
| 0207 | 2026-11-03 | a list opens as compare pairs (`--compare-pairs A1 B1 ...`, `loadlist PATH compare-pairs`): next / prev move both panes one pair, `x` keeps the side, an odd count refused, a changed list ends the pairs (T-159) | (this) | D-217 |
| 0206 | 2026-11-03 | a HEIF / AVIF grid decodes tile by tile into blik's one buffer through blik's own FFI to libheif's tile API: 216 MP 1857 -> 1053 MiB, shown under 1.5 GiB; a 12 MP phone grid 0.83x the time (T-148, B-41) | (this) | D-216 |
| 0205 | 2026-11-03 | `--verbose` prints a line per decode that lands (`blik: landed`), the bench counts the read-ahead ones before its peak read (`open_ahead_done`); testpc's run asked of bench_kit (T-156, B-40) | (this) | D-183 |
| 0204 | 2026-11-03 | a hidden blik on vulkan answers no socket line: egui-wgpu's `pre_present_notify` makes winit wait for a frame callback a hidden Wayland surface never gets, so no frame runs; a written limit, glow answers (T-163) | (this) | D-215 |
| 0203 | 2026-11-03 | bench.py measures through bench_kit's probes (window, region, uinput, gpumem, canaries) and writes the kit's version 2 manifest; one code path for both rigs; before / after the same blik 0 flagged (T-055, B-38) | (this) | D-115, D-117 |
| 0202 | 2026-11-03 | blik's start: libmpv loads at the first video, no longer linked; headless the window maps 29.9 ms after launch (66.4 before), the picture 81.6 ms (121.8), 39 MB less peak (T-016, B-37) | (this) | D-214, D-182, O-13 |
| 0201 | 2026-11-03 | blik on crates.io eframe `=0.36.2`; vendor/eframe and its start timers gone; `just idle-test` glow and vulkan 0.00 % idle and hidden; a hidden vulkan blik answers no socket question (T-163) (T-017) | (this) | D-212, O-7 |
| 0200 | 2026-11-03 | eframe 0.36.2 already carries the Wayland busy-loop fix blik vendored; D-111's premise corrected; T-017 then T-016 then T-055; the news for the other projects in two KB feedback sections (D-212) | (this) | D-212, D-111, O-7 |
| 0199 | 2026-11-02 | The collage's on-screen pictures as the socket property `blik-collage` (playlist indexes in placement order, `[]` without a page), for the media library organizer's engaged time (T-158, D-211) | (this) | D-211, D-210 |
| 0198 | 2026-11-02 | An mpv EDL (`.edl`) plays as one video, its time on the EDL's own timeline; blik reads it first and refuses a URL inside; the file tools and `blik sheet` refuse an EDL (T-157, D-211) | (this) | D-211, D-210 |
| 0197 | 2026-11-02 | B-36 filed: 0.6.52 vs 0.6.51 on testpc, z20 and laptop, no time or CPU row moved; laptop's formats peak 311 -> 289 MiB; testpc's formats peak bimodal per run, its median 320 -> 342 (T-156) | (this) | bench_kit:D-092 |
| 0196 | 2026-10-29 | A JPEG of 100 MP and up turned a quarter by its EXIF decodes in 4 strips into the turned picture (T-154, D-209): 216 MP 1748 -> 1133 MiB, shown under 1.5 GiB, at 1.6x the time; smaller photos as before | (this) | D-209, D-205 |
| 0195 | 2026-10-29 | RealMedia and the older containers mpv plays are videos (T-155, D-208); RealMedia's stream copies refuse (ffmpeg writes a file nothing plays); a turned avi / wmv / flv / mpg / ts / ogv copy kept no flag since 0.6.48 and is an MKV now | (this) | D-208, D-197 |
| 0194 | 2026-10-29 | EXIF flips and 180 in the decoded buffer, the flip of 5 / 7 too (T-151): a 216 MP JPEG at orientation 3 peaks 1748 -> 926 MB, at 5 shown at 1750 MB where 0.6.51 is killed under 2 GB; 6 / 8 as today (S26), the options are T-154 for the owner | (this) | D-205 |
| 0193 | 2026-10-29 | JPEG XL decodes event by event (T-149, D-206): blik's ceiling refuses it at the basic info (216 MP at 512 MB: refused at 85 MB, was killed), and libjxl writes into the buffer blik keeps (peak 1800 -> 1483 MB, shown under 1.5 GB) | (this) | D-206, D-202 |
| 0192 | 2026-10-29 | S26 exif_turn FAIL: no way turns a 216 MP EXIF-turned JPEG at <= 1.15x RGBA and <= 1.3x today's time (in place 1.09x / 4.5x, 16 strips 1.12x / 4.1x, lossless turn 3.14x / 3.3x and up to 7 levels off); a scanline decode is unmeasured; orientations 6 / 8 stay | (this) | D-205 |
| 0191 | 2026-10-29 | S25 heif_tiles FAIL on its peak bar: a 216 MP grid HEIF tile by tile into one buffer, 1840 -> 1129 MiB on 4 workers (1.37x RGBA, bar 1.10x), 0.81x today's time with a libheif context per worker (one shared context decodes one tile at a time), pixels equal; T-148 waits on the owner | (this) | D-205 |
| 0190 | 2026-10-29 | B-30 filed: the four T-123 rows on testpc, z20 and laptop (display only, bench_kit:D-091); blik's open 220-290 MiB, swayimg's 115-230; the kit's three findings: T-152 (swayimg's next on Intel), bench.py's unseen next, T-153 (blik's next ready before the key on laptop only) | (this) | D-183 |
| 0189 | 2026-10-29 | standard 2.16.5 -> 2.16.6: split spike ids in the checks, the calibration line (0.13 over 2066 steps); `standard.mk` deleted a fifth time | (this) | - |
| 0188 | 2026-10-25 | the image crate decodes into one RGBA buffer, RGB widened in place (A', T-143): a 216 MP PNG peaks 1868 -> 1250 MB (the owner's 1517 -> 899) and shows under a 1.5 GB cap where the old build is killed; `just memcap-test` (systemd-run memory caps, seven formats); HEIF, JPEG XL, lossless WebP and EXIF turns stay at 2x (T-148 .. T-151) | (this) | D-205, 19.1 |
| 0187 | 2026-10-25 | the bench reads peak memory (VmHWM of the viewer's process tree) and CPU time at every open and next: `open_vmhwm`, `open_cpu_ms`, `next_vmhwm`, `next_cpu_ms` (T-123 part 1, D-183); a forced headless --quick run: 44 of 44 rows valid | (this) | D-183 |
| 0186 | 2026-10-25 | huge pictures on limited RAM (T-142): six viewers read, all but libvips decode whole; spike S24 PASS: a 216 MP PNG streamed row by row fits the screen at 8-10 MiB (today 1444) in 1.19-1.35x the time, a 1:1 window 21 MiB; options A-D in DESIGN 19.1 for the owner | 84cbc31, 0be6c6b, (this) | 19.1 |
| 0185 | 2026-10-25 | the grid's libmpv cores decode on 2 threads (`vd-lavc-threads=2`, not one per core): on the S22 clips the grid's peak RSS 2520 -> 1040 MB, a frame's median 110 -> 79 ms; thumbfast's other options (+3 % / +5 %) left out | (this) | D-204, DESIGN 21, T-138 |
| 0184 | 2026-10-25 | the first config write (first-run answer, `blik init`) sizes `[perf] decode_max_mb` to the machine: a quarter of the RAM in whole GiB (8 GB -> 2048, 32 GB -> 8192, this box 23552); unreadable /proc/meminfo keeps 2048 | (this) | D-203, DESIGN 19.1, T-141 |
| 0183 | 2026-10-25 | blik's own decode ceiling `[perf] decode_max_mb` (default 2048 MiB): the image crate's 512 MiB default refused a 216 MP PNG; checked from the header before any decoder allocates; the owner's PNG decodes in 1010 ms, peak RSS 1518 MB | (this) | D-202, DESIGN 19.1, T-140 |
| 0182 | 2026-10-25 | spike S23 PASS: a libmpv core in software gathers 6 keyframes of the worst S22 clip (4K HDR10 HEVC) in 779 ms with the grid core's options, 427 ms with thumbfast's on 2 decoder threads; peak RSS 864 against 314 MB (T-138); the slideshow waits on the owner (T-139) | (this) | D-201, D-186 |
| 0181 | 2026-10-25 | a GIF reads only its A-B range: `palettegen` waits for its input's end and an output `-t` trims after the graph, so 0.6.48-0.6.49 decoded to the end of the file (huba.mkv: 26.9 -> 4.7 s from 155 s before its end, PSNR 26.4 -> 27.9) | (this) | D-197, D-200 |
| 0180 | 2026-10-24 | video tools after H-82: progress on the status plate (ffmpeg's `-progress`, the sheet's frames), WebP at compression level 4 (level 6 was 23x slower for 3 %), turned copies `-rot-right` / `-rot-left`, each key beside its word; video-test seconds per part, `load` by name (3 min 5 s without it) | (this) | D-200, D-199, D-197 |
| 0179 | 2026-10-24 | video file tools on alt+x (cut fast / exact, WebP / GIF, rotate, remux, no audio, contact sheet) + `blik sheet VIDEO`; the fast cut probes its keyframe, since ffmpeg's seek lands 3/23 s early on B-frame video; the grid aborted on 90-degree phone clips since 0.6.43 (libmpv's software renderer): frames turned by blik now; video-test `tools` 46/46, `rotated` 4/4 | (this) | D-197, D-198, D-182 |
| 0178 | 2026-10-24 | no "Cannot load libcuda.so.1": mpv 0.41's CUDA interop prints ffnvcodec's line to stderr (plain mpv too; fixed upstream in 8e88661); blik loads only the vaapi interop where libcuda cannot open; video-test `quiet` FAILs on 0.6.46, 77/77 PASS | (this) | D-195 |
| 0177 | 2026-10-24 | standard 2.13.0 -> 2.16.5: rules 16 (B-n, 28 runs numbered in BENCHMARKS), 29, 30, 31 (`Searches:`), the fast-pass hook (H-81), `raw-window-handle` backfilled | (this) | D-193, D-194 |
| 0176 | 2026-10-17 | the video bench on the fleet: sockets out of the repo (+ a preflight row), exit 1 without a valid row or after 4 identical failures, no A/V sync row without audio; batch 1 judged (FAILs only H.264 Full HD on z20 / yoga3050, T-126's baseline), yoga3050 refuses 4K | (this) | D-190 |
| 0175 | 2026-10-17 | The media library organizer's slideshow items: a video the slideshow reaches draws without input and plays (one pause, mpv's way); `PARTS=slideshow_video` fails on 0.6.45; the slideshow walks a strip 75 % an interval (strip-test 34/34); T-129 uosc's prev / next follow blik's list; T-100 the `shake` plugin | (this) | D-191, D-192 |
| 0174 | 2026-10-17 | T-130 the fleet's video bench as blik's script (`bench/video-bench.py`: blik vs mpv `--gpu-api=opengl`, fullscreen + 1280x720, 5 pairs, preflight, judge; `bench/mpv_ipc.py` shared with video-test); dry run PASS; blik seeks ~200 ms slower (T-126 lead) | (this) | D-190 |
| 0173 | 2026-10-17 | T-127 batch 1: six CC0 Commons videos (3 x 4K, 3 x Full HD) cut to 20 s as source / H.264 / HEVC 10-bit / AV1, `public-videos-1` with sha256; `PARTS=cc0` video-test 74/74; the fleet run handed to bench_kit | (this) | D-189 |
| 0172 | 2026-10-16 | H-75's notes on 0.6.43 (T-124): the end of a video moves on, `<` `>` on pictures, Left held at a video's start goes back, the keyframe near 10 % in the grid (libmpv in software), the status line over a video | (this) | D-184, D-185, D-186, D-187 |
| 0171 | 2026-10-16 | T-116 videos inside blik: libmpv on glow, mpv's keys / mouse / OSC / config, blik's file keys reserved, Right at the end moves on, `--mpv-config` / `--mpv-profile`, IPC passed to libmpv; `just video-test` 51/51 (0 drops at 4K60, CPU 1.2-1.4x mpv's) | (this) | D-180, D-182 |
| 0170 | 2026-10-16 | T-117 glow vs wgpu headless: opens 20-24 % sooner, idle VRAM +16.5 % on camera photos - bar missed, glow the default of a `video` build only; 8192 texture cap on glow (strip-test) | (this) | D-179 |
| 0169 | 2026-10-16 | H-74 passed (both GPU windows like the owner's mpv, glow cheaper); videos ruled: glow (T-117 checks pictures first), mpv's keys, mouse, OSC and config inside blik, Ctrl+M marks; pitch pictures and videos; bench additions after the release | (this) | D-179, D-180, D-181, D-182, D-183 |
| 0168 | 2026-10-16 | testpc: JPEG XL decodes in 59 ms, opens in 249; T-111 closed (part A ran under the first-run dialog) | (this) | - |
| 0167 | 2026-10-16 | S22: libmpv inside blik - glow PASS, dmabuf FAIL by small margins (+1 point of a core), sw FAIL; looks like vo=gpu, HDR darker than gpu-next; the bridge is the owner's | (this) | D-179, D-164, D-142 |
| 0166 | 2026-10-16 | z20: C-11 part B PASS with the seed fix; JPEG XL opens in 670 ms, decodes in 443 (warm slower than the first run); T-111's premise in doubt | (this) | D-175, D-176 |
| 0165 | 2026-10-16 | T-115: strips over 8192 px in tiles of 4096 rows (in view plus one each side, the next one prepared on a worker); the full-size request keeps strips whole; strip-test 27 checks | (this) | D-178, D-176 |
| 0164 | 2026-10-16 | S21 PASS: strips over 8192 px in tiles of 4096 rows with one overlap row; the tiles in view plus one each side on the GPU (first paint 17-20 ms, at most 100 MiB); T-115 builds it | (this) | D-178 |
| 0163 | 2026-10-16 | T-085: the strip view - a tall strip opens width-fitted at its top; wheel scrolls, Ctrl+wheel zooms, PgDn / Space / PgUp / Home / End inside it; cached at the window's width; strip-test 14 checks | (this) | D-156, D-174, D-177 |
| 0162 | 2026-10-16 | T-084: public-strips, tall strips from the CC0 frames (1600x6160 / 12360 / 12000 + a photo); today blik shows a strip whole in ~114 ms | (this) | D-156, D-174, D-177 |
| 0161 | 2026-10-16 | T-105: JPEG XL through the system libjxl (decode 12 MP 191 -> 26 ms; within 1 level of jxl-oxide on every file; restore through libjxl); PKGBUILD depends libjxl | (this) | D-168 |
| 0160 | 2026-10-16 | blik on testpc's OLED (open 229.7 / next 131.1 ms) and z20's panel (372.7 / 69.3); the fit bar 0.95 (D-175); ratio metrics with 3 decimals; T-111 | (this) | D-175 |
| 0159 | 2026-10-16 | The Rust KB's hardening pack: workspace lints (3 string slices fixed, 158 `let _ =` drops listed for T-112), debuginfo cap (76 GiB freed), `just test-package` | (this) | T-112 |
| 0158 | 2026-10-16 | public_release_standard's files: CONTRIBUTING.md, AGENTS.md, SECURITY.md (private reports: a crafted image is the attack), the GitHub PR and bug templates, release.just | (this) | D-173 |
| 0157 | 2026-10-16 | llm_vibecoding_standard 2.9.0 -> 2.13.0: tooling refreshed; rules 26 (work and wait), 4 (literal values), 28 (POSTMORTEM short entries, two written), STATUS.md; class public under Pulecz (D-172) | (this) | D-172, D-167 |
| 0156 | 2026-10-14 | T-090 the WASM plugin runtime (three contracts, a fresh instance per call, 256 MiB cap, 2 s deadline; built-in plugins embedded) + T-098 the histogram in the `i` overlay (11.6 ms the first time; plugin-test 12 checks) | (this) | D-166, D-167, D-160, D-143 |
| 0155 | 2026-10-13 | Spike S20 PASS for libjxl (T-082): 12 MP JPEG XL 245 -> 28 ms, 17.7 MP 363 -> 35 ms against jxl-oxide, pixels within 1 level, +0.07 MB against +2.85 MB; adoption is the owner's ruling | (this) | D-158, D-159, D-129 |
| 0154 | 2026-10-13 | T-083: still WebP through libwebp's advanced API with threads: decode lossy 185 -> 67 ms, lossless 170 -> 134 ms; headless open lossy 125 (qView 131), lossless 183 (qView 166) | (this) | D-158, D-072, D-051 |
| 0153 | 2026-10-13 | R-7 on the Toshiba Z20 (H-4), over exarch with `scripts/r7-drive.py`: a 15.8 MP open paints in 228 ms (Ryzen 149), next in one frame, idle 0 %, `--no-gpu` zooms in ~0.15 s; D-106, D-110, D-162 hold | (this) | D-106, D-110, D-162, O-8 |
| 0152 | 2026-10-13 | Decide session: plugins I-N accepted (D-163); videos inside blik through libmpv, spike S22 after T-083 (D-164; a second mpv window rejected on tiling sway, no fork); `[advanced] jpeg_scaled_first_paint` (D-165) | (this) | D-163, D-164, D-165 |
| 0151 | 2026-10-13 | T-081: the viewer's JPEGs through libjpeg-turbo, big ones painted first from the scaled decode, the first decode after the first frame: decode 31-42 % shorter (50 MP 343 -> 238 ms), upload under 1 ms (ipc-test 144) | (this) | D-162 |
| 0150 | 2026-10-13 | T-080: `--keys=mpv`, mpv's keys where they show on a picture (`>` `<` Enter, f, Esc leaves fullscreen, Space pause, Alt+arrows pan, F8 grid, Delete does nothing), blik's own on the rest; `<` / `>` read from the typed text (ipc-test 138) | (this) | D-154 |
| 0149 | 2026-10-13 | T-054 done: blik 0.6.36's baseline on the CC0 sets, run by bench_kit (repeat check PASS; open 150 ms on 17.7 MP, next 23-32 ms at every size to 155 MP, JXL the slowest decode); the kit's O-1 closed: headless stands in for blik's timers and idle CPU / GTT / VRAM, never for screen times or idle RSS (bench_kit:D-040) | (this) | - |
| 0148 | 2026-10-12 | T-054 `baseline-public` (blik + 2 controls on the CC0 sets) and O-1 run 3 `parity3` handed to bench_kit's night queue; T-067 parts 1 and 3 need bench modes first | (this) | D-152 |
| 0147 | 2026-10-12 | T-068: 17 CC0 files picked and pinned (ten 17.7 MP FZ1000 camera frames, 12-155 MP sizes, a CC0 animated GIF); make-sets builds public-camera / public-sizes / public-formats (D-153); fetch and build after bench_kit's runs | (this) | D-153 |
| 0146 | 2026-10-12 | H-64's notes: Open / Open folder open the picker with its path line ready (D-149, `[ui] picker_path_line`); status lines on a dark plate, alerts amber (D-150, `[colors] alert`); "cannot open", no apology (dialog-test 29) | (this) | D-149, D-150 |
| 0145 | 2026-10-12 | H-45 parity day 2 on a fresh boot (run parity2): blik's timers, idle CPU / GTT / VRAM and the probe delay PASS; other viewers' screen times and idle RSS FAIL (imv's first change 2x headless both days); day 1 is uptime-confounded; paths to bench_kit | (this) | - |
| 0144 | 2026-10-12 | T-061 done: the DP-1 repeat check PASSes on a fresh boot (A vs B, A vs C: 0 flagged, 31 rows; capture 6.2-6.3 ms per run); runs t061-repeat and parity2 in the matrix | (this) | - |
| 0143 | 2026-10-12 | T-076: `probe_capture_ms` per run (the median grim duration) and the `# capture:` header, read by bench_kit's compare without `--capture`; an uptime WARNING; blik's rows keep their run note again (a shadowed variable since c50e37d) | (this) | - |
| 0142 | 2026-10-12 | H-61: 5 minutes after a reboot the probe's capture max is 13.0 ms again (24-25 at 3.5 days up), every viewer back with it (blik next 46.0 -> 27.1): T-061's drift builds up with uptime; DP-1 runs compare within one uptime band | (this) | - |
| 0141 | 2026-10-12 | H-63: Open folder refuses a folder holding more than `[advanced] open_folder_limit` pictures (default 20000, 0 = off) with a polite line, the list kept (D-148; dialog-test 25) | (this) | D-148 |
| 0140 | 2026-10-12 | H-60's notes: Open folder loads subfolders by default (`[view] open_folder_recursive`, D-146); F10's menu bar on the very top in `toolbar`, the toolbar below it (D-147); chrome-test on the kit's VirtualPointer (dialog-test 22, chrome-test 33) | (this) | D-146, D-147 |
| 0139 | 2026-10-12 | H-50: the desktop is not T-061's trigger (capture max 25.0 ms as it was, 24.0 bare); the probe's capture time follows uptime and swap (13 / 18 / 25 ms at 0.3 / 2.8 / 3.5 days); a run after a reboot next (H-61) | (this) | - |
| 0138 | 2026-10-12 | llm_vibecoding_standard 2.8.1 -> 2.9.0: rule 4 (owner work as a conversation, H-n as numbered steps), rule 26 (estimates, D-137 already), rule 27 (no first-person authorship) | (this) | - |
| 0137 | 2026-10-12 | file dialogs T-079: Open, Open folder, Save a copy as with the in-app picker (D-145); a URL picture saved too (T-073); dialog-test 19, +624 KB | (this) | D-145 |
| 0136 | 2026-10-12 | H-59's notes: the first-run question previews 1-4 behind it and OK writes; information lines fade after 5 s, failures stay; F10's bar below the toolbar (chrome-test 31) | (this) | D-125, D-126 |
| 0135 | 2026-10-12 | chrome modes T-062: `[ui] chrome` minimal / menus / toolbar / full, menus and a 17-button Phosphor toolbar from the command registry, F10, the one-time first-run question writing the config (chrome-test 27 headless; a persistent virtual pointer replaced wlrctl) | (this) | D-124, D-125, D-126, D-144 |
| 0134 | 2026-10-12 | T-067 headless: IPC ms, blik vs mpv driven as the media library organizer does (first picture 95 vs 124 ms, next 11 vs 63 ms on screen); CLI batch vs magick / vips / jpegoptim / oxipng / exiftool (faster but AVIF; a wrong exiftool flag renamed the owner's g80 JPEGs, restored) | ceac45c, (this) | D-131, D-139 |
| 0133 | 2026-10-11 | spike S19 PASS for wasmtime: a 24 MP blur 350 ms vs 190 native (1.84x with compile and copies), no start cost, +11.3 MB; wasmi 20x; the O-9 plugin contract drafted (D-143; the runtime stays post-1.0) | (this) | D-143 |
| 0132 | 2026-10-11 | `--verbose` prints egui's repaint causes per second (`blik: why: main.rs:N=30 ...`), none while idle (T-056); `just ipc-test` 117 checks | (this) | - |
| 0131 | 2026-10-11 | spike S17 PASS for libav in process (4K first frame 34 ms, previews 21-412 ms, grid 0.07 s), FAIL for ffmpeg per frame; libav linked costs +23 ms every start, so a `blik-video` helper (D-142; the owner's H.264 clips confirmed it, H-55) | (this) | D-142 |
| 0130 | 2026-10-11 | plugins and presets (T-066): `[plugins] ipc`, `[ipc] server = "auto"`, `blik --version` names the features, dist/PKGBUILD `_preset=all|default|minimal`; `just ipc-test` 115 checks | (this) | D-128, D-132 |
| 0129 | 2026-10-11 | the collage (T-065): `w`, four layouts, a cursor the media library organizer acts on, pages; the slideshow's pages / rolling, shuffle, `[` / `]`, `p` pause that resumes, fade, the organizer's progress bar; JPEG cells decode scaled (194 -> 48 ms a page); `just collage-test` 47 checks PASS headless | (this) | D-133, D-138, D-141 |
| 0128 | 2026-10-11 | https pictures (T-064): rustls with ring, the system's certificates, `[http] max_mb`, `[plugins] http`; `just url-test` 32 checks PASS headless; makepkg's lto broke ring's link, so the PKGBUILD has `!lto` | (this) | D-134, D-128, D-140 |
| 0127 | 2026-10-11 | 0.6.28 tagged after H-52 (the media library organizer with blik: "epicly fast"); the `c` slip owned, the organizer no longer binds it; the organizer's slideshow progress bar into T-065; old rows first, then spike S19 WASM (T-077); T-067 gains IPC timings | (this) | D-138, D-139 |
| 0126 | 2026-10-11 | compare's hint and the bottom lines sit above the strips (the owner's H-52); the media library organizer's answers (`blik_bin`, `osd-overlay none` already accepted, a collage cursor cell into DESIGN 16); bench_kit 0.2.7 noted (T-076) | (this) | D-136, D-133 |
| 0125 | 2026-10-11 | the compare view (T-051): `d` pins the reference, the active pane riffles; linked zoom / pan (same region, `z` same pixel, `shift+d` unlink); cull keys on the active picture; `x` swap, `shift+x` new reference, hold `b` blink, `v` flip; strips light the larger copy; `just compare-test` 35 checks PASS headless | (this) | D-136 |
| 0124 | 2026-10-11 | The media library organizer can drive blik: mpv's JSON socket (`--input-ipc-server`, loadlist / observe / keybind / osd, `pause`, `loop-file`), plain http:// pictures with `--http-header-fields`; `just ipc-test` 108 checks PASS headless | (this) | D-132, D-135 |
| 0123 | 2026-10-11 | H-51 ruled: IPC = the mpv subset, socket only when asked; collage four layouts, 6 provisional, fade off by default; `blik URL` after IPC (ureq + rustls, 200 MB, view-only); owner items are self-contained | (this) | D-132, D-133, D-134 |
| 0122 | 2026-10-11 | T-061 offline: the DP-1 drift is the probe's own capture time (one `grim` run per sample; 12-14 ms -> 17-18 ms while viewers draw, headless flat); a run's time rises with it; `bench/probetime.py` | (this) | - |
| 0121 | 2026-10-11 | Rulings: v1.0 is the end (out of ideas, plugins, presets), public only then after a history rewrite; the first GUI start writes config.toml ds's way; plugins = features + `[plugins]` switches; next: T-061, IPC, collage, video spike | (this) | D-126, D-127, D-128, D-130, D-131 |
| 0120 | 2026-10-11 | Licence GPL-3.0-or-later: closed-source programs may not take blik's code (the owner: "closed-source projects taking things"); the vendored eframe keeps MIT / Apache | (this) | D-129 |
| 0119 | 2026-10-11 | Spike S16 FAIL for its lead: 60 hidden busy clients barely move the probe (+0.8 ms); times fall into two groups one 175 Hz refresh apart, and a median of 15 jumps between them (T-061) | (this) | - |
| 0118 | 2026-10-11 | The manifest names the GPU and decoder packages; `manifest.py --diff` says what changed between two runs (open windows 26 -> 62, Geeqie 3.2 -> 3.3) | (this) | - |
| 0117 | 2026-10-11 | T-060's DP-1 check: no titlebar (0 of 576), XnViewMP's next seen on both rigs (T-058 done); the repeat check FAILs A/C on the probe's own delay, which drifts 7-10 ms on DP-1 only (T-061, H-48) | (this) | - |
| 0116 | 2026-10-11 | Probe squares that hold inside a viewer's chrome: only XnViewMP's 50 -> 60 MP pair moves (T-058, H-46 (b)) | (this) | D-123 |
| 0115 | 2026-10-11 | No sway titlebar on the bench's DP-1 windows: default_border none for each batch, restored after (T-060, H-46 ruled yes) | (this) | D-122 |
| 0114 | 2026-10-11 | H-43's night: repeat check FAIL = sway's titlebar on DP-1 (T-060), pics2 met on DP-1, XnViewMP's square flat in its chrome, parity day 1 preview, Unda's batch 2 exit 0 | (this) | - |
| 0113 | 2026-10-09 | The night's invalid rows (T-058): X11 hangs = the probe's load (D-117 fixes), oculante seeded, probe squares hold image 2, XnViewMP's SVG next skipped | (this) | D-120, D-121 |
| 0112 | 2026-10-09 | Spike S15 FAIL for its lead: the X11 viewers' lost windows follow the probe's load (4 of 124), not Xwayland's lazy start (0 of 114) | (this) | - |
| 0111 | 2026-10-09 | No X11 clipboard on Wayland: blik's start no longer starts Xwayland, App::new 73 -> 37 ms (T-059) | (this) | D-118 |
| 0110 | 2026-10-09 | blik's compare is bench_kit's now (0.1.4: flag only outside the spread, NOT COMPARABLE) | (this) | bench_kit:D-009 |
| 0109 | 2026-10-09 | The probe check on DP-1: blik's start swing is gone, image 254 -> 152 ms (D-117) | (this) | D-117 |
| 0108 | 2026-10-09 | The probe waits for the map (D-117): blik's headless open 223 -> 153 ms in a smoke | (this) | D-117 |
| 0107 | 2026-10-09 | Spike S14: blik's ~50 ms swing is the bench's own screen probe (H-40) | (this) | - |
| 0106 | 2026-10-09 | The GPU level run: the GPU's power state does not hold blik's ~50 ms either (H-39) | (this) | - |
| 0105 | 2026-10-09 | The placement run: the swing is wgpu's set_window; CPU placement does not remove it (T-057) | (this) | D-116 |
| 0104 | 2026-10-09 | Timers inside the toolkit start: the slow mode sits in set_window (O-13, T-057) | (this) | D-116 |
| 0103 | 2026-10-09 | Every contender on the same CPUs: `--cpus`, the placement and parity runs (T-057) | (this) | D-116 |
| 0102 | 2026-10-09 | The overnight bench: repeat check FAIL, blik bimodal on DP-1, parity confounded (T-054) | (this) | D-113, D-115 |
| 0101 | 2026-10-09 | llm_vibecoding_standard 2.6.0 -> 2.8.1; check 11 replaces blik's kill guard | (this) | - |
| 0100 | 2026-10-09 | The DP-1 calibrate before the night: three holes in the matrix (T-054) | (this) | D-113, D-114 |
| 0099 | 2026-10-08 | The bench on bench_kit: headless rig, no network (T-054) | (this) | D-115 |
| 0098 | 2026-10-08 | The bench never kills by name (unda handoff) | (this) | D-113 |
| 0097 | 2026-10-08 | The bench in chunks, a rig manifest, a compare tool (T-054) | (this) | D-113 |
| 0096 | 2026-10-08 | Bench image sets: sizes, formats, 10,000 files (T-022) | (this) | D-114 |
| 0095 | 2026-10-08 | The disk thumbnail cache, off by default (T-015) | (this) | D-112 |
| 0094 | 2026-10-08 | JPEG grid thumbnails: camera preview / scaled decode (T-050) | (this) | D-109 |
| 0093 | 2026-10-08 | Renderer bench + `[perf] renderer` (T-048) | (this) | D-110 |
| 0092 | 2026-10-08 | Byte-exact undo for a lossless rotate (H-30) | (this) | D-108 |
| 0091 | 2026-10-08 | File work off the window thread (T-049, audit F2) | (this) | D-107 |
| 0090 | 2026-10-08 | T-030 audit: F1-F5 (F5: copy undo deleted retouched work) | (this) | D-063, D-019 |
| 0089 | 2026-10-08 | `--no-gpu`: blik on the CPU, no VRAM (T-019) | (this) | D-106 |
| 0088 | 2026-10-07 | S10 PASS: blik on lavapipe = `--no-gpu` (VRAM 0); GL finding | (this) | D-047, D-106 |
| 0087 | 2026-10-07 | `--srgb`: wide-gamut photos converted to sRGB (T-041) | (this) | D-105 |
| 0086 | 2026-10-07 | S13 PASS: moxcms converts profiles to sRGB like lcms2 | (this) | D-105 |
| 0085 | 2026-10-07 | Makefile -> justfile (T-023) | (this) | D-104 |
| 0084 | 2026-10-07 | JPEG XL: view .jxl, `blik recompress` JPEG <-> JPEG XL (T-040) | (this) | D-100 |
| 0083 | 2026-10-07 | Contact sheet themes: light, dark, print, custom colours (T-047) | (this) | D-099 |
| 0082 | 2026-10-07 | Animated WebP output: GIFs keep their animation (T-043) | (this) | D-098 |
| 0081 | 2026-10-07 | `blik sheet`: contact sheets with names (T-037) | (this) | D-097 |
| 0080 | 2026-10-07 | `blik pack`: a folder as one CBZ or PDF (T-036) | (this) | D-095 |
| 0079 | 2026-10-07 | `blik optimize`: same pixels, fewer bytes (T-038) | (this) | D-094 |
| 0078 | 2026-10-07 | Bulk rotate / flip over the marked images, one prompt, one undo (T-046) | (this) | D-091 |
| 0077 | 2026-10-07 | `blik dupes`: exact and near-duplicate images (T-035) | (this) | D-092 |
| 0076 | 2026-10-07 | Spike S11 PASS: burst grouping on drone frames (T-026) | (this) | D-090, D-091 |
| 0075 | 2026-10-07 | Open with: hand the image to an editor, reload on save (T-021) | (this) | D-089 |
| 0074 | 2026-10-07 | Resume: bare `blik` reopens where you were (T-012) | (this) | D-088 |
| 0073 | 2026-10-07 | Bulk rotate over marks: how other tools handle unaligned JPEGs (T-005) | (this) | D-043 |
| 0072 | 2026-10-07 | Leaner builds: two free trims, one `avif-out` feature | (this) | D-087 |
| 0071 | 2026-10-07 | What each piece of blik weighs (T-025) | (this) | D-086 |
| 0070 | 2026-10-07 | ctrl+c copies the picture, ctrl+shift+c its path | (this) | D-081, T-008 |
| 0069 | 2026-10-07 | F11 fullscreen; drop to open (X11 only) | (this) | D-082, D-084 |
| 0068 | 2026-10-07 | A checkerboard behind transparency; `n` for sharp pixels | (this) | D-082, D-083 |
| 0067 | 2026-10-07 | `blik fixext` and `blik rawsplit` | (this) | D-085, T-034 |
| 0066 | 2026-10-07 | XMP into PNG and WebP; previews are not lost metadata | (this) | T-044 |
| 0065 | 2026-10-07 | The file's bytes choose the decoder | (this) | T-014 |
| 0064 | 2026-10-07 | `?`: the key help overlay | (this) | D-080, T-028 |
| 0063 | 2026-10-07 | shift+alt+s: shrink to a typed size | (this) | D-079, T-042 |
| 0062 | 2026-10-07 | `[edit] crop_aspect_ratios` | (this) | D-078, T-004 |
| 0061 | 2026-10-07 | The viewer says when a JPEG is damaged | (this) | D-077, T-045 |
| 0060 | 2026-10-07 | `blik check`: trust the camera's MPF index | (this) | D-077 |
| 0059 | 2026-10-07 | `blik check`: camera previews behind padding are normal | (this) | D-077 |
| 0058 | 2026-10-07 | `blik check` and `blik stats` | (this) | D-076, D-077 |
| 0057 | 2026-10-07 | S12 decoder strictness: FAIL on WebP / AVIF | (this) | S12, D-076 |
| 0056 | 2026-10-07 | `blik strip` and `blik orient` | (this) | D-075 |
| 0055 | 2026-10-07 | `blik rename`, `blik datefolders` and `blik undo` | (this) | D-074 |
| 0054 | 2026-10-07 | Lossy WebP through the system libwebp | (this) | D-072 |
| 0053 | 2026-10-07 | Package build time: where the two minutes go | (this) | D-071 |
| 0052 | 2026-10-07 | alt+s / alt+x: shrink and convert from the viewer and grid | (this) | D-070 |
| 0051 | 2026-10-07 | llm_vibecoding_standard 2.5.3 -> 2.6.0 | (this) | - |
| 0050 | 2026-10-07 | `blik shrink` and `blik convert`: the first batch commands | (this) | D-064, D-067, D-069 |
| 0049 | 2026-10-07 | The batch cut list ruled: v0.7.0 set, nothing cut, organize in place | (this), 8414e05 | D-064..D-068 |
| 0048 | 2026-10-07 | v0.6.4 tagged; namcap only when packaging changes; audit gates v1.0 | (this), tag v0.6.4 | D-062, D-063 |
| 0047 | 2026-10-07 | Undo history and redo: `u` walks back, `U` comes forward | (this) | D-061 |
| 0046 | 2026-10-07 | Owner rulings: build tiers (O-15), `?` key help, 0.6.2 feedback | (this) | D-059, D-060 |
| 0045 | 2026-10-07 | Undo after Delete froze blik: cull restores by trash id | (this) | D-053 |
| 0044 | 2026-10-06 | Companions are a config list; JSON sidecars travel with their image | (this) | D-056 |
| 0043 | 2026-10-06 | Edit undo: `u` brings back what a crop or re-encode replaced | (this) | D-048, D-053 |
| 0042 | 2026-10-06 | Owner rulings: edit-undo details, v0.7 scope, companions, extras, burst | (this) | D-053..D-058 |
| 0041 | 2026-10-06 | llm_vibecoding_standard 2.2.0 -> 2.5.3 (risk Blocks, compact instructions) | (this) | - |
| 0040 | 2026-10-06 | 0.6.1: HEIF/AVIF fix released, packaging per /pkgbuild | (this) | D-052 |
| 0039 | 2026-10-06 | The interpreter is `python` everywhere | (this) | - |
| 0038 | 2026-10-06 | T-001: every HEIF/AVIF refused since v0.4.2, plane guard fixed | (this) | D-051, D-004 |
| 0037 | 2026-10-06 | v0.6.0 quick bench (H-2) + image-matrix task | (this) | D-049 |
| 0036 | 2026-10-06 | llm_vibecoding_standard 2.1.0 -> 2.2.0 (vendored eframe skipped) | (this) | D-050 |
| 0035 | 2026-10-06 | v0.6.0 tagged + owner rulings (undo, no-gpu, open-with, bench) | (this), tag v0.6.0 | D-046..D-049 |
| 0034 | 2026-10-06 | llm_vibecoding_standard 1.3.0 -> 2.1.0 (docs-check, self-test) | (this) | D-045 |
| 0033 | 2026-10-06 | llm_vibecoding_standard v1.3.0 adoption | 6582152..(this) | D-044, D-007 |
| 0032 | 2026-10-01 | v0.6 crop write-back (alt+c rubber-band, lossless MCU-snap) | (this) | 5, O-6 |
| 0031 | 2026-10-01 | S9 crop_transform spike PASS (crop is dest-space; doc wrong) | (this) | 5, 6, O-6 |
| 0030 | 2026-09-22 | lossy JPEG fallback (warn+confirm) + unbound-key feedback | (this) | 5, O-6 |
| 0029 | 2026-09-16 | v0.6 slice A: rotate/flip write-back (alt+r/h/v, [edit]) | (this) | 4, 5, O-6 |
| 0028 | 2026-09-16 | S8 edit_writeback spike PASS (lossless rotate/flip on disk) | (this) | 5, 6, O-6 |
| 0027 | 2026-09-01 | v0.5.1: recursive open (-r, [view] recursive, tree shift+Enter) + [colors] | (this) | 4, 5 |
| 0026 | 2026-09-01 | v0.5 extras: natural sort default, recent folders, companion files | 4003f3e,d564aa5,4239960 | 5 |
| 0025 | 2026-09-01 | v0.5 folder tree: model, folder switching, panel, runtime targets, new folder, drag-and-drop | 8f1e2c5,3020484,b7aa971,0256a08,1702783,2a616a0 | 5, 6, O-12 |
| 0024 | 2026-09-01 | v0.4.2 perf core: --verbose stamps (t_app_new / decode / scale / upload) + bench rows; then cache_mb, decode-to-fit, --quick preset, decode-crate spike | (this) | 5, O-8, O-13, O-14 |
| 0023 | 2026-08-29 | research re-check done properly (11 new files, corpus unfrozen + re-verified) + the first measured BENCHMARKS (bench/ harness, 7 viewers) + the v1.0 re-slice (v0.8 perf debts, v0.9 compare/color/JXL/RAW preview) | 24da4a5,a1cc89c,ff13089,6426ab6,648bcd4,4315d80,0b8bb9f,f3fa203,0b37f3c,b2636a8,(this) | 2, 5, 6, 7, 10, O-13, O-14 |
| 0022 | 2026-08-28 | 0021 ledger guards + S6 tree-panel spike (PASS) + research-gap audit + the owner's v1.0 definition | 68f3585,bd02dda,(this) | 2, 5, 6, 7, O-12 |
| 0021 | 2026-08-28 | v0.4.1 mouse support + review hardening: cull undo safety, config typo warnings, CLI usage errors, overlay correctness, doc-rot sweep | eb6ab19,72bfff2,36d1a3c,21c2695,(this) | 1, 5, 8(R-8), O-3 |
| 0020 | 2026-08-28 | v0.4 viewer polish: zoom-to-cursor + cull arm-lock + sort + slideshow + gif frame-step + configurable info | 18f39ef,d4a5c51,5547a9a,e49bc6a,2151bbc,5beade0,(this) | 5, O-1, O-12 |
| 0019 | 2026-08-28 | v0.3 grid overview: virtualized thumbnails + keyboard nav + cull-from-grid + configurable pool | 9413549,746f5fd,7def0df,788fa8d,98516b1,5ef998d,(this) | 5, 6(S1), R-3/S5, O-4, D-010 |
| 0018 | 2026-08-28 | v0.2 cull: keystroke sort/trash/move + marks + single-level undo | 6b0bf1f,2eb02f7,305d881,(this) | 5, 8(R-8), O-12, D-010 |
| 0017 | 2026-08-27 | fixes: static webp decode + huge-image GPU-texture crash (downscale) | (this) | 4, 5, O-8 |
| 0016 | 2026-08-27 | CLI file handling (mpv-style multi-arg, --single, --verbose) + info overlay | (this) | 4, 5 |
| 0015 | 2026-08-27 | Arch packaging (dist/ + PKGBUILD) + XDG config (init, config.toml.new) | (this) | (packaging) |
| 0014 | 2026-08-27 | v0.1.x Phase C: animated GIF/WebP playback | (this) | 5, D-010 |
| 0013 | 2026-08-27 | v0.1.x Phase B: static S3-lite formats (SVG/HEIF/AVIF) | (this) | D-004, 6 |
| 0012 | 2026-08-27 | v0.1.x Phase A: view rotate + fixed-scale modes | (this) | 5, D-010 |
| 0011 | 2026-08-27 | input architecture: command indirection + TOML keymap (O-1) | (this) | 5, O-1 |
| 0010 | 2026-08-27 | v0.1 GUI validation (idle/occluded 0%, screenshot render/nav/orientation) | (this) | 5,6 |
| 0009 | 2026-08-27 | v0.1 walking skeleton (integrated riffle loop) | (this) | 4,5,6 |
| 0008 | 2026-08-27 | The media library organizer's use-case; O-2/O-3 resolved; G'MIC example | (this) | 4,7,10,11,12 |
| 0007 | 2026-08-27 | extensibility + keymap/palette + roadmap milestones | (this) | 12, O-1, O-9/10 |
| 0006 | 2026-08-27 | organizer sweep + market-gap synthesis | (this) | 2,4,5,7,10,11 |
| 0005 | 2026-08-27 | viewer sweep finish (qView/pqiv/nomacs/shufti) | (this) | 4,5,7,10,11 |
| 0004 | 2026-08-27 | viewer research batch (imv/nsxiv/feh/vimiv) | (this) | 5,7,10,11 |
| 0003 | 2026-08-26 | S1 egui path + D-005 verdict | (this) | D-005, 6, 10 |
| 0002 | 2026-08-26 | S1 GUI hot-path (softbuffer + rig) | (this) | D-005, 6 |
| 0001 | 2026-08-26 | swayimg research         | (this)  | 5,6,7,8,10  |
| 0000 | 2026-08-27 | spike-phase recap        | (this)  | 4,5,6       |
