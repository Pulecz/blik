#!/usr/bin/env python
"""S25: one run.sh log -> median ms and peak per mode, the checksum check, the diff line.

  python -I spikes/heif_tiles/summary.py spikes/heif_tiles/results/<log>
"""

import re
import statistics
import sys


def main():
    text = open(sys.argv[1]).read()
    runs = {}
    sums = set()
    for line in text.splitlines():
        kv = dict(re.findall(r"(\w+)=(\S+)", line))
        if "round" in kv and "ms" in kv:
            key = "whole" if kv["mode"] == "whole" else f"{kv['mode']} {kv['threads']}"
            runs.setdefault(key, []).append((float(kv["ms"]), int(kv["time_peak_kb"]) // 1024, int(kv["rgba_mb"])))
            sums.add(kv["sum"])
    whole = statistics.median(ms for ms, _, _ in runs["whole"])
    print(next(line for line in text.splitlines() if line.startswith("size=")))
    print("mode         median ms  x whole  peak MiB  RGBA MiB  peak / RGBA")
    for key, rs in runs.items():
        ms = statistics.median(r[0] for r in rs)
        peak = max(r[1] for r in rs)
        rgba = rs[0][2]
        print(f"{key:<12} {ms:>9.0f}  {ms / whole:>7.2f}  {peak:>8}  {rgba:>8}  {peak / rgba:>11.2f}")
    stable = re.findall(r"^stable=\d+ .*sum=(\w+)", text, re.M)
    print(f"checksums over the timed runs: {len(sums)} distinct")
    print(f"stable runs: {len(stable)} of 20, {len(set(stable) | sums)} distinct checksum(s) with the timed runs")
    print(next(line for line in text.splitlines() if line.startswith("mode=diff")))
    return 0


if __name__ == "__main__":
    sys.exit(main())
