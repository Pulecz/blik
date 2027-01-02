# 0608 - blik 0.8.13 against twelve viewers and four players

- **Date:** 2027-01-02
- **Commits:** 05cde0a9 (the bench), and the one after it (the numbers)
- **Tier:** 2
- **Tasks:** T-652 (done), T-654, T-655 (new)
- **Decisions:** D-545 (the numbers go in before the tag)
- **Done when:** both boxes' runs have rows in docs/BENCHMARKS.md, and the README shows testpc's numbers, whichever way they
  came out

> Plain English. bench_kit measured blik beside everybody in one night, on a desktop PC and on an old laptop. The README shows
> it now, with the places where blik is behind. Three faults of our own bench came out on the way and are repaired. blik itself
> did not change.

## What came out
**First:** a camera photo on both PCs, a 12 megapixel photo on testpc, and the grid of 10,000 pictures. **Behind:** a small
photo (ninth of thirteen on testpc), the step from a large photo to a larger one (qView is quicker on both PCs), and memory
(nsxiv and feh take half). As a player blik takes a little more of the processor than mpv, loses the same frames and shows the
first picture sooner.

The small photo says something about blik and not about photos: a start costs about 300 ms of processor time whatever the
picture is. That is T-654.

## Three faults in our bench
**The set that could not start.** T-186 chose `a-1mp.jpg` and `c-24mp.jpg` as the pair of `public-sizes`, because the two before
looked the same on screen. Another file lies between them in name order, and bench.py refuses such a pair, so no run of that set
could start without naming a pair by hand. The pair is `b-12mp.jpg` and `c-24mp.jpg` now. `make-sets.py --selftest-next` looks
at every set that lists its files, and failed on the old pair.

**The clock of the seek.** The bench asks the player to tell when `seeking` changes, and the player answers with the value of
that moment first. On a busy PC this answer came after the seek had begun, and was taken for its end. The clock waits for that
answer now. The test is a made-up player that answers 40 ms late: the old script reads its seek of 120 ms as 38.

**Not proven on z20.** Both scripts ran there on two clips that had read 6 and 22 ms in the night, and both read about a second.
The night was hot and had a screen, this run was cool and had none. One seek of the repaired script took 63 ms where five
others took 950 to 1,300. That is longer than a frame, and no reason is known. T-655 begins with it.

**feh's window.** `viewers.toml` gave feh the window size of the owner's screen on every PC. It asks the PC now. The test
refuses any fixed size in that file.

**The memory the rig asks for.** bench_kit's rig wants 8 GiB free before it starts, and z20 has 8 in all. Its decision D-109
leaves the number to each project, so the video bench asks for half of the memory of the PC, and never more than 8. On the other
PCs nothing changes.

## Assumptions, and what would break them
- **The screen's 57.7 Hz explains the lost frames on testpc:** all players but Celluloid lose the same number. A run on a faster
  screen would show it.
- **Ten runs are enough to rank:** two viewers closer than one frame (17 ms on testpc) are level, whatever the table's order
  says.

## bench_kit KB feedback
The late first answer of `observe_property` can hit every script that times a change through mpv's socket: wait for the first
value before the clock starts.
