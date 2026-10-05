# 0004 - viewer research batch (imv, nsxiv, feh, vimiv-qt)

- Date: 2026-08-27
- Commits / spikes: this commit; RESEARCH_imv/nsxiv/feh/vimiv-qt.md
- DESIGN refs: section 5 (feature catalog), 7 (pipeline), 10 (decision log), 11 (O-1, O-4
  resolved)

## What + why
Batched the next four viewers (read their source in reference/, in parallel) to resolve the
two biggest open questions and to spec blik's differentiator (the cull). One frozen
RESEARCH_<tool>.md each; verdicts folded into DESIGN. The four tools converged so strongly
that O-1 and O-4 are now decided.

Outcomes:
- O-1 (config + input) RESOLVED: config = TOML; input = key -> NAMED-COMMAND indirection
  with a per-mode registry and a single dispatch sink (vimiv + imv both do exactly this).
  Multi-key sequences via a trie + count prefix + timeout + which-key hint (the whole "vim
  feel"). Modes stay LITE (viewer / grid / command later / global) - no editor mode. Lua is
  the optional scripting layer that points at the SAME command registry + a safe state
  surface, never a shell/env-vars.
- O-4 (thumbnails) RESOLVED: use the freedesktop shared thumbnail cache (feh already does) -
  interop + free correctness - plus an EXIF-embedded-thumbnail fast path (nsxiv).
- The NATIVE cull is fully specced: a keystroke moves/copies/trashes the target
  (marked-if-any-else-current) to a TOML-mapped folder and advances. nsxiv/feh prove the
  interaction model but implement it by spawning a shell script and then GUESSING what
  happened via mtime/stat-diff (fragile, blocking, ghost entries). blik does the op
  natively, so it KNOWS it moved A->B and updates the list model directly (async, undoable).

## Concepts explained
- Command indirection: instead of "key X calls function Y", every action is a named command
  in a registry, and a keypress just looks up the command name for the current mode and runs
  it. This one choice makes TOML rebinding, a command palette, and Lua scripting all fall
  out for free - they are just other ways to name the same command.
- Trie + count + timeout: keybindings are stored in a tree so a partial match (after `g`)
  waits for the next key (`gg`); a leading digit accumulates a count (`5j`); a timeout
  clears a half-typed sequence. This is how vim-style chords work with no hand-written state
  machine - and it is exactly blik's cull-chord idiom.
- freedesktop thumbnail cache: a shared on-disk cache every Linux image app agrees on -
  ~/.cache/thumbnails/<size>/<md5 of the file:// URI>.png, validated by the source file's
  mtime. Using it means blik's thumbnails and the file manager's are the same files.
- XDG trash vs unlink: feh's delete is a hard unlink (gone forever); blik defaults to moving
  to the XDG trash (recoverable) with an undo, and only permanently deletes on an explicit
  action.

## Key files walked
- reference/{imv,nsxiv,feh,vimiv-qt}/ source (backends, bind/command engines, key-handler /
  --action, marks, thumbnail cache, config parsers). Wrote
  RESEARCH_imv/nsxiv/feh/vimiv-qt.md (frozen). Amended DESIGN (section 5 Browser/organizer
  group; O-1 + O-4 resolved; decision log) and SURVEY (steal/avoid per tool).

## Assumptions + risks (the postmortem ledger)
- Assumed: command-indirection + mode-lite is the right input architecture for a culler.
  Would break if: users want a heavier modal/editor surface. DESIGN bet: O-1 - the
  indirection scales UP (palette, Lua) without committing to editor modes now.
- Assumed: native cull (direct list-model update) beats the spawn+stat-diff pattern. Would
  break if: users rely on arbitrary external scripts for culling. DESIGN bet: native for the
  common ops + an optional Lua/ exec hook for the rest.
- Assumed: the freedesktop thumbnail cache is the right store (O-4). Would break if: blik
  needs thumbnails the spec's size buckets can't serve (e.g. a huge grid tile). DESIGN bet:
  use the spec buckets + generate larger live when needed.
- Assumed: these 4 RESEARCH files are complete enough to freeze. Would break if: a later
  tool contradicts a verdict. DESIGN bet: verdicts live in DESIGN (amendable); RESEARCH
  files stay frozen.

## How to verify
- RESEARCH_imv/nsxiv/feh/vimiv-qt.md exist, committed, frozen, license-guarded; their
  verdicts match DESIGN section 5 + O-1/O-4. SURVEY marks all four STUDIED. `make
  ascii-check` clean.

## Open questions
- The exact command-name vocabulary + when the `:` palette lands (after the command registry
  exists).
- Whether "library" and "thumbnail/grid" collapse into one browse surface (lean yes).
- Remaining research: qView, nomacs (organizer), pqiv, gThumb, Geeqie + the
  organizer/processing/compression sweeps. Then the "most-similar program + market gap"
  synthesis.
