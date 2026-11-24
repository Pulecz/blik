# 0399 - h164 on 0.6.120: two misreads, the watch loses a delete on a relative path (T-361), short owner scripts (D-353)

- **Date:** 2026-11-24
- **Commits:** (this) (the results and the rule), then T-361's fix and 0.6.121 (below as
  they come)
- **Tier:** 1 (owner-test results, a rule)
- **Decisions:** D-353 (owner tests as short scripts, one per feature), D-096, D-341 R13
- **Done when:** every h164 CHECK FAIL has its cause from blik's own lines (a misread or a
  row); the redo of the failed steps runs on 0.6.121 as short scripts and passes; 0.6.121
  tagged.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner ran h164 on the installed 0.6.120: sixteen steps, fifteen of them in a window.
The script was started five times: three starts stopped after step 1's marks failed on a
misread, one after step 5, and the fifth ran all sixteen, where steps 7, 10, 13 and 14
printed CHECK FAIL. The owner: "16 steps in one h task.... that was
exhausting", "let's never do this again!", sixteen short scripts "would be pain as well for
this huge batch but still better than one huge script". Each failed step was read from
blik's own `--verbose` lines in that run's folder (~/tmp/blik_test/h164/run-5/stepN.out;
synthetic pictures only).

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
- `grep -E 'blik: (palette runs|compare|recompress|watch|alert)'
  ~/tmp/blik_test/h164/run-5/step{7,10,13,14}.out` shows the lines quoted above.
