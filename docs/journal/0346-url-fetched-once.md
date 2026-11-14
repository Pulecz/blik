# 0346 - An https picture is fetched once per open, not once per decode (T-297)

- **Date:** 2026-11-14
- **Commits:** (this) prefetch.rs `Ready::source`, the unit test, url-test's Z checks
- **Tier:** 2 (the read-ahead cache holds new bytes; a fix that ships)
- **Decisions:** D-134 (https pictures), D-135 (a media library organizer drives blik)
- **Done when:** a loopback server counts one GET for an open whose window grows (fit + refit), a
  check in `just url-test`; a file's read stays as it is; `just test` passes

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
blik decodes the picture on screen more than once:
- first as a copy that fits the window (fast to show);
- again when the window grows (a bigger fit copy);
- again at full size when you zoom in.

Each decode started by reading its source. For a file that is cheap: the second read comes
from the kernel's page cache. For an `https://` picture each read was a new download. h144's
headless replay showed it: one 9 MB Wikimedia photo was fetched twice per open, and the next
run within a minute got `HTTP 429` (too many requests). On blik 0.6.101, url-test's new check
counts 3 GETs for one fit-then-zoom open. a media library organizer's picture tiles (D-232) open URLs too, so every
tile paid this.

Now a URL picture's downloaded bytes stay with its entry in the read-ahead cache. A later
decode of the same entry reads them from memory. The bytes count against `[perf] cache_mb`
like the decoded pixels do, and they leave with the entry: when it falls out of the
read-ahead window, when the cache needs room, and on `forget` / `clear`. A file's entry keeps
no bytes, so nothing changes for folders. A new open of the same URL (a later `loadfile`, or
the picture coming back after it was evicted) downloads again. That keeps a picture that
changes on its server fresh.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`Arc<[u8]>`:** a shared, read-only byte buffer. Cloning it copies a pointer and counts one
  more owner; the bytes are freed when the last owner goes. The cache entry, its fit copy and
  the next decode all share one download this way.
- **A deferred `let read;`:** Rust lets a variable be declared first and given its value in one
  branch only, as long as it is read only where it was set. Here a file's bytes are owned in
  that variable; a kept URL's bytes are only borrowed, so no copy is made in either case.

## Key files walked
- `crates/blik-core/src/prefetch.rs` - `Ready::source`, `decode_entry` (takes the kept bytes),
  `kept_source`, the budget's `Ready::bytes`; the test
  `a_url_picture_is_fetched_once_for_its_refit_and_full_decode` (3 GETs with the bytes not kept,
  1 with them).
- `scripts/url-test.py` - the Z part: a 4000 x 2500 JPEG over https, fit first, `=` twice,
  the server's GET count.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** one open of a URL may show the bytes of its first download for every decode.
  **Would break if:** a controller expects a zoom to show a newer picture from the same URL
  without a new `loadfile`. Not checked against a media library organizer (UNVERIFIED); 0.6.102's handoff to a media library organizer
  names the change. **DESIGN bet:** D-135.
- **Assumed:** keeping the encoded bytes fits the cache budget. **Would break if:** a URL list
  of large pictures evicts decoded neighbours sooner; the bytes are a fraction of the decoded
  pixels (a 9 MB JPEG decodes to about 57 MB). **DESIGN bet:** D-030.
- **Not changed:** the grid's thumbnails of a URL list (`thumbs.rs`) and `Save a copy as` read
  the URL again; each is one read per action.

## How to verify
- `cargo test -p blik-core --lib a_url_picture_is_fetched_once`: passes.
- `just url-test`: "Z: one GET for the fit copy and the full frame (T-297)" PASS; against 0.6.101
  (`BLIK=... python -I scripts/url-test.py`) it FAILs with 3 GETs.
