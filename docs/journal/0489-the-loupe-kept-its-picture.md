# 0489 - The loupe keeps the full picture; look runs in two halves

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-414, D-258
- **Done when:** a 17.7 MP picture under the loupe is decoded in full once, and the look suite stays under 30 s.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
**The loupe never stopped reading.** On a camera picture it switched between the colour and "reading the picture ..."
about ten times a second, and one processor core decoded the same file over and over, 80 ms each. blik keeps
a picture in the cache at the window's size and gets the full one only when asked. When the full one came, the
window took it, the cache then went back to the small copy (70 MB of the 256 are better spent on the next
pictures), and the loupe, looking into the cache on its next frame, asked again.

The loupe now holds the full picture itself while it is on, one picture at a time. It goes when the loupe goes, when
another picture shows, and when blik changes the file.

**How it was found.** By looking at the screenshots of the release's own proof. The suite's test picture is 4 MP:
small enough that the cache keeps it whole, so the fault never came. The new check uses the 17.7 MP public pictures.

**The look suite in two halves.** It grew from six parts to eleven and from 15 s to 38 s one after another. Its
parts do not need each other, so the suite runs itself twice, side by side, each half in its own rig.

## Concepts explained (Rust / Wayland / GPU / terminal)
- `Arc<Frames>`: a shared handle on the decoded picture. Keeping it copies nothing; the pixels stay in memory until
  the last holder lets go. So the loupe costs no copy, only that the 70 MB stay while it is on.

## Key files walked
- `crates/blik/src/loupe.rs` - `App::loupe_picture` - the full picture: from the cache, kept, or asked for once.
- `scripts/look-test.py` - `HALVES`, `lanes` - the two halves and the one count for both.
- `scripts/route-replay.py` - `route_h187` - the owner's script, replayed in its order and in another.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 70 MB more while the loupe is on is no trouble. **Would break if:** pictures of 200 MP (800 MB each).
- **Assumed:** only `after_disk_edit` and the cull's `invalidated_ids` change a shown file's bytes. **Would break
  if:** another program rewrites the file while the loupe is on: it shows the old pixels until the next picture.

## How to verify
`LOOK=loupe just look-test`; `ROUTES=h187 python -I scripts/route-replay.py` with `BLIK=`.
