# 0399 - h164 on 0.6.120: two misreads, the watch loses a delete on a relative path (T-361), short owner scripts (D-353)

- **Date:** 2026-11-24
- **Commits:** 21f12b0 (the results and the rule), a85c5cb (T-361's fix), 0a6fdc5, 94f1ae5,
  302500a (the replay), 4c8712a (0.6.121), c5f7857 (the fuzz lock), this entry's last commit
- **Tier:** 1 (owner-test results, a rule); 2 (T-361's fix, below)
- **Decisions:** D-353 (owner tests as short scripts, one per feature), D-096, D-341 R13
- **Done when:** every h164 CHECK FAIL has its cause from blik's own lines (a misread or a
  row); the redo of the failed steps runs on 0.6.121 as short scripts and passes; 0.6.121
  tagged.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner ran h164 on the installed 0.6.120: sixteen steps, fifteen of them in a window. The
script was started five times: three starts stopped after step 1's marks failed on a
misread, one after step 5, and the fifth ran all sixteen, where steps 7, 10, 13 and 14
printed CHECK FAIL. The owner: "16 steps in one h task.... that was exhausting", "let's
never do this again!", sixteen short scripts "would be pain as well for this huge batch but
still better than one huge script". Each failed step was read from blik's own `--verbose`
lines in that run's folder (~/tmp/blik_test/h164/run-5/stepN.out; synthetic pictures only).

## Each failed step
- **Step 7, the palette's faint row: a misread.** The step said to type `compare`, press
  Down, then Enter, so that the faint `compare_swap` row would name why it cannot act. The
  log shows `palette runs compare` and `compare on`: Enter came first, so compare itself
  opened. In compare, Down and Enter ran `compare_swap`, which can act there, so no "compare
  is off" line could come. The rest of the step passed; the owner saw the faint rows (answer
  y).
- **Step 10, recompress copies: a misread.** Strip, its two copies and their undo all
  passed. Then `recompress confirm ...` and `recompress cancelled`: the second Enter was not
  pressed, and q (the step's last line) cancelled the confirm and quit. No copies is right
  for a cancel.
- **Step 13, the folder watch: a real bug, T-361.** b.jpg copied in joined the list (`watch
  joined 1 left 0`). a.jpg deleted gave `watch joined 0 left 0 ... (list 4)`, and the owner
  saw its cell stay (answer n). h164 starts blik as `blik --grid watch/c.jpg`, a path
  relative to the run folder, so the list holds `watch/a.jpg`. The watch reads its events in
  the folder blik made absolute at the start (`absolute_dir`), so the event says
  `~/.../watch/a.jpg`. The list looks the leaving path up by its exact spelling, and the
  two spellings never meet. A joining file needs no lookup, which is why joins work.
  route-replay's A13 and chrome-test's watch case start blik on absolute paths, so 0.6.118
  .. 0.6.120 passed both.
- **Step 14, shift+a drops a pane: open.** Every key up to ctrl+tab and the Right that
  changed the top-right pane is in the log. Then nothing until Esc: no `compare panes 3`,
  and no refusal, which shift+a prints when it cannot drop. So shift+a reached no handler.
  Either it was not pressed (the owner answered y to "did shift+a leave three panes"), or a
  key pressed while the new pane's picture loads is lost. A synthetic route waits for each
  line before the next key, so it would never see the second. The next step checks it
  headless, keys 20 ms apart.

Steps 1-6, 8, 9, 11, 12, 15 and 16 passed, with every answer y except satty on the first run
(y on the rerun). The owner's own config starts 0.6.120 with 0 errors and 0 dropped keys.

## The fix (T-361)
The list keeps the paths as they were written, so a title, a status line and the socket's
`path` read as before. What changes is the watch's side: before a batch reaches the list,
each of its paths is written the list's way (`Change::respell` in blik-core's watch.rs).
blik first gathers how the list writes its folders (`Spelling::of`): each listed file's
folder, as written, keyed by its absolute form. `std::path::absolute` builds that form from
the words alone, without reading the disk, so a symlinked folder stays itself. A bare
`c.jpg` has an empty folder, which is the current one. A path from the watch then takes the
spelling of its nearest folder the list writes otherwise: `~/.../watch/a.jpg` becomes
`watch/a.jpg`, and a file in a new subfolder becomes `watch/sub/d.jpg`. A list of absolute
paths gathers nothing, so it costs nothing. The overflow's rescan, which compares the folder
with the list after the kernel dropped events, writes its paths the same way. The filter's
hidden pictures count as listed.

Respelling the watch's paths was chosen over making the list's paths absolute at the start.
That would have changed what the socket's `path` and every status line say for each relative
start, all to fix a lookup.

## The rule: one short script per feature (D-353)
From the next owner test on, a release's features each get their own `hNN-<feature>.sh`:
- one blik start, at most 8 numbered actions, one key or one click per line;
- the CHECK lines print as soon as blik quits;
- on a FAIL the script shows blik's last own lines and asks "run this step again? [y/n]", in
  a new run folder, so a misread costs one step and not a restart of the whole test;
- a y/n question only where a count cannot see;
- the headless replay runs each script's exact blik command line, relative paths and cwd
  included, since T-361 hid behind an absolute path in the replay.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** steps 7 and 10 were misreads, since blik's lines show other keys than the
  steps said. **Would break if:** a key was pressed and lost before blik's key loop (step
  14's open question); the redo of both, one key per line, tells. **DESIGN bet:** D-353.
- **Assumed:** 0.6.121 changes only the watch's path lookup, so the 12 passing steps hold on
  it without a rerun. **Would break if:** the fix touches the list's paths elsewhere
  (titles, the socket's `path`); the fix keeps the list's own spelling and only compares in
  absolute form.

## How to verify
- `just test`: `a_list_written_relative_follows_the_watch_s_absolute_paths` shows 0.6.120's
  signature (joined 1, left 0) without the respell and the leave with it;
  `a_spelling_keeps_dot_bare_and_subfolder_forms_and_skips_absolute_lists` covers `./w`, a
  bare name, a subfolder and an absolute list. 749 passed, test-minimal 607, both clippy
  runs and fmt-check clean, the unsafe inventory unchanged at 277 sites.
- chrome-test on testpc: the dev build 114 of 114; 0.6.120's package FAILs the relative case
  with the bug's own signature, joined 0 left 0 (list 4). route-replay on 0.6.120 here: A13
  FAILs the same way (116 of 117).
- Step 14 headless: route-replay's A14b sends Right and shift+a back to back, with no wait
  for Right's picture. On 0.6.120 shift+a still drops the pane, so no key is lost that a
  synthetic keyboard can show, and no row opens; h165-panes.sh decides it.
- h165's four scripts replayed with their exact command lines and cwd (`ROUTES=h165`, route
  H165): 20 of 20 on the dev build. "swap the panes" leaves one row, compare_swap;
  "recompress" puts recompress_marked on top.
- chrome-test's watch case and route-replay's A13 now start blik as h164 did, on the
  relative `watch/c.png` / `watch/c.jpg` from the folder above.
- `grep -E 'blik: (palette runs|compare|recompress|watch|alert)'
  ~/tmp/blik_test/h164/run-5/step{7,10,13,14}.out` shows the lines quoted above.
- 0.6.121's package: `just build`, check() 749 passed; namcap lists the same dlopened
  libraries and the ld-linux note; /usr/bin/blik links no libjxl. The extraction:
  usr/bin/blik sha256 38d876c41a375b96..., usr/lib/blik/libblik_jxl.so b207943285bc3da3....
- On the package: chrome 114 of 114 and plugin 151 of 151 plus its 23 timing checks on
  testpc through the fleet (`sh scripts/fleet-installed-test.sh
  bench/scratch/pkg-0.6.121/usr/bin/blik testpc "chrome plugin"`, the watch's two suites;
  nothing else changed since 0.6.120's full run); route-replay here 137 of 137 (h164's
  routes with A13 relative and A14b, and H165).
- After the owner's install: `sha256sum /usr/bin/blik /usr/lib/blik/libblik_jxl.so` against
  the hashes above; the tag waits on the four h165 scripts.

## H-165 on 0.6.121 (the owner, 2026-11-24)
All four scripts passed. The owner: copies "fine, nice, step by step, no wall of text",
watch "now works", panes "done, nice".
- **h165-palette:** check 2 FAILed twice on the script's own check. The owner typed `swap`,
  which already leaves the one row (`palette 'swap' 1 of 212 rows ... first compare_swap`),
  and pressed Enter. The check wanted the line for the full text `swap the panes`, so it
  tested the typing, not the outcome. Its check now takes any typed text that leaves
  compare_swap alone on top, which both runs' logs hold (3 lines each). The faint row's
  reason came both times, and the owner saw the row fainter (y). A D-353 check counts what
  the step is for, never the exact keystrokes.
- **h165-copies:** every CHECK ok; two JPEG XL copies in pics/export.
- **h165-watch:** run 1 stopped after `watch ready` (ended early, nothing counted); run 2
  every CHECK ok, the delete left the list (T-361 on the package), the owner y.
- **h165-panes:** every CHECK ok, shift+a dropped the pane, the owner y; step 14's open
  question in h164 was a key not pressed (blik's key path loses nothing at a person's speed,
  A14b).
- `sha256sum /usr/bin/blik /usr/lib/blik/libblik_jxl.so` equals the extraction
  (38d876c41a375b96..., b207943285bc3da3...). 0.6.121 tagged.
