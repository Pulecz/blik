# RESEARCH: vimiv-qt

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last verified: 2026-08-27. Changelog: 2026-08-27 written; 2026-08-29 unfrozen (rule change). Source: reference/vimiv-qt/ (behavior + ideas only).
License: GPL-3.0 (confirmed) - ideas ONLY, no code copied. Lang: Python/PyQt.

One-line identity: every user action is a NAMED COMMAND; keys and the `:`-commandline are two front-ends
that both resolve to the same per-mode command registry (key -> command string -> function). This
indirection is the single most important structural idea for blik's O-1.

## Modal keybinding architecture (the main lesson)
- Modes: IMAGE, LIBRARY, THUMBNAIL, COMMAND, MANIPULATE + a GLOBAL macro (binds into image+library+thumb at
  once). A mode = "which pane has focus + which keymap is live" (mode == focused widget). Modes remember
  `_last` for stack-return.
- Per-keypress dispatch: Qt event -> canonical string tuple (`("<ctrl>","f")`, printable chars verbatim);
  bare digit -> a COUNT buffer; `<escape>` -> cancel + clear partial. Lookup `keybindings.get(mode)`.
- Sequences + counts: per-mode TRIE (utils/trie.py) with full/partial/no-match; partial match pushes keys
  into a TempKeyStorage (QTimer, 5s timeout) and waits for the next key -> `gg`, `zz`, `yy` with no explicit
  state machine; a separate count TempKeyStorage -> `5j` runs with count=5. Startup SHADOW check warns when
  a short binding hides a longer one. WHICH-KEY hint widget shows completions after ~500ms on a partial.
- Command system: commands registered by decorator, NAME inferred from function name (`hello_planet` ->
  `:hello-planet`), args+types inferred from the signature (argparse), help from docstring. Special auto
  args `count` + `paths` (glob). One registry PER MODE (GLOBAL folds into the 3 view modes). Runner: alias
  -> wildcard (`%`,`%f`,`%m`) -> `&&` chaining -> `!` external -> single sink `runners.run(command, count,
  mode)` that BOTH the keymap and the commandline call. `.` repeats last command.
- Command mode UX: `:` enters COMMAND; `/`?` reuse the line for search; per-mode history + tab-completion.
- blik verdict (resolves O-1 architecture): ADD the key->command-string->function INDIRECTION with a
  per-mode command registry + single dispatch sink (gives TOML rebinding + a future palette + optional Lua
  all pointing at one command vocabulary - do NOT hardcode key->behavior). ADD the trie + count + timeout +
  which-key + shadow-check (the whole vim-feel, cheap in Rust). Go MODE-LITE: `viewer`, `grid` (thumbnail),
  `command`/palette (later) + a global layer; SKIP MANIPULATE (blik is not an editor); collapse
  library+thumbnail toward ONE browse surface. DEFER the `:` palette + `&&` chaining; `!` external -> Lua.

## Config format (INI today) -> confirms TOML
- keys.conf: INI, `[MODE]` sections, `keybinding : command`; `unbind` removes a default; bind to `nop` =
  explicit no-op; GOTCHA: `%` must be escaped `%%` (configparser interpolation) - exactly the papercut TOML
  avoids. vimiv.conf: typed settings with validation/clamp/suggestions + defaults + a `changed` signal ->
  live UI reload; `:set name value|name!|+step|name(reset)`; runtime `:bind`/`:unbind`.
  - blik: HAVE/keep TOML. Shape: `[settings]`, `[keys.viewer]`, `[keys.grid]`, `[keys.global]`, `[cull]`.
    ADD typed-setting-with-default + validation + live-reload (Rust enums/newtypes). ADD `unbind`/`nop`
    semantics. ADD runtime rebind IF the palette exists (else a config-reload hotkey). REJECT the `%%`
    escaping (INI artifact - confirms TOML). Keep a stable documented command-name vocabulary TOML references.

## Library + thumbnail modes
- Library = ranger-style file browser (dirs then images; hjkl; `l`=open/enter, `h`=parent; `gg`/`G`/count;
  `p`/`n` = move AND auto-open so holding a direction riffles images; PER-DIRECTORY cursor memory). Thumbnail
  grid reuses the SAME command vocabulary; marks drawn on thumbs; `+`/`-` size (64/128/256/512). Library,
  thumbnail, image = three VIEWS onto one shared filelist, synced by signals, entered via enter/toggle.
  - blik: HAVE/ADD grid + single-image over one shared filelist, synced. ADD ranger-style riffle (cursor
    move auto-loads focused image) + per-directory cursor memory (high-value cull ergonomics) + ONE nav
    vocabulary across grid+viewer. DEFER/SIMPLIFY the full miller-column library toward a single browse
    surface (keep `h`=parent/`l`=enter). REJECT size/mtime columns + row styling early.

## Marks / tags (informs culling)
- Marks = in-memory list of absolute paths, toggled `:mark %` (bound `m`); a QFileSystemWatcher auto-
  UNMARKS deleted paths; `mark-clear`+`mark-restore` = undo; count + `*` indicator; live highlight. Payoff:
  the `%m` wildcard ("all marked") expands into ANY command -> marks = generic multi-select, every
  path-taking command becomes a batch op. Tags = named PERSISTED mark-sets as flat text files under
  `$XDG_DATA_HOME/vimiv/tags` (# comments, one path/line) - lightweight collections, no DB. Delete = `x` ->
  XDG trash + `:undelete`, `--ask` confirm.
  - blik: ADD marks as first-class multi-select (toggle key, live count + highlight, auto-unmark-on-delete,
    clear/restore undo). ADD a `%m`-equivalent selection token feeding blik's cull ops. blik's EDGE: make
    move/copy-to-target ONE keypress (bind `1..9`/letters to target dirs in `[cull]` TOML) vs vimiv's typed
    commands. ADD (light) tags as flat text files (zero-DB collections, fits "not a DAM"). ADD XDG-trash
    delete + undo. REJECT exiv2/IPTC keysets, rename schemes, manipulate transforms (editor/DAM).

## Top 3 to steal
1. The key->command-string->function indirection + per-mode command registry + single `run()` sink -> gives
   TOML rebinding, a palette, and Lua for free. (O-1: go command-indirection, mode-lite.)
2. The sequence trie + count + timeout + which-key hint + shadow-check (~the whole vim-feel).
3. Marks-as-generic-multiselect + `%m` expansion + tags-as-flat-text-files; blik makes cull ONE keypress
   per target folder. Steal auto-unmark-on-delete, clear/restore-undo, XDG-trash delete.
