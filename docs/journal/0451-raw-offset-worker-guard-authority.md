# 0451 - A RAW's offset past its end, the workers' guard, a URL's authority (T-467, T-468, T-469)

- **Date:** 2026-12-19
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new. It answers auditer's review of 404f1cd (its T-133) for T-107, blik's security
  audit, and it touches T-374 and T-375 (the header fields' guard, the waiting line's login).
- **Done when:** the 88-byte RAF is no preview and no panic; a panic in a worker's per-item decode is that
  file's error and the worker decodes the next file; a redirect to `http://evil.example?x@trusted:9997/` is
  another origin; T-375's passwords stay off the screen; `just test`, `just test-minimal`, clippy and fmt
  clean.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
auditer reviewed the fix of 2026-12-18 (404f1cd, T-436: a RAW's preview scan bounded in work) and found that
the fix itself brought in a crash. Every JPEG walk inside a RAW now pays from a shared budget, and the payment
is the distance walked, clamped between the start offset and the walk's stop. A RAW file names its preview's
offset itself (a Fuji RAF at byte 84). When that offset points past the end of the file, the stop (the file's
end) falls below the start, and Rust's `clamp` panics when its lower bound is above its upper one. A file of 88
bytes was enough, under any name, as a local file or a URL's body. 0.6.135, 0.6.136 and 0.6.137 ship it.

The panic landed in the picture-loading thread or a thumbnail thread, and neither caught it: the loading
thread died and no picture decoded again until blik restarted; each thumbnail thread died with its cell left
"in flight", so the grid stopped after a few such files. blik already had a guard for this, `decode::guarded`,
written for the third-party decoders. It did not cover the code that runs before them: the RAW walk, the
scaled JPEG paths and colour management. Both per-item calls now run inside it whole, and so does the RAW walk
in `decode::profile_of`, which the review had left unexamined. The next panic, wherever it comes from, is that
one file's error.

The third finding is in the redirect guard of T-374: blik sends `--http-header-fields` (a login, an API key)
only to the first URL's scheme, host and port. It found the host by cutting at the first `/`. The URL standard
(RFC 3986) and the HTTP client end the host part at the first `/`, `?` or `#`. So for
`http://evil.example?x@trusted:9997/`, blik read the host as `trusted:9997` (the part after the `@`), but the
request went to `evil.example`, and the header fields went with it. It needs the trusted server to issue that
redirect (an open redirector there), hence MEDIUM. Now one function, `authority_of`, ends the host part where
the client does, for the origin check, for resolving a relative redirect and for the waiting line.

## The waiting line, T-375 against T-469
T-375 (2026-11-25) cut at `/` only on purpose. A URL typed as `https://me:p?ss@example.org/a.jpg`, a password
holding `?`, must not paint "me" or "p" on the screen. The standard reads that URL as host `me` with the
port `p`, which the client refuses. Neither reading is safe to show: the part after the `@` is not where the
request goes, and the part before it holds a login. When an `@` sits past the host's end and before the path,
`Source::host` now names no host, and the waiting line says `fetching 1 of 3 ...` without one. T-375's test
asserts that now, so its passwords still stay off the screen.

## Concepts explained
- **`Ord::clamp(min, max)`** panics when `min > max`. It reads like an arithmetic helper but works as an
  assertion. The fix returns before the arithmetic when the offset is at or past the end.
- **`std::panic::catch_unwind`**: a panic unwinds the thread's stack up to the nearest catch. Without one, the
  thread ends. `guarded` catches and turns the panic into `DecodeError::Format("the decoder crashed on it
  (...)")`. The default hook still prints the message to stderr.
- **A planted panic** (`decode::PLANTED_PANIC`, test builds only, `#[cfg(test)]`): the real panic is fixed, so a
  test needs another one. Bytes that start with a marker panic at the start of both per-item calls. The
  thumbnail test gives a one-worker pool that file, then a real picture. Without the guard the second never
  decodes.

## Key files walked
- `crates/blik-core/src/raw.rs` - `jpeg_walk`: the early None; test `an_offset_past_the_end_is_no_preview`.
- `crates/blik-core/src/decode.rs` - `profile_of`'s RAW branch inside `guarded`; `PLANTED_PANIC`, `planted`.
- `crates/blik-core/src/prefetch.rs` - `decode_entry` runs `decode_read` inside `guarded`; test
  `a_decoder_panic_is_the_file_s_error`.
- `crates/blik-core/src/thumbs.rs` - `decode_thumb` runs `decode_bytes_thumb` inside `guarded`; test
  `a_decoder_panic_is_the_file_s_error_and_the_worker_goes_on`.
- `crates/blik-core/src/source.rs` - `authority_of`; `origin`, `resolve`, `Source::host`, `waiting_line`;
  test `a_redirect_past_a_query_at_sign_is_another_origin`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** ureq's request goes to the authority ended at the first `/`, `?` or `#` (it parses through
  `http::Uri`, which follows RFC 3986). **Would break if:** a client read `?` inside the authority as part of a
  login. The origin check would then refuse headers to a redirect that is the same server, which fails closed.
- **Assumed:** every per-item path of the two workers goes through `decode_entry` and `decode_thumb`.
  **Would break if:** a new per-item path were added beside them. A video's frame comes from the front-end's
  `VideoFrameFn`, outside this guard, as before.
- **Assumed:** a panic leaves no shared state broken: `guarded` wraps the call in `AssertUnwindSafe`, and the
  per-item work writes only its own result. **Would break if:** a per-item call took a lock the worker loop
  holds, which none does.

## How to verify
- `just test`: 804 passed (800 before, 4 new); `just test-minimal` 639; `just clippy`, `just fmt-check` clean.
- Each new test failed on 0.6.137's code first: the RAW test panicked at `raw.rs:113` (the `clamp`); the source
  tests failed on all three redirect forms and on the T-375 URLs naming a host.
- The fuzz corpus is local and gitignored, and `just fuzz-test` runs only the harness's library tests. The
  regression is the unit test. `fuzz/fuzz_targets/raw.rs` calls `find_preview` directly, so a `just fuzz` run
  reaches the same path.

## The release and the owner test (0.6.138, H-182)
- 0.6.138 (7026f39, the fuzz lock a55e292): check() 804 passed in makepkg, and namcap showed the same warnings
  as 0.6.137. On testpc the chrome, dialog, ipc, compare and collage suites passed 576 of 576 on the package
  (113 s); url-test passed 39 of 39 here.
- h182's route replayed headless: 3 of 3 on 0.6.138. On 0.6.137 it got 1 of 3: "thread 'blik-prefetch'
  panicked at crates/blik-core/src/raw.rs:113:22: min > max. min = 4294967295, max = 88", and c.jpg never
  showed.
- The owner's run (h182.log run 1, 2026-12-19 10:36, blik 0.6.138-1): every CHECK ok. b.raf said it cannot be
  opened, c.jpg showed after it, no thread crashed, rc 0, and the owner read the line. The installed
  /usr/bin/blik is the package's binary (sha256 00636370...). Tagged v0.6.138 on the owner's "Yes tag".
- auditer's reply is in its root: all three `real`, fixed in b48d081, with a fix review asked on the owner's
  go.

## Rust KB feedback
The lesson "A scan that restarts a parser at every signature shares one work budget" (rust_lesson_learned,
strings-and-input.md) gains its catch: the charge clamps between the start and the stop, and an offset taken
from the file can put the start past the stop. Committed there.
