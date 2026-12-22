# 0420 - blik's event log of daily use (T-399)

- **Date:** 2026-11-26
- **Commits:** the `feat: the event log ...` commit
- **Tier:** 2
- **Decisions:** D-380 (the log, on in a development version), D-381 (the session reads its digest);
  DESIGN 43
- **Done when:** unit tests hold every line to the vocabulary, numbers and times, and the rotation at
  1 MB; an ipc-test check riffles 5 pictures and quits, then reads start, 5 shown and quit lines and
  0 `/` in the file; `[log] events = false` writes nothing

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner's daily use, mostly through the media library organizer's tiles, is blik's real test,
but blik kept no record of it. Without `--verbose` it prints only warnings, and with it a line
every frame. The owner, 2026-11-26: "Let's gather logs from my daily usage and keep reading them
a.s.a.p."

blik now appends one short line per event to `~/.local/state/blik/events.log`:
- `start`: the window is up;
- `shown`: a picture after a key;
- `video` and `video_end`: a video's first frame, and its drops at the close;
- `stall`: the window held for 100 ms or more;
- `minute`: memory, CPU and paints;
- `quit`;
- `panic`.

Every line holds numbers and blik's own words only, so a file name cannot get in. That lets the
session read the digest (T-400) without seeing which files the owner looked at.

The log is on by default while blik's version starts with 0. From 1.0 it is off unless the config
says `[log] events = true` (D-380).

## Concepts explained
- **A line that cannot carry a name:**
  - A field's key is a `&'static str`, text compiled into blik.
  - A value is a number, a compiled word, or a panic's place cut down to its file name
    (`main.rs:123`).
  - A file's extension is matched against blik's own list (`jpg` becomes `jpeg`, anything unknown
    `other`), so the word written is always blik's.
  - Each word must also be lowercase ASCII with no `/`. A line that breaks the rule is dropped,
    and stderr says so.
- **O_APPEND, one write a line:**
  - The kernel puts every write on a file opened for appending at the current end.
  - A line under 512 bytes, written in one call, never mixes with another process's line.
  - The media library organizer runs several bliks at once, and the `pid=` field tells them
    apart.
- **The rotation:**
  - At 1 MB the file moves to `events.log.1` and a new one starts.
  - Only the blik whose open file is still the one at that path moves it (same inode).
  - A blik that finds another file there (another blik moved it) opens the new one.
- **The panic hook:**
  - It writes the panic's place, then calls Rust's own hook, which still prints the message.
  - It uses `try_lock`, so a panic inside the log's own write cannot deadlock on the log's lock.

## Key files walked
- `crates/blik-core/src/events.rs` NEW:
  - `line` (the rules), `emit` / `write`, `rotate`;
  - the `minute` thread (`/proc/self/stat` and `statm`, read lossily);
  - `format_word`, `codec_word`, `height_class`.
- `crates/blik-core/src/config.rs` - `[log] events`, `LOG_EVENTS_DEFAULT` from the crate's version
  major; default-config.toml's commented `[log]`.
- `crates/blik/src/main.rs`:
  - `note_shown`: the `shown` line at a new picture's first upload. Its ms count from the start of
    the frame that took the key; `ahead=1` when the read-ahead had the picture then.
  - `note_pass` around `ui`: the paint count and `stall`.
  - `start` at the window's first frame, `quit` at the end of `on_exit`.
- `crates/blik/src/video.rs`:
  - `note_first_frame`: the `video` line. Its ms run from libmpv's `START_FILE`, heard on the event
    thread, to the file's first drawn frame. It also carries mpv's `video-format` as blik's codec
    word and the height class.
  - `close`: `video_end` with `frame-drop-count`.
  - A collage cell is `kind=cell`, a tile `tile`, the viewer `viewer`.
- `scripts/ipc-test.py` - the riffle check and the `events = false` check.
- `scripts/events-digest.py` NEW (T-400):
  - a summary per day (starts, `shown` ms medians and p95 by format, the first picture apart,
    videos by kind / codec / height, drops, stalls by screen, RSS and CPU, quits, panics by place);
  - `--at HH:MM` prints the lines within 2 minutes of that time;
  - two guards: the parser counts a line of any other shape as `refused` and never prints it,
    and each printed token must be a number, date, time or vocabulary word (else exit 2, nothing
    printed);
  - `--selftest` plants a path, a name and a URL in 11 line kinds. A probe that switched off
    either guard made the selftest FAIL (the other still caught the plants).
  - The media library organizer's crash logs are left out: in the organizer's state folder
    has no crash folder.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the start of the frame that took the key stands for the key's time. **Would break
  if:** winit delivers a key late. Then `shown` reads short by that delay; B-60's timer finding
  (D-250) is about repeats, not the first press. **DESIGN bet:** DESIGN 43.2.
- **Assumed:** a word list plus the character rule keeps every name out. **Would break if:** a
  later hook passes a `Val::Place` built from something other than a source location. Guarded
  twice: `line` refuses a `/`, and the digest's guard (T-400) refuses any word outside its list.
  **DESIGN bet:** D-381.
- **Assumed:** a `minute` line a minute and a line per picture stay far under 1 MB a day for the
  owner's use (a line is about 60 bytes, so 1 MB holds about 17,000 lines).
  **Would break if:** a stall storm writes a line a frame. The cap still holds the disk at 2 MB.

## The owner's run (H-174, 0.6.131)
The owner installed 0.6.131-1 and ran h174-events.sh (2026-11-26 21:44): one start, Right five times, q.
The real state folder's events.log held that start's lines: start 1, shown 6, quit 1, no `/` (also by the
owner's own `grep -c /`, 0). The digest: starts 1 (25 ms to the first picture), shown png 5 (key to screen
median 1 ms, read-ahead 1.00), the first picture 39 ms, stalls 0, quit 3 ms, panics none. The replay had
the same route 18 of 18 headless; the suites on the package passed on testpc (tilebuttons after its read
fix, ece7356).

## How to verify
- `cargo test -p blik-core --lib events::` (5 tests).
- `just ipc-test`: the `events:` checks and `[log] events = false: no line of its own`.
- `python -I scripts/events-digest.py --selftest` prints `selftest PASS`.
- On the installed package: `grep -c / ~/.local/state/blik/events.log` prints 0 (h174).
