# 0127 - 0.6.28 tagged (H-52 with a media library organizer); the progress bar, the WASM spike, the order

- **Date:** 2026-10-11
- **Commits:** this commit (docs only); tag v0.6.28 on 3671a9c
- **Tier:** 1 (rulings recorded, a handoff applied)
- **Decisions:** D-138 (slideshow progress bar), D-139 (the order, spike S19, IPC timings)
- **Tag:** v0.6.28

> Plain English for an owner who does not read Rust fluently.

## What + why
Your H-52 run of the 0.6.28 package: both headless tests passed against the installed blik
(IPC 108 of 108, compare 36 of 36), compare on a copy of your photos "All good, good job"
(the hint sits above the strips now), the copy had every photo back after `u`, and a media library organizer
with blik "y". In a media library organizer's H-38 the same evening: "yes, works, epicly fast, mpv can get
stuffed" and "j, tab, rating, and n works perfectly". v0.6.28 is tagged on 3671a9c. That
closes T-063, T-074 and T-051 on the package as well as headless.

A slip, owned: h52.sh asked you to try `c` in a media library organizer. `c` is a media library organizer's marker key, and markers
are for videos only ("we don't make markers for pictures remember?"). I copied a media library organizer's key
list into a picture test without asking what each key does there. a media library organizer has since stopped
binding `c` on picture lists (a media library organizer 91c8119), so blik's own `c` (arm cull) works inside an
a media library organizer session again; DESIGN 16's list of a media library organizer's keys drops it.

a media library organizer's handoff asked for a slideshow progress bar like your mpv's (uosc's thin line,
`progress=windowed`, 2 px). You put it inside T-065 (D-138): it fills over the picture's
time, stands still on pause and resumes from there, restarts on a manual next / previous,
and hides without a slideshow. It shows when blik is windowed by default, as in your uosc;
a media library organizer starts blik tiled, so you see it there. `fullscreen`, `always` and `never` are the
other settings. It repaints at most 30 times a second and only while it shows, so an idle
blik stays at 0 % CPU.

Your order (D-139): the old rows first, then new ones. That is T-064 https now, T-065
collage, slideshow and the bar, T-070 spike S17 (video), then the new spike S19 (T-077): a
pixel filter compiled to WebAssembly, run under wasmtime and wasmi, against the same filter
built into blik. "Both" for the ms hunt: T-067 gains blik's own IPC timings, and a media library organizer's plan
joins when its handoff comes (a handoff to a media library organizer says what blik will measure).

## Concepts explained
- **wasmtime and wasmi.** Two ways to run a WebAssembly plugin. wasmtime compiles the plugin
  to machine code when it loads (fast to run, heavy to ship); wasmi interprets it (small,
  slower). S19 measures both on one 24 MP frame, so the ruling rests on numbers.
- **Why only a spike now.** D-016 and D-128 keep the plugin runtime after 1.0. A spike
  writes no app code (the spike gate), so it can run any time and its result is what you
  rule on.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** `windowed` as the bar's default fits how you use blik from a media library organizer. **Would
  break if:** you watch a media library organizer slideshows fullscreen; then `always` is the setting.
  **DESIGN bet:** D-138.
- **Assumed:** a 30-a-second repaint is smooth enough for a 2 px line. **Would break if:**
  the steps show on a wide screen; T-065's CPU sample decides.

## How to verify
`git tag -l v0.6.28`; DESIGN 16's progress bar bullet; TASKS rows T-065, T-067, T-077.
