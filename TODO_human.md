# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

A package test is a script (D-096): `sh hNN.sh` in the repo root. It says what each step does,
waits for Enter at the GUI steps, and logs everything to `hNN.log`, which the LLM reads itself.
Report back "done", plus anything that looked wrong.

## Run now
- **H-33** (2026-10-08, unblocks T-015 done, the v0.6.24 tag) The 0.6.24 package:
  - the disk thumbnail cache on your sshfs folder (two runs: the first fills the cache, the
    second reads from it);
  - moves and Delete dropping the cached thumbnail;
  - the new default renderer's VRAM;
  - optionally, a rotate + undo on an exFAT card.

  About 4 minutes. Two blik windows (steps 3 and 4) wait for you; everything else runs
  alone. The sshfs folder is only read. Scratch config, cache and trash folders; counts and
  times only.
  ```
  (cd dist && makepkg -sircf)
  sh h33.sh <the sshfs folder from H-32>
  grep -nE '(^| )/' h33.log
  ```
  The last command must print nothing. For step 4, type the card's mount folder, or press
  Enter to skip it. Report back: "done"; the LLM reads h33.log.

  RERUN FROM STEP 3 (2026-10-08): steps 1-2 passed (journal 0095). Step 3 hung on the script's
  output buffering, now fixed. The package stays installed:
  ```
  sh h33.sh <the sshfs folder from H-32> 3
  grep -nE '(^| )/' h33.log
  ```

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands, including a `blik --no-gpu` riffle + zoom (journal 0089: the Ryzen showed no
  slowdown, so this box is the real test). Question: may blik sessions use ssh to it
  (exarch's key is authorized for exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
