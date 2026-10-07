# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

## Run now
- **H-22** (2026-10-07, unblocks every cargo run: makepkg, `make test`) Put Arch's `rust`
  back. `pacman -S cargo-hack` (the LLM's advice, unchecked) pulled `rustup`, which replaced
  `rust`; cargo now says "no installed toolchains". cargo-hack is dropped for a plain
  script, so it can go:
  ```
  sudo pacman -R cargo-hack
  sudo pacman -S rust
  cargo --version
  ```
  `pacman -S rust` asks "Remove rustup?" - answer y. Report back: the `cargo --version`
  line (expected cargo 1.99.0).

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands. Question: may blik sessions use ssh to it (exarch's key is authorized for
  exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
