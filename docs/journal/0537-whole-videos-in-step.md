# 0537 - Whole videos play in step, by time (T-530, D-442)

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-442

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The media library organizer wants to show two to six copies of one video beside each other, so that a person can say which
copy to keep. blik's clip screens could already step clips together, but by frame *number*: picture 500 of a 25-a-second
copy is second 20, picture 500 of a 50-a-second copy is second 10.

Now the first video of the screen says the moment, and every other one shows its own picture at that moment.

## How it is built
**One small type does the arithmetic.** `Pace` holds two rates and an offset and answers "the reference is at picture `k`:
which picture is that in this copy?". The old way is the same type with both rates equal, so there is one path through the
code and not two.

**Asking for a picture that does not exist.** A copy with uneven times has no picture at every moment. mpv then shows the
next one. The code waited for the exact picture and would have waited forever, so now it notices "the jump has ended, and I
stand somewhere else" and takes that as the answer for this one operation.

**Two clocks.** A player with sound follows the sound card, one without follows the computer. They are off by thousandths of
a second a minute. blik watches the difference and lets a copy run a little faster or slower until it is back. The middle of
one second's values is taken, not one value: a single reading jitters by a whole screen refresh.

## What went wrong on the way
- An empty label before an offset (`path<TAB><TAB>2.5`) lost its tab, because the label was trimmed before it was split. A
  unit test caught it.
- With tiles open the new socket command went to the focused video's mpv, which said "invalid parameter". The list of
  commands blik keeps for itself is written in two places, and neither knew the new one.
- The test's uneven clip had lost its *first* picture, and mpv counts from a file's first picture: every number was one off.
  Ten minutes of looking at blik for a fault of the clip. Asking mpv alone about the same file settled it.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** `container-fps` is the video's real rate. **Would break if:** a file says 25 and holds 50: its steps would be
  counted wrongly, its moments still right to 1/25 s.
- **Assumed:** the copies start at the same content unless the list says otherwise. blik does not look for the offset itself.
- A copy too heavy for the machine cannot catch up at 5 % and stays behind; it drops pictures as mpv alone does.

## How to verify
`PARTS=cliptime just video-test` (13 checks), `PARTS=clipsync just video-test` for the way by frame, `cargo test -p blik-core
clip_screens`.
