#!/usr/bin/env python
"""T-309: two ui-shots sets compared shot by shot: changed pixels and their bounding box.

  python -I scripts/shots-diff.py BEFORE AFTER [--noise BEFORE2] [--html DIR]

BEFORE and AFTER are ui-shots folders (OUT=DIR python -I scripts/ui-shots.py), each holding <size>/<name>.png.
One line per shot in either set: `same`, `N changed pixels in x0,y0 .. x1,y1`, a size mismatch, or missing on a
side. --noise names a second BEFORE set taken from the same binary: a shot that differs between BEFORE and
BEFORE2 (a playing video, a clock) is non-deterministic, said in its line and left out of the verdict; a shot
missing from either BEFORE set is left out the same way. --html DIR writes DIR/index.html: each changed shot
before beside after, whole and cut to its changed box (doubled when small), for a look change read side by
side (the web KB's local page; never opened by the session). Exits 0 when every deterministic shot is the
same, 1 otherwise, 2 on bad arguments.
"""
import html
import shutil
import sys
import urllib.parse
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


PAGE_HEAD = """<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<style>
:root {{ --bg: #14161a; --panel: #1c1f26; --fg: #e6e8ec; --muted: #8b93a1; --line: #2a2e37; }}
@media (prefers-color-scheme: light) {{
  :root {{ --bg: #f6f7f9; --panel: #ffffff; --fg: #1b1e24; --muted: #5d6573; --line: #d9dde4; }}
}}
body {{ margin: 0 auto; max-width: 1880px; padding: 16px; background: var(--bg); color: var(--fg);
  font: 14px/1.5 system-ui, sans-serif; }}
h1 {{ font-size: 20px; }} h2 {{ font-size: 16px; margin-top: 32px; border-bottom: 1px solid var(--line); }}
.pair {{ display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }}
figure {{ margin: 0; }} img {{ max-width: 100%; border: 1px solid var(--line); image-rendering: pixelated; }}
figcaption, .muted {{ color: var(--muted); font-size: 13px; }}
</style>
</head>
<body>
<h1>{title}</h1>
<p class="muted">Before: {before}. After: {after}. Each changed shot: its changed box cut out (doubled
when under 400 px wide), then the whole shot.</p>
"""


def link(path):
    """A path as an address inside the page, whatever the shot is called."""
    return html.escape(urllib.parse.quote(path))


def write_page(out, before, after, a, b, shown):
    """DIR/index.html and DIR/img/: each changed shot before beside after, its box and the whole shot."""
    img = out / "img"
    img.mkdir(parents=True, exist_ok=True)
    parts = [PAGE_HEAD.format(title=f"blik shots: {html.escape(after.name)} against {html.escape(before.name)}",
                              before=html.escape(str(before)), after=html.escape(str(after)))]
    for name, (n, (x0, y0, x1, y1)) in shown:
        stem = name.replace("/", "-")
        row = []
        for side, src in (("before", a[name]), ("after", b[name])):
            whole = img / f"{stem}-{side}.png"
            shutil.copyfile(src, whole)
            with Image.open(src) as im:
                pad = 24
                box = (max(0, x0 - pad), max(0, y0 - pad),
                       min(im.width, x1 + pad + 1), min(im.height, y1 + pad + 1))
                cut = im.crop(box)
                if cut.width < 400:
                    cut = cut.resize((cut.width * 2, cut.height * 2), Image.NEAREST)
                cut.save(img / f"{stem}-{side}-box.png")
            row.append((side, f"img/{stem}-{side}-box.png", f"img/{stem}-{side}.png"))
        parts.append(f"<h2>{html.escape(name)}</h2>\n<p class=\"muted\">{n} changed pixels in "
                     f"{x0},{y0} .. {x1},{y1}</p>\n<div class=\"pair\">")
        for side, box, _ in row:
            parts.append(f"<figure><img src=\"{link(box)}\" alt=\"{side}, the changed box\"><figcaption>{side}"
                         "</figcaption></figure>")
        parts.append("</div>\n<div class=\"pair\">")
        for side, _, whole in row:
            parts.append(f"<figure><img src=\"{link(whole)}\" alt=\"{side}, the whole shot\"><figcaption>{side}, "
                         "whole</figcaption></figure>")
        parts.append("</div>")
    parts.append("</body>\n</html>\n")
    (out / "index.html").write_text("\n".join(parts))


def main(argv):
    args = list(argv)
    opts = {}
    for flag in ("--noise", "--html"):
        if flag in args:
            i = args.index(flag)
            if i + 1 >= len(args):
                print(f"{flag} needs a folder", file=sys.stderr)
                return 2
            opts[flag] = Path(args[i + 1])
            del args[i:i + 2]
    noise, page = opts.get("--noise"), opts.get("--html")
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
    shown = []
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
            if not isinstance(d, str):
                shown.append((name, d))
    print(f"shots-diff: {same} same, {changed} changed or missing, {skipped} left out")
    if page:
        write_page(page, before, after, a, b, shown)
        print(f"shots-diff: {page / 'index.html'} ({len(shown)} changed shots)")
    return 0 if changed == 0 else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
