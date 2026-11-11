# 0298 - every dropped value with a destructor reviewed: printed, handled, or kept with a reason

- **Date:** 2026-11-11
- **Commits:** (this and the two before) `besteffort` and `testutil` in blik-core, the tests'
  `common` modules, the 170 sites
- **Tier:** 2
- **Decisions:** none new (the fail-loudly rule, CLAUDE.md; the KB's lint block, T-112)
- **Done when:** no file-level `let_underscore_drop` allow left, clippy x2 clean (T-112).

> Plain English for an owner who does not read Rust fluently.

## What + why
`let _ = something();` in Rust runs the call and throws its result away. When the result is an
error, the error is gone without a word. The Rust KB's lint block turned on a warning for every such
line whose value has a destructor (mostly a dropped `Result`); in October each of 41 files got a
blanket "allow, T-112 reviews it" to keep the build clean. This is that review: the 41 allows are
gone, and clippy found 170 lines.

113 were in tests, 104 of them removing a test's scratch folder. They now call a `remove_tree`
helper: a folder that is not there is fine, any other failure is printed (never a test failure,
since a test's worker thread may still be writing into its folder). 57 were in blik itself:
- **Printed now (28):** a temp file left after a failed write, a cache entry, the socket at exit
  go through `besteffort::remove_file`, which prints any failure but "already gone"; a worker
  thread that panicked is named at shutdown (`besteffort::join`); the config template's marker
  and `config.toml.new` print when they cannot be written; the control socket prints when a
  client's reader or writer thread cannot start, or its write timeout cannot be set.
- **Shown to the owner (1):** after a redo of an edit, a failed save of the undo record was
  silent, so undo would quietly not survive a restart; the status line now says "u to undo until
  quit: ..." as the first edit's line already did.
- **Dropped by one rule (19):** a message to a receiver that is gone (a closed window, a dropped
  job, a client that hung up) goes through `besteffort::send`, whose comment states the rule once.
- **Kept, each with its reason on the line (8):** setting a file's time (best-effort by design, two
  sites), a value set once (two `OnceLock`s), reaping an opened program, a folder the next rename
  reports, a TIFF without an orientation tag, the last flush to a gone client; the reason sits in
  `#[expect(let_underscore_drop, reason = "...")]`, which fails the build if the drop ever goes away.
- **Gone (1):** `let _ = resp;` before the video area drew, a leftover that dropped egui's response
  early; the line is removed (and the minimal build's `let _ = headers;` became `drop(headers)`).

## Concepts explained
- **`#[expect]` against `#[allow]`.** An allow silences a warning whether or not it fires; an
  expect is an allow that itself warns when the warning it names no longer fires, so a stale
  reason cannot stay behind.
- **A destructor.** A value that cleans up when dropped (an error holding a message, a thread
  handle, a file). `let _ = x;` on a plain number or a reference drops nothing, which is why 30-odd
  `let _ = name;` lines (an argument unused in one build) stay as they are.

## Key files walked
- `crates/blik-core/src/besteffort.rs` NEW - `remove_file`, `join`, `send`, two tests.
- `crates/blik-core/src/testutil.rs` NEW, `crates/blik/tests/common/mod.rs` NEW,
  `crates/blik-core/tests/common/mod.rs` NEW - `remove_tree`.
- `crates/blik-core/src/config.rs` - `write_marker`; `write_update_at` prints a `.new` it cannot
  write.
- `crates/blik/src/ipc.rs` - the threads that cannot start; `crates/blik/src/main.rs` - the redo's
  undo record, the job threads' sends.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a message nobody receives is never needed. **Would break if:** a job's result
  carries something the disk does not already hold (an undo record kept only in memory) while the
  window is closing; today the window is then gone too.
- **Assumed:** a printed cleanup failure is enough. **Would break if:** a leftover temp file
  matters (a full disk); the print names it, nothing retries.
- **Risk:** the `--no-default-features --features ipc` build warns that `Pending` is never built
  (crates/blik/src/ipc.rs, there before this change); `just test-features` builds it, clippy x2 does
  not.

## How to verify
```
grep -rn 'let_underscore_drop' crates --include='*.rs'      # only per-site #[expect]s
cargo clippy --workspace --all-targets --features blik/heif,blik/libwebp,blik/wasm
cargo clippy --workspace --all-targets --no-default-features
just test && just test-minimal
```
Results (2026-11-11): 10 `#[expect]`s (8 in blik, 2 in the dead-mount probes) and no allow;
both clippy runs without a warning; `just
test` and `just test-minimal` pass, no test printed a failed cleanup.

## Rust KB feedback
lints.md, the `let_underscore_drop` paragraph ("image_viewer_organizator: an allow per file
naming the task that works them off"): the sweep is done (journal 0298). 170 sites under `--all-
targets` (113 test, 104 of them `remove_dir_all` of a scratch folder; 57 production): 28 now
print through three helpers (`remove_file` past NotFound, `join` naming the panicked worker, a
config marker writer), 1 surfaced to the user (a redo's undo record save), 19 sends to a gone
receiver through one documented `send` helper, 8 `#[expect]` with a reason, 1 removed. A test
cleanup that prints instead of panicking kept the suite free of new flakes (worker threads still
writing into the folder). About 25 minutes of session time.
