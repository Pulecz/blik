# 0008 - a media library organizer image-backend use case; O-2 + O-3 resolved; G'MIC plugin example

- Date: 2026-08-27
- Commits / spikes: this commit (docs only); a private note; a media library organizer/docs/blik-request.md
  (filed into a media library organizer)
- DESIGN refs: section 4 (Source), 7 (deferred sweep), 10 (log), 11 (O-2/O-3 resolved,
  O-11), 12 (G'MIC + bidirectional IPC)

## What + why
Studied a SECOND, real use-case - blik as a media library organizer's fast image backend - and used it to resolve
two open questions + sharpen the core. Also answered the owner's "one cool .wasm plugin"
(G'MIC) and filed a cross-project request to a media library organizer.

- a media library organizer (the owner's self-hosted library server) drives a local mpv for image slideshows via
  spawn + a per-instance Unix JSON socket. Packed images have NO local file - they are
  `/blob/<blake3>` HTTP URLs with a bearer header. a media library organizer loads the whole playlist EAGERLY
  with no mpv prefetch, so hitting "next" onto a 10MB image stalls ~1-2s. That stall is
  blik's whole reason to exist as a media library organizer's image backend.
- This forced three concrete sharpenings of blik's design:
  1. a SOURCE abstraction (blik-core section 4): the decoder input is not only a filesystem
     path but file | HTTP(S)+headers | bytes | fd | stdin. Designed in from day 0 because it
     shapes the Decoder input.
  2. O-3 resolved: single-instance is an OPTIONAL default; blik MUST also run N independent
     instances each with its own IPC socket; and the IPC is a BIDIRECTIONAL remote-control
     protocol (commands in / events out) - fully specced by a media library organizer's mpv control surface.
  3. blik's client-side N-ahead prefetch (already in the design) is VALIDATED as the
     cross-use-case bet.
- O-2 resolved WITHOUT the processing sweep: native-first hybrid - common ops via Rust
  crates (image, fast_image_resize, oxipng, mozjpeg, webp/ravif) so blik is a self-contained
  binary; the long tail is optional user-configured shell-out via the Tier-1 hook (argv, no
  shell). The ImageMagick/G'MIC lean sweep is deferred until feature-selection - it would
  only refine the long-tail list.
- Extensibility: G'MIC is now section 12's headline WASM example - gmic-qt's 500+ filters as
  one sandboxed gmic.wasm, so blik-core never grows a filter engine yet users get the whole
  library on demand.
- Filed a media library organizer/docs/blik-request.md: how a media library organizer can make blik fast (server-side fit-to-viewport
  renditions = the biggest win; a rich manifest with dims + thumbhash; Range/progressive; a
  prewarm hint; a local co-located fast path; the shared bidirectional protocol), the
  reciprocal contract, and the "blik as a media library organizer's Wayland desktop cull/view client" idea.

## Concepts explained
- Why a Source abstraction matters: most viewers assume "an image = a file path." a media library organizer
  proves that's wrong for a real consumer (its images live inside packfiles, served over
  HTTP). Making the decoder take a Source (path OR url+headers OR bytes OR fd) from day 0
  costs little and unlocks the a media library organizer backend, stdin pipelines, and clipboard/bytes later.
- Bidirectional IPC: blik must not only ACCEPT commands (next/prev/goto) but EMIT events
  (which item is showing, which action key was pressed) - otherwise an embedder like a media library organizer
  can't record ratings/marks/views for images. mpv gives this via observe_property +
  client-message; blik must match it.

## Key files walked
- reference-less: a media library organizer was read via a scout (internal/mpv, internal/web/mpv.go,
  DESIGN/UI_UX). Wrote a private note (frozen use-case study) + a media library organizer/docs/blik-request.md
  (in a media library organizer, left for the a media library organizer effort to commit). Amended DESIGN (sections 4, 7, 10,
  11, 12) + ROADMAP (a media library organizer integration under v0.5+).

## Assumptions + risks (the postmortem ledger)
- Assumed: the Source abstraction + bidirectional IPC are the right day-0 seams for the a media library organizer
  backend. Would break if: a media library organizer prefers a totally different transport (embed a lib - it
  deliberately avoided that for mpv). DESIGN bet: match a media library organizer's existing spawn+socket model;
  the request doc lets a media library organizer counter-propose.
- Assumed: native-first hybrid (O-2) is right without the processing sweep. Would break if:
  users need many exotic ops blik can't do natively. DESIGN bet: the shell-out long tail
  covers it; the sweep refines it later.
- Assumed: G'MIC compiles to usable WASM. It has emscripten/WASM builds (web demos); confirm
  at build time. This is a post-v1 example, so low risk now.

## How to verify
- a private note committed + frozen; DESIGN has the Source abstraction, O-2 + O-3
  RESOLVED, O-11, and the G'MIC example + bidirectional-IPC spec in section 12; ROADMAP has
  the a media library organizer integration; a media library organizer/docs/ blik-request.md exists in the a media library organizer tree (uncommitted
  there). `make ascii-check` clean.

## Open questions
- O-11 (in-player overlay). The a media library organizer effort's response to blik-request.md (which asks are
  cheap wins). The v0.1 app build plan is the next real step; the ImageMagick/G'MIC lean
  sweep is deferred to feature-time.
