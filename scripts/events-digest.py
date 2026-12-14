#!/usr/bin/env python
"""T-400 (D-381, DESIGN 43.4): blik's event log as numbers, for the session to read.

blik writes ~/.local/state/blik/events.log (T-399): one line per event, of numbers and blik's own
words only. This prints a summary per day, or with `--at HH:MM` the lines within 2 minutes of that
time. Two guards keep any other text out of the output:
- each line is parsed against the log's own shape: a known event, known keys, and each value a
  number, a version, a source place (`main.rs:12`) or a word of blik's own lists; a line that
  fails is only counted (`refused N`), never printed;
- every printed line passes `guard`: a token that is not a number, a date, a time, a word of the
  digest's vocabulary or one of the log's values stops the run with nothing printed (exit 2).
`--selftest` plants a path, a name and a URL in every line kind and checks none is printed.

usage: python -I scripts/events-digest.py [--day YYYY-MM-DD] [--at HH:MM] [--file LOG]... | --selftest
  --day   one day (default: every day in the log, oldest first)
  --at    the lines within 2 minutes of HH:MM (on --day, default the newest day)
  --file  a log (default blik's state folder's events.log.1 and events.log, in that order)
"""

import argparse
import os
import re
import statistics
import sys
from collections import Counter, defaultdict
from pathlib import Path

LINE = re.compile(r"^([0-9]{4}-[0-9]{2}-[0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2}) pid=([0-9]{1,10}) ([a-z_]{1,16})((?: [a-z_]{1,16}=[^ ]{1,40})*)$")
NUMBER = re.compile(r"^-?[0-9]+(\.[0-9]+)?$")
VERSION = re.compile(r"^[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,4}$")
PLACE = re.compile(r"^[a-z0-9_]{1,24}\.rs:[0-9]{1,6}$")
DATE = re.compile(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}$")
CLOCK = re.compile(r"^[0-9]{2}:[0-9]{2}(:[0-9]{2})?$")
FORMATS = {"jpeg", "png", "webp", "gif", "heif", "avif", "jxl", "tiff", "bmp", "svg", "raw", "book",
           "none", "other", "url"}
CODECS = {"h264", "hevc", "av1", "vp9", "vp8", "mpeg2", "mpeg4", "prores", "mjpeg", "theora", "vc1",
          "rv", "none", "other"}
KINDS = {"viewer", "tile", "cell"}
SCREENS = {"view", "grid", "tiles", "collage", "compare", "strip"}
# each event's keys and what each value may be
NUM, VER, AT = "num", "ver", "at"
EVENTS = {
    "start": {"ms": NUM, "v": VER},
    "shown": {"ms": NUM, "fmt": FORMATS, "mp": NUM, "ahead": NUM, "first": NUM},
    "video": {"kind": KINDS, "ms": NUM, "codec": CODECS, "h": NUM},
    "video_end": {"kind": KINDS, "drops": NUM},
    "stall": {"ms": NUM, "screen": SCREENS},
    "minute": {"paints": NUM, "rss_mb": NUM, "cpu": NUM},
    "quit": {"ms": NUM, "close_ms": NUM, "ipc_ms": NUM},
    "panic": {"at": AT},
}
VOCAB = {
    "events", "digest", "of", "lines", "refused", "starts", "ms", "median", "p95", "shown", "ahead",
    "first", "video", "drops", "stalls", "worst", "by", "screen", "minutes", "rss", "peak", "mb",
    "cpu", "max", "quits", "panics", "none", "at", "within", "2", "no", "lines", "versions", "pids",
    "paints", "per", "minute", "files", "-", "x", "=", "pid",
}
VOCAB |= FORMATS | CODECS | KINDS | SCREENS | set(EVENTS) | {k for ks in EVENTS.values() for k in ks}


class Leak(Exception):
    pass


def value_ok(kind, v):
    if kind == NUM:
        return bool(NUMBER.match(v))
    if kind == VER:
        return bool(VERSION.match(v))
    if kind == AT:
        return bool(PLACE.match(v))
    return v in kind


def parse(text):
    """(events, refused): each event (date, seconds of the day, pid, name, {key: value}); a line of any
    other shape is only counted."""
    out, refused = [], 0
    for raw in text.splitlines():
        m = LINE.match(raw)
        keys = EVENTS.get(m.group(6)) if m else None
        if keys is None:
            refused += 1
            continue
        fields = {}
        for kv in m.group(7).split():
            k, _, v = kv.partition("=")
            if k not in keys or k in fields or not value_ok(keys[k], v):
                fields = None
                break
            fields[k] = v
        if fields is None:
            refused += 1
            continue
        secs = int(m.group(2)) * 3600 + int(m.group(3)) * 60 + int(m.group(4))
        out.append((m.group(1), secs, int(m.group(5)), m.group(6), fields))
    return out, refused


def guard(line):
    """The line as printed, or Leak: numbers, dates, times, vocabulary and the log's own values."""
    for tok in line.replace(",", " ").replace("(", " ").replace(")", " ").replace("=", " = ").split():
        tok = tok.rstrip(":")
        if (tok in VOCAB or NUMBER.match(tok) or VERSION.match(tok) or PLACE.match(tok)
                or DATE.match(tok) or CLOCK.match(tok)):
            continue
        raise Leak(f"token outside the vocabulary ({len(tok)} characters)")
    return line


def med(xs):
    return f"{statistics.median(xs):.0f}" if xs else "-"


def p95(xs):
    if not xs:
        return "-"
    s = sorted(xs)
    return f"{s[min(len(s) - 1, int(0.95 * len(s)))]:.0f}"


def num(d, k):
    return float(d[k]) if k in d else None


def day_lines(day, evs, refused):
    by = defaultdict(list)
    for e in evs:
        by[e[3]].append(e[4])
    lines = [f"events digest of {day} ({len(evs)} lines, refused {refused}, "
             f"pids {len({e[2] for e in evs})})"]
    starts = by["start"]
    vers = sorted({d["v"] for d in starts if "v" in d})
    lines.append(f"starts {len(starts)}, ms median {med([num(d, 'ms') for d in starts if 'ms' in d])}"
                 + (f", versions {' '.join(vers)}" if vers else ""))
    shown = [d for d in by["shown"] if "first" not in d]
    for fmt in sorted({d.get("fmt", "none") for d in shown}):
        group = [d for d in shown if d.get("fmt", "none") == fmt]
        ms = [num(d, "ms") for d in group if "ms" in d]
        ahead = [num(d, "ahead") for d in group if "ahead" in d]
        lines.append(f"shown {fmt} {len(group)}, ms median {med(ms)} p95 {p95(ms)}, "
                     f"ahead {sum(ahead) / len(ahead):.2f}" if ahead else
                     f"shown {fmt} {len(group)}, ms median {med(ms)} p95 {p95(ms)}")
    first = [num(d, "ms") for d in by["shown"] if "first" in d and "ms" in d]
    if first:
        lines.append(f"shown first {len(first)}, ms median {med(first)}")
    vids = by["video"]
    for key in sorted({(d.get("kind", "viewer"), d.get("codec", "none"), d.get("h", "0")) for d in vids}):
        group = [d for d in vids if (d.get("kind", "viewer"), d.get("codec", "none"), d.get("h", "0")) == key]
        ms = [num(d, "ms") for d in group if "ms" in d]
        lines.append(f"video {key[0]} {key[1]} {key[2]} {len(group)}, ms median {med(ms)} p95 {p95(ms)}")
    for kind in sorted({d.get("kind", "viewer") for d in by["video_end"]}):
        drops = [num(d, "drops") for d in by["video_end"] if d.get("kind", "viewer") == kind and "drops" in d]
        lines.append(f"video_end {kind} {len(drops)}, drops {sum(drops):.0f}, worst {max(drops, default=0):.0f}")
    stalls = by["stall"]
    if stalls:
        per = Counter(d.get("screen", "view") for d in stalls)
        lines.append(f"stalls {len(stalls)}, worst {max(num(d, 'ms') for d in stalls):.0f} ms, by screen "
                     + " ".join(f"{s} {n}" for s, n in sorted(per.items())))
    else:
        lines.append("stalls 0")
    mins = by["minute"]
    if mins:
        rss = [num(d, "rss_mb") for d in mins if "rss_mb" in d]
        cpu = [num(d, "cpu") for d in mins if "cpu" in d]
        lines.append(f"minutes {len(mins)}, rss peak {max(rss, default=0):.0f} mb, cpu median "
                     f"{statistics.median(cpu) if cpu else 0:.1f} max {max(cpu, default=0):.1f}")
    quits = [num(d, "ms") for d in by["quit"] if "ms" in d]
    # T-415 (0.6.134): the viewer core's close and the socket's shutdown, where a slow quit waited
    closes = [num(d, "close_ms") for d in by["quit"] if "close_ms" in d]
    ipcs = [num(d, "ipc_ms") for d in by["quit"] if "ipc_ms" in d]
    lines.append(f"quits {len(by['quit'])}, ms median {med(quits)} max {max(quits, default=0):.0f}, "
                 f"close_ms max {max(closes, default=0):.0f}, ipc_ms max {max(ipcs, default=0):.0f}")
    panics = Counter(d["at"] for d in by["panic"])
    lines.append("panics " + (" ".join(f"{at} x {n}" for at, n in sorted(panics.items())) or "none"))
    return lines


def at_lines(evs, day, hhmm):
    h, m = (int(x) for x in hhmm.split(":"))
    centre = h * 3600 + m * 60
    near = [e for e in evs if e[0] == day and abs(e[1] - centre) <= 120]
    out = [f"events within 2 minutes of {day} {hhmm}: {len(near)} lines"]
    for d, secs, pid, name, fields in near:
        clock = f"{secs // 3600:02}:{secs % 3600 // 60:02}:{secs % 60:02}"
        out.append(" ".join([clock, f"pid {pid}", name] + [f"{k}={v}" for k, v in fields.items()]))
    return out


def digest(text, day=None, at=None):
    """The printed lines for log `text`; Leak when one would carry a token outside the vocabulary."""
    evs, refused = parse(text)
    days = sorted({e[0] for e in evs})
    if at:
        if not CLOCK.match(at):
            raise SystemExit("--at takes HH:MM")
        lines = at_lines(evs, day or (days[-1] if days else "0000-00-00"), at)
    elif not evs:
        lines = [f"events digest: no lines (refused {refused})"]
    else:
        lines = []
        for d in [day] if day else days:
            lines += day_lines(d, [e for e in evs if e[0] == d], refused)
    return [guard(x) for x in lines]


def selftest():
    good = [
        "2026-11-26T14:30:00 pid=10 start ms=230 v=0.6.131",
        "2026-11-26T14:30:00 pid=10 shown ms=240 fmt=jpeg mp=24.2 ahead=0 first=1",
        "2026-11-26T14:30:01 pid=10 shown ms=12 fmt=jpeg mp=24.2 ahead=1",
        "2026-11-26T14:30:02 pid=10 shown ms=180 fmt=heif mp=12.0 ahead=0",
        "2026-11-26T14:31:00 pid=11 video kind=tile ms=140 codec=hevc h=2160",
        "2026-11-26T14:31:30 pid=11 stall ms=340 screen=tiles",
        "2026-11-26T14:32:00 pid=10 minute paints=900 rss_mb=1200 cpu=12.5",
        "2026-11-26T14:33:00 pid=11 video_end kind=tile drops=3",
        "2026-11-26T14:33:01 pid=10 quit ms=55 close_ms=40 ipc_ms=0",
        "2026-11-26T14:33:02 pid=11 panic at=video.rs:123",
    ]
    planted = ["/home/user/Pictures/holiday-rome.jpg", "holiday-rome", "https://example.org/x.jpg"]
    bad = []
    for p in planted:
        bad += [
            f"2026-11-26T14:30:00 pid=10 start ms=230 v={p}",
            f"2026-11-26T14:30:00 pid=10 shown ms=240 fmt={p} mp=24.2",
            f"2026-11-26T14:31:00 pid=11 video kind=tile ms=140 codec={p} h=2160",
            f"2026-11-26T14:33:00 pid=11 video_end kind={p} drops=3",
            f"2026-11-26T14:31:30 pid=11 stall ms=340 screen={p}",
            f"2026-11-26T14:32:00 pid=10 minute paints={p}",
            f"2026-11-26T14:33:01 pid=10 quit ms=55 path={p}",
            f"2026-11-26T14:33:02 pid=11 panic at={p}",
            f"2026-11-26T14:33:02 pid=11 panic at={p}.rs:12",
            f"{p}",
            f"2026-11-26T14:33:02 pid=11 {p}",
        ]
    fails = []
    out = digest("\n".join(good + bad))
    text = "\n".join(out + digest("\n".join(good + bad), at="14:31"))
    for p in planted + ["Pictures", "example", "someone"]:
        if p in text:
            fails.append(f"a planted string reached the output ({len(p)} characters)")
    checks = [
        (f"refused {len(bad)}" in out[0], "every planted line refused"),
        ("starts 1, ms median 230, versions 0.6.131" in text, "the start line"),
        ("shown jpeg 1, ms median 12 p95 12, ahead 1.00" in text, "shown by format"),
        ("shown first 1, ms median 240" in text, "the first picture apart"),
        ("video tile hevc 2160 1, ms median 140" in text, "video by kind, codec, height"),
        ("stalls 1, worst 340 ms, by screen tiles 1" in text, "stalls"),
        ("rss peak 1200 mb" in text, "minutes"),
        ("panics video.rs:123 x 1" in text, "panics by place"),
        ("quits 1, ms median 55 max 55, close_ms max 40, ipc_ms max 0" in text, "quits with their close (T-415)"),
        ("events within 2 minutes of 2026-11-26 14:31: " in text, "--at"),
    ]
    fails += [f"missing: {what}" for ok, what in checks if not ok]
    # the guard itself: fed what it exists to catch
    for p in planted:
        try:
            guard(f"shown {p} 1")
            fails.append(f"guard passed a planted token ({len(p)} characters)")
        except Leak:
            pass
    for f in fails:
        print(f"selftest FAIL: {f}")
    print(f"selftest {'PASS' if not fails else 'FAIL'}: {len(checks)} checks, {len(planted)} plants in "
          f"{len(bad) // len(planted)} line kinds")
    return 1 if fails else 0


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    ap.add_argument("--day")
    ap.add_argument("--at")
    ap.add_argument("--file", action="append", type=Path)
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    if a.day and not DATE.match(a.day):
        raise SystemExit("--day takes YYYY-MM-DD")
    # blik's own order (config.rs resolve_from): BLIK_STATE_HOME, then $XDG_STATE_HOME/blik, then ~
    state = (Path(os.environ["BLIK_STATE_HOME"]) if os.environ.get("BLIK_STATE_HOME") else
             Path(os.environ.get("XDG_STATE_HOME") or Path.home() / ".local/state") / "blik")
    files = a.file or [state / "events.log.1", state / "events.log"]
    text = "\n".join(f.read_text(errors="replace") for f in files if f.exists())
    try:
        lines = digest(text, a.day, a.at)
    except Leak as e:
        print(f"events-digest: stopped, nothing printed: {e}", file=sys.stderr)
        return 2
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
