#!/usr/bin/env python
"""Render bench/results/*.csv into bench/charts/*.svg + a markdown table block for BENCHMARKS.md.

usage: plot.py RESULTS.csv [--out bench/charts] [--table BENCHMARKS-tables.md]

One SVG per metric: grouped bars (one group per viewer, one bar per condition), bar = median, whisker =
p95 (with N = 10 that is effectively the max - the label says N). Invalid rows are excluded and counted.
SVG output is deterministic (fixed hashsalt, no date metadata) so a re-render of the same CSV is a no-op
in git. ASCII-only labels.
"""
import argparse
import csv
import statistics
import sys
from collections import defaultdict
from pathlib import Path

import matplotlib

matplotlib.use("svg")
matplotlib.rcParams["svg.hashsalt"] = "blik-bench"
matplotlib.rcParams["svg.fonttype"] = "none"
import matplotlib.pyplot as plt  # noqa: E402

METRICS = {
    "open_t_image": ("open-to-pixels", "ms", "spawn -> image content on screen (lower is better)"),
    "open_t_map": ("window-mapped", "ms", "spawn -> window in the sway tree"),
    "next_t_image": ("next-image", "ms", "key press -> next image content on screen"),
    "idle_cpu": ("idle CPU", "% of one core", "viewer sitting still, focused"),
    "occluded_cpu": ("occluded CPU", "% of one core", "viewer on a hidden workspace"),
    "idle_rss": ("resident memory", "MB", "VmRSS after the idle window"),
    "open_vmhwm": ("peak memory at open", "MB", "VmHWM of the viewer's process tree, picture on screen"),
    "open_cpu_ms": ("CPU per open", "ms of CPU", "the viewer's process tree, spawn -> picture on screen"),
    "next_vmhwm": ("peak memory after next", "MB", "VmHWM of the process tree, next picture on screen"),
    "next_cpu_ms": ("CPU per next", "ms of CPU", "the viewer's process tree, key -> next picture on screen"),
    "gallery_t_image": ("gallery-open", "ms", "spawn -> first thumbnails on screen (10k files)"),
    "probe_delta_internal": ("probe latency vs blik's own stamp", "ms", "external minus internal first-paint"),
}
COND_ORDER = ["warm", "file-cold", "full-cold", "first-run", "gallery-warm", "gallery-first-run", "calibrate"]


def p95(xs):
    xs = sorted(xs)
    if len(xs) == 1:
        return xs[0]
    k = 0.95 * (len(xs) - 1)
    lo = int(k)
    hi = min(lo + 1, len(xs) - 1)
    return xs[lo] + (xs[hi] - xs[lo]) * (k - lo)


def load(path):
    rows = []
    header = {}
    with open(path, newline="") as fh:
        for line in fh:
            if line.startswith("#"):
                if ":" in line:
                    k, v = line[1:].split(":", 1)
                    header[k.strip()] = v.strip()
                continue
            break
        fh.seek(0)
        rd = csv.DictReader(l for l in fh if not l.startswith("#"))
        for r in rd:
            rows.append(r)
    return header, rows


def aggregate(rows):
    data = defaultdict(lambda: defaultdict(list))  # metric -> (viewer, cond) -> values
    invalid = defaultdict(int)
    versions = {}
    for r in rows:
        if r["condition"] == "calibrate":
            continue
        key = (r["viewer"], r["condition"])
        versions[r["viewer"]] = r["version"]
        if r["valid"] != "yes" or r["value"] == "":
            invalid[(r["metric"],) + key] += 1
            continue
        v = float(r["value"])
        if r["metric"] in ("idle_rss", "open_vmhwm", "next_vmhwm"):
            v = v / 1024
        m = r["metric"]
        if m == "open_t_image" and r["condition"].startswith("gallery"):
            m = "gallery_t_image"
        data[m][key].append(v)
    return data, invalid, versions


def chart(metric, groups, invalid, out):
    title, unit, sub = METRICS.get(metric, (metric, "", ""))
    # Tie-break on the name: a set of strings iterates in hash order, which Python randomizes per process,
    # so equal medians (every viewer idles at 0%) would reorder the chart on every run.
    viewers = sorted({k[0] for k in groups}, key=lambda v: (statistics.median(groups.get((v, "warm"), groups.get((v, next(iter(c for c in COND_ORDER if (v, c) in groups), "warm")), [1e9]))), v))
    conds = [c for c in COND_ORDER if any((v, c) in groups for v in viewers)]
    fig, ax = plt.subplots(figsize=(max(6, 1.2 * len(viewers) + 2), 4.2))
    width = 0.8 / max(1, len(conds))
    for ci, cond in enumerate(conds):
        xs, meds, errs, labels = [], [], [], []
        for vi, v in enumerate(viewers):
            vals = groups.get((v, cond))
            if not vals:
                continue
            med = statistics.median(vals)
            xs.append(vi + (ci - (len(conds) - 1) / 2) * width)
            meds.append(med)
            errs.append(max(0.0, p95(vals) - med))
            bad = invalid.get((metric, v, cond), 0)
            labels.append((xs[-1], med + errs[-1], f"{med:.0f}\nN={len(vals)}" + (f" x{bad}" if bad else "")))
        bars = ax.bar(xs, meds, width * 0.92, yerr=errs, capsize=3, label=cond, error_kw={"lw": 0.8})
        for x, y, t in labels:
            ax.text(x, y, t, ha="center", va="bottom", fontsize=7)
    ax.set_xticks(range(len(viewers)))
    ax.set_xticklabels(viewers, rotation=20, ha="right")
    ax.set_ylabel(unit)
    ax.set_title(f"{title} - median, whisker = p95\n{sub}", fontsize=10)
    ax.grid(axis="y", lw=0.3)
    ax.set_axisbelow(True)
    if len(conds) > 1:
        ax.legend(fontsize=8)
    ymax = ax.get_ylim()[1]
    ax.set_ylim(0, ymax * 1.18)
    fig.tight_layout()
    fig.savefig(out, metadata={"Date": None, "Creator": None})
    plt.close(fig)


def table(metric, groups, invalid, versions):
    title, unit, _ = METRICS.get(metric, (metric, "", ""))
    conds = [c for c in COND_ORDER if any(k[1] == c for k in groups)]
    viewers = sorted({k[0] for k in groups}, key=lambda v: (statistics.median(groups.get((v, conds[0]), [1e9])), v))
    out = [f"### {title} ({unit})", "", "| viewer | version | " + " | ".join(f"{c} median / p95 (N)" for c in conds) + " |", "|---|---|" + "---|" * len(conds)]
    for v in viewers:
        cells = []
        for c in conds:
            vals = groups.get((v, c))
            bad = invalid.get((metric, v, c), 0)
            if not vals:
                cells.append("-" + (f" (x{bad})" if bad else ""))
            else:
                cells.append(f"{statistics.median(vals):.0f} / {p95(vals):.0f} ({len(vals)}" + (f", x{bad}" if bad else "") + ")")
        out.append(f"| {v} | {versions.get(v, '?')} | " + " | ".join(cells) + " |")
    out.append("")
    return "\n".join(out)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("csv")
    ap.add_argument("--out", default=str(Path(__file__).resolve().parent / "charts"))
    ap.add_argument("--table", default="")
    ap.add_argument("--set", default="", help="image-set tag for the chart names; default = the CSV header's set (bare names for g80-jpeg)")
    a = ap.parse_args()
    header, rows = load(a.csv)
    set_name = a.set or header.get("set", "g80-jpeg")
    tag = "" if set_name == "g80-jpeg" else f"-{set_name}"
    data, invalid, versions = aggregate(rows)
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    tables = [f"Rig: {header.get('cpu', '?')}; {header.get('output', '?')}; {header.get('sway', '?')}; {header.get('mesa', '?')}; kernel {header.get('kernel', '?')}; governor {header.get('governor', '?')}; {header.get('date', '?')}; image set {set_name}.", ""]
    for metric, groups in data.items():
        if metric not in METRICS:
            continue
        svg = out / f"{metric}{tag}.svg"
        chart(metric, groups, invalid, svg)
        tables.append(table(metric, groups, invalid, versions))
        print(f"{metric}: {len(groups)} viewer/condition groups -> {svg}")
    if a.table:
        Path(a.table).write_text("\n".join(tables))
        print(f"tables -> {a.table}")
    else:
        print("\n".join(tables))
    return 0


if __name__ == "__main__":
    sys.exit(main())
