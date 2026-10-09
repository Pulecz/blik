#!/usr/bin/env python
"""blik's named bench runs (bench/matrix.toml) in chunks, through bench_kit's chunk runner (journals 0097,
0099; D-113, D-115).

usage (from the repo root):
  python -I bench/chunks.py --status overnight
  python -I bench/chunks.py --run overnight --keep-going --max-wait-min 30
  python -I bench/chunks.py --run reliability [--only rel-A,rel-B] [--redo]

Every measured chunk is one bench.py call (its own CSV + rig manifest, tag RUN-ID); before it the
kit's preflight runs (governor performance, kernel = installed, load1 < 1.5 waited for, no CPU hog,
DP-1 powered at 3440x1440, no swayidle or locker, no contender already running). Compare steps write
PASS / FAIL / NOT COMPARABLE into bench/results/RUN.verdict.md (bench_kit:D-009); a reliability compare
that is not a PASS marks the rest of the run (owner 2026-10-08: continue, mark). Every display-taking
run needs the owner's go (CLAUDE.md).
"""
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
KIT = Path(os.environ.get("BENCH_KIT", HERE.parent.parent / "bench_kit"))
sys.path.insert(0, str(KIT))
try:
    import bench_kit
    from bench_kit import chunks
except ImportError as e:
    raise SystemExit(f"bench/chunks.py needs bench_kit at {KIT} (BENCH_KIT=...): {e}")

bench_kit.require("0.1.4")
os.chdir(HERE.parent)  # the matrix's commands and paths are relative to the repo root
sys.exit(chunks.main(sys.argv[1:], defaults={"matrix": "bench/matrix.toml", "results": "bench/results"}))
