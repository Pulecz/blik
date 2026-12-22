# 0517 - the filter's words

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-423 (the words follow the media library organizer's)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The filter knew four fixed states. This is the language that replaces them; the bar that uses it comes next.

- `blik_core::query` reads a line such as `coast rating:>=3 -kind:video date:2024..2026` once, and answers for each
  picture.
- **The grammar was taken from the organizer's code**, its own test values are in the tests: `rating:9` is refused
  there and here, `size:1..4gb` is no range (is the 1 a byte?), `date:2024..2026` has both years whole,
  `label:red|blue` gives the second part the first one's key, a `|` standing alone joins its neighbours, a colon
  copied along at the end goes.
- **Three answers, not two.** What a word asks may still be on its way from the disk. Then the answer is "not known",
  and `-` leaves it that. So `-date:2024` never shows a picture for a moment because its date was not read yet, and
  nothing vanishes and comes back.
- **A word that cannot be read filters nothing and says why**, the others go on: `ratng:3` says that there is no such
  word.
- **Only what is asked is read**: a name or `kind:` nothing, `size:` one stat, `res:` a header, `date:` EXIF, `label:`
  the XMP files.
- blik's own: `label:`, `kind:`, `marked:`, and `has:` / `no:` for a rating or a label (the old "labelled" state is
  `has:label`, "no screenshots" is `-kind:screenshot`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a date is the camera's, without EXIF the file's, as under the pictures and in the time order. The
  organizer has no date for such a file, so `date:` finds more here.
- **Assumed:** a rejected picture (-1) is below every star, so `rating:<3` finds it. **Would break if:** someone wants
  it apart; no word names it yet.
- **Left out:** the organizer's parentheses and its `@` and `#`; a word in parentheses is a text in the name here.

## How to verify
`cargo test -p blik-core --lib -- query` (14 tests).
