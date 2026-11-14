# 0356 - A picture over http says "fetching" until its bytes are in (T-313)

- **Date:** 2026-11-14
- **Commits:** (this) prefetch.rs's fetched mark, source.rs's waiting line, main.rs's centre
  line
- **Tier:** 2 (a visible change of the viewer's text)
- **Decisions:** none new; D-134 (https pictures), T-297 (one GET per open)
- **Done when:** (T-313) a URL picture whose bytes are not in yet shows "fetching N/M from
  HOST ...", then "decoding N/M ..." once the worker has them; a file's line stays;
  unit tests on the worker's mark and on the text fail without the change; h146 shows it on
  the 9 MB Wikimedia photo

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
On h145 (2026-11-14), the owner opened a 9 MB photo over https. The window said "decoding
1/1 ..." the whole time, though most of that time went to the download. The window had one
text for "no picture yet, no error yet", because it did not know which phase the background
worker was in.

The worker (prefetch.rs) reads a picture's bytes first (`Source::read_bytes`, which for a
URL is the http GET) and decodes them after. Now, when a URL's bytes are in, the worker:
- adds the picture's id to a small set in its cache ("fetched");
- wakes the window, which then redraws its line.

The id leaves the set when the decode's result is published. The window's line asks for the
set:
- a URL picture not in it: "fetching 1/1 from upload.wikimedia.org ...";
- in it, or any file: "decoding 1/1 ..." as before.

The host shows without any `user:password@` part of the URL, so a password never reaches the
screen.

A refit or the full-size decode reuses the bytes kept from the first fetch (T-297). It sets
no mark, since nothing is fetched.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`&dyn Fn()` (a callback):** `decode_entry` gets "a function to call once the bytes are
  in". The worker passes one that sets the mark and wakes the window. Tests pass `&|| {}`, a
  function that does nothing. `decode_entry` itself needs no access to the cache.
- **Why the test records state inside the wake:** the decode of the small test photo takes
  about a millisecond, so a test polling from outside would rarely catch the moment between
  "bytes in" and "decoded". The wake runs on the worker exactly at that moment, so it reads
  the cache there: the first wake must see "fetched, not decoded".

## Measured
- The new prefetch test fails without the mark: its first wake saw `(false, true)` (decoded,
  never marked), against `(true, false)` with it.
- `just test` and `just test-minimal` 1172 tests pass (13 ignored; 3 new), both clippy runs
  zero warnings, `just fmt-check` and `just deny` pass, on eframe 0.37.

- On the 0.6.103 package in bench_kit's headless sway, with a loopback server holding the
  body: the window read "fetching 1/1 from 127.0.0.1:PORT ..." (the list's position prints
  as N/M; T-313's row said "N of M").

## Key files walked
- `crates/blik-core/src/prefetch.rs`: `Cache::fetched`, `mark_fetched`, `decode_entry`'s
  `on_read`, `publish`, `Prefetcher::fetched`.
- `crates/blik-core/src/source.rs`: `Source::host`, `Source::waiting_line`.
- `crates/blik/src/main.rs`: the viewer's centre line for a picture not decoded yet.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the window redraws when the worker wakes it. **Would break if:** a wake
  landed while the window sleeps without a repaint. The wake is the same callback a finished
  decode uses (`request_repaint`), so the line changes as a decode's result would.
- **Assumed:** the read is most of a URL picture's wait. **Would break if:** the server
  sends the bytes quickly and the decode is slow. The line then says "decoding" for that
  part, which is right.
- **Not done:** a byte count or percentage while fetching. That needs `http_get` to report
  its progress, a larger change for a later row if wanted.

## How to verify
- `cargo test -p blik-core --features http --lib -- a_url_picture_is_marked
  the_waiting_line`.
- h146's step on the 9 MB Wikimedia photo.
