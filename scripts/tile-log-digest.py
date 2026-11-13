#!/usr/bin/env python
"""T-222: what each blik tile's video did, from the libmpv logs a media library organizer keeps, as numbers only.

a media library organizer starts each blik tile with `--log-file`; the logs sit in ~/.local/state/a media library organizer/players as
`YYYYMMDD-HHMMSS-N-blik-tile.mpv.log`. They hold the owner's file names and URLs, so this prints
only what mpv itself writes in fixed places: times, sizes, codec and pixel format names, module
tags, command and property names, end codes, and blik's own `blik: render` lines. No message text
reaches the output: each value printed comes from a capture of one of mpv's own fixed messages,
of a fixed shape. Every printed line also goes through `guard`, which stops the run (nothing
printed) on a token that is not a number, a size, a word of the digest's own vocabulary or a
lowercase name of at most 24 characters (a codec, pixel format, command, property or module):
a path, a URL, a capital letter, a dot outside a number stops it. `--selftest` plants a name and
a URL in every message the digest reads and checks that neither is printed.

usage: python -I scripts/tile-log-digest.py [--last N] [--dir DIR] | --files LOG... | --selftest
  --last N     the newest N tile logs (default 13), numbered oldest first as h116 numbered them
  --dir DIR    another folder of logs (default ~/.local/state/a media library organizer/players)
  --files LOG  these logs, in this order (blik's own `--log-file=X` writes X and X-tileN, D-255)
"""

import argparse
import re
import sys
from collections import Counter
from pathlib import Path

LINE = re.compile(r"^\[\s*([0-9]+\.[0-9]+)\]\[([a-z])\]\[([^\]]{1,60})\] (.*)$")
NAME = re.compile(r"^([0-9]{8})-([0-9]{6})-([0-9]+)-blik-tile\.mpv\.log$")
SLOT = re.compile(r"^[a-z0-9_]{1,24}(\[[a-z0-9_]{1,12}\])?$")
MODULE = re.compile(r"^[a-z0-9_]{1,24}(/[a-z0-9_]{1,24}){0,2}$")
NUMBER = re.compile(r"^[+-]?[0-9]+(\.[0-9]+)?$")
SIZE = re.compile(r"^[0-9]{1,5}x[0-9]{1,5}$")
VOCAB = {
    "digest", "of", "tile", "logs", "log", "starts", "s", "after", "the", "first", "events", "more",
    "not", "shown", "counts", "commands", "set", "properties", "errors", "and", "warnings", "by",
    "module", "none", "render", "new", "was", "lit", "decoder", "open", "format", "hw", "sw",
    "hwdec", "failed", "vo", "stuck", "video", "eof", "code", "uninit", "cmd", "error", "warning",
    "sizes", "samples", "dark", "times", "(", ")", ",", "?", "again", "gl", "state", "earlier", "pack",
    "buffer", "file", "same", "gap", "gaps", "ms",
}
# commands worth a line in the timeline (the rest are counted): the list, the seeks, the end
CMDS = {"loadfile", "loadlist", "playlist-next", "playlist-prev", "playlist-play-index", "seek",
        "stop", "quit", "revert-seek", "frame-step", "frame-back-step", "playlist-clear",
        "playlist-remove", "playlist-shuffle", "set", "cycle", "add", "keypress", "script-message"}
# properties whose sets get a line in the timeline (T-223: who unmuted, and when), the value only
# when it is yes, no or a number
SET_EVENTS = {"mute", "ao_mute", "volume", "pause", "fullscreen"}


class Leak(Exception):
    pass


def guard(line):
    """The line as printed, or Leak: only numbers, sizes, vocabulary, slot values, module tags."""
    for tok in line.replace("(", " ( ").replace(")", " ) ").replace(",", " , ").split():
        tok = tok.rstrip(":")
        if (tok in VOCAB or NUMBER.match(tok) or SIZE.match(tok) or SLOT.match(tok)
                or MODULE.match(tok) or tok == ""):
            continue
        raise Leak(f"refused token of {len(tok)} characters")
    return line


def slot(value):
    """A value from a place mpv fills itself (a codec, a pixel format, a command or property
    name), or '?' when it is not that shape."""
    return value if value and SLOT.match(value) else "?"


def digest(path):
    """The timeline (time, words) and the counts of one log."""
    events, counts, cmds, props, mods = [], Counter(), Counter(), Counter(), Counter()
    # T-269: the decoder opened last and whether a VO line came since, for a file sample's line
    decoder, vo_new = "?", False
    with open(path, encoding="utf-8", errors="replace") as f:
        for raw in f:
            m = LINE.match(raw.rstrip("\n"))
            if not m:
                continue
            ts, lvl, mod, msg = float(m.group(1)), m.group(2), m.group(3), m.group(4)
            if lvl in "ef":
                mods[("error", mod if MODULE.match(mod) else "?")] += 1
                events.append((ts, f"error {mod if MODULE.match(mod) else '?'}"))
                continue
            if lvl == "w":
                mods[("warning", mod if MODULE.match(mod) else "?")] += 1
                # mpv's own warnings by a fixed name (T-224: a window out of sight logs this one
                # with a stuck render every 200 ms); its other lines stay the module's
                if mod == "cplayer" and msg.startswith("Audio/Video desynchronisation detected"):
                    counts["av desync"] += 1
                    events.append((ts, "warning av desync"))
                else:
                    events.append((ts, f"warning {mod if MODULE.match(mod) else '?'}"))
                continue
            r = re.match(r"blik: render ([0-9]+x[0-9]+) \((new|was ([0-9]+x[0-9]+))\)$", msg)
            if mod == "cplayer" and r:
                counts["render sizes"] += 1
                events.append((ts, f"render {r.group(1)} " + ("new" if r.group(2) == "new"
                                                              else f"was {r.group(3)}")))
                continue
            # blik 0.6.92 (T-256, D-305): a size before libmpv's first frame gets a new texture, and a
            # plain tile takes a frame waiting before its shape undrawn
            r = re.match(r"blik: render ([0-9]+x[0-9]+) new texture before the first frame$", msg)
            if mod == "cplayer" and r:
                counts["new texture before the first frame"] += 1
                events.append((ts, f"render {r.group(1)} new texture before the first frame"))
                continue
            if mod == "cplayer" and msg == "blik: first frame taken before the shape":
                counts["first frame taken before the shape"] += 1
                events.append((ts, "first frame taken before the shape"))
                continue
            # blik 0.6.89 (T-253): `again` marks the render read again after a sample under 0.9, and a
            # tail names the GL state when OpenGL reported an error or a pack buffer was bound
            r = re.match(r"blik: render ([0-9]+x[0-9]+) lit ([0-9.]+) ([0-9.]+) ([0-9.]+) (again )?after ([0-9.]+) s"
                         r"( \(gl error 0x([0-9a-f]+), earlier 0x([0-9a-f]+), pack buffer ([0-9]+)\))?$", msg)
            if mod == "cplayer" and r:
                counts["lit samples"] += 1
                if min(float(r.group(i)) for i in (2, 3, 4)) < 0.5:
                    counts["dark samples"] += 1
                if r.group(5):
                    counts["again samples"] += 1
                gl = ""
                if r.group(7):
                    counts["gl state samples"] += 1
                    # decimal: the guard passes numbers, never a 0x token
                    gl = (f" gl error {int(r.group(8), 16)} earlier {int(r.group(9), 16)}"
                          f" pack buffer {r.group(10)}")
                events.append((ts, f"render {r.group(1)} lit {r.group(2)} {r.group(3)} {r.group(4)} "
                                   f"{'again ' if r.group(5) else ''}after {r.group(6)} s{gl}"))
                continue
            # blik 0.6.95 (T-269): the same rows 1 s and 5 s after each file's first video frame,
            # named here by the decoder opened last and whether its file brought a VO line
            r = re.match(r"blik: render ([0-9]+x[0-9]+) file lit ([0-9.]+) ([0-9.]+) ([0-9.]+) after ([0-9.]+) s"
                         r"( \(gl error 0x([0-9a-f]+), earlier 0x([0-9a-f]+), pack buffer ([0-9]+)\))?$", msg)
            if mod == "cplayer" and r:
                counts["file samples"] += 1
                if min(float(r.group(i)) for i in (2, 3, 4)) < 0.5:
                    counts["dark file samples"] += 1
                gl = ""
                if r.group(6):
                    counts["gl state samples"] += 1
                    gl = (f" gl error {int(r.group(7), 16)} earlier {int(r.group(8), 16)}"
                          f" pack buffer {r.group(9)}")
                events.append((ts, f"render {r.group(1)} file lit {r.group(2)} {r.group(3)} {r.group(4)} "
                                   f"after {r.group(5)} s (decoder {decoder}, vo {'new' if vo_new else 'same'})"
                                   f"{gl}"))
                continue
            # blik 0.6.95 (T-269): a pass of the core after none for 200 ms or more while it plays
            r = re.match(r"blik: render gap ([0-9]+) ms$", msg)
            if mod == "cplayer" and r:
                counts["render gaps"] += 1
                events.append((ts, f"render gap {r.group(1)} ms"))
                continue
            if mod == "vd":
                r = re.match(r"Opening decoder ([a-z0-9_]+)$", msg)
                if r:
                    counts["decoder open"] += 1
                    decoder, vo_new = slot(r.group(1)), False
                    events.append((ts, f"decoder open {slot(r.group(1))}"))
                    continue
                r = re.match(r"Using hardware decoding \(([a-z0-9_-]+)\)", msg)
                if r:
                    counts["hw"] += 1
                    events.append((ts, f"hw {slot(r.group(1).replace('-', '_'))}"))
                    continue
                if msg.startswith("Using software decoding"):
                    counts["sw"] += 1
                    events.append((ts, "sw"))
                    continue
                if re.search(r"(?i)fall(ing)? ?back|hwdec.*fail|failed.*hw", msg):
                    counts["hwdec failed"] += 1
                    events.append((ts, "hwdec failed"))
                    continue
                r = re.match(r"Decoder format: ([0-9]+x[0-9]+) ([a-z0-9_]+(\[[a-z0-9_]+\])?)", msg)
                if r:
                    counts["decoder format"] += 1
                    events.append((ts, f"decoder format {r.group(1)} {slot(r.group(2))}"))
                    continue
                if msg.startswith("Uninit decoder"):
                    counts["uninit"] += 1
                    events.append((ts, "decoder uninit"))
                    continue
            if mod == "cplayer":
                r = re.match(r"VO: \[libmpv\] ([0-9]+x[0-9]+) ([a-z0-9_]+(\[[a-z0-9_]+\])?)$", msg)
                if r:
                    counts["vo"] += 1
                    vo_new = True
                    events.append((ts, f"vo {r.group(1)} {slot(r.group(2))}"))
                    continue
                if msg.startswith("video EOF reached"):
                    counts["video eof"] += 1
                    events.append((ts, "video eof"))
                    continue
                r = re.match(r"EOF code: ([0-9]+)", msg)
                if r:
                    counts[f"eof code {r.group(1)}"] += 1
                    events.append((ts, f"eof code {r.group(1)}"))
                    continue
                r = re.match(r"Run command: ([a-z_-]+),", msg)
                if r:
                    name = r.group(1)
                    cmds[name.replace("-", "_") if SLOT.match(name.replace("-", "_")) else "?"] += 1
                    if name in CMDS:
                        events.append((ts, f"cmd {slot(name.replace('-', '_'))}"))
                    continue
                r = re.match(r"Set property: ([a-z0-9/_-]+)", msg)
                if r:
                    name = r.group(1).replace("-", "_").replace("/", "_")
                    props[slot(name)] += 1
                    if name in SET_EVENTS:
                        v = re.match(r"Set property: [a-z_-]+=(yes|no|[0-9]+(\.[0-9]+)?) -> ", msg)
                        events.append((ts, f"set {name}" + (f" {v.group(1)}" if v else "")))
                    continue
            if mod == "vo/libmpv" and "not being called or stuck" in msg:
                counts["stuck"] += 1
                events.append((ts, "vo stuck"))
    return events, counts, cmds, props, mods


def fold(events):
    """Runs of the same event as one (time of the first, words, how many): a list of 1360 files is
    1360 `loadfile` lines, a render that is not called is a `vo stuck` a frame."""
    runs = []
    for ts, words in events:
        if runs and runs[-1][1] == words:
            runs[-1][2] += 1
        else:
            runs.append([ts, words, 1])
    return runs


def start_of(name):
    """The log's start in seconds of the day, from a media library organizer's file name, or None."""
    m = NAME.match(name)
    if not m:
        return None
    hms = m.group(2)
    return int(hms[:2]) * 3600 + int(hms[2:4]) * 60 + int(hms[4:])


SELFTEST_LOG = """\
[   0.001][v][cplayer] Playing: http://example.invalid/Planted Name One [abcdef].mp4_.mkv
[   0.002][d][cplayer] Run command: loadfile, flags=64, args=[url="/home/user/Planted Name One.mkv"]
[   0.002][d][cplayer] Run command: loadlist, flags=64, args=[url="/run/x/Planted.pl"]
[   0.002][d][cplayer] Run command: loadfile, flags=64, args=[url="/home/user/Planted Two.mkv", flags="append"]
[   0.002][d][cplayer] Run command: loadfile, flags=64, args=[url="/home/user/Planted Three.mkv", flags="append"]
[   0.002][d][cplayer] Run command: loadfile, flags=64, args=[url="/home/user/Planted Four.mkv", flags="append"]
[   0.003][v][cplayer] Set property: path=/home/user/Planted Name One.mkv -> 1
[   0.003][v][cplayer] Set property: user-data/a media library organizer/title="Planted Name One" -> 1
[   0.004][v][cplayer] Set property: mute -> 1
[   0.004][v][cplayer] Set property: mute=no -> 1
[   0.004][v][cplayer] Set property: volume=Planted -> 1
[   0.004][i][cplayer] blik: render 1280x720 (new)
[   0.005][i][cplayer] blik: render 2518x1416 new texture before the first frame
[   0.006][i][cplayer] blik: render Planted Name One new texture before the first frame
[   0.010][e][ffmpeg] http: HTTP error 404 for http://example.invalid/Planted Name One.mp4
[   0.011][w][stream_callback] Planted Name One could not be opened
[   0.012][e][Planted.Name] Planted Name One
[   0.400][v][vd] Opening decoder mpeg4
[   0.401][v][vd] Trying hardware decoding via mpeg4-vaapi.
[   0.402][v][vd] Could not create device. Falling back to software decoding (Planted Name One).
[   0.403][v][vd] Using software decoding.
[   0.404][v][vd] Decoder format: 640x480 yuv420p auto/auto/auto/limited/auto CL=mpeg2/4/h264
[   0.405][i][cplayer] VO: [libmpv] 640x480 yuv420p
[   0.406][i][cplayer] blik: first frame taken before the shape
[   0.407][i][cplayer] blik: first frame taken before the shape Planted Name One
[   0.600][i][cplayer] blik: render 642x482 (was 1280x720)
[   0.660][v][vo/libmpv] mpv_render_context_render() not being called or stuck.
[   0.700][w][cplayer] Audio/Video desynchronisation detected! Possible reasons include too slow
[   0.700][w][cplayer] hardware, temporary CPU spikes, broken drivers, and broken files. Audio
[   1.600][i][cplayer] blik: render 642x482 lit 0.02 0.02 0.00 after 1.0 s
[   1.700][i][cplayer] blik: render 642x482 lit 0.03 0.03 0.01 again after 1.1 s (gl error 0x502, earlier 0x0, pack buffer 3)
[   1.800][i][cplayer] blik: render 642x482 file lit 0.95 0.96 0.97 after 1.0 s
[   1.850][i][cplayer] blik: render Planted Name One file lit 0.10 0.10 0.10 after 1.0 s
[   1.900][v][vd] Opening decoder h264
[   1.920][i][cplayer] blik: render gap 3512 ms
[   1.930][i][cplayer] blik: render gap Planted ms
[   1.950][i][cplayer] blik: render 642x482 file lit 0.00 0.06 0.77 after 5.0 s (gl error 0x0, earlier 0x500, pack buffer 0)
[   2.000][i][cplayer] Title: Planted Name One
[   2.100][v][cplayer] video EOF reached
[   2.200][d][vd] Uninit decoder.
[   2.300][v][cplayer] EOF code: 1
[   2.400][i][cplayer] blik: render Planted Name One
"""


def selftest():
    """Plant a name and a URL in every message the digest reads; neither may reach the output."""
    import contextlib
    import io
    import tempfile
    with tempfile.TemporaryDirectory() as d:
        Path(d, "20261110-120000-1-blik-tile.mpv.log").write_text(SELFTEST_LOG)
        Path(d, "20261110-120007-2-blik-tile.mpv.log").write_text(SELFTEST_LOG)
        Path(d, "20261110-120009-3-ffmpeg.mpv.log").write_text(SELFTEST_LOG)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            run(d, 13, 400)
        out = buf.getvalue()
        Path(d, "a.log").write_text(SELFTEST_LOG)
        Path(d, "a.log-tile1").write_text(SELFTEST_LOG)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            run(d, 13, 400, [str(Path(d, "a.log")), str(Path(d, "a.log-tile1")), str(Path(d, "none.log"))])
        named = buf.getvalue()
    checks = [
        ("--files: the logs named, a missing one left out, no name printed",
         "digest of 2 tile logs" in named and "tile log 2 starts ? s" in named
         and "planted" not in named.lower() and "a.log" not in named),
        ("two tile logs, the other log left out", "digest of 2 tile logs" in out),
        ("the second log starts 7 s after the first", "tile log 2 starts 7 s after" in out),
        ("no planted name", "planted" not in out.lower() and "name one" not in out.lower()),
        ("no URL, host or path", all(x not in out for x in ("http", "example", "invalid", "/home", "/run",
                                                             ".mkv", ".mp4", ".pl"))),
        ("no capital letter", not any(c.isupper() for c in out)),
        ("the software fallback counted", "hwdec failed 1" in out and "sw 1" in out),
        ("the decoder, its format and the VO", "decoder open mpeg4" in out
         and "decoder format 640x480 yuv420p" in out and "vo 640x480 yuv420p" in out),
        ("the render lines, the dark one counted", "render 642x482 lit 0.02 0.02 0.00 after 1.0 s" in out),
        ("0.6.89's read-again line with its GL state, in decimal (T-253)",
         "render 642x482 lit 0.03 0.03 0.01 again after 1.1 s gl error 1282 earlier 0 pack buffer 3" in out
         and "again samples 1" in out and "dark samples 2" in out
         # the T-269 file sample below carries GL state too: one counter for both kinds
         and "gl state samples 2" in out),
        ("T-269: a file sample names the decoder and whether its file brought a VO line",
         "render 642x482 file lit 0.95 0.96 0.97 after 1.0 s (decoder mpeg4, vo new)" in out
         and "render 642x482 file lit 0.00 0.06 0.77 after 5.0 s (decoder h264, vo same) gl error 0 "
             "earlier 1280 pack buffer 0" in out
         and "file samples 2" in out and "dark file samples 1" in out),
        ("T-269: a render gap by its ms, counted", "render gap 3512 ms" in out and "render gaps 1" in out),
        ("the stuck render and the end", "vo stuck" in out and "eof code 1" in out),
        ("a run of one event folded into one line", "cmd loadfile , 3 times" in out),
        ("commands and properties by name only", "loadfile 4" in out and "loadlist 1" in out
         and "path 1" in out and "user_data_arus_title 1" in out),
        ("the error modules, a bad one as ?", "error ffmpeg" in out and "error ?" in out),
        ("mpv's A/V desync warning by name, its next line as the module",
         "warning av desync" in out and "av desync 1" in out and "warning cplayer" in out),
        ("a mute set in the timeline, its value when yes / no, never another value",
         "set mute\n" in out and "set mute no" in out and "set volume\n" in out and "mute 2" in out),
    ]
    bad = 0
    for what, ok in checks:
        print(f"{'PASS' if ok else 'FAIL'}  {what}")
        bad += not ok
    try:
        guard("render 642x482 lit 0.02 Planted")
        print("FAIL  the guard stops a capital letter")
        bad += 1
    except Leak:
        print("PASS  the guard stops a capital letter")
    try:
        guard("render /home/user/a.mkv")
        print("FAIL  the guard stops a path")
        bad += 1
    except Leak:
        print("PASS  the guard stops a path")
    total = len(checks) + 2
    print(f"selftest: {total - bad}/{total} PASS")
    return 1 if bad else 0


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--last", type=int, default=13)
    ap.add_argument("--dir", default=str(Path.home() / ".local/state/a media library organizer/players"))
    ap.add_argument("--max-events", type=int, default=400)
    ap.add_argument("--files", nargs="+")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        sys.exit(selftest())
    run(a.dir, a.last, a.max_events, a.files)


def run(folder, last, max_events, files=None):
    if files:
        logs = [Path(f) for f in files if Path(f).is_file()]
    else:
        logs = sorted(p for p in Path(folder).glob("*blik-tile*.mpv.log") if p.is_file())[-last:]
    out = [guard(f"digest of {len(logs)} tile logs")]
    first = None
    for i, p in enumerate(logs, 1):
        events, counts, cmds, props, mods = digest(p)
        start = start_of(p.name)
        if first is None:
            first = start
        rel = "?" if start is None or first is None else str(start - first)
        out.append("")
        out.append(guard(f"tile log {i} starts {rel} s after the first , {len(events)} events"))
        runs = fold(events)
        for ts, words, k in runs[:max_events]:
            out.append(guard(f"  {ts:.3f} {words}" + (f" , {k} times" if k > 1 else "")))
        if len(runs) > max_events:
            out.append(guard(f"  {len(runs) - max_events} more events not shown"))
        c = " , ".join(f"{k} {v}" for k, v in sorted(counts.items())) or "none"
        out.append(guard(f"  counts : {c}"))
        c = " , ".join(f"{k} {v}" for k, v in sorted(cmds.items())) or "none"
        out.append(guard(f"  commands : {c}"))
        c = " , ".join(f"{k} {v}" for k, v in sorted(props.items())) or "none"
        out.append(guard(f"  set properties : {c}"))
        c = " , ".join(f"{k} {m} {v}" for (k, m), v in sorted(mods.items())) or "none"
        out.append(guard(f"  errors and warnings by module : {c}"))
    print("\n".join(out))


if __name__ == "__main__":
    try:
        main()
    except Leak as e:
        print(f"tile-log-digest: stopped, a line would hold text it does not know ({e}); nothing "
              "of that log printed", file=sys.stderr)
        sys.exit(2)
