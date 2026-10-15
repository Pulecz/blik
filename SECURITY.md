# Security policy

blik opens image files from anywhere (a crafted image is the attack), fetches http(s)
pictures, listens on a local control socket and runs WASM plugins, so a vulnerability in it
can hurt someone who only opened a file or a page. Report one privately first; the fix
ships, then the details are published.

## How to report
- GitHub: the mirror's Security tab, "Report a vulnerability" (the mirror's address comes with
  the first public push, T-069).

Include what you found, how to reproduce it (a file or a request that triggers it), and which
version (`blik --version`).

## What happens next
- A reply that the report was seen; no fix time is promised. The code was vibecoded and may be
  dangerous by design (see the README's first block).
- The fix lands with a commit message that does not carry the recipe; a release follows.
- About a week after the release the details are published as an advisory, crediting you unless
  you ask not to be named.

Please do not publish the details before the advisory, or 90 days after your report, whichever
comes first.
