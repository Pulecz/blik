# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

## Run now
- **H-1** (2026-10-06, unblocks the v0.6.0 tag) Package test of 0.6.0 (D-032): build,
  install, try the v0.6 edit keys on a COPY of a few photos.
  ```
  make build
  sudo pacman -U dist/blik-0.6.0-1-x86_64.pkg.tar.zst
  blik --version
  ```
  Then in blik: alt+r on a JPEG (rotates on disk, lossless); alt+r twice on an odd-sized
  JPEG (warning first, re-encode on the second press); alt+c, drag, Enter (crop); alt+k
  (status shows "unbound: alt+k").
  Report back: "ok", or what broke. On ok the LLM tags v0.6.0 on the commit you built.

## Decide
- **H-2** (2026-10-06, unblocks the v0.5 measurement debt) Go for one bench window
  (~5 min, display taken, hands off): `python3 bench/bench.py --quick` with the tree panel
  closed, plus one idle sample with the panel open. The LLM runs both on your go.
  Report back: "go" and when.
- **H-3** (2026-10-06, answers D-040) Annotation delegation: pipe the current image to
  satty (or swappy) via a configurable opener and reload on save - post-1.0 with the O-3
  hooks. Recommendation: yes, as an opener on a COPY. Report back: yes / no / later.
- **H-4** (2026-10-06, unblocks R-7, v1.0 gate) Slow-CPU validation: which machine, and
  when? The LLM then writes the exact `--quick` + open-to-pixels commands for that box.
  Report back: the box (CPU, GPU, distro) and a date.
- **H-5** (2026-10-06, unblocks T-019) Keep D-005's `--no-gpu` softbuffer fallback promise
  (post-1.0 build), or drop it? Recommendation: drop - S1 measured it at 9-19 ms per zoom
  and nothing has needed it. Report back: keep / drop.
