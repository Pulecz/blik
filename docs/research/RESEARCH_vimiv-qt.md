# RESEARCH: vimiv-qt

> D-159 (2026-10-13): blik is GPL-3.0-or-later (D-129), so this file's "behavior + ideas
> only" guard is superseded where the licence named below allows code reuse: MIT, BSD,
> Apache-2.0, MPL-2.0, LGPL and GPL-2.0-or-later / GPL-3.0-or-later code may be copied with
> its notices; GPL-3.0-only code only per case with the owner. T-089 re-reads the code.

Status: LIVING inventory (edit any time; verdicts still live only in DESIGN.md). Last
verified: 2026-11-14 (round 2 section, reference/vimiv-qt cbce18b). Changelog: 2026-11-24
the folder watch flipped to HAVE (T-326); 2026-11-24 the `:` command palette flipped the
command line to PARTIAL (T-332); the mark range and invert flipped to HAVE (T-329);
2026-11-14 round 2 (T-089): the decoders, big pictures, archives and the first paint read
from the clone, the licence from its source; 2026-08-27 written; 2026-08-29 unfrozen (rule
change); 2026-08-29 refreshed (blik status vs v0.4.1 + rulings, citations re-checked,
maintenance state added). Source: reference/vimiv-qt/ (shallow clone, HEAD cbce18b
2024-07-26; behavior + ideas only). All file:line below are relative to that clone and were
re-read 2026-08-29. License: GPL-3.0 (confirmed) - ideas ONLY, no code copied. Lang: Python
3 / PyQt (PyQt5 or PyQt6 auto-selected, PySide6 experimental) [vimiv/qt/__init__.py:9-56].
Upstream: github.com/karlch/vimiv-qt. Maintenance state (GitHub API + PyPI, 2026-08-29):
last release v0.9.0 2023-07-15 (PyPI upload same day); last commit 2024-07-26 (cbce18b,
"fix-bind-semicolon"), last push 2024-08-10; 37 open issues + 24 open PRs; not archived;
docs/changelog.rst has a "v0.10.0 (unreleased)" section (PyQt6 support) that never shipped
[docs/changelog.rst:6-18,46]. No maintenance notice in README (checked whole 40-line file).
Verdict: DORMANT - two years without a commit, a finished Qt6 port sitting unreleased,
dependency-bump PRs merged until 2024-05 and nothing since. Packaging: AUR `vimiv-qt` 0.9.0
(last touched 2023-07-15); Arch's `extra/vimiv` 0.9.1 is the OLD GTK vimiv (python-gobject +
gtk3), not this project.

One-line identity: every user action is a NAMED COMMAND; keys and the `:` command line are
two front-ends that both resolve to the same per-mode command registry (key -> command
string -> function). That indirection is the single most important structural idea here, and
blik already has the first half of it (`[keys]` tables -> named actions).

## Verdict legend
`blik: HAVE / PARTIAL / MISSING (evidence). PROPOSED: ADD <slice> | REJECT why | POST-1.0 |
KEEP.` Slices = the 2026-08-28/29 rulings (v0.5 ... v1.0, post-1.0).

## 1. Modal keybinding architecture (the main lesson)
- Modes: GLOBAL, IMAGE, LIBRARY, THUMBNAIL, COMMAND, MANIPULATE; GLOBAL is a macro that
  binds into IMAGE+LIBRARY+THUMBNAIL at once [vimiv/api/modes.py:279-292;
  vimiv/api/keybindings.py:70]. A mode == the focused widget (entering a mode shows +
  focuses its widget) [vimiv/api/modes.py:98-104,212-241]; each mode remembers `_last` so
  closing returns to the previous one [vimiv/api/modes.py:74,109-115,133-152].
- Per-keypress dispatch: Qt event -> canonical tuple (`("<ctrl>","f")`, printable chars
  verbatim) [vimiv/gui/eventhandler.py:192-206,237-294]; a bare digit goes to a COUNT buffer
  [vimiv/gui/eventhandler.py:127-130]; `<escape>` cancels count + partial keys
  [vimiv/gui/eventhandler.py:92-99,122-126]; lookup = `keybindings.get(mode).match(stored +
  new)` [vimiv/gui/eventhandler.py:169-172].
- Sequences + counts: one TRIE per mode with full / partial / no match
  [vimiv/utils/trie.py:19,80-99,128-145; vimiv/api/keybindings.py:124]; a partial match
  parks keys in a QTimer-backed TempKeyStorage (`keyhint.timeout`, default 5000 ms) and
  waits [vimiv/gui/eventhandler.py:20-33; vimiv/api/settings.py:542-547]; the count has its
  own separate storage [vimiv/gui/eventhandler.py:88-89]. So `gg`, `5j` need no explicit
  state machine. Startup SHADOW check logs "X hides longer keys" when a short binding hides
  a longer one, re-run after every `:bind` [vimiv/utils/trie.py:118-126;
  vimiv/config/keyfile.py:19-20; vimiv/config/configcommands.py:78]. WHICH-KEY hint widget
  after `keyhint.delay` (default 500 ms) [vimiv/gui/keyhintwidget.py:39-42;
  vimiv/api/settings.py:536-541]. Gotcha: the partial/count buffer is a CLASS attribute
  shared by every widget, not per mode [vimiv/gui/eventhandler.py:110].
- Command system: `@commands.register` decorator [vimiv/api/commands.py:88-107]; name =
  function name with `_` -> `-` [vimiv/api/commands.py:345-347]; arguments + types from the
  signature via argparse [vimiv/api/commands.py:180-193,219-256]; help from the docstring, a
  missing docstring is logged as an error [vimiv/api/commands.py:298-305]; auto args `count`
  and `paths` (glob-expanded) [vimiv/api/commands.py:245-262,333-336]; one registry PER MODE
  [vimiv/api/commands.py:153-156]. CORRECTED runner order (the 2026-08-27 text had it
  backwards): split on `&&` FIRST, then alias + wildcard (`%`, `%f`, `%m`) expansion per
  leaf part, then a leading `!` sends the part to the shell; both the keymap and the command
  line end in the same `runners.run(text, mode, count)` sink
  [vimiv/commands/runners.py:19,51-96; vimiv/gui/eventhandler.py:178]. `.` repeats the last
  stored command, per mode [vimiv/commands/runners.py:22,119-132]. `edit=True` commands
  refuse to run under `settings.read_only` [vimiv/api/commands.py:317-318].
- Command-line UX: `<colon>` enters COMMAND [vimiv/gui/commandwidget.py:45-46]; `/` and `?`
  reuse the same QLineEdit for search (prefix decides) [vimiv/gui/commandline.py:33,92-103];
  per-mode history persisted to history.json [vimiv/commands/history.py:26-41,72-74]; tab
  completion [vimiv/gui/completionwidget.py:49-52]. blik: PARTIAL (v0.4.1 `[keys]` tables
  bind keys to named actions per table, typos warned, keys applied in file order = the
  key->name half of the indirection; NO sequences, counts, which-key or shadow check). The `:`
  line: PARTIAL since T-332 (2026-11-24, D-330 .. D-333, D-343): `:` and ctrl+p open a palette
  of every command by phrase and id with a word-prefix match, digits go to picture N; no
  arguments beyond the digits, no history file, no tab completion. PROPOSED: KEEP the
  named-action vocabulary as the one thing every front-end points at (v0.5 `[keys.tree]`
  extends it); the trie + count + timeout + which-key + shadow-check package is POST-1.0 (the
  `:` palette came before it, T-332; the rest belongs with the post-1.0 "config presets
  (vim/mc)" ruling - a vim preset without `gg`/counts is half a preset). REJECT MANIPULATE
  mode (blik is not an editor) and `!` shell-out from keys (post-1.0 IPC/hooks O-3 covers
  it).

## 2. Config format (INI today) -> confirms TOML
- keys.conf is INI with `[MODE]` sections and `key : command` lines (delimiter `:`,
  case-sensitive keys) [vimiv/config/keyfile.py:30-38,46-50,81-89]; mapping a key to
  `unbind` removes a default [vimiv/config/keyfile.py:14,59-60,71-78]; `:nop` is the
  explicit no-op [vimiv/config/configcommands.py:97-104]. GOTCHA: `%` must be written `%%`
  (configparser interpolation) - the defaults dump does `replace("%", "%%")` and the docs
  say so [vimiv/config/keyfile.py:37;
  docs/documentation/configuration/keybindings.rst:30-38]; and `:` `=` `;` `#` have to be
  spelled `<colon>` `<equal>` `<semicolon>` `<number>` to survive the parser
  [vimiv/gui/eventhandler.py:277-282]. Exactly the papercuts TOML avoids.
- vimiv.conf: typed Setting objects (QObject) with `convert()` validation raising ValueError
  and a `changed` signal that widgets subscribe to for live reload
  [vimiv/api/settings.py:75,110-116,128-137; vimiv/config/configfile.py:29-31,74-93].
  CORRECTED syntax: `:set name[!] [[+|-]value]` - `!` toggles a bool, `+`/`-` steps a
  number, and reset is `:set name` with NO value (not `name(reset)`)
  [vimiv/config/configcommands.py:17-46]. Runtime `:bind` / `:unbind` with `--mode`
  [vimiv/config/configcommands.py:63-94]. blik: HAVE TOML (`blik init` template, `[keys]`
  tables, typo warnings). MISSING: unbind / no-op semantics, typed live reload, runtime
  rebind. PROPOSED: ADD `unbind`/`nop` semantics to `[keys]` (tiny; slice unruled - fits
  v0.8 table stakes, DESIGN to place); live config reload = POST-1.0 (needs a watcher; the
  folder watch since 0.6.118 is no config watch, T-326); runtime `:bind` = POST-1.0 with the
  palette. REJECT the `%%` and `<colon>` escaping - INI artifacts, TOML confirmed.

## 3. Library + thumbnail modes
- Library = ranger-style browser: directories first, then images
  [vimiv/gui/library.py:402-411]; `j`/`k`/`h`/`l` [vimiv/gui/library.py:194-205]; `l` opens
  (chdir into a dir, load an image) [vimiv/gui/library.py:166-183,232-234]; `h` = parent
  after storing the cursor [vimiv/gui/library.py:235-241]; `gg`/`G`/count via `goto`
  [vimiv/gui/library.py:257-291]; `p`/`n` = move AND auto-open (`scroll --open-selected`),
  so holding a direction riffles images [vimiv/gui/library.py:194-200]; PER-DIRECTORY cursor
  memory = `Library._positions: Dict[str, Position(path,row)]`
  [vimiv/gui/library.py:24-34,91,240,326-352].
- Thumbnail grid re-registers the SAME command names for its mode (`open-selected`,
  `scroll`, `goto`, `zoom`) [vimiv/gui/thumbnail.py:230-353]; marks drawn as a corner
  rectangle [vimiv/gui/thumbnail.py:550-568]; `+`/`-` step the size through 64/128/256/512,
  default 128 [vimiv/gui/thumbnail.py:345-348; vimiv/api/settings.py:283-296,471]. Library,
  thumbnail and image are three views over ONE module-level filelist, synced by signals
  [vimiv/imutils/filelist.py:21,145-190; vimiv/gui/synchronize.py:13-18;
  vimiv/api/working_directory.py:69-99].
- Sorting: `alphabetical` / `natural` / `recently-modified` / `none` (+ `size`),
  `sort.reverse`, `sort.ignore_case`, `sort.shuffle` (shuffle bypasses the rest)
  [vimiv/api/settings.py:314-326,585-618; vimiv/utils/__init__.py:516]. blik: HAVE grid +
  viewer over one shared list (v0.3), Enter toggles, thumb size fixed by config; PARTIAL
  navigation (per-directory cursor memory, next_dir/prev_dir, random = PLANNED); MISSING
  natural sort and folder browsing (tree = v0.5 BUILD after S6 PASS). PROPOSED: KEEP one
  action vocabulary across grid/viewer/tree; ADD per-directory cursor memory with the v0.5
  tree (it is what makes tree-hopping cheap; the Dict[path, (path,row)] shape is the whole
  design); ADD natural sort v0.8 as ruled (`[view] sort = "natural"`); ADD random as ruled
  (PLANNED navigation). REJECT the miller-column library itself - the v0.5 tree panel + grid
  is blik's browse surface; REJECT `sort.ignore_case`/`size`-for-directories nuance until
  someone asks.

## 4. Marks / tags (informs culling)
- Marks = in-memory list of absolute paths, never persisted [vimiv/api/_mark.py:51,239-242];
  `m` = `mark %` toggle [vimiv/api/_mark.py:81-83]; a lazily-created QFileSystemWatcher
  auto-UNMARKS paths that stop existing [vimiv/api/_mark.py:66-75,274-278]; `:mark-clear`
  parks the list and `:mark-restore` brings it back (mark undo)
  [vimiv/api/_mark.py:108-135]; `{mark-count}` / `{mark-indicator}` (default `*`) status
  modules [vimiv/api/_mark.py:221-235; vimiv/api/settings.py:506-510]. Payoff: `%m` expands
  to all marked paths in ANY command, so marks are a generic multi-select
  [vimiv/commands/wildcards.py:42-46]. Expansion shell-quotes and escapes paths
  [vimiv/commands/wildcards.py:61-98].
- Tags = named PERSISTED mark-sets as flat text files under `$XDG_DATA_HOME/vimiv/tags` (`#`
  comments, one path per line; `:tag-write` appends the set difference rather than
  overwriting) [vimiv/api/_mark.py:296-395, esp. 321,353-379].
- Delete: `x` = `delete %` -> the project's OWN freedesktop trash implementation
  ($XDG_DATA_HOME/Trash/{files,info}; no send2trash) + `:undelete` (defaults to the last
  deleted) + `--ask` confirm [vimiv/commands/delete_command.py:14-16,25-32,56-72;
  vimiv/utils/trash_manager.py:3-11,29-33].
- There is NO move/copy-to-folder command at all - only `:copy-name`, `:copy-image`
  (clipboard), `:rename`, `:mark-rename` among the 98 registered commands
  [vimiv/api/_modules.py:67-72,88-91,160,211]. Batch file organisation in vimiv means `!mv
  %m target` typed by hand. blik: HAVE marks toggle/clear/count (v0.2), marks act as the
  multi-select for every cull op (1-9 move / shift+1-9 copy / Delete trash / u undo), XDG
  trash + single-level undo, one keypress per target = the exact gap vimiv leaves. PARTIAL:
  anchor/range/invert since T-329; paint/jump + named bins + a `%m` token are PLANNED.
  MISSING: mark-restore (blik's `u` undoes file ops, not mark state), auto-unmark of
  vanished files, persisted mark-sets. PROPOSED: ADD mark-restore when the PLANNED marks
  slice lands (one saved Vec, cheap, and the shape is proven here); ADD the `%m` token as
  ruled (PLANNED marks); tags-as-flat-text-files -> POST-1.0 "persistent marks / flags /
  collections" (note for DESIGN: vimiv proves the zero-DB flat-file shape works, and it is
  NOT a per-image sidecar, so it does not hit the sidecar rejection); auto-unmark on vanish
  HAVE (0.6.118, T-326: a file that goes away leaves with its mark). REJECT exiv2/piexif
  metadata keysets, rename schemes, MANIPULATE transforms (their three most-recent open
  issues are all about the exiv2/piexif dependency mess [GitHub issues 855, 857, 858] -
  metadata plumbing is what stalls small viewers).

## 5. Formats, slideshow, fullscreen, plugins, CLI
- Formats = whatever QImageReader.supportedImageFormats() reports, plus an `imageformats`
  plugin that adds header sniffing for extra types (CR2 example)
  [vimiv/utils/imagereader.py:56-67,102; vimiv/plugins/imageformats.py:1-27]. Slideshow
  `ss`, `slideshow.delay` default 2.0 s [vimiv/imutils/slideshow.py:12-33;
  vimiv/api/settings.py:483-491]. Fullscreen `f` and `-f` [vimiv/gui/mainwindow.py:73-78;
  vimiv/parser.py:41-43]. Plugins = Python modules with `init(info)`/`cleanup()` in
  vimiv/plugins or `$XDG_DATA_HOME/vimiv/plugins`, enabled in `[PLUGINS]`
  [vimiv/plugins/__init__.py:71-129; vimiv/config/configfile.py:141]. CLI `--command`
  (repeatable, NO `-c` short form) runs commands after startup, `%` = focused path
  [vimiv/parser.py:89-94; vimiv/startup.py:87-88]. blik: HAVE slideshow `s`, formats via the
  image crate + libheif feature; MISSING fullscreen (v0.8 ruled), plugins (WASM plugins
  post-1.0), `--command` startup hook (post-1.0 IPC/hooks O-3). PROPOSED: KEEP; nothing here
  changes a ruling.

## Top 3 to steal
1. The key -> command-name -> function indirection with ONE dispatch sink (sec 1). blik has
   the vocabulary; keep every future front-end (tree keys, palette, hooks) pointing at it
   instead of at behavior.
2. Per-directory cursor memory as `Dict[dir, (path,row)]` + move-and-auto-open riffle
   (sec 3) - lands with the v0.5 tree.
3. Marks as the universal multi-select (`%m` into any op) + mark-restore + tags as flat text
   files (sec 4). blik already beat the one thing vimiv lacks (one-key move/copy to a
   target); the flat-file tag store is the post-1.0 collections shape.

## Reject / overkill for blik
The miller-column library (tree + grid is blik's browse surface); MANIPULATE mode; `!`
shell-out from keys; INI escaping (`%%`, `<colon>`); the exiv2/piexif metadata stack; the
whole project as a dependency (dormant since 2024-07, Qt6 port never released).

## Round 2 (2026-11-14, T-089): the decoders and the first paint
Source: reference/vimiv-qt/ (HEAD cbce18b, 2024-07-26; no newer commit on 2026-11-14). Licence
GPL-3.0-or-later: vimiv/version.py:97 ("either version 3 of the License, or (at your option) any
later version"); LICENSE is the GPL-3.0 text. Under D-159 the code may be copied with its notice.
- **Every picture through Qt's QImageReader, full size** [vimiv/imutils/_file_handler.py:86-120
  `_load`: SVG to QtSvg's widget, an animation to `QMovie`, the rest `reader.get_pixmap()`]. JPEG,
  WebP and JPEG XL only through the installed Qt image plugins. No scaled decode, no progressive
  display, no tiles.
- **Archives:** none.
- **The first paint:** the load runs on the window thread, in the `new_image_opened` slot
  [_file_handler.py:42, :48-51]; vimiv's thread pool is only for edits
  [vimiv/imutils/immanipulate.py:333].
- Findings for blik: none new.
