# 0049 - The batch cut list ruled: v0.7.0 set, nothing cut, organize in place

- **Date:** 2026-10-07
- **Commits:** this commit; research 8414e05
- **Tier:** 2 (decide-session, docs only)
- **Decisions:** D-064, D-065, D-066, D-067, D-068 (amends D-054)
- **Done when:** T-006's line - one PROPOSED line per use in a RESEARCH file, owner-ruled in
  DESIGN.

> No code changed.

## What + why
T-006 asked how the established tools handle each of the owner's batch uses, what blik would
build each one from, and what it costs. The answer is RESEARCH_batch-uses.md: 22 uses
ranked, each with a PROPOSED line. The owner ruled it the same day.

**v0.7.0 (D-064).** Ten uses, all built from things blik already links: shrink for the web
(with a size budget and a fill-to-aspect mode), convert, rename by capture date, sort into
date folders, strip metadata, auto-orient, an integrity check and folder stats. The check
needs spike S12 first: some JPEG decoders quietly pad a truncated file with grey instead of
reporting it, and a check built on such a decoder would call damaged files fine.

**Nothing cut (D-065).** The owner kept every other use. They follow v0.7.0 as v0.7.x slices
(T-034..T-041); to-sRGB waits for the colour-management work in v0.9 because it is the same
machinery.

**Two kinds of batch command (D-066).** D-054 said a batch writes into `-o DIR` and never
touches its sources. That is right for commands that PRODUCE new files (shrink, convert,
strip). It cannot be right for commands that ORGANIZE (rename by date, date folders): moving
the sources is their whole job. The owner chose: these print what they would do, act only
with `--apply`, never overwrite, take companion files along, and write an undo log that
`blik undo LOG` reverses - the batch counterpart of the `u` key.

**Defaults (D-067).** Output keeps all metadata; GPS or other groups can be stripped by
config or flag. Renames use `20261007_143205`-style names; files with no capture date are
skipped and counted rather than guessed from the file time (copies and downloads get fresh
file times). An animated GIF converted to a still format is refused unless asked for the
first frame - fail loudly, not silently drop the animation.

**Native, hook, licence (D-068).** The research proposed two things the owner corrected.
Lossy and animated WebP are wanted: they go native through libwebp in the full tier - the
package the owner installs - and only lean or pure-Rust builds lack them. PNG squeeze goes
native through the oxipng crate, as D-014 already said; the research had proposed shelling
out to the oxipng program instead, which the owner turned down. JPEG XL is different: the
good Rust bindings are GPL, and blik is MIT / Apache, so recompression runs the installed
`cjxl` program (the first "hook"). The owner's question exposed a gap in the research: blik
cannot show a .jxl file today, so a recompress command alone would turn an archive into
files blik itself cannot open. JPEG XL viewing (jxl-oxide, pure Rust) comes with it.

## Concepts explained
- **Produce vs organize.** A produce command reads sources and writes new files elsewhere; a
  mistake costs a deleted output folder. An organize command changes the sources themselves;
  a mistake costs the owner's folder layout, hence the dry run and the log.
- **Argv hook.** blik starts an external program with a fixed argument list - no shell, so a
  filename with spaces or `;` is just a filename. The program writes a temp file; blik then
  does the rename, so D-019 (never overwrite) still holds.
- **Copyleft.** A GPL / AGPL library linked into blik would make the whole binary GPL.
  Calling a separate program does not.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the pure-Rust decoders and libjpeg-turbo can be made to report truncation.
  **Would break if:** S12 shows a decoder pads silently with no warning hook - `blik check`
  then needs a second decoder or its own JPEG marker scan. **DESIGN bet:** D-064.
- **Assumed:** the libwebp binding links the system libwebp, not a bundled copy. **Would
  break if:** the crate only builds its own copy - then namcap and the PKGBUILD depends
  change shape (D-062 says namcap the package then). **DESIGN bet:** D-068.
- **Assumed:** an undo log replayed later still finds the files where `--apply` left them.
  **Would break if:** the owner moves them in between - the undo must refuse per file and
  count, never guess. **DESIGN bet:** D-066.

## How to verify
- DESIGN ledger D-064..D-068 and the sec 5 "CLI / batch" lines; TASKS T-031..T-041; ROADMAP
  v0.7; spikes/README S12; RESEARCH_batch-uses.md "Owner ruling".
