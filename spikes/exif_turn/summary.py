#!/usr/bin/env python
"""S26: one run.sh log -> median ms and peak per way, against today's; the compare lines.

  python -I spikes/exif_turn/summary.py spikes/exif_turn/results/<log>
"""

import re
import statistics
import sys


def main():
    text = open(sys.argv[1]).read()
    runs = {}
    sums = {}
    for line in text.splitlines():
        kv = dict(re.findall(r"(\w+)=(\S+)", line))
        if "round" in kv and "ms" in kv:
            key = f"strips {kv['n']}" if kv["mode"] == "strips" else kv["mode"]
            runs.setdefault(key, []).append((float(kv["ms"]), int(kv["time_peak_kb"]) // 1024, int(kv["rgba_mb"])))
            sums.setdefault(key, set()).add(kv["sum"])
    today = statistics.median(r[0] for r in runs["today"])
    print("way          median ms  x today  peak MiB  RGBA MiB  peak / RGBA  checksum = today's")
    for key, rs in runs.items():
        ms = statistics.median(r[0] for r in rs)
        peak = max(r[1] for r in rs)
        rgba = rs[0][2]
        same = "yes" if sums[key] == sums["today"] else "no"
        print(f"{key:<12} {ms:>9.0f}  {ms / today:>7.2f}  {peak:>8}  {rgba:>8}  {peak / rgba:>11.2f}  {same}")
    for line in text.splitlines():
        if line.startswith("compare="):
            print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
