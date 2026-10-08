#!/usr/bin/env python
"""Compare two sets of bench runs (journal 0097): the reliability pass (the same run twice) and
pre / post numbers (before and after a change, maybe years apart).

usage: python -I bench/compare.py A.csv [A2.csv ...] -- B.csv [B2.csv ...] [--controls swayimg,qview]
       python -I bench/compare.py --selftest

Per viewer x condition x metric: N, median, IQR and p95 on each side, and the median difference in
the metric's unit and in %. A row is FLAGGED when the difference is over max(5 %, 3 ms) - 3 ms for
time metrics, 0.5 points for CPU %, 5 % alone for the rest - with N >= 5 on both sides; fewer runs are listed, never
flagged. The control line is the control viewers' median drift: a rig that moved shows there, and
blik's own change is read against it. With a `.manifest.json` beside each CSV, the rig differences
are listed too (kernel, governor, packages, blik's commit, ...). The exit code is 1 when anything is
flagged - for the reliability pass that is a FAIL.
"""

import json
import statistics
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import plot  # noqa: E402 - sibling module

PCT = 5.0
MS = 3.0
MIN_N = 5
CPU_PTS = 0.5  # idle CPU sits near 0 %: 5 % of it would flag any wobble


def load_side(paths):
    rows = []
    for p in paths:
        rows += plot.load(p)[1]
    data, invalid, versions = plot.aggregate(rows)
    return data, invalid, versions


def spread(v):
    v = sorted(v)
    q = lambda f: v[min(len(v) - 1, round(f * (len(v) - 1)))]  # noqa: E731
    return statistics.median(v), q(0.75) - q(0.25), q(0.95)


def compare(a, b, controls):
    da, ia, _ = a
    db, ib, _ = b
    lines, flagged, drift = [], 0, {}
    for metric in sorted(set(da) | set(db)):
        for key in sorted(set(da.get(metric, {})) | set(db.get(metric, {}))):
            va, vb = da.get(metric, {}).get(key, []), db.get(metric, {}).get(key, [])
            viewer, cond = key
            if not va or not vb:
                lines.append(f"  {metric:18} {viewer:9} {cond:12} only on side {'A' if va else 'B'}")
                continue
            ma, iqa, pa = spread(va)
            mb, iqb, pb = spread(vb)
            d = mb - ma
            pct = d / ma * 100 if ma else 0.0
            time_metric = metric.endswith(("t_image", "t_map", "t_change", "_step")) or "ms" in metric
            floor = MS if time_metric else (CPU_PTS if metric.endswith("_cpu") else 0.0)
            limit = max(abs(ma) * PCT / 100, floor)
            enough = len(va) >= MIN_N and len(vb) >= MIN_N
            flag = enough and abs(d) > limit
            flagged += flag
            if viewer in controls and enough:
                drift.setdefault(metric, []).append(pct)
            mark = "FLAG" if flag else ("    " if enough else "n<5")
            lines.append(f"{mark} {metric:18} {viewer:9} {cond:12} A {ma:8.1f} (iqr {iqa:6.1f}, p95 {pa:8.1f}, n {len(va):2}) "
                         f"B {mb:8.1f} (iqr {iqb:6.1f}, p95 {pb:8.1f}, n {len(vb):2})  {d:+7.1f} {pct:+6.1f} %")
    inv = [f"  invalid rows: {k} A {ia.get(k, 0)} B {ib.get(k, 0)}" for k in sorted(set(ia) | set(ib))]
    ctl = [f"  control drift {m}: " + ", ".join(f"{p:+.1f} %" for p in ps) for m, ps in sorted(drift.items())]
    return lines, inv, ctl, flagged


def manifest_of(csv_path):
    p = Path(str(Path(csv_path).with_suffix("")) + ".manifest.json")
    return json.loads(p.read_text()) if p.exists() else None


def flat(d, prefix=""):
    out = {}
    for k, v in (d or {}).items():
        if k in ("start", "end", "command", "log", "top_cpu_processes"):
            continue
        if isinstance(v, dict):
            out.update(flat(v, f"{prefix}{k}."))
        else:
            out[f"{prefix}{k}"] = json.dumps(v) if isinstance(v, list) else str(v)
    return out


def manifest_diff(a_paths, b_paths):
    ma, mb = manifest_of(a_paths[0]), manifest_of(b_paths[0])
    if not ma or not mb:
        return ["  (no manifest on " + ("A" if not ma else "B") + " - runs before journal 0097)"]
    fa, fb = flat(ma), flat(mb)
    return [f"  {k}: {fa.get(k, '-')}  ->  {fb.get(k, '-')}" for k in sorted(set(fa) | set(fb)) if fa.get(k) != fb.get(k)] or ["  none"]


def selftest():
    import csv
    import random
    import tempfile
    rng = random.Random(7)
    with tempfile.TemporaryDirectory() as d:
        paths = []
        for side, shift in (("a", 0.0), ("b", 0.0), ("c", 30.0)):
            p = Path(d) / f"{side}.csv"
            with open(p, "w", newline="") as fh:
                fh.write("# date: test\n")
                w = csv.writer(fh)
                w.writerow(["viewer", "version", "condition", "metric", "unit", "run", "value", "valid", "note"])
                for viewer, base in (("blik", 200.0), ("swayimg", 90.0)):
                    for run in range(10):
                        v = base + rng.gauss(0, 2) + (shift if viewer == "blik" else 0)
                        w.writerow([viewer, "1", "warm", "open_t_image", "ms", run, f"{v:.1f}", "yes", ""])
            paths.append(str(p))
        _, _, _, same = compare(load_side([paths[0]]), load_side([paths[1]]), {"swayimg"})
        _, _, ctl, moved = compare(load_side([paths[0]]), load_side([paths[2]]), {"swayimg"})
        assert same == 0, f"two draws of the same numbers flagged {same}"
        assert moved == 1, f"blik +30 ms not flagged once: {moved}"
        assert ctl and abs(float(ctl[0].split(": ")[1].split()[0])) < 5, ctl
    print("compare selftest: ok (same numbers: 0 flags; blik +30 ms: 1 flag; control steady)")
    return 0


def main(argv):
    if argv == ["--selftest"]:
        return selftest()
    controls = {"swayimg", "qview"}
    if "--controls" in argv:
        i = argv.index("--controls")
        controls = set(argv[i + 1].split(","))
        argv = argv[:i] + argv[i + 2:]
    if "--" not in argv:
        print(__doc__)
        return 2
    i = argv.index("--")
    a_paths, b_paths = argv[:i], argv[i + 1:]
    lines, inv, ctl, flagged = compare(load_side(a_paths), load_side(b_paths), controls)
    print(f"A: {', '.join(Path(p).name for p in a_paths)}\nB: {', '.join(Path(p).name for p in b_paths)}")
    print(f"threshold: max({PCT:.0f} %, {MS:.0f} ms) for time metrics, {PCT:.0f} % otherwise; flagged only with n >= {MIN_N} both sides\n")
    print("\n".join(lines))
    print("\n".join(["", "controls (" + ", ".join(sorted(controls)) + "):"] + (ctl or ["  none with n >= 5"])))
    if inv:
        print("\n".join(["", "invalid rows:"] + inv))
    print("\n".join(["", "rig differences (manifests):"] + manifest_diff(a_paths, b_paths)))
    print(f"\n{flagged} flagged -> {'FAIL' if flagged else 'PASS'}")
    return 1 if flagged else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
