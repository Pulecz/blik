"""blik's fuzz targets (T-295, D-319): build them with cargo-fuzz and run each one for a set time,
several at once, with libFuzzer's value profile (the Rust KB's cargo-fuzz lesson). Seeds come from
blik's test pictures; the corpus grows in fuzz/corpus/TARGET, a crash lands in fuzz/artifacts/TARGET
(both gitignored). Prints one line per target: its inputs, its corpus, its crashes.

`--plant` builds with the `plant` feature (every target panics on the 3-byte input "PLT"), starts each
target from an empty corpus and passes only when every target finds that crash: the check that a run
of this length finds a crash behind a multi-byte compare.

usage, from the repo root:
  python -I scripts/fuzz-run.py --seconds 900 [--jobs 8] [--long TARGET=SECONDS ...] [TARGET ...]
  python -I scripts/fuzz-run.py --plant --seconds 120
"""
import argparse
import os
import queue
import re
import shutil
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FUZZ = ROOT / "fuzz"
# the plant build has a target folder of its own, so a planted run and a real one can run side by side
def bin_dir(plant):
    return FUZZ / ("target-plant" if plant else "target") / "x86_64-unknown-linux-gnu" / "release"
DATA = ROOT / "crates" / "blik-core" / "testdata"
# the seeds of each target: blik's test pictures by suffix (none: libFuzzer starts from nothing)
SEEDS = {
    "turbojpeg": (".jpg",), "jpeg_header": (".jpg",), "exif": (".jpg",), "raw": (".jpg",), "libjxl": (".jxl",),
    "libwebp": (".webp",),
    # T-295's split: one target per format (the many-format targets missed the planted crash in 900 s)
    "image_png": (".png",), "image_tiff": (".tif",), "image_sniff": (".jpg", ".png", ".tif", ".heic", ".avif", ".jxl"),
    "check_jpeg": (".jpg",), "check_png": (".png",), "check_webp": (".webp",), "check_bmff": (".heic", ".avif"),
    "libheif_decode": (".heic", ".avif"), "libheif_profile": (".heic", ".avif"),
}
# testdata holds no GIF, BMP or SVG: their targets start from one small file written here
GIF_1X1 = (b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff"
           b",\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02D\x01\x00;")
BMP_1X1 = (b"BM" + (58).to_bytes(4, "little") + bytes(4) + (54).to_bytes(4, "little")
           + (40).to_bytes(4, "little") + (1).to_bytes(4, "little") + (1).to_bytes(4, "little")
           + (1).to_bytes(2, "little") + (24).to_bytes(2, "little") + bytes(4) + (4).to_bytes(4, "little")
           + (2835).to_bytes(4, "little") * 2 + bytes(8) + b"\x33\x33\xcc\x00")
SVG_SMALL = b'<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="#c33"/></svg>\n'
WRITTEN = {"image_gif": ("1x1.gif", GIF_1X1), "check_gif": ("1x1.gif", GIF_1X1), "image_bmp": ("1x1.bmp", BMP_1X1),
           "image_svg": ("small.svg", SVG_SMALL)}
# how long a run may go past its own time limit before its session is stopped (a decode stuck in C)
GRACE_S = 120


def targets():
    return sorted(p.stem for p in (FUZZ / "fuzz_targets").glob("*.rs"))


def build(plant):
    cmd = ["cargo", "fuzz", "build", "-O"] + (["--features", "plant", "--target-dir", "target-plant"] if plant else [])
    env = dict(os.environ, RUSTC_BOOTSTRAP="1")
    r = subprocess.run(cmd, cwd=FUZZ, env=env, stdin=subprocess.DEVNULL, check=False)
    if r.returncode != 0:
        sys.exit(f"fuzz: the build failed ({' '.join(cmd)})")


def seed(name, corpus):
    """Copy the test pictures of the target's kinds into an empty corpus (a corpus that grew stays)."""
    if any(corpus.iterdir()):
        return
    for p in sorted(DATA.iterdir()):
        if p.suffix in SEEDS.get(name, ()) and p.stat().st_size <= 1 << 20:
            shutil.copy(p, corpus / p.name)
    if name in WRITTEN:
        (corpus / WRITTEN[name][0]).write_bytes(WRITTEN[name][1])
    if name == "libarchive":
        book = corpus / "seed.cbz"
        src = min(DATA.glob("cc0-camera-*.jpg"))
        subprocess.run(["bsdtar", "-c", "-f", str(book), "--format", "zip", "-C", str(DATA), src.name],
                       cwd=corpus, check=True, stdin=subprocess.DEVNULL)
    if name == "comicinfo":
        (corpus / "manga.xml").write_text("<ComicInfo><Manga>YesAndRightToLeft</Manga></ComicInfo>\n")
    if name == "xmp":
        (corpus / "a.xmp").write_text('<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF><rdf:Description '
                                      'xmp:Rating="4" xmp:Label="Red"/></rdf:RDF></x:xmpmeta>\n')
    if name == "ipc":
        (corpus / "line").write_text('{"command": ["set_property", "pause", true], "request_id": 7}\n')
    if name == "config":
        (corpus / "config.toml").write_text('[ui]\nchrome = "minimal"\n[perf]\ncache_mb = 256\n')
    if name == "lut":
        (corpus / "a.cube").write_text('TITLE "two"\nLUT_3D_SIZE 2\n' + "".join(
            f"{r} {g} {b}\n" for b in (0, 1) for g in (0, 1) for r in (0, 1)))
    if name == "url":
        (corpus / "url").write_text("https://example.org/a.jpg\n")
        (corpus / "link").write_text("blik://show?path=/a%20b/%C5%BE.jpg")


def start(name, run, seconds, plant):
    corpus = FUZZ / "corpus" / name
    if plant:
        corpus = run / "plant-corpus" / name
        shutil.rmtree(corpus, ignore_errors=True)
    corpus.mkdir(parents=True, exist_ok=True)
    if not plant:
        seed(name, corpus)
    arts = (run / "plant-artifacts" if plant else FUZZ / "artifacts") / name
    arts.mkdir(parents=True, exist_ok=True)
    log = run / f"{name}{'-plant' if plant else ''}.log"
    cmd = [str(bin_dir(plant) / name), str(corpus), f"-artifact_prefix={arts}/", f"-max_total_time={seconds}",
           "-timeout=10", "-rss_limit_mb=2048", "-use_value_profile=1", "-print_final_stats=1"]
    env = dict(os.environ, BLIK_FUZZ_DIR=str(run))
    out = log.open("w")
    proc = subprocess.Popen(cmd, cwd=run, env=env, stdin=subprocess.DEVNULL, stdout=out,
                            stderr=subprocess.STDOUT, start_new_session=True)
    # a finding of an earlier run stays in fuzz/artifacts (its file is the reproducer); this run counts its own
    before = {p.name for p in arts.iterdir()}
    return {"name": name, "proc": proc, "log": log, "out": out, "arts": arts, "corpus": corpus, "before": before,
            "deadline": time.monotonic() + seconds + GRACE_S}


def finish(job):
    """Wait for the run's own end; past its grace, stop its session (the pid recorded at start)."""
    try:
        code = job["proc"].wait(max(0.0, job["deadline"] - time.monotonic()))
    except subprocess.TimeoutExpired:
        os.killpg(job["proc"].pid, signal.SIGKILL)
        code = job["proc"].wait()
        job["stuck"] = True
    job["out"].close()
    job["code"] = code
    text = job["log"].read_text(errors="replace")
    m = re.search(r"stat::number_of_executed_units:\s*(\d+)", text)
    job["execs"] = int(m.group(1)) if m else 0
    job["crashes"] = sorted(p.name for p in job["arts"].iterdir() if p.name not in job["before"])
    job["planted"] = "planted crash (T-295" in text
    job["units"] = sum(1 for _ in job["corpus"].iterdir())
    return job


def longer(text):
    name, _, seconds = text.partition("=")
    if name not in targets() or not seconds.isdigit():
        raise argparse.ArgumentTypeError(f"{text!r} is no TARGET=SECONDS")
    return name, int(seconds)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seconds", type=int, required=True)
    ap.add_argument("--jobs", type=int, default=8)
    ap.add_argument("--long", type=longer, action="append", default=[], metavar="TARGET=SECONDS",
                    help="a time of its own for a target; it starts before the others")
    ap.add_argument("--plant", action="store_true")
    ap.add_argument("only", nargs="*")
    a = ap.parse_args()
    names = a.only or targets()
    unknown = sorted(set(names) - set(targets()))
    if unknown:
        sys.exit(f"fuzz: no such target: {' '.join(unknown)}")
    long = dict(a.long)
    times = {n: long.get(n, a.seconds) for n in sorted(names, key=lambda n: -long.get(n, a.seconds))}
    build(a.plant)
    run = FUZZ / "work"
    run.mkdir(exist_ok=True)
    # a slot takes the next target when its last one ends
    slots = [0] * a.jobs
    for s in times.values():
        slots[slots.index(min(slots))] += s
    print(f"fuzz: {len(names)} targets, {a.seconds} s each{''.join(f', {n} {s} s' for n, s in long.items())}, "
          f"{a.jobs} at once: at most about {max(slots)} s"
          f"{' (plant: a run ends at its find)' if a.plant else ''}", flush=True)
    # a worker per slot takes the next target as soon as its run ends (a planted run ends at its find)
    todo, done, errors, lock = queue.SimpleQueue(), [], [], threading.Lock()
    for n in times:
        todo.put(n)
    t0 = time.monotonic()

    def worker():
        while True:
            try:
                name = todo.get_nowait()
            except queue.Empty:
                return
            try:
                j = finish(start(name, run, times[name], a.plant))
            except Exception as e:  # noqa: BLE001  (reported at the end, the other runs go on)
                with lock:
                    errors.append(f"{name}: {e!r}")
                continue
            with lock:
                done.append(j)
                print(f"  {j['name']}: {j['execs']} inputs, corpus {j['units']}, crashes {len(j['crashes'])}"
                      f"{', planted found' if j['planted'] else ''}"
                      f"{', STOPPED past its time' if j.get('stuck') else ''}"
                      f" ({len(done)} of {len(names)}, {time.monotonic() - t0:.0f} s)", flush=True)

    workers = [threading.Thread(target=worker) for _ in range(min(a.jobs, len(names)))]
    for w in workers:
        w.start()
    for w in workers:
        w.join()
    if errors:
        print("CHECK FAIL: the runner itself failed on: " + "; ".join(errors))
        return 1
    if a.plant:
        missed = [j["name"] for j in done if not j["planted"]]
        print("CHECK ok: every target found the planted crash" if not missed else
              f"CHECK FAIL: the planted crash was not found by: {' '.join(missed)}")
        return 1 if missed else 0
    bad = [j for j in done if j["crashes"] or j.get("stuck")]
    for j in bad:
        print(f"  {j['name']}: {' '.join(j['crashes']) or 'stopped past its time'} (log {j['log']})")
    print("CHECK ok: no crash, no stuck run" if not bad else f"CHECK FAIL: {len(bad)} targets with a finding")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
