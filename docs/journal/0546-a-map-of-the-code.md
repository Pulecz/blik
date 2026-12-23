# 0546 - A map of the code

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-445 (closes T-109, T-532)
- **Done when:** a reader finds the file for a topic from DESIGN section 4, and what the split changed stands in numbers.

## What + why
The five big files are now 183 smaller ones with the rest. That helps only if a reader can find the right one. Two things do it:

- DESIGN section 4 has a table of the places where reading starts, and the few rules that must stay true between them.
- `just code-map` prints every source file with its length and the first sentence of its head comment. `just code-map tiles`
  prints only the lines with that word. It reads the files each time, so it cannot go stale, and it fails when a file has no
  head comment.

The table is short on purpose. A full list in DESIGN would be wrong after the next new file.

The head of `main.rs` still told the story of version 0.2, with keys that have changed since. It now says what the file holds.

**What the split changed** is in `docs/module-map.md`: 25.2 % of the function lines stood in functions over 100 lines, now
14.3 %; 25 functions were over 200 lines, now 11. The code grew by 0.7 %.

**Speed.** 0.6.153 and the new build took turns on testpc, five rounds each, without a screen. A hundred next pictures: 498 ms
both. A playing video: 4.2 % of a core both. The start to the first picture: 56 ms before, 58 ms now, and the rounds of both
overlap (55.9 to 60.0 and 55.9 to 62.2), so five rounds do not tell them apart. One round of the new build dropped 4 frames of
about 300, the nine others none. No step was put back into one piece.

## Decision ledger
- **Assumed:** the first sentence of a head comment says what the file owns. `code-map` checks that there is one, not that it
  is true.
- **Would break it:** a file that takes on a second topic without its head saying so.
- **Not done:** the ten long functions outside the five files (T-533, parked).

