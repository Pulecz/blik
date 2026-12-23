# 0528 - three handoffs, and the first look at an HDR screen

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new; D-435, D-436 and D-173 confirmed

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
**Wide colours on the real monitor (H-200, T-460).** Until now they were proven only on a headless screen that a
preload lets claim HDR. The owner's blind test on the Philips, HDR on, two windows side by side:
- the hidden words were read in the wide window and only there: the colours past sRGB reach the panel;
- the sky had no more stripes in one window than in the other: 8 bits over BT.2020 cost nothing one can see in HDR;
- the wet street at night: the owner picked the window WITHOUT wide colours as the one that looks right, and calls the
  difference slight.

So T-460 is done as built, and its worth is smaller than its row hoped. A profile's extra colours are few in an ordinary
photo. The test showed colours only, no more light: how bright the panel gets (455 nits at its peak, 254 over the
whole screen, by its EDID) played no part in it. That is T-526.

**The volume's bar (H-199, T-524).** It stays at the speaker, the text at the top left. The script asked the owner to
choose between that and mpv's long bar, although D-435 had settled it the day before. A script asks whether a thing
works; what is ruled is not asked again.

**The files for strangers (H-198, T-108).** Agreed. Held against public_release_standard's templates they differ only in
filled placeholders and blik's own additions, but for one thing: three files sent a stranger's agent to
llm_vibecoding_standard, which is not public. Its public name is llm_slop_rules, and the templates say so.

**The handoffs.**
- The standard's 2.37.0: tooling, rules 26, 33, 37 and 45. It also ends what blocked the history rewrite.
- bench_kit 0.4.7 puts labels in place of private names in a run's record itself, so blik's own code for it goes.
- The media library organizer: two new filter words, `subs:` and `audio:`, filed as T-528, and a crash in its reader of
  nested parentheses. blik's filter knows none: a parenthesis is text. A test holds that, with 300,000 characters.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** one blind answer about one photo is no reason to switch the setting off: `auto` shows what the file says.
  **Would break if:** more of the owner's photos look wrong in wide colours. Then the default is the question.

## How to verify
- h193.log: `ANSWER words: l (the wide window: l)`, `photo: r`, `stripes: n`.
- `cargo test -p blik-core query::`, `just bench-test`, `just names-check`.

## Standard feedback
- Helped: rule 24, three handoffs in one night, none lost.
- Hurt: nothing.
- Never applied: rule 37's switch for `claude -p`, no script here calls it.
