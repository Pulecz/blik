"""S23: medians per clip x mode from run.sh's jsonl (python -I summary.py results/DATE.jsonl)."""
import json
import statistics
import sys

rows = [json.loads(line) for line in open(sys.argv[1])]
by = {}
for r in rows:
    by.setdefault((r["clip"], r["mode"]), []).append(r)
print("| clip | mode | first ms | per keyframe ms | 6 frames ms | 8 frames ms | distinct | peak RSS MB |")
print("|---|---|---|---|---|---|---|---|")
for (clip, mode), rs in sorted(by.items()):
    med = lambda k: statistics.median(r[k] for r in rs)
    if mode == "s17-libav":
        print(f"| {clip} | {mode} (n={len(rs)}) | - | - | - | {med('internal_ms'):.0f} (9 frames) | {rs[0]['distinct']} | - |")
        continue
    each = statistics.median(e for r in rs for e in r["each_ms"])
    six = statistics.median(r["core_ms"] + r["t6_ms"] for r in rs)
    eight = statistics.median(r["core_ms"] + r["t8_ms"] for r in rs)
    print(f"| {clip} | {mode} t{rs[0]['threads']} (n={len(rs)}) | {med('first_ms'):.0f} | {each:.0f} | {six:.0f} | {eight:.0f} | "
          f"{min(r['distinct'] for r in rs)} | {med('vmhwm_kb') / 1024:.0f} |")
