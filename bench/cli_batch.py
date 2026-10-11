#!/usr/bin/env python
"""T-067 part 2 (D-131): blik's batch commands against the usual command-line tools, no display.

  python -I bench/cli_batch.py [--runs N] [--only TASK,...] [--selftest]

bench_kit's cmdbench per task: the contenders round-robin, a fresh output folder per launch, wall /
CPU / peak RSS of the process tree, the disturbance monitor, the timed mark held. A verify hook
counts the outputs, checks each one decodes (`magick identify`) and records their total bytes
(`out_bytes`). Every tool runs with its own defaults for parallelism, said per task below.
Every task works on COPIES under bench/scratch/t067-cli, never on bench/images: the originals
(g80-jpeg: the owner's camera JPEGs; formats and pics2, SET.toml / SOURCES.toml say where from)
are only copied, and their names, sizes and times are compared before and after the run - a
change fails the run loudly. Reason: 2026-10-12 a wrong exiftool flag (`-testname`, ignored)
turned the rename dry run into a real rename of g80-jpeg (restored the same night).
  shrink   g80-jpeg (10 camera JPEGs, 16 MP) -> fit 2048 px, JPEG quality 85:
           blik shrink (4 files at once) / magick mogrify / vipsthumbnail (one file at a time,
           each threaded inside; vipsthumbnail shrinks while it decodes)
  webp     g80-jpeg -> WebP quality 80: blik convert / magick mogrify
  avif     web2048 (the 10 at 2048 px) -> AVIF quality 70: blik convert (rav1e) / magick
           mogrify (libheif)
  jpegopt  g80-jpeg, lossless Huffman optimisation: blik optimize / jpegoptim
  pngopt   png (5 PNGs: two screenshots, 8-bit, 16-bit, alpha) at oxipng level 2: blik
           optimize / oxipng -o 2
  rename   g80-jpeg, dry run (nothing moves): blik rename / exiftool '-TestName<DateTimeOriginal'
  dupes    dupes (the 10 originals + their 2048 px copies): blik dupes alone (czkawka_cli is
           not installed: AUR only)
CSV + manifest per task: bench/results/<date>-t067-cli-<task>.csv. --selftest: one run of every
task into bench/scratch, and checks each launch was valid.
"""
import argparse
import csv
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
sys.path.insert(0, str(KIT))
import bench_kit  # noqa: E402
from bench_kit import cmdbench  # noqa: E402

bench_kit.require("0.2.9")

BLIK = os.environ.get("BLIK", "/usr/bin/blik")
IMAGES = ROOT / "bench" / "images"
SCRATCH = ROOT / "bench" / "scratch" / "t067-cli"
OUT = ROOT / "bench" / "results"
PNGS = [IMAGES / "formats" / n for n in ("02-png8.png", "03-png16.png", "12-png-alpha.png")] + sorted(
    (IMAGES / "pics2").glob("*.png"))


def version(argv):
    try:
        r = subprocess.run(argv, capture_output=True, text=True, timeout=10)
        return (r.stdout or r.stderr).splitlines()[0].split(" Copyright")[0].split(" https:")[0].strip()
    except (OSError, IndexError, subprocess.TimeoutExpired):
        return "?"


def files(corpus, *suffixes):
    return sorted(str(p) for p in Path(corpus).iterdir() if p.suffix.lower() in suffixes)


def verify(n_expected, *suffixes):
    """The outputs: as many as expected (0 = report-only, nothing written), each one decodes."""
    def check(c, work, corpus):
        outs = sorted(p for p in Path(work).rglob("*") if p.is_file() and p.suffix.lower() in suffixes)
        if n_expected and len(outs) != n_expected:
            return False, f"{len(outs)} outputs, expected {n_expected}", {}
        if outs:
            r = subprocess.run(["magick", "identify", "-format", "%w\n", *map(str, outs)], capture_output=True, text=True)
            if r.returncode != 0 or len(r.stdout.split()) < len(outs):
                return False, f"an output does not decode: {r.stderr.strip()[:200]}", {}
        return True, "", {"out_bytes": (sum(p.stat().st_size for p in outs), "B")}
    return check


def tasks():
    v = {"blik": version([BLIK, "--version"]), "magick": version(["magick", "-version"]),
         "vips": version(["vips", "--version"]), "jpegoptim": version(["jpegoptim", "--version"]),
         "oxipng": version(["oxipng", "--version"]), "exiftool": "exiftool " + version(["exiftool", "-ver"])}
    jpg = (".jpg", ".jpeg")
    return {
        "shrink": (SCRATCH / "g80", [
            cmdbench.Contender("blik-shrink", lambda w, c: [BLIK, "shrink", "-o", str(w), "--size", "2048",
                                                           "--quality", "85", str(c)], v["blik"], verify(10, *jpg)),
            cmdbench.Contender("magick-mogrify", lambda w, c: ["magick", "mogrify", "-path", str(w), "-resize",
                                                              "2048x2048>", "-quality", "85", *files(c, *jpg)],
                               v["magick"], verify(10, *jpg)),
            cmdbench.Contender("vipsthumbnail", lambda w, c: ["vipsthumbnail", "-s", "2048", "-o",
                                                             f"{w}/%s.jpg[Q=85]", *files(c, *jpg)],
                               v["vips"], verify(10, *jpg)),
        ]),
        "webp": (SCRATCH / "g80", [
            cmdbench.Contender("blik-convert", lambda w, c: [BLIK, "convert", "-o", str(w), "--to", "webp",
                                                            "--quality", "80", str(c)], v["blik"], verify(10, ".webp")),
            cmdbench.Contender("magick-mogrify", lambda w, c: ["magick", "mogrify", "-path", str(w), "-format", "webp",
                                                              "-quality", "80", *files(c, *jpg)],
                               v["magick"], verify(10, ".webp")),
        ]),
        "avif": (SCRATCH / "web2048", [
            cmdbench.Contender("blik-convert", lambda w, c: [BLIK, "convert", "-o", str(w), "--to", "avif",
                                                            "--quality", "70", str(c)], v["blik"], verify(10, ".avif")),
            cmdbench.Contender("magick-mogrify", lambda w, c: ["magick", "mogrify", "-path", str(w), "-format", "avif",
                                                              "-quality", "70", *files(c, *jpg)],
                               v["magick"], verify(10, ".avif")),
        ]),
        "jpegopt": (SCRATCH / "g80", [
            cmdbench.Contender("blik-optimize", lambda w, c: [BLIK, "optimize", "-o", str(w), str(c)], v["blik"],
                               verify(10, *jpg)),
            cmdbench.Contender("jpegoptim", lambda w, c: ["jpegoptim", "-q", "-d", str(w), *files(c, *jpg)],
                               v["jpegoptim"], verify(10, *jpg)),
        ]),
        "pngopt": (SCRATCH / "png", [
            cmdbench.Contender("blik-optimize", lambda w, c: [BLIK, "optimize", "-o", str(w), "--level", "2", str(c)],
                               v["blik"], verify(len(PNGS), ".png")),
            cmdbench.Contender("oxipng", lambda w, c: ["oxipng", "-q", "-o", "2", "--dir", str(w), *files(c, ".png")],
                               v["oxipng"], verify(len(PNGS), ".png")),
        ]),
        "rename": (SCRATCH / "g80", [
            cmdbench.Contender("blik-rename", lambda w, c: [BLIK, "rename", str(c)], v["blik"], verify(0, *jpg)),
            # TestName is exiftool's dry run of a FileName write: it prints the plan, renames nothing.
            cmdbench.Contender("exiftool", lambda w, c: ["exiftool", "-q", "-d", "%Y%m%d_%H%M%S_%%f.%%e",
                                                        "-TestName<DateTimeOriginal", str(c)],
                               v["exiftool"], verify(0, *jpg)),
        ]),
        "dupes": (SCRATCH / "dupes", [
            cmdbench.Contender("blik-dupes", lambda w, c: [BLIK, "dupes", str(c)], v["blik"], verify(0, *jpg)),
        ]),
    }


def snapshot():
    """Names, sizes and modification times of every original picture the tasks copy from."""
    dirs = [IMAGES / "g80-jpeg", IMAGES / "formats", IMAGES / "pics2"]
    return sorted((str(p.relative_to(IMAGES)), p.stat().st_size, p.stat().st_mtime_ns)
                  for d in dirs for p in d.iterdir() if p.is_file())


def corpora():
    """The corpora, built once: copies (the originals are only read)."""
    g80 = SCRATCH / "g80"
    if not g80.exists():
        tmp = SCRATCH / "g80.part"
        shutil.rmtree(tmp, ignore_errors=True)
        tmp.mkdir(parents=True)
        for p in (IMAGES / "g80-jpeg").glob("*.JPG"):
            shutil.copyfile(p, tmp / p.name)
        tmp.rename(g80)
    web = SCRATCH / "web2048"
    if not web.exists():
        tmp = SCRATCH / "web2048.part"
        shutil.rmtree(tmp, ignore_errors=True)
        tmp.mkdir(parents=True)
        subprocess.run(["magick", "mogrify", "-path", str(tmp), "-resize", "2048x2048>", "-quality", "90",
                        *files(g80, ".jpg")], check=True)
        tmp.rename(web)
    png = SCRATCH / "png"
    if not png.exists():
        png.mkdir(parents=True)
        for i, p in enumerate(PNGS, 1):
            shutil.copyfile(p, png / f"{i:02}.png")
    dupes = SCRATCH / "dupes"
    if not dupes.exists():
        dupes.mkdir(parents=True)
        for p in g80.iterdir():
            shutil.copyfile(p, dupes / p.name)
        for p in web.iterdir():
            shutil.copyfile(p, dupes / f"web-{p.name}")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--runs", type=int, default=3)
    ap.add_argument("--only", default="")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    missing = [p for p in [IMAGES / "g80-jpeg", *PNGS] if not p.exists()]
    if missing:
        print(f"missing bench pictures (bench/fetch.py): {len(missing)}", file=sys.stderr)
        return 2
    before = snapshot()
    corpora()
    xdg = SCRATCH / "xdg"
    env = dict(os.environ, XDG_CONFIG_HOME=str(xdg / "config"), XDG_STATE_HOME=str(xdg / "state"),
               XDG_DATA_HOME=str(xdg / "data"), XDG_CACHE_HOME=str(xdg / "cache"))
    only = {t for t in a.only.split(",") if t}
    runs = 1 if a.selftest else a.runs
    bad = []
    for name, (corpus, contenders) in tasks().items():
        if only and name not in only:
            continue
        out = (SCRATCH / "selftest" / f"{name}.csv") if a.selftest else OUT / f"{time.strftime('%Y-%m-%d')}-t067-cli-{name}.csv"
        cmdbench.run(contenders, corpus, name, runs, out, ROOT, scratch=SCRATCH / "work", env=env, project="blik",
                     log=lambda m: print(m, flush=True))
        rows = csv.DictReader(line for line in out.read_text().splitlines() if not line.startswith("#"))
        bad += [f"{name} {r['contender']} run {r['run']}: {r['note']}" for r in rows
                if r["metric"] == "wall_s" and r["valid"] != "yes"]
    shutil.rmtree(SCRATCH / "xdg", ignore_errors=True)
    if snapshot() != before:
        print("cli_batch: an ORIGINAL picture under bench/images changed during the run - stop and look",
              file=sys.stderr)
        return 3
    if a.selftest:
        print(f"selftest: {'PASS' if not bad else 'FAIL'}" + (f" ({len(bad)} invalid rows)" if bad else ""))
        for line in bad[:10]:
            print("  " + line)
        return 1 if bad else 0
    return 0


if __name__ == "__main__":
    sys.exit(main())
