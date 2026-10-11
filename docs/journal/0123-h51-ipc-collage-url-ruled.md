# 0123 - H-51 ruled: IPC, the collage and `blik URL`; owner items are self-contained

- **Date:** 2026-10-11
- **Commits:** this commit (docs only)
- **Tier:** decide session (no code)
- **Decisions:** D-132 (IPC), D-133 (collage), D-134 (the HTTP(S) source)
- **Done when:** the three done-whens agreed in chat stand in the ledger and in TASKS; the
  rule about owner items is in CLAUDE.md and TODO_human.

> Plain English for an owner who does not read Rust fluently.

## What + why
H-51 asked you to agree T-063's done-when and pointed at DESIGN 15 for the command list. You
answered: "you write it here and then I decide, terrible approach ... I never want to open
multiple terminals for project just to read what you already wrote". The collage half of the
same item worked because every choice was written out. So the proposal was written out in
chat, and you ruled:
- **IPC (D-132).** blik speaks a subset of mpv's socket protocol, so a media library organizer keeps its socket
  code. The socket exists only when asked (`--input-ipc-server=PATH`, or `[ipc] server =
  "auto"`). The done-when is agreed: a Python script drives every command in the headless
  sway and sees the events in order; two windows never cross; the socket is cleaned up.
- **Collage (D-133).** Four layouts to start (justified, grid, masonry, featured), more
  later; 6 pictures at once, not settled until you have tried it; transitions off by
  default, a fade of 500 ms you can change (to 1000 ms, say). Culling inside a collage waits
  until you have used it (T-072).
- **`blik URL` (D-134).** You asked for `blik "https://..."` like mpv. It is T-064, after
  IPC as ruled: `ureq` with Rust's own TLS (`rustls`) and the system's certificates, a 200
  MB cap, the picture held in memory only, view-only. Saving a copy needs its own design
  first (T-073).
- **The new rule.** Anything you must run or decide is written out in the message itself:
  commands in full, and for a decision the proposal, each option and the done-when. Never a
  pointer to DESIGN or TASKS (CLAUDE.md hard rule, TODO_human's item shape, and the session
  memory).

## Concepts explained
- **Why reuse mpv's protocol.** A protocol is the agreed shape of messages over the socket.
  a media library organizer already has working code that speaks mpv's shape; if blik speaks the same shape, a media library organizer
  only changes which program it starts. A protocol of blik's own would mean a second client
  in a media library organizer.
- **Why `ureq` and not `reqwest`.** Both download over HTTP. `reqwest` brings the tokio
  async runtime, a large dependency built for servers juggling many connections; blik
  fetches one picture at a time from a worker thread, which a small blocking client does
  well. `rustls` does the encryption in Rust, without the system's OpenSSL.

## Key files walked
- `DESIGN.md` - ledger rows D-132..D-134; sections 15 and 16 marked RULED.
- `TASKS.md` - T-063 (next), T-064, T-065 with the agreed done-whens; NEW T-072, T-073.
- `TODO_human.md` - H-51 deleted; the item shape asks for self-contained decision items.
- `CLAUDE.md` - the hard rule "Owner items are self-contained".

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a media library organizer's image path needs nothing beyond the mpv subset. **Would break if:**
  a media library organizer's answer to blik's handoff names a property it relies on (`time-pos`, `loop-file`);
  the subset grows before T-063's code. **DESIGN bet:** D-132.
- **Assumed:** the system's certificate store is what a user expects blik to trust. **Would
  break if:** a self-hosted server with its own certificate authority; then a config key for
  an extra certificate file is a small follow-up. **DESIGN bet:** D-134.

## How to verify
`just docs-check` passes; DESIGN has D-132 to D-134; TASKS shows T-063 as `next`.
