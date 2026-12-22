# 0385 - 0.6.116 built and checked; h160 folded into h161 (D-341 batch C)

- **Date:** 2026-11-24
- **Commits:** 2dbe1b1 (the bump), 3a6ca6f (the fuzz lock), this entry's commit (the replay's
  routes, three suite fixes, chrome's budget)
- **Tier:** 2 (the replay script's new routes; the release itself is tier 1)
- **Decisions:** D-341 R13 (a batch never waits for the previous owner test), D-297, D-343
- **Done when:** the package built with its check(); installed-test green on it; h161's routes, the
  scripted one and a minimal one, CHECK ok on it; the owner's h161 and the tag still to come.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
0.6.116 carries batch C, the command palette (T-332, journal 0384). 0.6.115 was built but
never installed, so its owner test h160 moves into h161 unchanged as steps 1-6 (R13). h160
already held h159's steps. h161's step 7 is the palette: `:` opens it, `rot` narrows the rows,
a digit goes to a picture, `theme black` switches the theme, a dimmed compare row gives its
reason, ctrl+p opens the same box, Esc closes it and blik stays open, and `:` works in the
grid too. 0.6.115 stays untagged.

The step asks the owner whether the area around the picture turned black. Before that question
went in, the replay measured the difference on the rig's screen. The canvas pixel goes from
(32, 32, 36) to (0, 0, 0), a step of 32 levels. On 2026-11-11 an on / off difference went to the
owner unmeasured and could not be told apart by eye (POSTMORTEM 2026-11-11).

The release run of the suites found three misses. None was in the shipped binary's behaviour,
so the package stands as built:
- **plugin-test's TG check read the old line.** T-332 put the command's id first in every
  refusal (D-343), so ctrl+right outside the time order now says `group_next: in the time
  order only ...`. The check still waited for `time groups`. Journal 0384 named the new form,
  and the media library organizer's handoff carries it. This suite was not run while T-332
  was built, so the miss showed only here.
- **chrome-test passed every check but took 24 s against its 23 s budget.** T-332 added 20
  palette checks and never measured the suite's time again. The global rule is that a suite's
  budget is measured whenever a part is added, and it was not. desktop's row is now 30 s: this
  run's 24 s beside the other lanes, +25 %, the lane rule of D-314. testpc's row is still 23 s,
  from its own run of T-307. Its next fleet run measures it, and a FAIL there is the same miss.
- **video-test's T-196 check raced, 1 of 4 rigs.** It sets the window fullscreen through
  sway, then presses f, and f should leave fullscreen. blik tells libmpv the window's state
  through its calls thread (T-264). The check waited for two window frames after the
  configure, which is no proof that libmpv heard. On the loaded rig, f reached libmpv first.
  libmpv cycled its own `fullscreen` from no to yes, and the window stayed. On a video, a
  socket `get` of a property blik does not own goes to the core (D-307) and queues behind
  blik's own set. So the check now presses f once the core itself reads `fullscreen` as yes.
  blik's code is unchanged since 0.6.113 (T-196, journal 0253). A user meets the race only
  with f pressed inside the calls thread's delay after sway's fullscreen. How long that delay
  runs under load is not measured (UNVERIFIED).

## Key files walked
- `scripts/route-replay.py`: A7 (the palette in h161's order, the canvas measured), and
  route B's palette from the grid (ctrl+p first, a dimmed row, a digit on the filtered list).
- `scripts/plugin-test.py`: TG waits for `group_next: in the time order only`.
- `scripts/video-test.py`: `fullscreen_part` waits for the core's `fullscreen` over the socket.
- `scripts/suite-budgets.txt`: desktop chrome 30.
- `h161.sh` (gitignored), H-161 in TODO_human.md, `image_viewer_organizator_handoff.md` in the
  media library organizer's repo.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** blik's calls thread answers a socket's `get` after any `set` queued before it.
  **Would break if:** the gets went through another queue than the sets. Then the check could
  read yes before libmpv's state changed, and the race comes back as a rare FAIL. **DESIGN
  bet:** D-307, T-264.
- **Assumed:** 30 s holds chrome-test on desktop with the palette. **Would break if:** the lanes'
  load on the box grows. Then the suite FAILs on its budget, never on a check. **DESIGN bet:**
  D-294.

## How to verify
- `just build`: check() 721 passed; namcap on the package lists the same dlopened libraries as
  before; the extraction holds usr/bin/blik (sha256 bce088f17ec15f30...) and
  usr/lib/blik/libblik_jxl.so (47cbd4cb67e433a2...).
- `sh scripts/installed-test.sh bench/scratch/pkg-0.6.116/usr/bin/blik` on desktop: video 427 of
  428 (the T-196 race), plugin 127 of 128 (TG), chrome 89 of 89 in 24 s of 23. After the fixes,
  on the same binary: `PARTS=fullscreen` 2 of 2, twice; plugin-test 128 of 128 plus its 23
  timing checks.
- `BLIK=bench/scratch/pkg-0.6.116/usr/bin/blik python -I scripts/route-replay.py`: 61 of 61.
  That covers A1-A7 and route B with the palette.
- After the owner's install: `sha256sum /usr/bin/blik /usr/lib/blik/libblik_jxl.so` against the
  extraction's hashes above.
