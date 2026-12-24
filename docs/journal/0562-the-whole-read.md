# 0562 - auditer's whole read: fourteen kinds of fault

- **Date:** 2026-12-24
- **Commits:** the commits of T-563 to T-576, this entry grows with each
- **Tier:** 2
- **Tasks:** T-563 to T-576
- **Decisions:** D-462 on (DESIGN 52)
- **Done when:** every finding has a test that fails before its fix, or a written reason

## What + why
auditer read the whole public copy at 92798805: 207 findings, 6 of them high, of 14 kinds. The release waits until each is
answered. One commit ends one kind, because the same slip stood in many places.

**Names that begin with a dash** (T-563, D-462). A shell turns `blik *` into the names of the folder, and blik read those
that begin with `-` as its own options: a stranger's folder could choose the config or the mpv folder. auditer's
advice was to stop reading options at the first name. That would end `blik folder --grid`, and it does not help when the
odd name comes first. What a `*` gives always stands in the folder, so blik asks exactly that: such a word that is also a
name here is refused, and the message says how to mean the one or the other. All commands read their words through one
place now, `crates/blik/src/words.rs`; before, there were six. Names that are not UTF-8 pass as they are (they ended the
program before).
`blik undo` is the one command that changes files with no option at all, so it does not start where something is named
`undo`. The programs of "Open with" get absolute paths, which never begin with a dash.

**Lists and addresses** (T-564, T-565, D-463). libmpv follows an `.edl` anywhere, so blik looked into each before, and
auditer still found 22 ways past the look. They have one root: blik read the list, but libmpv read it again, by rules that
differ in a dozen small places (`%0x10%` is a count for mpv, a repeated `file=` is taken from the front, a byte that is no
text made a named list look like a video). More rules would only move the gap. Now libmpv never sees the list: blik writes
its own from what it understood. The three ways in without any look, the collage, clip screens and an added sound track,
cannot come back, since the function that builds the `loadfile` command is the one that asks.
The same function ends the second kind: `x:/y.mp4` is a file in a folder named `x:` for blik and a protocol for mpv and
ffmpeg, but `/home/me/x:/y.mp4` is a file for all three.
mpv 0.42 has its own http reader and no longer uses ffmpeg's; the first try to switch the network off for such a file had
no effect until that one was off as well.

**Memory and time** (T-566, D-464). A thumbnail of a big JPEG is cheap, since libjpeg-turbo reads it row by row and
shrinks on
the way; blik checked the size of the small result. A progressive JPEG comes in passes over the whole picture, so the
decoder keeps all of it until the last one, whatever size is asked for. The same is true of a plain JPEG whose colours
stand in
separate scans, which no flag tells: blik reads the first scan's header for that. libjpeg-turbo has a limit for this
memory, but
the turbojpeg crate does not pass it on, so `turbo.rs` calls the library itself; the crate stays for writing and turning.
libjxl has no such limit, but it lets the caller bring malloc: blik brings one that counts.
Two things came out better on the way: a thumbnail of an animation decodes one frame now, not all, and the jpegxl-rs
crate and
the 98 lines it added to Cargo.lock are gone.
What six workers may hold together is a number under a lock (`share.rs`). A worker that holds something never waits for
more,
or two could wait for each other; the read-ahead thread never waits, so a folder of monsters does not hold up the picture.

**A helper for SVG** (T-567, D-465). blik counted what an SVG costs before drawing it, and auditer got past the count five
times. Two of the ways end the program whatever the count says: Rust ends a program whose allocation fails, and a stack that
runs out is a signal, not an error. A limit that holds for everything can only come from the system, and it holds for a
whole
process; so the drawing has one of its own.
blik starts itself for it. `/proc/self/exe` leads to the running program even after an upgrade replaced the file. The memory
limit is on address space, so everything that reserves some without using it had to go: other threads (one rayon thread) and
their malloc arenas (one).

**The old thumbnail** (T-568, D-466). auditer named the EXIF thumbnail; the same photo can hold its old self in seven more
places, so the filter knows the forms and not one tag. A vendor's preview runs over several segments without a mark on the
later ones: with one start found, none of the vendor segments stays.

**One door for files** (T-569, D-467). Opening a FIFO waits until somebody writes into it; `O_NONBLOCK` makes the open
return at once, and the look at the open file (not at the name) says whether it is a regular one. The same flag has a side
effect on regular files: when a Samba server holds a lease, the open fails instead of waiting for the lease to be given up,
so that one case is opened again the plain way. The rule is a test over the sources, and on its first run it found a reader
that my own search had missed (`open_image`, behind every PNG edit).

**Rights** (T-570, D-468). An edit writes a new file and puts it in the place of the old one, so the old one's rights
were lost
with it. A copy had the opposite fault: `set_permissions` with everything the source has passes setuid on, and the copy then
belongs to the user. `strip` had a list of what goes; what nobody thought of stayed. Now the list says what may stay.
A picture deleted while a worker made its thumbnail left the thumbnail behind: the clearing ran before the store. The store
looks at the picture once more afterwards, so whoever comes second cleans up.

**Logins** (T-571, D-469). mpv's `--http-header-fields` belong to no server: whatever is opened gets them. A picture's
way was
right since T-374 (a redirect to elsewhere loses them), the videos' way was libmpv's. The type `ServerFields` holds both the
fields and whose they are, and its copies share that answer, so no caller can forget to ask.
The log was the harder half. libmpv writes each command and property with its value; only what is set before the core starts
goes unwritten. For fields that come later over the socket the log is closed for that one call.

**Printing, numbers, names** (T-572 to T-574, D-470). There are 626 lines that print. To change each would leave the 627th
open, so the name `println!` itself now means blik's own: a macro defined in the crate goes before the standard one. The price
is that a text of several lines has to say so (`print_text!`); the help texts, a theme and the report of `stats` do.
Odd numbers came from three sides (a list's offsets, the socket, the command line) and ended in one call that panics, so the
call is what got a gate. `...jpg` is a name nobody thinks of: its stem is `..`, and a folder pattern with `{name}` then leads
one folder up.

**Twenty single ones** (T-575, D-471). Two were more than their finding. The half-written video: ffmpeg wrote under the final
name, so what a failure removed could be another's file, and a killed run left something that looks whole. With a folder of
its own the question goes away, but another comes: blik used to close while ffmpeg went on alone, and now nobody would give
its file a name. So the quit waits, says so, and a second one ends ffmpeg. And the module beside the binary: whoever can
write into that folder can replace blik itself, so a check adds nothing there, except in a folder with the sticky bit, `/tmp`,
where everybody may add a file and nobody may replace one. That is the one case the check is for.

**The scripts** (T-576, D-472). The stack guard on Windows had one trap: MinGW's compiler takes it from a DLL of its own,
`libssp-0.dll`, unless everything is linked `-static`, as it is here. meson reads the flags from its cross file and not from
`CFLAGS`, so they stand in both, and a check at the end looks for the guard in each library instead of trusting the flags.
`names_check` had a fault auditer did not name: `git grep` prints the pattern when it cannot read it, and the pattern is a name.

**What the runs found** that no unit test had. The print of a narrow tile bar held two lines, and the new `println!` made them
one: seen by the video suite, in a part that had not run since step 9. Lesson: a change of something that everything uses (here
the print) needs every suite at once, not the parts that belong to its files. `just test-slow` found a test that measured the
clock: on a full machine the clock runs on while the test waits. `testutil::worked` gives the processor time of the thread. It
also found that it had leaned on a file an earlier build had left. `just clippy-features` found a feature mark that had moved to
the wrong test.

## Concepts explained
- **A glob** (`*`) is filled in by the shell. The program sees only the names, not that they came from a `*`.
- **`OsString`** is a text as the system has it, in any bytes; `String` must be UTF-8.

- **The sticky bit** on a folder: everybody may put files there, and only its owner may remove or replace one.
- **`renameat2`** is the kernel's rename with a wish: `RENAME_NOREPLACE` fails when the name is taken, in the same step.

- **A stack guard** is a value the compiler puts behind a function's buffers and looks at before it returns; if it changed, the
  program ends instead of running what was written there.

## What was measured (2026-12-24, testpc unless said)
- **The Arch package**, all suites: video 617, look 256, ipc 348, plugin 151 and 23, chrome 119, dialog 40, compare 80,
  collage 60 and 1: 1,695 of 1,695. The side suites took 132 s, 129 with a cheaper check; their budget is 140 s now, 128 was
  November's.
- **0.7.0 before and after the fixes**, medians of 5, in turn: AVIF, BMP, GIF, HEIC, JPEG, JPEG XL, PNG, TIFF and WebP
  within 2 %, a thumbnail's decode 77.8 and 78.1 ms. SVG alone costs more: 207 and 247 ms for one of 16 megapixels, and 79
  and 92 ms for 1,000 icons on this PC; the pixels go through a pipe from the helper.
- **The start**, medians of 15: 52.1 and 52.2 ms to the window; the media library organizer's start replayed, the same.
- **Windows**: the zip from a trial tag in 95 s, `just windows-test` 123 of 123 steps, no white window in 66 looks.
- `just test-slow`, `test-features`, `clippy-features`, `deny`, `fuzz-test`: ok.

## Assumptions + risks  (the postmortem ledger)
- **Assumed:** mpv 0.42 reads the list that blik writes the way blik does: counted names and plain numbers. **Would break
  if:** a later mpv changes its grammar. The video suite's part `edl` would see it.
- **Assumed:** 256 MB beside the drawing are enough for the SVG helper's own work. **Would break if:** usvg keeps more; the
  drawing is then tried once more with the whole ceiling.
- **Assumed:** whoever can write into blik's folder of the session is the user. **Would break if:** `$XDG_RUNTIME_DIR` is
  shared; blik looks at its owner and its rights at each start.
- **Not tried:** the rules for Windows that only a hostile server on the network could show (`os::elsewhere`, the folder
  watch).

## How to verify
`cargo test -p blik --test cli_flags`, `cargo test -p blik-core -- edl:: playable:: turns::`, `PARTS=edl` of video-test,
`cargo test -p blik-core -- share:: jpeg_thumb:: jxl::`,
`cargo test -p blik --test cli_svg`, `cargo test -p blik-core -- previews old_picture`,
`cargo test -p blik-core -- os:: scan:: watch:: link` and `--test one_door`,
`cargo test -p blik-core -- rights private strip:: pack:: went_meanwhile every_way`,
`cargo test -p blik-core -- source:: hidden_argument a_log_is`, `PARTS=tilehttp` of video-test,
`cargo test -p blik-core -- say:: units:: pass:: save:: outside odd_numbers`, `cargo test -p blik --test cli_check`,
`cargo test -p blik-core -- ends_early stuck_lane drive_s_trash rename_if_free beside read_the_same no_utf8 init_writes`,
`cargo test -p blik --test cli_pack`, `dialog-test`, `PARTS=tools` of video-test,
`python -I scripts/names_check.py --selftest`, `python -I scripts/public_copy.py --selftest`, `bash scripts/windows-libs.sh`.
