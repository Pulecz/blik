# 0499 - the owner's answers on 0.6.147; blik's strip becomes a video's default

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 1
- **Decisions:** D-419

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
**H-194 (one video in two designs):** the strip is right, the lists are right, and `b`: blik's strip is what a video alone
in the window has by default. That goes into 0.6.148 (T-504); 0.6.147 keeps `"uosc"`.

The owner asked what the problem is with mpv's scripts not running, since blik has no scripts of its own. For this owner
there is none: the mpv folder of blik's config is empty, so blik loads no script today and a video has mpv's stock bar.
It matters to a user who put uosc or another script there, and to a program that starts blik with an mpv profile that
loads some: the media library organizer does. Both keep them with `single_ui = "uosc"`, and the release says so.

The second question: the strip's height is not configurable. It is 32 px in the window and 24 px in a tile (T-505).

**H-193 (pictures by hand):** the grey, the strip, the next folder and both loupes are right. One count failed in both of the
owner's runs: the press on the long band never led to a picture. The log shows the pointer going over the whole band, a
plate for each picture, and no press on it. The replay presses and drags there with a virtual pointer and it works, and
the single video's band, the same code, took one press of the owner's. So either the button was not held, since the plates come
without it too, or a real mouse finds something the replay does not. H-195 asks for one click.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the organizer reads its handoff before a user installs 0.6.148. **Would break if:** it does not: a blik it
  starts with a uosc profile shows blik's strip in place of uosc. Nothing stops working.

## How to verify
`h187.log` and `h188.log` hold the answers.

