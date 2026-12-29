# 0593 - The Recycle Bin that deletes for good

- **Date:** 2026-12-29
- **Commits:** this commit; comes with 0.8.5
- **Tier:** 2
- **Decisions:** D-522
- **Done when:** T-630: the time of 1,000 files is known, and repaired if it is more than a few seconds

## What + why
T-630 asked how long 1,000 pictures take into the Recycle Bin of Windows. The answer was 20 s, and more than two minutes back
out. While I repaired that I looked at what becomes of a file that the bin does not take. That was the worse fault:

| on Windows 11 | 0.8.4 | now |
|---|---|---|
| 1,000 pictures into the bin | about 20 s (709 to 823 of them in 15 s) | 5.2 s |
| and back with `u` | 0.14 s each, so over 2 minutes | 1.2 s |
| `Delete` with the bin switched off | gone for good, nobody asked, "trashed p1.png (u to undo)" | refused, with the reason |
| `Delete` on a network share | the same | refused |
| a crop on a network share | the picture gone, the crop too, "file kept as is" | refused, the picture stays |
| a file larger than the bin | Windows asks; after a yes, `u` tried that file for ever and reached no older step | refused; such a step goes |

No version with this fault was ever public. The Linux and macOS versions never had it: there the call itself fails.

## Concepts explained (Rust / Wayland / GPU / terminal)
**`IFileOperation`** is what the Explorer deletes with. "Allow undo" in it means "into the bin, if there is one". A share
and most sticks have none, and a person can switch it off. There Windows deletes for good and reports success. Only for a file
larger than the bin does it ask.

## Prior art (cited)
`ds` met the same call a few weeks ago (its journal 0140, part 30): it asks the drive and the registry before, and so does
blik now. New here is the sum of a call's files; `ds` hears of it.

## Design / approach
- **Asked before anything goes** (`recycled::drive::bin_of`): is it a disk that stays, is its bin on, how much does it take.
  No bin, or a file larger than it: an error with the reason, and nothing was touched. An edit then says how to do without a
  trash (`[edit] undo = "memory"`), as it always did on Linux.
- **Many files in one call** (`fileops::trash_all`): a call costs 17 ms, whatever is in it. A hundred at most, of one drive,
  and together half of the bin at most: Windows holds the sum against the bin, and three files of 2 MB with a bin of 3 MB gave
  "An unknown error has occurred", about the first of them.
- **Each file is still told apart** by the note Windows writes for it, now all of a call at once. What a failed call left
  behind goes again alone, so that one bad file does not stop 99 others and has a reason of its own.
- **Its companions go after the picture went**, a call of their own. A picture that stays keeps them.
- **Undo renames the file back** and takes the note away, by the code Linux has.
- **What no trash knows leaves the history.** It was looked for by its old path, and in one trial that brought back an older
  file of the same name.

## Trade-offs
- `Delete` does nothing on a stick or a share. Windows has no place there to put a file. `shift+Delete` deletes for good, as
  everywhere. The other way was a question of our own before each such delete: D-018 has no questions in the way of a cull.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** where the Explorer never wrote the size of a bin, it is a tenth of the first 40 GiB and a twentieth of the
  rest. **Would break if:** Windows counts otherwise; then its own question comes up, and nothing goes without a yes.
- **Assumed:** a disk that calls itself fixed has a bin. **Would break if:** one has none; then the shell deletes for good.
  Not tried: a disk with exFAT on USB, for want of one at that PC.

## How to verify
`just windows-test --part many,bin`: 1,000 files there and back; a bin of 60 MB, a bin switched off, a share, a crop on the
share. Both fail with a step put wrong. The test leaves nothing in the bin of that PC any more; the 1,712 files of earlier
runs are gone from it, the two that were not ours are still there. All 20 parts: 461 steps, 138 s.
On Linux: `cargo test -p blik-core --lib recycled:: cull::`.

## Rust KB feedback
`FOF_ALLOWUNDO` is a wish. A test of a delete looks into the trash, never only at the place where the file was.

