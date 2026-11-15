#!/usr/bin/env python
"""T-309: two ui-shots sets compared shot by shot: changed pixels and their bounding box.

  python -I scripts/shots-diff.py BEFORE AFTER [--noise BEFORE2]

BEFORE and AFTER are ui-shots folders (OUT=DIR python -I scripts/ui-shots.py), each holding <size>/<name>.png.
One line per shot in either set: `same`, `N changed pixels in x0,y0 .. x1,y1`, a size mismatch, or missing on a
side. --noise names a second BEFORE set taken from the same binary: a shot that differs between BEFORE and
BEFORE2 (a playing video, a clock) is non-deterministic, said in its line and left out of the verdict; a shot
missing from either BEFORE set is left out the same way. Exits 0 when every deterministic shot is the same,
1 otherwise, 2 on bad arguments.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image


def shots(d):
    return {p.relative_to(d).with_suffix("").as_posix(): p for p in sorted(d.glob("*/*.png"))}


def pixels(p):
    with Image.open(p) as im:
        return np.asarray(im.convert("RGBA"))


def diff(a, b):
    """None when equal; else (count, (x0, y0, x1, y1)) or a size-mismatch string."""
    pa, pb = pixels(a), pixels(b)
    if pa.shape != pb.shape:
        return f"size {pa.shape[1]}x{pa.shape[0]} against {pb.shape[1]}x{pb.shape[0]}"
    changed = np.any(pa != pb, axis=2)
    n = int(changed.sum())
    if n == 0:
        return None
    ys, xs = np.nonzero(changed)
    return n, (int(xs.min()), int(ys.min()), int(xs.max()), int(ys.max()))


def say(d):
    if isinstance(d, str):
        return d
    n, (x0, y0, x1, y1) = d
    return f"{n} changed pixels in {x0},{y0} .. {x1},{y1}"


def main(argv):
    args = list(argv)
    noise = None
    if "--noise" in args:
        i = args.index("--noise")
        if i + 1 >= len(args):
            print("--noise needs a folder", file=sys.stderr)
            return 2
        noise = Path(args[i + 1])
        del args[i:i + 2]
    if len(args) != 2:
        print(__doc__.strip().splitlines()[2].strip(), file=sys.stderr)
        return 2
    before, after = Path(args[0]), Path(args[1])
    for d in (before, after, noise):
        if d is not None and not d.is_dir():
            print(f"not a folder: {d}", file=sys.stderr)
            return 2
    a, b = shots(before), shots(after)
    n = shots(noise) if noise else {}
    same = changed = skipped = 0
    for name in sorted(set(a) | set(b)):
        if noise and (name not in a or name not in n):
            print(f"{name}: left out, not in both BEFORE sets")
            skipped += 1
            continue
        if noise and diff(a[name], n[name]) is not None:
            print(f"{name}: left out, non-deterministic (BEFORE against BEFORE2: {say(diff(a[name], n[name]))})")
            skipped += 1
            continue
        if name not in b:
            print(f"{name}: missing in AFTER")
            changed += 1
            continue
        if name not in a:
            print(f"{name}: missing in BEFORE")
            changed += 1
            continue
        d = diff(a[name], b[name])
        if d is None:
            print(f"{name}: same")
            same += 1
        else:
            print(f"{name}: {say(d)}")
            changed += 1
    print(f"shots-diff: {same} same, {changed} changed or missing, {skipped} left out")
    return 0 if changed == 0 else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
