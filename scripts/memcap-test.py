#!/usr/bin/env python
"""T-143 (D-205): blik's decode under a memory cap, today's build against another.

Every build x cap x picture folder is one `blik --selftest-decode DIR` (the viewer's decoder, every
file in DIR) inside a transient systemd scope that caps its memory, under /usr/bin/time for the peak:

  systemd-run --user --scope -p MemoryMax=<cap>M -p MemorySwapMax=0 -p OOMPolicy=continue -- ...

The config in its scratch XDG dirs sets `[perf] decode_max_mb` to the cap, so blik's own ceiling
refuses what could never fit. A cell reads `shown` (decoded), `refused` (blik's ceiling line),
`killed` (the cap's out-of-memory kill) or `failed` (any other decode error).

  python -I scripts/memcap-test.py --make                       the test pictures (once)
  python -I scripts/memcap-test.py --blik today=PATH --blik new=PATH [--extra LABEL=DIR] [--caps MB,..]

Pictures (`--make`, in bench/scratch/memcap/<format>/): spike S24's 216 MP CC0 mosaic as PNG, and
the same picture as JPEG, an EXIF-turned JPEG, TIFF, JPEG XL, lossless and lossy WebP (cropped to
its 16383 px limit) and HEIF (a grid of 2048 px HEVC tiles). `--formats jxl,heif` runs only those
folders. An `--extra` folder (the owner's pictures) gives
numbers only: nothing here prints a path or a file name, only the folder's label.
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
BASE = REPO / "bench" / "scratch" / "memcap"
SOURCE = BASE / "png" / "cc0-216mp.png"
CAPS = (512, 1024, 1536, 2048)


def run(argv, **kw):
    return subprocess.run(argv, capture_output=True, text=True, stdin=subprocess.DEVNULL, **kw)


def make(only=()):
    """The pictures, each in its own folder (`only`: these folders); an existing one is kept."""
    if not SOURCE.exists():
        r = run(["sh", "spikes/big_png/make-picture.sh", str(SOURCE)], cwd=REPO)
        if r.returncode:
            sys.exit(f"memcap: the mosaic failed: {r.stderr.strip()[-300:]}")
    steps = [
        ("jpg", "cc0-216mp.jpg", [["vips", "jpegsave", SOURCE, "{out}", "--Q", "90"]]),
        ("jpg-turned", "cc0-216mp-turned.jpg", [["vips", "jpegsave", SOURCE, "{out}", "--Q", "90"],
                                                ["exiftool", "-q", "-overwrite_original", "-Orientation#=6", "{out}"]]),
        ("tif", "cc0-216mp.tif", [["vips", "tiffsave", SOURCE, "{out}", "--compression", "deflate"]]),
        ("jxl", "cc0-216mp.jxl", [["cjxl", SOURCE, "{out}", "-e", "1", "-d", "1", "--quiet"]]),
        # lossless: lossy VP8 refused 12000 x 16383 ("unable to encode"); VP8L has no partition limit
        ("webp", "cc0-196mp.webp", [["vips", "crop", SOURCE, "{tmp}.v", "0", "0", "12000", "16383"],
                                    ["vips", "webpsave", "{tmp}.v", "{out}", "--lossless", "--effort", "0"]]),
        # the same crop lossy (T-150: is lossless's 2x libwebp's own ARGB picture?); cwebp's
        # -partition_limit lets VP8's 512 KB first partition hold a picture this size
        ("webp-lossy", "cc0-196mp-lossy.webp", [["vips", "crop", SOURCE, "{tmp}.png", "0", "0", "12000", "16383"],
                                                ["cwebp", "-quiet", "-mt", "-q", "75", "-partition_limit", "100",
                                                 "{tmp}.png", "-o", "{out}"]]),
        # a grid of 2048 px HEVC tiles, as big HEIFs are stored: one HEVC or AV1 frame of 12000 x 18000
        # was refused ("image too large", vips heifsave); libheif decodes the grid into one picture
        ("heif", "cc0-216mp.heic", [["heif-enc", "--cut-tiles", "2048", "-q", "80", "-p", "preset=ultrafast",
                                     "-o", "{out}", SOURCE]]),
    ]
    for fmt, name, cmds in steps:
        if only and fmt not in only:
            continue
        d = BASE / fmt
        out = d / name
        if out.exists():
            continue
        d.mkdir(parents=True, exist_ok=True)
        tmp = BASE / f"tmp-{fmt}"
        for cmd in cmds:
            argv = [str(a).replace("{out}", str(out)).replace("{tmp}", str(tmp)) for a in cmd]
            r = run(argv)
            if r.returncode:
                print(f"memcap: {fmt}: {argv[0]} {argv[1]} failed: {r.stderr.strip()[-300:]}")
                out.unlink(missing_ok=True)
                break
        Path(f"{tmp}.v").unlink(missing_ok=True)
        Path(f"{tmp}.png").unlink(missing_ok=True)
        size = run(["vipsheader", "-f", "width", str(out)]).stdout.strip() if out.exists() else ""
        print(f"memcap: {fmt}: {'made' if out.exists() else 'NOT made'}" + (f", {size} px wide" if size else ""))


def cell(blik, cap, folder, scratch):
    """One capped run; returns (outcome, peak MB, median ms, ceiling MB, detail)."""
    xdg = scratch / f"cap-{cap}"
    for sub in ("config/blik", "cache", "data", "state"):
        (xdg / sub).mkdir(parents=True, exist_ok=True)
    (xdg / "config/blik/config.toml").write_text(f"[perf]\ndecode_max_mb = {cap}\n")
    env = {"PATH": "/usr/bin:/bin", "HOME": str(xdg), "XDG_CONFIG_HOME": str(xdg / "config"),
           "XDG_CACHE_HOME": str(xdg / "cache"), "XDG_DATA_HOME": str(xdg / "data"),
           "XDG_STATE_HOME": str(xdg / "state"), "XDG_RUNTIME_DIR": f"/run/user/{os.getuid()}",
           "DBUS_SESSION_BUS_ADDRESS": f"unix:path=/run/user/{os.getuid()}/bus"}
    argv = ["systemd-run", "--user", "--scope", "--quiet", "-p", f"MemoryMax={cap}M", "-p", "MemorySwapMax=0",
            "-p", "OOMPolicy=continue", "--", "/usr/bin/time", "-f", "memcap peak_kb=%M", "--",
            str(blik), "--selftest-decode", str(folder)]
    r = run(argv, env=env, timeout=600)
    peak = re.search(r"memcap peak_kb=(\d+)", r.stderr)
    peak_mb = int(peak.group(1)) // 1024 if peak else None
    ceiling = re.search(r"decode ceiling (\d+) MB", r.stdout)
    row = re.search(r"(\d+) ok, \d+ damaged, (\d+) failed; \d+ frames; median (\d+) ms", r.stdout)
    killed = "signal 9" in r.stderr or r.returncode in (137, -9)
    if row and int(row.group(1)) > 0:
        outcome, detail = "shown", ""
    elif row and int(row.group(2)) > 0:
        # the selftest cuts its error lines short; the class is enough (an --extra folder stays numbers
        # only): blik's ceiling, the image crate's limit, or anything else
        if re.search(r"needs \d+ MB decoded, over the", r.stdout):
            outcome, detail = "refused", "blik's ceiling"
        elif "Memory limit exceeded" in r.stdout:
            outcome, detail = "refused", "the image crate's limit"
        else:
            outcome, detail = "failed", "decode error"
    elif killed:
        outcome, detail = "killed", ""
    else:
        outcome, detail = "other", f"rc {r.returncode}"
    ms = int(row.group(3)) if row and int(row.group(1)) > 0 else None
    return outcome, peak_mb, ms, int(ceiling.group(1)) if ceiling else None, detail


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--make", action="store_true", help="make the test pictures and stop")
    ap.add_argument("--blik", action="append", default=[], help="LABEL=PATH of a blik binary (repeat)")
    ap.add_argument("--extra", action="append", default=[], help="LABEL=DIR of more pictures (numbers only)")
    ap.add_argument("--caps", default=",".join(map(str, CAPS)), help="memory caps in MiB")
    ap.add_argument("--formats", default="", help="comma list of picture folders (png,jxl,..); default all")
    a = ap.parse_args()
    if a.make:
        make(a.formats.split(",") if a.formats else ())
        return 0
    if not a.blik:
        ap.error("--blik LABEL=PATH, at least one")
    probe = run(["systemd-run", "--user", "--scope", "--quiet", "-p", "MemoryMax=64M", "--", "true"])
    if probe.returncode:
        sys.exit(f"memcap: systemd-run --user --scope does not run here: {probe.stderr.strip()}")
    builds = [b.split("=", 1) for b in a.blik]
    folders = [(d.name, d) for d in sorted(BASE.iterdir()) if d.is_dir() and d.name not in ("xdg",)
               and not d.name.startswith("tmp-")]
    if a.formats:
        want = a.formats.split(",")
        unknown = sorted(set(want) - {name for name, _ in folders})
        if unknown:
            sys.exit(f"memcap: no picture folder {', '.join(unknown)} (run --make)")
        folders = [f for f in folders if f[0] in want]
    folders += [tuple(e.split("=", 1)) for e in a.extra]
    caps = [int(c) for c in a.caps.split(",")]
    scratch = BASE / "xdg"
    print("build    cap MiB  ceiling  picture      outcome  peak MB  median ms")
    for label, folder in folders:
        for cap in caps:
            for build, path in builds:
                outcome, peak, ms, ceiling, detail = cell(path, cap, Path(folder), scratch)
                print(f"{build:<8} {cap:>7}  {ceiling or '-':>7}  {label:<12} {outcome:<8} {peak or '-':>7}  "
                      f"{ms if ms is not None else '-':>9}" + (f"  {detail}" if detail else ""), flush=True)
    shutil.rmtree(scratch, ignore_errors=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
