#!/usr/bin/env python
"""How long the probe's captures took, against the times it measured (T-061, journal 0122).

Each probe sample is one whole `grim` run (bench.py `grab`), and a screen time is the midpoint of the
second content sample (`detect_image`), so a slower capture adds to every open and next time. Each such
row carries `probe_period_max=<ms>` in its note: the longest of the last 50 captures. This reads it
back out of result CSVs; it never runs a bench.

usage (from the repo root):
  python -I bench/probetime.py CSV [CSV ...]            per file: rig, capture max, blik's medians
  python -I bench/probetime.py --by-capture VIEWER METRIC CSV [CSV ...]
                                                       the metric's median per capture-max value
  python -I bench/probetime.py --selftest
"""
import csv
import re
import statistics
import sys
from pathlib import Path

CAPTURE = re.compile(r"probe_period_max=([0-9.]+)ms")
# The probe rows, and the row whose capture max a blik-only metric shares (probe_delta_internal is
# blik's first-frame stamp against the probe seeing it: the open's own detection).
PROBE_METRICS = ("open_t_change", "open_t_image", "next_t_image")
CAPTURE_FROM = {"probe_delta_internal": "open_t_image"}


def load(path):
    """(rig, rows): rig is 'DP-1' style output name from the `# output:` header, rows the warm valid ones
    with a value, each with `capture` (ms or None) filled in."""
    lines = Path(path).read_text().splitlines()
    rig = "?"
    for line in lines:
        if line.startswith("# output:"):
            rig = line.split(":", 1)[1].split()[0]
    rows = [r for r in csv.DictReader(line for line in lines if not line.startswith("#"))
            if r["condition"] == "warm" and r["valid"] == "yes" and r["value"] != ""]
    by_run = {}
    for r in rows:
        m = CAPTURE.search(r["note"])
        r["capture"] = float(m.group(1)) if m else None
        by_run.setdefault((r["viewer"], r["run"]), {})[r["metric"]] = r
    for r in rows:
        src = CAPTURE_FROM.get(r["metric"])
        if src and r["capture"] is None:
            other = by_run[(r["viewer"], r["run"])].get(src)
            r["capture"] = other["capture"] if other else None
    return rig, rows


def median(vals):
    return statistics.median(vals) if vals else None


def summary(path):
    """One line per file: rig, the capture max over every probe row, blik's next and probe delta."""
    rig, rows = load(path)
    caps = [r["capture"] for r in rows if r["metric"] in PROBE_METRICS and r["capture"] is not None]
    nxt = [float(r["value"]) for r in rows if r["viewer"] == "blik" and r["metric"] == "next_t_image"]
    pdi = [float(r["value"]) for r in rows if r["viewer"] == "blik" and r["metric"] == "probe_delta_internal"]
    if not caps:
        return None
    fmt = lambda v: f"{v:6.1f}" if v is not None else "     -"  # noqa: E731
    return f"{Path(path).stem[:56]:56} {rig:10} {fmt(median(caps))} {fmt(median(nxt))} {fmt(median(pdi))}"


def by_capture(viewer, metric, paths):
    """{capture ms: [values]} over every given file."""
    bins = {}
    for p in paths:
        for r in load(p)[1]:
            if r["viewer"] == viewer and r["metric"] == metric and r["capture"] is not None:
                bins.setdefault(r["capture"], []).append(float(r["value"]))
    return dict(sorted(bins.items()))


def selftest():
    """Two synthetic runs: the capture max is parsed, probe_delta_internal borrows the open's, invalid and
    first-run rows are left out, and the bins hold the right medians."""
    import tempfile  # noqa: PLC0415

    head = "# output: DP-1 3440x1440@175Hz scale 1.0\nviewer,version,condition,metric,unit,run,value,valid,note\n"
    body = (
        'blik,x,warm,open_t_image,ms,1,150.0,yes,"a; probe_period_max=12ms"\n'
        "blik,x,warm,probe_delta_internal,ms,1,24.0,yes,stamp\n"
        'blik,x,warm,next_t_image,ms,1,28.0,yes,"dwell=1500; probe_period_max=12ms"\n'
        'blik,x,warm,open_t_image,ms,2,160.0,yes,"a; probe_period_max=20ms"\n'
        "blik,x,warm,probe_delta_internal,ms,2,36.0,yes,stamp\n"
        'blik,x,warm,next_t_image,ms,2,38.0,yes,"dwell=1500; probe_period_max=20ms"\n'
        'blik,x,warm,next_t_image,ms,3,,no,"no change"\n'
        'blik,x,first-run,next_t_image,ms,0,99.0,yes,"probe_period_max=30ms"\n'
    )
    with tempfile.TemporaryDirectory() as tmp:
        p = Path(tmp) / "s.csv"
        p.write_text(head + body)
        rig, rows = load(p)
        got = (rig, len(rows), by_capture("blik", "probe_delta_internal", [p]), by_capture("blik", "next_t_image", [p]),
               summary(p).split()[1:])
    want = ("DP-1", 6, {12.0: [24.0], 20.0: [36.0]}, {12.0: [28.0], 20.0: [38.0]}, ["DP-1", "16.0", "33.0", "30.0"])
    print(f"probetime selftest: {'ok' if got == want else f'FAIL {got}'}")
    return 0 if got == want else 1


def main(argv):
    if argv[:1] == ["--selftest"]:
        return selftest()
    if argv[:1] == ["--by-capture"] and len(argv) >= 4:
        viewer, metric, paths = argv[1], argv[2], argv[3:]
        for cap, vals in by_capture(viewer, metric, paths).items():
            print(f"capture max {cap:5.1f} ms: n {len(vals):3}, {metric} median {median(vals):6.1f} ms")
        return 0
    if not argv or argv[0].startswith("-"):
        print(__doc__)
        return 2
    print(f"{'file':56} {'rig':10} {'capture':>6} {'next':>6} {'delta':>6}   (ms; capture = median capture max; "
          "next, delta = blik's medians)")
    for p in argv:
        line = summary(p)
        if line:
            print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
