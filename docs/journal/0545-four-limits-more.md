# 0545 - Four limits more

- **Date:** 2026-12-23
- **Commits:** (this and the next three)
- **Tier:** 2
- **Decisions:** D-447, D-448
- **Done when:** each of auditer's four findings of 2026-12-23 has its cause fixed and a test that fails without the fix.

## What + why
auditer read 0.6.148's four fixes again. They hold, and beside them it found four more places where a made-up file or
address gets more than it should. Each has its commit.

### An SVG that asks for more than the machine has (T-534, D-447)
**What was found:** 120 MB of empty elements packed into 122 KB took 2.3 GB. **What lay beside it was worse:** an SVG of 180
bytes ended the whole program. It declares a pattern of 200,000 by 200,000 pixels; the painter asks for 160 GB, gets nothing,
and Rust ends a program whose memory request fails. Another of 468 bytes painted for more than 100 seconds: a line of
10,000 corners with a marker at each, the marker itself 40,000 lines.

The cause is one: an SVG says "again" cheaply (`use`, `marker`, `pattern`, entities, groups in groups), and the library blik
uses makes every copy. It has no limits to set. So blik counts first, in `svg_cost.rs`: once in the text, what all copies
would add up to, and once in the finished tree, how large the layers and patterns are. Both limits grow with
`decode_max_mb`. Measured: the made-up files are refused in under 0.01 s at 19 MB; the heaviest that still draws takes
1.6 GB of the 2 GB allowed. All 34,809 SVG files of this PC give the same result as before, 33 of them broken before too.

### A list that calls itself a video (T-535, D-448)
libmpv looks at what is in a file, not at its name. A text file named `film.mkv` that says "play http://..." is a playlist to
it, and it asks that address. blik's own check looked only at files named `.edl`.

mpv has a switch for it, `access-references`: may a file open other files? It is off now for every player blik starts, and
blik turns it on for two kinds only: an EDL (nothing but other files), after blik has looked at each file it names, and an
address the user gave. What the check looks for: every list libmpv knows is text, and no video starts with 16 characters of
text.

### A HEIC or AVIF without a grid (T-536)
A grid's tiles were decoded under a memory budget (0.6.134), a picture in one piece was not: its real size can be larger than
the one it declares, and libheif allocates it before blik sees it. The budget is now the same call. It is `decode_max_mb`, or
three times the declared picture when that is more, so that nothing which opened before is refused.
The Rust library blik used for this step has no such call, so the step went over to blik's own few lines beside the grid's.

### A login in an address (T-537)
The info panel's Path and the `--verbose` lines printed the address as it was given, `user:password@` included. There are two
functions now: `location()` is for people and has no login in it, `address()` is for programs (libmpv, the socket). A password
with a `/` in it fooled the window's title too: where the login ends cannot be told then, and blik says "picture from the web".

## Assumptions + risks
- **Assumed:** the measured costs (75 bytes an element, 4 for each character of a drawn path) hold for usvg 0.44. **Would
  break if:** resvg is upgraded and its tree grows. Measure again then. **DESIGN bet:** D-447.
- **Not limited:** time. A style sheet of 20,000 rules on 20,000 elements works for 5 s; it holds one worker, not the window.
- **Assumed:** libmpv asks the switch for every kind of list. **Would break if:** a new mpv adds one that does not; the suite's
  `edl` part has a server that counts requests, and mpv alone must send one for each file there. **DESIGN bet:** D-448.
- **Assumed:** libheif counts all it allocates for a picture. **Would break if:** a decoder inside it allocates by itself.
- **Assumed:** whoever asks the socket for `path` gave the address and may see its login. **Would break if:** the socket ever
  answers someone else than the user's own programs.
