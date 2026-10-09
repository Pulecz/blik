#!/usr/bin/env python
"""Compare two sets of bench runs: the reliability pass (the same run twice) and pre / post numbers
(before and after a change, maybe years apart). bench_kit's compare (journals 0097, 0099, 0110;
T-055), so the chunk runner's verdicts and a compare from the shell use one rule (bench_kit:D-008,
bench_kit:D-009): flag a row when its median moved over max(5 %, 3 ms) AND over the larger IQR of the two sides,
with n >= 5 on both; no such row = NOT COMPARABLE.

usage (from the repo root):
  python -I bench/compare.py A.csv [A2.csv ...] -- B.csv [B2.csv ...] [--controls swayimg,qview]
                             [--skip metric,metric]
  python -I bench/compare.py --selftest

Exit code: 0 PASS, 1 FAIL, 3 NOT COMPARABLE.
"""
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
KIT = Path(os.environ.get("BENCH_KIT", HERE.parent.parent / "bench_kit"))
sys.path.insert(0, str(KIT))
try:
    import bench_kit
    from bench_kit import compare
except ImportError as e:
    raise SystemExit(f"bench/compare.py needs bench_kit at {KIT} (BENCH_KIT=...): {e}")

bench_kit.require("0.1.4")
sys.exit(compare.main(sys.argv[1:]))
