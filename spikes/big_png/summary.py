"""S24: medians per mode from run.sh logs. usage: python -I summary.py LOG..."""
import re, statistics, sys
for path in sys.argv[1:]:
    lines = open(path).read().splitlines()
    print(lines[0])
    rows = {}
    order = []
    prev = None
    for l in lines:
        m = re.match(r"(\w[\w-]*): (\d+) ms, (.*), VmHWM (\d+) MiB", l)
        if m:
            key = m.group(1)
            if key in ("window", "fromfile"):
                key += " " + m.group(3).split(" at row ")[1].split(" of ")[0]
            prev = key
            rows.setdefault(key, {"ms": [], "mib": [], "what": m.group(3)})["ms"].append(int(m.group(2)))
            rows[key]["mib"].append(int(m.group(4)))
            if key not in order:
                order.append(key)
            continue
        if l.startswith("vips thumbnail"):
            prev = "vips"
            continue
        m = re.match(r"  process: ([\d.]+) s wall, peak RSS (\d+) KB", l)
        if m and prev:
            rows.setdefault(prev, {"ms": [], "mib": [], "what": ""}).setdefault("rss", []).append(int(m.group(2)) // 1024)
            if prev == "vips":
                rows[prev]["ms"].append(int(float(m.group(1)) * 1000))
                if prev not in order:
                    order.append(prev)
        if l.startswith("fit vs") or l.startswith("Error"):
            print(" ", l)
    for k in order:
        r = rows[k]
        print(f"  {k:16} ms {statistics.median(r['ms']):6.0f} {r['ms']}  RSS MiB {statistics.median(r.get('rss',[0])):5.0f} {r.get('rss')}  {r['what']}")
