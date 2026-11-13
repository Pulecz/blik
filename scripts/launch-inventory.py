#!/usr/bin/env python
"""T-241: the suites' launch ledgers (bench/scratch/launches/*.json, scripts/launch_ledger.py) as one
inventory: per suite its launches, their seconds added up and the checks they carried; per part the
same, the slowest first; then the launches that carried at most one check while up for 2 s or more,
the first candidates for sharing a launch.

usage: python -I scripts/launch-inventory.py [DIR]   (default bench/scratch/launches)"""

import json
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def load(folder):
    """Every launch row of every file, with its suite (and the rig slot of a parallel run's child)."""
    rows, checks = [], defaultdict(int)
    for f in sorted(Path(folder).glob("*.json")):
        body = json.loads(f.read_text())
        for r in body["launches"]:
            rows.append(dict(r, suite=body["suite"], slot=body.get("slot")))
        for part, n in body.get("part_checks", {}).items():
            checks[(body["suite"], part)] += n
    return rows, checks


def main():
    folder = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "bench" / "scratch" / "launches"
    rows, checks = load(folder)
    if not rows:
        print(f"no launch ledger in {folder}")
        return 1
    suites = defaultdict(list)
    for r in rows:
        suites[r["suite"]].append(r)
    total_n = len(rows)
    total_s = sum(r["s"] for r in rows)
    print(f"launches: {total_n}, {total_s:.0f} s added up, in {len(suites)} suites")
    for suite, mine in sorted(suites.items(), key=lambda kv: -sum(r["s"] for r in kv[1])):
        s = sum(r["s"] for r in mine)
        c = sum(n for (su, _p), n in checks.items() if su == suite)
        u = sum(r["checks"] for r in mine)
        print(f"\n{suite}: {len(mine)} launches, {s:.1f} s, {c} checks ({u} while up), {s / len(mine):.1f} s a launch")
        parts = defaultdict(list)
        for r in mine:
            parts[r["part"]].append(r)
        if len(parts) > 1:
            for part, pr in sorted(parts.items(), key=lambda kv: -sum(r["s"] for r in kv[1])):
                ps = sum(r["s"] for r in pr)
                pc = checks.get((suite, part), 0)
                pu = sum(r["checks"] for r in pr)
                names = defaultdict(int)
                for r in pr:
                    names[r["name"]] += 1
                kinds = ", ".join(f"{n} {k}" for k, n in sorted(names.items()))
                print(f"  {part}: {len(pr)} launches ({kinds}), {ps:.1f} s, {pc} checks ({pu} while up)")
    lean = sorted((r for r in rows if r["checks"] <= 1 and r["s"] >= 2.0), key=lambda r: -r["s"])
    print(f"\nlaunches up 2 s or more with at most one check: {len(lean)}, {sum(r['s'] for r in lean):.0f} s")
    for r in lean[:25]:
        print(f"  {r['suite']} {r['part']} {r['name']}: {r['s']:.1f} s, {r['checks']} check(s)")
    up = [r for r in rows if r.get("up_at_report")]
    if up:
        print(f"\nstill up at their suite's report (counted to it): {len(up)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
