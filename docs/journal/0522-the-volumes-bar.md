# 0522 - the volume's bar comes with a turn of the wheel

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-435 (blik's slider at the speaker, not mpv's bar across the middle)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner: "when moving wheelmouse in video tile the volume scrollbar should appear too, together with the text, mpv
does this too".

A probe turned the wheel one notch in four places on 0.6.149 and took a picture of each. A plain tile and a collage's
cell showed mpv's own bar. A single video and a view tile showed the words "Volume: 98%" alone. That was T-495's
doing: it had turned mpv's bar off there, so that a seek would not draw a second bar over blik's strip, and nobody
thought of the volume, which used the same bar.

- **The slider at the speaker rises for 2 s** after a wheel turn over the video and after a key that changes the
  volume, on all three. The strip comes with it, since the slider stands on it.
- **mpv's bar is off on a plain tile now too**, for the same reason as on a single video: never two bars. A seek by
  key then raises the tile's strip, which it did not before.
- **Which keys?** blik reads mpv's own list of bindings once a start (it did so for the seeks already) and picks those
  that change `volume`. So `input.conf` is followed, and the slider comes also at 0 and at the top, where mpv says its
  words though nothing changes.
- **Two tiles:** the keys can be on one tile and the pointer on another. Each has its strip then.
- A volume the media library organizer sets over the socket raises nothing: nobody at the screen asked for it.

**H-197, the owner's look at 0.6.149:** the cells stay with the pictures at the left (the default), names, tree,
filter, its line and the culling of a burst all "yes". Two counts of the scripts missed, neither blik's fault: in one
of three runs of h190 a folder of the tree was opened before its top was reached, and in h191 the word was typed
without the star.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nobody wants mpv's bar and blik's slider at once. An `osd-bar=yes` in the user's mpv.conf is overruled,
  as on a single video since T-495.
- **Accepted:** a tile lower than 60 pt has no strip, so there the words come alone.
- **Accepted:** a clip screen's tile has no strip either; it keeps mpv's bar.
- **Accepted:** `m` raises nothing; mpv says "Mute: yes" in words and never had a bar for it.

## How to verify
`PARTS=t369,single,mute python -I scripts/video-test.py`: a notch and `9` on each of the three, how long the slider
stays, the volume set over the socket, 0, and the two tiles. `cargo test -p blik --lib -- bound_keys`.
