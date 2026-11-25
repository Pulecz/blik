"""T-371 (B-89): blik's own stamps for its first picture, from a local folder and from the same
files on a network mount, interleaved, on bench_kit's headless rig. Each launch: blik --verbose on
FIRST in its folder, until the first-paint line and the read-ahead's first landed line, then
stopped by its pid; fresh scratch XDG dirs each time. Prints per place the medians of decode_ms
and read_ms (the read inside it), when the decode started after main(), and whether a read-ahead
decode landed before the first paint. Aggregate numbers only; for CC0 sets.

  python -I scripts/nas-open-stamps.py BLIK[,BLIK2...] ROUNDS [LOCAL_DIR NAS_DIR FIRST]

Several binaries (T-386, journal 0414): each round opens every place with every binary, the
binaries' order turned each round, and prints each binary's medians, the first-paint line's
`preread=` words, and the later binaries' medians against the first's.

Defaults: bench/scratch/img-public-camera, the NAS copy B-87 used, cc0-camera-01.jpg. The box's
load moves the decode's CPU time, not the read; run scripts/rig-preflight.py first.
"""
import re
import statistics
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
KIT = REPO.parent / "bench_kit"
SCRATCH = REPO / "bench/scratch/nas-stamps-rig"
PLACES = {
    "local": REPO / "bench/scratch/img-public-camera",
    "nas": Path("/mnt/nas/blik_test/bench/nas-scratch/img-public-camera"),
}
FIRST = "cc0-camera-01.jpg"
sys.path.insert(0, str(KIT))
sys.path.insert(0, str(REPO / "bench"))
import mpv_ipc


def fields(line):
    out = {}
    for f in line.split():
        k, _, v = f.partition("=")
        if v:
            try:
                out[k] = float(v)
            except ValueError:
                pass
    return out


def wait_for(pred, timeout):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if pred():
            return True
        time.sleep(0.02)  # a poll interval, not a stand-in for the event: the loop ends on the line
    return pred()


def one(blik, env, folder):
    p = mpv_ipc.Proc([str(blik), "--verbose", str(folder / FIRST)], env, cwd=str(folder))
    try:
        painted = wait_for(lambda: any(x.startswith("blik: first-paint ") for x in p.out), 20)
        ahead = wait_for(lambda: any(x.startswith("blik: landed ") and " center=0 " in x for x in p.out), 10)
        fp = fields(next((x for x in p.out if x.startswith("blik: first-paint ")), ""))
        landed = [fields(x) for x in p.out if x.startswith("blik: landed ")]
        before = sum(1 for d in landed if d.get("center") == 0 and d.get("unix_ms", 1e18) < fp.get("unix_ms", 0))
        word = re.search(r" preread=(\w+)", next((x for x in p.out if x.startswith("blik: first-paint ")), ""))
        return painted and ahead, fp, before, word.group(1) if word else "none"
    finally:
        p.stop()


def main():
    global FIRST
    if len(sys.argv) not in (3, 6):
        print(__doc__, file=sys.stderr)
        return 2
    bliks, rounds = [Path(x).resolve() for x in sys.argv[1].split(",")], int(sys.argv[2])
    if len(sys.argv) == 6:
        PLACES["local"], PLACES["nas"], FIRST = Path(sys.argv[3]), Path(sys.argv[4]), sys.argv[5]
    for place, folder in PLACES.items():
        if not (folder / FIRST).is_file():
            print(f"{place}: no {FIRST} in that folder (the set copied? the NAS mounted?)", file=sys.stderr)
            return 2
    import bench_kit
    bench_kit.require("0.2.10")
    from bench_kit import rig as kit_rig
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig("blik-t371", SCRATCH)
    rig.up(gui=True)
    res = {(b, k): {"decode": [], "read": [], "start": [], "mono": [], "ahead_before": 0, "fails": 0,
                    "preread": {}} for b in range(len(bliks)) for k in PLACES}
    try:
        for n in range(rounds):
            order = list(range(len(bliks)))
            if n % 2:
                order.reverse()
            for place, folder in PLACES.items():
                for b in order:
                    env = rig.env_for("blik-t371", fresh=True)
                    ok, fp, before, word = one(bliks[b], env, folder)
                    r = res[(b, place)]
                    r["preread"][word] = r["preread"].get(word, 0) + 1
                    if not ok or "read_ms" not in fp:
                        r["fails"] += 1
                        continue
                    r["decode"].append(fp["decode_ms"])
                    r["read"].append(fp["read_ms"])
                    r["mono"].append(fp["mono_ms"])
                    r["start"].append(fp["mono_ms"] - fp["decode_ms"] - fp["scale_ms"] - fp["upload_ms"])
                    r["ahead_before"] += before
    finally:
        rig.down()
    print(f"load at the end: {Path('/proc/loadavg').read_text().split()[:3]}")
    for (b, place), r in res.items():
        print(f"== binary {b + 1} ({bliks[b].relative_to(REPO) if bliks[b].is_relative_to(REPO) else bliks[b].name}), "
              f"{place}: preread {r['preread']}")
        if not r["decode"]:
            print(f"{place}: no stamps ({r['fails']} launches failed)")
            continue
        dec, rd = statistics.median(r["decode"]), statistics.median(r["read"])
        print(f"{place:5}: {len(r['decode'])} opens, decode_ms median {dec:.1f} (min {min(r['decode']):.1f}, "
              f"max {max(r['decode']):.1f}), read_ms median {rd:.1f} (min {min(r['read']):.1f}, max "
              f"{max(r['read']):.1f}), decode without the read {dec - rd:.1f}; read-ahead decodes landed before "
              f"the first paint: {r['ahead_before']}; failed launches {r['fails']}")
        print(f"       first paint at {statistics.median(r['mono']):.0f} ms after main(), the decode (its read first) "
              f"started at {statistics.median(r['start']):.0f} ms (median)")
    for b in range(1, len(bliks)):
        for place in PLACES:
            base, r = res[(0, place)], res[(b, place)]
            if base["read"] and r["read"]:
                print(f"binary {b + 1} against binary 1, {place}: read_ms median "
                      f"{statistics.median(r['read']) - statistics.median(base['read']):+.1f} ms, first paint "
                      f"{statistics.median(r['mono']) - statistics.median(base['mono']):+.1f} ms")
    return 0


if __name__ == "__main__":
    sys.exit(main())
