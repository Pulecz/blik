# 0545 - Four limits more

- **Date:** 2026-12-23
- **Commits:** (this and the next three)
- **Tier:** 2
- **Decisions:** D-447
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

## Assumptions + risks
- **Assumed:** the measured costs (75 bytes an element, 4 for each character of a drawn path) hold for usvg 0.44. **Would
  break if:** resvg is upgraded and its tree grows. Measure again then. **DESIGN bet:** D-447.
- **Not limited:** time. A style sheet of 20,000 rules on 20,000 elements works for 5 s; it holds one worker, not the window.
