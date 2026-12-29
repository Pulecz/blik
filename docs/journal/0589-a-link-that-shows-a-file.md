# 0589 - A link in a web page shows a file

- **Date:** 2026-12-29
- **Commits:** 6531b03f; released as 0.8.4-1; the click on Windows came with a later one
- **Tier:** 2
- **Decisions:** D-516 (what was asked and ruled), D-520 (how it is built)
- **Done when:** T-620's row: a DESIGN section, a test for each refusal, the link followed from a browser on Linux and on
  Windows. Both done

## What + why
A web page can start no program. The media library organizer's page lists files that lie on this computer and could only
offer "copy folder". Now it can hold a link, `blik://show?path=/pictures/a.jpg`: the browser asks "Open blik?", and the
folder opens in the file manager with the file marked. blik opens no file, shows no window and tells the page nothing.

Any page can hold such a link, so most of the code is about saying no:

| what a page could try | what happens | test |
|---|---|---|
| anything, before you named folders | a notice that names the setting | live, and `nothing_is_asked_of_a_disk_...` |
| another command, a second parameter, a line break, half a letter | nothing | `a_link_is_one_path_and_nothing_else` |
| a file outside, `..`, a folder whose name only begins the same | a notice, the disk is not touched | `a_path_is_held_against_...` |
| `\\server\share` on Windows, where a look logs you in there | the same | `windows_paths_are_held_by_windows_rules` |
| a folder inside that is a link leading out | a notice | `a_folder_that_leads_out_is_seen_...` |
| a file that is not there | a notice; the page does not learn it | live |
| a hundred links at once | one window a second, one notice in ten | `a_page_that_asks_again_...` |

Each of the 17 checks in `link.rs` was taken out once and a test failed each time. One was not seen at first, the rule that
`{path}` is a word of its own beside another `{path}` inside a shell's text; it has its test now.

**Live** (`IPC=links python -I scripts/ipc-test.py`, 14 checks, 7 s on testpc): the package's own entry, Chromium 159 and
Firefox 162, each with a new profile and a real click, the browser's question answered by keys. The file's name has blanks,
a comma, quotes, `&`, `%` and two accents. And once by eye with Nautilus 51: the file is marked, through the desktop's
service and with `[links] program = ["nautilus", "--select", "{path}"]`.

**On Windows** (`just windows-test --part links`, 17 steps in 5 s, on the build of 0.8.4): `blik link on`, a page in Edge with
a new profile, a real click, a click on "Open". The Explorer opens with a file marked whose name has an accent, a comma and an
`&`; a link that leads outside gets its notice; `blik link off`. With another folder named in the config the part fails, as it
should. The first run found the question and did not know it: Edge draws it inside its own window now, where the test waited
for a second one. It asks for the button by name, the way a screen reader does (UI Automation).

## Where it differs from what was asked and planned
- **A menu entry of its own,** `blik-link.desktop`, not a line in `blik.desktop`. That one says `%F`, "give me file names",
  and with `%F` a desktop drops an address or fetches it first. With `%U` it would work, but then files from a file manager
  may come as `file:///a%20b.jpg` too, which blik does not read. Two entries leave the first one alone.
- **A command, `blik link URL`,** not a bare `blik://...` among the files. The page writes that text, so it goes to code that
  takes exactly one word and nothing else.
- **On Windows no `explorer /select,PATH`.** That command line has rules of its own for quotes and commas. Windows has a call
  that does the same with a path as a path (`SHOpenFolderAndSelectItems`).

## Concepts explained (Rust / Wayland / GPU / terminal)
**A scheme handler.** `http` in `http://...` is a scheme. A desktop keeps a list of which program answers which scheme, made
from the menu entries' `MimeType=x-scheme-handler/blik` lines. The browser asks that list.

**D-Bus.** Programs on a Linux desktop can call each other by name. `org.freedesktop.FileManager1` is the name under which
file managers answer; Nautilus, Dolphin, Nemo and others do, and `ds` does on the owner's PC. blik calls it with `dbus-send`
or `gdbus`, one of which every desktop has, instead of carrying a library for one call.

**`File::try_lock`.** A lock on a file is held by one process and freed by the system when that process ends, however it
ends. blik holds one while it shows a notice, so a second blik knows, and no crash leaves it shut.

**An enum of refusals.** `No::Off`, `No::Elsewhere`, `No::Gone`: a function returns one of them, and one table turns it into
words. No refusal can carry the link's own text into a notice, since there is no place for it.

## Key files walked
- `crates/blik-core/src/link.rs` - `path_of` (the text), `named` (the folders), `really_there` (the disk), `follow` (the
  order of the three), `show` and `by_desktop` (the file manager), `tell` (the notice), `registry` (Windows).
- `crates/blik/src/cli.rs` - `run_link`.
- `crates/blik-core/src/config/read.rs` - `read_links`.
- `pkg/blik-link.desktop` - what the browser starts.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a file manager that takes the call also shows the file. **Would break if:** one answers and does nothing: blik
  then says nothing either. `[links] program` is the way round it.
- **Assumed:** ten seconds are enough for a disk that sleeps. **Would break if:** a NAS takes longer to wake: the notice says
  that the disk does not answer, and the second click works.
- **Assumed:** a file named in a named folder may be a link to anywhere, since it is only shown. **Would break if:** a file
  manager followed it. Nautilus does not.
- **Open:** two rows of the check ask the disk twice, and a folder could be swapped between the look and the show. Whoever can
  do that on this computer needs no link.

## How to verify
`just test`; `IPC=links python -I scripts/ipc-test.py`; on Windows `just windows-test --part links`.

## Rust KB feedback
A limit on a thread's work is a channel with `recv_timeout`; the thread itself stays, so it fits a program that ends right
after.
