# 0345 - The unsafe inventory: 214 sites, each with its SAFETY note, one fixed (T-294)

- **Date:** 2026-11-14
- **Commits:** (this) docs/unsafe-inventory.md, scripts/unsafe-inventory.py, `just unsafe-check`,
  the workspace lint, the notes added, the render offset fix
- **Tier:** 2 (a new check over the code; one fix that ships)
- **Decisions:** D-171 (a security audit before 1.0; T-107 split into T-293 .. T-295)
- **Done when:** docs/unsafe-inventory.md lists every site (where, the call, what it relies on, its
  SAFETY note), every missing SAFETY note added, each real defect its own row

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Rust checks memory safety itself, except inside `unsafe`. There the programmer promises
what the compiler cannot see: that a pointer from a C library is valid, that a buffer is big
enough, that a callback runs on the right thread. A wrong promise there can make blik read or
write memory it does not own. With a hostile file, that is how a viewer gets exploited. The
audit (D-171) needs every such promise written down and read.

blik has 214 `unsafe` sites, plus 39 function-pointer types, which are types and not code. All
214 are calls into C libraries or the kernel. 145 of them are libmpv, opened at the first video,
so each of its calls goes through a looked-up pointer. Notes were missing in three places:
- the 22 libmpv wrapper functions had no `# Safety` doc;
- the scan then found 11 more sites without a note: second blocks that shared the note above
  them, the error paths, a callback;
- clippy found 4 more (below).

Each one now names what it relies on. The doc's review section reads the sites where a file's
own sizes reach a buffer: the HEIF tile copy, the archive read, the cropped JPEG rows, the
WebP structs, and the grid's software video frames.

One promise did not hold. The software renderer aligns its buffer to 64 bytes with
`align_offset(64)`, and its note needs that offset to be under 64. Rust's documentation lets
`align_offset` return `usize::MAX` ("Only your algorithm's performance can depend on getting a
usable offset here, not its correctness"). It never does so for a byte pointer at run time,
so this was never seen. The offset is now computed from the address, which is under 64 by
arithmetic. No other site needed a change.

Two checks keep it so:
- clippy's `undocumented_unsafe_blocks` lint warns on a block without a `// SAFETY:` note
  directly above it. Clippy found 4 HEIF notes the text scan had accepted: they sat above the
  `check(` call, not above `unsafe`. They were moved.
- `just unsafe-check` compares the doc's table with the code.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`unsafe` block, `unsafe fn`, `unsafe impl`:** a block is code whose memory safety the
  programmer vouches for. An `unsafe fn` is one whose callers must keep a contract, written in
  its `# Safety` doc. An `unsafe impl Send` / `Sync` claims a type may move or be shared
  between threads, which the compiler cannot check for a raw pointer.
- **Why the table has no line numbers:** the script prints file:line for reading the code, but
  the doc lists file, function and note. An edit above a site moves its line and would make the
  doc stale every time; a new site or a changed note is what a reviewer must read, so only that
  makes `--check` fail.

## Key files walked
- `docs/unsafe-inventory.md` - where the `unsafe` is and why, the review, the generated table.
- `scripts/unsafe-inventory.py` - the scan (strings and comments blanked, function-pointer types
  apart, the note found above the statement) and `--write` / `--check`.
- `Cargo.toml` - `undocumented_unsafe_blocks = "warn"` in the workspace lints.
- `crates/blik/src/video.rs` - `ThumbCore::render`'s offset; the wrappers' `# Safety` docs.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the scan finds every `unsafe` keyword in code. **Would break if:** a macro
  generated `unsafe` (none in blik's own code; a dependency's macros are the dependency's).
  clippy's lint sees expanded code, so a missing note still warns. **DESIGN bet:** D-171.
- **Assumed:** a SAFETY note that was read is right. **Would break if:** a C library's contract
  differs from its header, as turbojpeg's crop doc did (S9, journal 0031). The fuzz targets
  (T-295) run the wrappers on hostile bytes for that. **DESIGN bet:** D-171.
- **Assumed:** the C libraries' own decoders are out of this inventory's reach. **Would break
  if:** a reader takes this doc as covering them; it says it does not. **DESIGN bet:** D-171.

## How to verify
- `just unsafe-check`: "214 sites, the doc is current".
- `cargo clippy --workspace --all-targets --features blik/heif,blik/libwebp,blik/wasm` and with
  `--no-default-features`: zero warnings.

## Rust KB feedback
- The lesson on `align_offset` (it may return `usize::MAX`, so a SAFETY note never relies on it)
  is committed to the KB with this entry's story.
