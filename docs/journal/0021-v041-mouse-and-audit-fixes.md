# 0021 - v0.4.1: mouse support + the review-driven hardening sweep

- Date: 2026-08-28
- Commits / spikes: eb6ab19 (mouse + key repeat + first-frame grid fix), 72bfff2 (cull undo
  safety, cull.rs into blik-core), 36d1a3c (config typo warnings, file-order keymap, CLI
  usage errors), 21c2695 (overlay correctness, red failed-thumb cell, dev profile), (this:
  doc-rot sweep + release)
- DESIGN refs: 1 (principle 5, mouse), 5 (Grid, Cull, Navigation, File ops, Info overlay), 8
  (R-8), O-3

## What + why
The owner asked for two things after v0.4: mouse clicks in the grid, and a fresh pair of
eyes (this session ran on a different model than the one that wrote v0.1-v0.4) over the
whole codebase and its docs. The mouse work is small: click selects a grid cell,
double-click opens it, right-click toggles its mark; in the viewer a left / right click
steps next / prev (`[mouse] click_navigates`, on by default, the owner's choice),
middle-click fits, drag-pan and wheel-zoom stay as they were. Held movement keys now
auto-repeat (they were filtered out entirely, so holding Right did not riffle - odd for a
tool whose principle 2 is "riffle, do not click"); cull keys never repeat, so a held `1`
cannot empty a folder.

The review found real bugs, the worst in the one place a viewer must never be wrong: cull
undo. Undo of a move did a bare `rename` onto the original path, which silently overwrote
any file that had appeared there meanwhile; undo re-inserted list entries even when the
restore had failed (phantom entries pointing at files still in the bin); a cull where every
file op failed still overwrote the undo record (a `3` against an unwritable bin destroyed
the undo of a previous 20-file trash); culling marked images BEFORE the cursor silently
changed which image was current; and the decode caches kept a per-id FAILURE with no way to
clear it, so an undo could leave a restored file showing "read error" forever. All fixed,
all unit-tested (the cull orchestration moved from the bin into blik-core to make that
possible: 51 tests became 82).

Smaller findings, also fixed: `slideshow_secs = 1e300` panicked the frame loop; a config
typo such as `slideshow_sec` was silently ignored (the file was re-parsed seven times, each
helper looking at one key); `[keys.*]` applied in alphabetical order, not file order; `blik
shot.jpeg.bak` opened the folder's FIRST image; `--help` did not exist and wrote a state
file; the info overlay showed the previous image's dimensions while the next one decoded,
called a 2250% fit "100%", and labeled 1024-based sizes "KB". Plus a doc-rot sweep:
CLAUDE.md and DESIGN.md still opened with "NO application code yet" four releases in,
HANDOFF's self-test taught that the toolkit was undecided, ROADMAP stopped at v0.1 and
numbered milestones that no longer matched what shipped, README omitted `shift+Delete` (the
one destructive key).

## Concepts explained (Rust / Wayland / GPU / terminal)
- Check-then-act on the filesystem. `move_back` now asks "is anything at the original path?"
  and refuses if so. Between that check and the rename another process could create the file
  (a "TOCTOU" window). The atomic alternative (`renameat2` with `RENAME_NOREPLACE`) needs a
  libc dependency and does not work on every filesystem, so for a single-user desktop tool
  we accept the tiny window and document it. What we do NOT accept is the old behaviour: no
  check at all.
- `symlink_metadata` vs `exists`. `Path::exists` follows symbolic links: a link that points
  nowhere reports "does not exist", and a rename onto it would destroy the link.
  `symlink_metadata` looks at the link itself, so "occupied" now means "anything is there,
  including a dangling link".
- Why undo keeps failed entries. Undo restores a batch in original-index order; an entry
  whose file could not be put back is NOT re-inserted into the list (the list must never
  name a file that is not there) and is kept in the undo record, so pressing `u` again
  retries exactly those. The landing index of a later entry is its original index minus the
  failed entries below it - they are absent from the list, so everything above them sits one
  slot lower. That arithmetic keeps relative order exact across a partial undo and its
  retries; a test traces it.
- A "dirty" flag instead of a wake. The decode workers block on a condition variable until
  the wanted window CHANGES (the anti-spin gate from journal 0018). Forgetting a cached
  decode for an id inside the current window would not change the ids, so the worker would
  never revisit it. `forget` therefore marks the window dirty; the very next `set_want`
  (which the app issues after every list mutation anyway) treats a dirty window as changed.
  One wake, no new wake-ups, idle stays ~0%.
- `preserve_order` in the `toml` crate. By default a parsed TOML table is a BTreeMap - keys
  come back sorted alphabetically. With the `preserve_order` feature it is an IndexMap -
  keys come back in file order. For a keymap, file order is what a reader expects ("the
  later line wins").
- egui click semantics. `Response::clicked()` is true only for a press + release without a
  drag, so a click that turned into a pan never steps; a double-click reports BOTH
  `clicked()` and `double_clicked()` on the second press, so the grid tests the double
  first. The click is recorded during the paint closure (which only reads `App`) and applied
  after it, then one repaint is requested so the change shows without waiting for the next
  input event.

## Key files walked
- crates/blik-core/src/fileops.rs - `occupied` / `move_back` / `copy_no_partial` /
  `copy_then_remove` - the no-clobber, no-partial-file, no-symlink-dereference invariants,
  each with a test.
- crates/blik-core/src/cull.rs (moved from crates/blik/src) - `restore_batch` - the
  retryable undo; `status` carries the first error; `Outcome.changed` = "the current id
  differs"; `Outcome.invalidated_ids`.
- crates/blik-core/src/playlist.rs - `remove` / `insert` - the same item stays current
  through a removal or insert below the cursor; `insert` returns the landing index and no
  longer moves the cursor.
- crates/blik-core/src/prefetch.rs + thumbs.rs - `forget` + the `dirty` flag on the wanted
  window.
- crates/blik-core/src/config.rs - `parse` (one TOML parse, `KNOWN_TABLES`,
  `warn_unknown_entries`), the `slideshow_secs` range, `[view] slideshow_loop`, `[mouse]
  click_navigates`.
- crates/blik-core/src/input.rs - `Command::repeats`; `Keymap::apply_table` same-key + super
  warnings.
- crates/blik/src/grid.rs - `geometry` (computed before the key loop) + `GridClick`; the red
  failed cell.
- crates/blik/src/main.rs - `USAGE` / `usage_error`; `resolve_sources` (the named file
  always opens); `apply_outcome` (forget -> status -> reset or refocus); the overlay's
  `cur_dims`; `run_selftest_cull`'s isolated trash + occupied-original step; the bin crate's
  first unit tests.

## Assumptions + risks (the postmortem ledger)
- Assumed: refusing an occupied original on undo (retryable) is safer than restoring under a
  `(n)` name. Would break if: users expect undo to always succeed and never look at the
  status line - the file stays in the bin until they move the occupant away. DESIGN bet:
  R-8 - undo must never destroy data; the trash crate's own restore refuses the same way, so
  both undo paths agree.
- Assumed: keeping the same image current through a batch cull (and NOT resetting the view)
  is what the user wants. Would break if: someone relied on the old accidental jump. DESIGN
  bet: principle 2 (riffle) - the image under the cursor is the one being judged; a cull of
  OTHER images must not disturb it.
- Assumed: a dirty-window flag consumed by the next `set_want` always reaches the worker.
  Would break if: a path forgets an id without any later `set_want` (today every mutation
  ends in `refocus`, and the grid calls `set_want` each frame). DESIGN bet: D-010 - no extra
  wake-ups; the gate holds (tests `forget_drops_failed_entry_and_dirties_window`,
  `forget_refills_queue_on_unchanged_window`).
- Assumed: warning on unknown config keys is always right. Would break if: a future release
  removes a key and old configs start warning - acceptable (the warning says "ignored"), and
  the `config.toml.new` notice covers upgrades. DESIGN bet: O-1 - the config is the UI; a
  silent typo is worse than a warning.
- Assumed: the named file always belongs in the list even when the folder scan rejects its
  extension. Would break if: the decoder cannot sniff the bytes either - then the viewer
  shows "decode error" for the file the user named, which is still the honest outcome.
  DESIGN bet: principle 1 (open THIS image).
- Assumed: key auto-repeat only for movement is the safe split. Would break if: a movement
  command ever gains a side effect (e.g. next-with-auto-cull). DESIGN bet:
  `Command::repeats` is one explicit list, pinned by a test that names every cull command as
  non-repeating.
- Assumed: `--selftest-cull` pointing `XDG_DATA_HOME` at the sandbox keeps the real trash
  clean. Would break if: the sandbox is on a different mount than $HOME - the trash crate
  then uses that mount's `.Trash-<uid>` (still not the home trash). DESIGN bet: the sentinel
  guard remains the real protection.

## How to verify
- `make test` (82 tests: 75 blik-core + 7 bin), `cargo clippy --workspace --all-targets` (0
  warnings), `cargo fmt --all -- --check`, `make ascii-check`.
- `scripts/gen_cull_sandbox.sh /tmp/sb 8 && target/release/blik --selftest-cull /tmp/sb` ->
  PASS, including "undo onto an occupied original is refused + retryable".
- CLI: `blik --help` (exit 0, writes nothing under ~/.local/state), `blik --config` (usage
  error, exit 2), `blik --single <dir>` (usage error), `blik shot.jpeg.bak` opens THAT file,
  a config with `slideshow_sec` warns "unknown key [view] slideshow_sec ignored".
- GUI (confirmed 2026-08-28, fullscreen on DP-1 driven by `swaymsg seat - cursor` + `wtype`,
  captured with `grim`): grid click -> "25 / 40" + blue ring, right-click -> amber ring + "1
  marked", double-click opened 11/40 in the viewer, viewer left / right click 12 -> 11,
  middle-click fit, held Right riffled 11 -> 15, Down on the first grid frame moved a full
  row (15 -> 36); `i` shows "64 x 64 px", "91 B", "Fit 2250% of actual size"; a garbage
  `.png` shows a red-cross grid cell and "decode error" in the viewer with no Dims.

## Open questions
- The tree-panel spike (v0.5) is next and the owner wants Opus 4.8 on it; see ROADMAP.md +
  DESIGN section 6.
- Two low-severity findings were NOT fixed here, noted for the ledger: `Frames::total_ms`
  sums frame delays in u32 (a pathological gif with tens of thousands of maximal delays
  could overflow in a debug build), and the HEIF plane copy (`decode.rs`, behind `--features
  heif`) slices a libheif plane without a bounds check on the reported stride. Both are
  one-line guards when someone is next in those files.
