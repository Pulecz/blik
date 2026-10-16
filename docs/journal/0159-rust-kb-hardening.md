# 0159 - The Rust KB's hardening pack: lints, a debuginfo cap, package-style tests

- **Date:** 2026-10-16
- **Commits:** this commit
- **Tier:** 2 (45 Rust files touched by one attribute each; no behaviour change)
- **Decisions:** the owner's rulings of 2026-10-16 (release-mode tests at the release step
  only); T-112 opened
- **Done when (the handoff):** the KB section in CLAUDE.md; the lint block with every hit
  fixed or marked; release-profile tests; the debuginfo cap and one `cargo clean`

> Plain English for an owner who does not read Rust fluently.

## What + why
The Rust experience KB told every Rust project of yours to write lessons into it unasked, and
sent a hardening pack: a lint block, tests run the way makepkg runs them, a debuginfo cap.
- **Lints:** clippy now warns on byte-slicing text (a panic on a multi-byte character),
  refuses a mutex held across `.await`, and rustc warns when `let _ =` throws away a value with
  a destructor, often an error.
  - **string_slice:** three hits. Each was already guarded (an ASCII check before the slice,
    or a one-byte `+`), so none was a live bug. They read the text with `.get()` and
    `strip_suffix` now.
  - **let_underscore_drop:** 158 places in 40 files drop something with `let _ =`, mostly a
    `Result`. Deciding each one is real work: handle it, log it, or keep the drop with a
    reason. So every such file carries an allow that names T-112, and new files are checked.
  - **let_underscore_must_use:** the KB's noise note allows leaving it out; it fired 162 times
    on the same places.
- **Debuginfo cap:** dependencies build without debug info, your own code with line tables
  only. `target/` had grown to 76 GiB; one `cargo clean` freed it, and `just bench-build`
  rebuilt bench_kit's binary at once.
- **`just test-package`:** the tests in release mode, then on a pseudo-terminal, the way
  makepkg's `check()` runs them. Your ruling: before each `just dist`, not every commit.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a file-level allow is honest bookkeeping, not a hidden debt. **Would break
  if:** T-112 never runs; it sits next to the security audit (T-107) before 1.0.
- **Assumed:** line-tables-only debug info is enough here. **Would break if:** a session
  needs a debugger's local variables; then that one build turns it back on.

## How to verify
- `cargo clippy --workspace --all-targets` with the package's features and with none: no
  warnings. `just test`, `just test-minimal`. `du -sh target`.

## Rust KB feedback
- let_underscore_must_use and let_underscore_drop overlap almost one to one on a codebase that
  drops Results with `let _ =` (162 against 158 sites); lints.md's noise note could say so.
