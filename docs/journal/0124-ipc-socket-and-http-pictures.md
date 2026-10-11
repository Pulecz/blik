# 0124 - a media library organizer can drive blik: the mpv-style IPC socket (T-063) and http:// pictures (T-074)

- **Date:** 2026-10-11
- **Commits:** this commit (code, tests, the acceptance script, docs)
- **Tier:** 2
- **Decisions:** D-132 (the mpv subset), D-135 (plain http:// with it), D-134 (https later)
- **Done when:** T-063 (D-132): a Python script drives every command against blik in the
  kit's headless sway, checks every reply and sees the events in order; two windows never
  cross; the socket is gone after quit and a stale one is replaced; blik-core unit tests,
  `just test`. T-074 (D-135): the same script's http part (a loopback server that demands
  the header: a JPEG and a PNG shown, a 404, a non-picture and a 201 MB reply are errors and
  blik keeps running; an `https://` line refused; nothing written under the scratch HOME);
  unit tests for URL detection, header parsing and the cap; `just test`,
  `just test-minimal`.

> Plain English for an owner who does not read Rust fluently.

## What + why
You asked to use a media library organizer with blik today. a media library organizer drives mpv through mpv's socket: it starts mpv
with `--input-ipc-server=SOCK`, sends one JSON line per command, and reads replies and
events back. a media library organizer hands mpv its pictures as `http://127.0.0.1:<port>/blob/<hash>` URLs with
a login header, because the pictures live inside a media library organizer's pack files and have no path of their
own. So blik needed two things at once: the socket (T-063) and a way to fetch a picture over
plain http (T-074, D-135).

blik now speaks the part of mpv's protocol a media library organizer uses, with mpv's names, so a media library organizer changes only
the program it starts and its flags (the handoff in a media library organizer says which). `scripts/ipc-test.py`
(`just ipc-test`) starts blik in the bench kit's private headless sway and plays a media library organizer:
108 checks, all PASS (the second run; the first run's one FAIL was the test itself, which
connected to a dead socket file before the new blik had replaced it).

## Concepts explained
- **A Unix socket.** A file-like address on disk that two programs talk through. blik
  "binds" it (creates it and listens); a media library organizer "connects". Only the owner may connect: blik
  sets the process's file-creation mask (umask) to 077 for the moment of binding, so the
  file is created owner-only, without a chmod afterwards. It comes out `0700` rather than
  the `0600` DESIGN 15 first wrote: the mask is process-wide, and with 177 a folder another
  thread made in that same moment came out unusable (the unit tests hit it). The extra x
  bit means nothing on a socket.
- **A stale socket.** If blik is killed, its socket file stays. On the next start blik tries
  to connect to it: nobody answers, so the file is replaced. If something does answer,
  another program is using it and blik refuses to start. A plain file at that path is never
  touched.
- **Threads and the window.** One thread waits for connections; each connection gets a
  reader thread (lines in) and a writer thread (lines out). The readers hand lines to the
  window over a channel and wake it. The window runs the command and queues the reply. It
  runs them in eframe's `logic` step, which keeps running while the window sits hidden on
  another workspace (`ui`, the drawing step, does not). So a media library organizer never waits on a hidden
  blik.
- **Observing a property.** a media library organizer says "tell me when playlist-pos changes". At the end of
  every step blik compares each watched value with what it last sent and sends an event when
  it moved. The first event comes at once, as in mpv.
- **keybind.** a media library organizer binds keys (`1`-`5`, `c`, `j`, `Tab`, `a`, `n`) to
  `script-message a media library organizer ...`. While bound, a key is a media library organizer's instead of blik's own (so `1`
  rates a picture instead of moving it to target 1), and blik sends the words back as a
  `client-message` event.
- **loop-file.** mpv plays a GIF like a video, so its slideshow never ends a looping GIF;
  a media library organizer advances GIFs itself with its own timer. a media library organizer says `loop-file inf` on a GIF, and blik
  then holds its own slideshow on that picture. Otherwise both would advance it, and one
  picture would be skipped.
- **The http fetch.** `ureq` without its TLS part: plain http only, no C code built, nothing
  written to disk. It allows 5 redirects, 10 s to connect, 60 s in all. The picture is
  refused before any byte is read when its declared size is over 200 MB, and the reading
  stops at 200 MB when no size is declared. An `https://` address gets a clear message on
  the canvas: https needs TLS, T-064's step.

## Key files walked
- `crates/blik-core/src/ipc.rs` NEW - `parse_request` / `parse_command` (a line into an
  `IpcCommand`), `reply`, `event_*`, `mpv_key` (mpv's key names, `B` = shift+b),
  `ass_to_plain`, `playlist_lines`, `split_words`; 7 unit tests.
- `crates/blik-core/src/source.rs` - `Source::Url { url, headers }`, `is_url`,
  `parse_header_fields`, `http_get` (feature `http`); 6 tests, one against a loopback
  server that checks the header and the cap.
- `crates/blik-core/src/playlist.rs` - `append` (fresh ids, the shown picture stays).
- `crates/blik/src/ipc.rs` NEW - `bind` (owner-only, stale / live / plain-file rules),
  `Server` (threads, `send`, `broadcast`, `shutdown`), `IpcState`, and the `App` methods
  `ipc_logic`, `ipc_sync`, `ipc_key`, `ipc_run`; 2 tests.
- `crates/blik/src/main.rs` - the mpv flags (`MpvFlags`), the idle start and URL lists, the
  socket bound before the window, `App::logic`, `on_exit` sending `shutdown`, the
  slideshow's `pause` / `loop-file` / mpv-duration rules, the OSD text, the title as a
  forced or computed string.
- `scripts/ipc-test.py` NEW, `justfile` `ipc-test`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a media library organizer's image path needs only what its `internal/mpv` sends today (read
  2026-10-11). **Would break if:** a media library organizer starts using another mpv command or property on
  images; blik answers an unknown command with an error, so a media library organizer would log it, not hang.
  **DESIGN bet:** D-132.
- **Assumed:** a media library organizer routes only picture lists to blik. **Would break if:** a mixed list
  reaches blik: a video URL then shows as "cannot decode". **DESIGN bet:** D-135 (the
  handoff asks a media library organizer to route).
- **Assumed:** a controller reads its replies. **Would break if:** one stops reading: its
  writer thread gives up after 2 s per line, and the window never blocks on it.
- **Assumed:** blik is not killed while a media library organizer waits on `quit`. **Would break if:** blik
  hangs on exit: a media library organizer kills it after its own 2 s, the socket file stays, and the next start
  replaces it (tested).
- **Assumed:** the loopback http server sends a Content-Length (a media library organizer does; the cap's early
  refusal reads it). **Would break if:** a chunked 201 MB reply: the 200 MB read limit still
  stops it, after reading 200 MB into memory.

## How to verify
`just ipc-test` (headless; prints PASS / FAIL per check, 108 checks). `just test`, `just
test-minimal`, clippy on both feature sets, `just fmt-check`. The real check is yours: build
the package (H-52) and open a picture list from a media library organizer once a media library organizer has applied its handoff.

