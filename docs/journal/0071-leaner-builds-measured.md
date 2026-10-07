# 0071 - What each piece of blik weighs (T-025, before the build tiers)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2 (research)
- **Decisions:** D-086 (measure before tiering); feeds the T-027 ruling (D-059, D-060)
- **Done when:** binary size per variant and per crate, headless RSS, written up with a
  PROPOSED line for the owner.

> Plain English for an owner who does not read Rust fluently.

## What + why
D-059 planned build tiers: a "core" blik without the folder tree, edits, SVG and so on, for
people who want a smaller program. Before cutting the code into optional pieces, the owner
asked to measure what each piece weighs (D-086). The full numbers and the method are in
RESEARCH_leaner-builds.md.

The short answer: blik's own code is under 3 % of its 31 MB binary. The tiers as planned
would save well under a megabyte and double the test paths. The weight is elsewhere:
- **Two free trims, nothing lost:** the image library compiles a dozen formats blik never
  opens (EXR, TGA, ...): 1.6 MB. The SVG renderer carries a text-layout engine although blik
  never gives it fonts, so SVG text does not render anyway: 1.05 MB.
- **AVIF output:** the AV1 encoder behind `convert --to avif` is 3.4 MB. AVIF viewing is
  separate (libheif) and stays.
- **The pure-Rust build is the same size:** the C libraries are shared system libraries, not
  compiled in.
- **Memory:** the same for every variant (153-154 MB headless). Saving memory is a
  GPU-toolkit question (S10 `--no-gpu`, O-7), not a features question.

## Concepts explained
- **Stripped binary.** The program without its symbol names - what the package installs.
  The names are kept for the measurement only, to see which library each piece belongs to.
- **Cargo feature.** A switch at build time that leaves a library out. Every switch is a
  build the tests must cover, which is why only heavy pieces deserve one.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** per-crate symbol sums are close enough with thin LTO (it inlines across
  libraries). **Would break if:** a decision hinged on a crate under ~100 KiB - none does;
  the three findings are whole-binary differences of real builds.

## How to verify
- Recipe in RESEARCH_leaner-builds.md "Method"; the variant sizes reproduce on the measured
  commit.
