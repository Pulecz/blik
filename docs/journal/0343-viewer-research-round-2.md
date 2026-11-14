# 0343 - Viewer research round 2, slice 2: sixteen viewers read, one task (T-089)

- **Date:** 2026-11-14
- **Commits:** `a05d20a` (Emulsion, oculante), `310382f` (feh, imv, nsxiv, pqiv, swiv, shufti;
  T-291), `9fb6e19` (Geeqie, gThumb, nomacs, vimiv-qt), `da77200` (mcomix, YACReader), `33b79e1`
  (IrfanView, XnView MP), (this) the licence table and the record
- **Tier:** 1 (research docs; no code)
- **Decisions:** none new (D-159 code reuse by licence, D-236 how blik reads a book's page)
- **Done when:** T-089's row: each viewer's RESEARCH file has its `Last verified` and `Changelog`
  updated, SURVEY.md has a table of licences and what may be copied, the findings are filed as
  tasks
- **Tag:** none (no package change)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
T-089 redoes every viewer's research now that blik is GPL-3.0-or-later and may copy code by
licence (D-159). Round 1 described what each viewer does; round 2 reads how, from its source,
for five techniques: big JPEGs (a scaled decode, a progressive display), the JPEG XL and WebP
decoders, tall pictures and tiles, comic archives, and the first paint. Slice 1 (2026-10-13)
did swayimg, qView and Loupe. This slice did the other sixteen:
- from their clones in reference/, each fetched to its newest commit first: Emulsion, oculante,
  feh, imv, nsxiv, pqiv, swiv, shufti, Geeqie, gThumb, nomacs, vimiv-qt, mcomix, YACReader;
- behaviour only, from the vendors' own pages: IrfanView and XnView MP (proprietary).

Each file got a `## Round 2 (2026-11-14, T-089)` section, every claim with a file:line in the
clone (or the page and row), and each cited line was read again before its commit.

What came out:
- **One task, T-291 (S):** imv decodes every JPEG with turbojpeg's fast integer IDCT
  (`TJFLAG_FASTDCT`, reference/imv src/backend_libjpeg.c:49-50); blik's full-size decode uses the
  accurate one. Whether the fast one is faster on this CPU and how far its pixels move is not
  known, so the row measures both before any change, and the change is the owner's ruling.
- **No viewer shows a JPEG pass by pass.** Geeqie draws rows as libjpeg hands them over; the
  others decode whole, then draw. blik's scaled first paint (D-162) already puts a whole picture
  on screen sooner than a row-by-row draw would.
- **Scaled JPEG decodes exist, but only for thumbnails:** Geeqie, gThumb and mcomix ask libjpeg
  (or Pillow) for a scaled decode only when a thumbnail or overview asks a size (Geeqie
  thumb.cc:269 and pan-view.cc:253; gThumb ImageViewer.vala:86 asks none); their shown picture
  and the Qt viewers' (nomacs, vimiv-qt, YACReader) decode at full size. blik's first paint is
  a scaled decode (D-162).
- **Tiles:** only Geeqie renders the visible part in tiles; blik has its own (T-115, D-178).
- **The licence table** in SURVEY.md now has a row for every viewer read: gThumb, nsxiv, swiv
  and mcomix GPL-2.0-or-later, vimiv-qt GPL-3.0-or-later (copy); YACReader GPL-3.0 with no "or
  later" (per case, like qView); IrfanView and XnView MP behaviour only. Geeqie's row now
  counts 60 SPDX files at its newer commit.

## blik's book reads, set against four readers
pqiv's section left this check for here. blik reads page N of a book by opening the archive
again and walking forward to entry N (blik-core archive.rs:541 `read_page`, D-236), so the
read-ahead's workers never share an open archive. The readers read here do it three other
ways:
- pqiv: the same walk, over a copy of the whole archive in memory (backends/archive.c:50,
  :88-95);
- mcomix and Geeqie: the book is extracted to a temporary folder (mcomix file_handler.py:280,
  a solid book in one pass, archive_extractor.py:125-145; Geeqie archives.cc:170-200);
- YACReader: one reader per book, read forward and reopened on a jump back
  (compressed_archive/libarchive/compressed_archive.cpp:70-104), and every page's bytes kept
  in memory from the open on (common/comic.cpp:483-490).

D-236 already weighed the last two and did not take them: a disk copy breaks T-086's "no page
written to disk", and one forward reader serializes the workers. YACReader adds a cost D-236
did not list: the whole book stays in RAM. So D-236 stands, with its written limit (a solid
LZMA1 7z is slow late in the book).

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Fast against accurate IDCT:** a JPEG stores each 8x8 block as frequencies; the inverse DCT
  turns them back into pixels. libjpeg-turbo has an accurate integer version (its default) and a
  fast one (fewer bits, small rounding errors). Which is faster depends on the CPU and is not
  known for this one (UNVERIFIED), which is why T-291 measures before it changes anything.
- **A solid archive:** 7z and rar can compress many files as one stream. Reading file 100 then
  means decoding files 1-99 first. A reader that keeps one stream open pays that once per book;
  one that reopens pays it per page.

## Key files walked
- `RESEARCH_<viewer>.md` (sixteen) - the `## Round 2` sections.
- `SURVEY.md` - "Licences and code reuse (D-159, T-089)".
- `crates/blik-core/src/archive.rs` - `read_page`, for the book read check.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** each clone's newest commit on 2026-11-14 is the code the viewers ship next.
  **Would break if:** a viewer's release branch differs from its default branch; the sections
  name the commit read, so a later read compares against it. **DESIGN bet:** D-159.
- **Assumed:** a technique the vendor pages of IrfanView and XnView MP do not document is not
  one blik can learn from them. **Would break if:** either does a mechanism the change logs
  never name (XnView MP's "LibJpeg" rows fit libjpeg-turbo's versions, UNVERIFIED); the bench
  (B-n) is where their speed is measured, not their docs. **DESIGN bet:** D-159.
- **Assumed:** no reader read here has a cheaper way to read a book's page than D-236's.
  **Would break if:** the owner's books turn out to be solid LZMA1 7z (H-9 said none are).
  **DESIGN bet:** D-236.

## How to verify
- `grep -c '^## Round 2' RESEARCH_*.md`: 1 for each of the nineteen viewer files.
- `grep -n 'Last verified: 2026-11-14' RESEARCH_*.md`: the sixteen of this slice.
- SURVEY.md's licence table: a row for every viewer, each with its evidence line.
