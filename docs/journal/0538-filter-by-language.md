# 0538 - The filter knows a video's languages (T-528, D-443)

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-443

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
`subs:en` in the filter's line shows the videos with English subtitles, `audio:ja` those with Japanese sound. The media
library organizer has both words, and one habit should serve both programs. So the rules are taken from its code and not
thought up again, and its own test cases stand in blik's test.

The table of languages is written by a small program from the same library the organizer uses: 187 lines, code, other codes,
name. That is why both know that `ger`, `deu` and `German` are one.

## How it is built
blik keeps no database, so it has to look into the files: `ffprobe` reads the head of each one, four at a time, away from the
window. Every fact in the filter has three states: yes, no, and *not known yet*. "Not known" shows the video, and "not" of
"not known" is still "not known". So a list never blinks empty while it is being read.

`Pass`, the piece that runs such readings, asked its reader to be `Copy` (a value the computer may duplicate by copying its
bytes). The reader now carries a shared list of the folders' subtitle files, which cannot be copied like that. `Clone` (make
another one, on purpose) is what was meant all along.

## What went wrong on the way
- Cantonese has no other codes, so its line has an empty field, and the empty text matched it: every subtitle file without a
  language was Cantonese. Four unit tests said so at once.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the languages in the files are stated rightly. Many files say `und` or nothing.
- **Accepted:** a thousand videos take 10 to 25 seconds, again for each list. **Would break if:** somebody filters a library of
  50,000 videos here: that is the organizer's work.
- A file is not trusted to name other files: ffprobe may open nothing but the file itself (`-protocol_whitelist file`).

## How to verify
`cargo test -p blik-core tracks query`; `LOOK=languages just look-test` makes four videos, a broken one and a photo (12 checks).
