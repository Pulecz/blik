# How blik's big files would be split (T-109)

For the owner's decision: split the big files, write blik fresh (D-293), or leave them. Measured at 357ac78, 2026-12-23, after
`../research_readable_rust/GUIDE.md`. Only a map: no code was moved.

## Where it stands
- 111,116 lines of Rust, 26,444 of them in test modules; 2,935 functions, 65 of them over 100 lines. Those 65 hold 24.5 % of the
  function lines; the guide, with its own counter, found 15.4 % in twenty known crates.
- Five files hold 31,700 of the 111,000 lines. Every other file is under 2,000 lines.
- The hard part to read is not the length of a file but five functions: `content` (1110 lines: paints the picture and everything
  over it), `main` (877: the command line), `frame_ui` (735: one frame of the window), `build` (579: the start) and `execute`
  (516: what each key does), all in main.rs. The same in `Video::new` (572), `defaults` (555, the keys), `tiles_content` (514)
  and `parse_in` (479, the settings).

## The map
Lines are today's, rounded, cut from the outline of each file; tests in brackets where they would move along.

| file now | parts | lines |
|---|---|---|
| `main.rs`, 12,609 | `app.rs` the window's state and its start | 1,400 |
| | `args.rs` the command line, one function an option group | 1,600 |
| | `frame.rs` one frame: input, bars, view, dialogs | 1,000 |
| | `picture_view.rs` `content` as twelve steps in the order they are painted | 1,300 |
| | `video_view.rs` the video in the viewer, its keys and lines | 850 |
| | `strip_view.rs` long pictures | 270 |
| | `commands.rs` `execute`, one call a command | 520 |
| | `edits.rs` rotate, crop, bulk edits, undo and redo | 650 |
| | `exports.rs` copies, video tools, open with | 800 |
| | `order.rs` sort, groups, sharpness and time passes | 620 |
| | `previews.rs` colour tables, focus peaking | 190 |
| | `books.rs`, `help.rs`, `cull_run.rs` | 430 |
| | `selftests.rs` the `--selftest-*` runs | 880 |
| | `main.rs` what is left, with its tests | 2,100 (505) |
| `video.rs`, 5,605 | `video/ffi.rs` libmpv's functions | 520 |
| | `video/mirror.rs` what libmpv last said | 500 |
| | `video/core.rs` a player: start, load, close; `new` in four steps | 1,900 |
| | `video/frame.rs` drawing its frame | 600 |
| | `video/stills.rs` frames for the grid and sheets | 850 |
| | what is left, tests with their parts | 415 (820) |
| `config.rs`, 5,649 | `config/theme.rs`, `config/settings.rs`, `config/read.rs` (`parse_in`, one function a table), `config/strict.rs`, `config/write.rs` | 3,600 (2,015) |
| `input.rs`, 3,988 | `input/command.rs`: name, group, phrase and order of a command stand in six long lists (1,239 lines), one table instead | 1,450 |
| | `input/key.rs`, `input/keymap.rs` the default keys, one function an area | 1,200 (1,331) |
| `video_tiles.rs`, 3,880 | `tiles_content` in six steps, `video_tiles/socket.rs`, `video_tiles/screens.rs` | 3,400 (443) |

## What each way costs
| | split | write fresh | leave |
|---|---|---|---|
| lines written | an estimate: 1,500 new ones, 30,000 moved | about 111,000; the first writing took from 2026-08-26 to today | none |
| can break | what a move breaks, the compiler names; the order of steps inside the five long functions is the risk | every fix since 2026-08: EXIF, HEIF tiles, libmpv's start and close, the tiles' focus, all of POSTMORTEM.md | nothing |
| guard | 998 unit tests and about 1,600 checks on the package, unchanged | the same checks, once the whole of it runs | - |
| ships meanwhile | after every file | nothing until all of it matches (D-293) | yes |
| what a reader gets | functions under about 100 lines, one topic a file | the same, and types chosen anew (states as enums, ids as types) | nothing new |
| against it | `git blame` stops at the move; the types stay as they grew | no feature until it is done; the new code is written by the same models and has no users yet | an outside reader has to get through `content` and `main` first, and both still grow (`content` was 773 lines on 2026-11-05) |

**The session's pick: split.** It gives a reader most of what a fresh writing would, blik keeps shipping, and it can stop after any
file. Fresh is the better choice only if the types themselves are what is wrong, and the guide's measurements do not say that.

The order for a split, each its own commit and release: input.rs (the table), config.rs, video.rs, video_tiles.rs, main.rs last,
from the leaves (`selftests`, `books`, `previews`) to `content` and `frame_ui`.
