# blik - POSTMORTEM

One entry per direction that went bad enough to revert, rewrite, or reopen a DESIGN
decision. Input = the assumptions + risks ledgers of the journal entries that bet on the
direction. Output = a DESIGN change (D-nnn superseded / added) so it cannot recur the same
way. Write it while the failure is fresh.

---

## <YYYY-MM-DD> - <short title>

### Trigger / symptom
What went wrong, observed. Exact error text if short.

### Timeline
What happened, in order.

### Root cause
The actual cause, not the symptom.

### Which assumptions broke
Cite the journal ledger bullets that turned out false ("Assumed X. Would break if Y." - and
Y happened), each with the D-nnn it bet on.

### Blast radius / recovery
What was affected, how it was reverted or fixed; the last known-good tag `vX.Y.Z`.

### DESIGN updates
D-nnn rows superseded, D-mmm rows added, sections changed.

### Lessons
Durable takeaways. Candidate hard-rules for CLAUDE.md.

## 2026-10-06 - Every HEIF/AVIF refused for four releases (v0.4.2-v0.6.0)

### Trigger / symptom
The owner's report (T-001, 36 AVIF files): an error on the canvas, an X in the grid. blik's
message: `decode error: heif: bad plane geometry (1200x1500, stride 4800, 7200000 bytes, 8
bpp)`.

### Timeline
- 2026-08-26 S3: HEIF/AVIF decodes via libheif behind the `heif` feature (D-004).
- 2026-08-28 68f3585: a hardening pass adds a geometry guard to the libheif plane copy,
  including "the plane must be 32 bits per pixel". Its commit body says the guard is
  compile-checked only: no heif fixture exists.
- v0.4.2, v0.5.0, v0.5.1, v0.6.0 ship with `--features heif`; no test ran the heif path
  and no release check reported a HEIF/AVIF file (which folders the owner's package tests
  used is UNVERIFIED).
- 2026-10-03 the owner drops the broken files into the repo; 2026-10-06 T-001 reproduces
  it read-only (`blik --selftest`: 36 of 36 FAILED).

### Root cause
libheif-rs 1.1 names two numbers: `bits_per_pixel` is the bits per CHANNEL value (8 for
RGBA8) and `storage_bits_per_pixel` is what one pixel occupies (32). The guard read the
first and expected the second. The stride and the buffer length it also checked were
correct for every file.

### Which assumptions broke
- D-004, journal 0022: "the HEIF geometry guard before the plane copy (compile-checked
  with `--features heif`; no fixture in the tree)" - stated, and accepted as enough. A
  guard's job is to say no; untested, nothing showed it says no to everything.
- D-032, no journal ledger line (the gap itself): package tests were treated as covering
  every decoder; nothing in them names the formats to open.

### Blast radius / recovery
HEIF/AVIF only (JPEG / PNG / GIF / WebP / SVG use other backends): no data touched, the
files were never written. Fixed in journal 0038 (the guard checks storage 32 and 8 per
channel; fixture tests). No known-good tag for HEIF after v0.4.1.

### DESIGN updates
D-051 added (a feature-gated decoder ships with fixture tests that `make test` runs; `make
test` and PKGBUILD check() use the package's feature set). DESIGN sec 4 defect D5.

### Lessons
- Compile-checked is not tested: a feature-gated path needs at least one fixture that runs
  in the default test command (now a CLAUDE.md rule with this entry as its reason).
- Test with the feature set that ships, not the default one.
- A display-free decode pass over one file per format would have caught this in seconds
  (T-022 adds it to the bench set work).
