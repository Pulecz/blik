#!/usr/bin/env python
"""The headless rig's own load check, read once before a chain of rig suites starts
(installed-test: chrome, dialog, video). Each suite's `rig.up` refuses a busy box
(bench_kit:D-093: someone else's work keeps more than 1.5 cores busy on the contenders' L3),
but only when that suite starts. Read here first, a busy box stops the chain in a second, not
after ten minutes of the earlier suites (the owner, 2026-11-06: "not that you run for 10 minutes
and then realize the load was too high!"). Load1 is not the measure: the rig counts foreign
busy cores. Exit 0 with a CHECK ok line, 1 with a CHECK FAIL line naming the top foreign
processes.

usage, from the repo root: python -I scripts/rig-preflight.py
"""

import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))


def main():
    if not (KIT / "bench_kit" / "loadcheck.py").exists():
        print(f"CHECK FAIL: rig preflight: no bench_kit at {KIT}", flush=True)
        return 1
    sys.path.insert(0, str(KIT))
    from bench_kit import loadcheck, rig  # noqa: PLC0415

    # the contenders' CPUs as Rig.contender_cpus picks them without a profile: the larger-L3 CCD
    domains = rig.ccds()
    cpus = None if len(domains) < 2 else rig.parse_cpus(max(domains, key=lambda k: domains[k]))
    chk = loadcheck.check(cpus=cpus)
    try:
        loadcheck.refuse_above(chk)
    except loadcheck.Busy:
        print(f"CHECK FAIL: rig preflight: the box is busy ({loadcheck.text(chk)}; bar "
              f"{loadcheck.BAR} cores); the rig suites would refuse", flush=True)
        return 1
    print(f"CHECK ok: rig preflight ({loadcheck.text(chk)})", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
