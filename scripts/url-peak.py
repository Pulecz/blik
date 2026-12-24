#!/usr/bin/env python
"""T-378 (image_viewer_organizator:B-88): peak memory of a URL picture at the `[http] max_mb` cap.

  python -I scripts/url-peak.py BLIK [BLIK ...]

Each blik opens one picture over http from a loopback server in this process: a noise PNG of 37 MB
(made here, seeded, so every run serves the same bytes) under `[http] max_mb = 40`. The window runs
in bench_kit's private headless sway, never the owner's screen, with fresh scratch XDG dirs. Once
blik prints `picture drawn` (the decode done and painted), its VmHWM (the peak resident set since it
started) is read from /proc, then it is stopped by its own pid. RUNS (default 3) runs per binary;
prints each run and the median per binary. Every wait is on a line blik prints (D-290)."""
import http.server
import importlib.util
import os
import random
import statistics
import struct
import subprocess
import sys
import threading
import zlib
from pathlib import Path

sys.dont_write_bytecode = True
_spec = importlib.util.spec_from_file_location("chrome_test", Path(__file__).with_name("chrome-test.py"))
cht = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(cht)
ct = cht.ct
wait_for, Blik = ct.wait_for, ct.Blik
suite_waits = ct.suite_waits
ROOT, KIT = ct.ROOT, ct.KIT
SCRATCH = ROOT / "bench" / "scratch" / "url-peak"
ct.SCRATCH = SCRATCH
SIDE = 3600  # 3600 x 3600 RGB noise: 37.1 MB (MiB) of pixels, about as much compressed
CAP_MB = 40


def noise_png(path):
    """A seeded noise PNG (incompressible, so the body is as big as its pixels)."""
    rng = random.Random(88)
    row = SIDE * 3
    raw = b"".join(b"\0" + rng.randbytes(row) for _ in range(SIDE))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    head = struct.pack(">IIBBBBB", SIDE, SIDE, 8, 2, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 1))
                     + chunk(b"IEND", b""))


def vmhwm_kb(pid):
    for line in Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith("VmHWM:"):
            return int(line.split()[1])
    return None


def main():
    if os.environ.get("SELFTEST"):  # D-290's guard, watched failing on planted sleeps
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__, arguments=True)
    bliks = [Path(b).resolve() for b in sys.argv[1:]]  # blik runs in the scratch folder
    if not bliks or not all(b.exists() for b in bliks):
        print("usage: python -I scripts/url-peak.py BLIK [BLIK ...]", file=sys.stderr)
        return 2
    runs = int(os.environ.get("RUNS", "3"))
    SCRATCH.mkdir(parents=True, exist_ok=True)
    pic = SCRATCH / "noise.png"
    if not pic.exists():
        noise_png(pic)
    body_mb = pic.stat().st_size / (1024 * 1024)
    if body_mb >= CAP_MB:
        print(f"the body is {body_mb:.1f} MB, not under the {CAP_MB} MB cap", file=sys.stderr)
        return 2
    (SCRATCH / "peak.toml").write_text(f'[ui]\nchrome = "minimal"\n[http]\nmax_mb = {CAP_MB}\n')

    class Quiet(http.server.SimpleHTTPRequestHandler):
        def send_head(self):  # the one picture, not the folder
            return super().send_head() if self.path == "/noise.png" else self.send_error(404)

        def log_message(self, *args):
            pass

    server = http.server.ThreadingHTTPServer(
        ("127.0.0.1", 0), lambda *a, **k: Quiet(*a, directory=str(SCRATCH), **k))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    url = f"http://127.0.0.1:{server.server_address[1]}/noise.png"
    sys.path.insert(0, str(KIT))
    import bench_kit  # noqa: PLC0415
    bench_kit.require("0.4")
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    rig = kit_rig.Rig("blik-url-peak", SCRATCH / "rig")
    rig.up(gui=True)
    results = {}
    failed = 0
    try:
        for b in bliks:
            ct.BLIK = b
            version = subprocess.run([str(b), "--version"], capture_output=True, text=True,
                                     check=True).stdout.split(" (")[0]
            for k in range(1, runs + 1):
                env = rig.env_for("blik-url-peak", fresh=True)
                w = Blik(env, "--config", str(SCRATCH / "peak.toml"), url, cwd=SCRATCH)
                try:
                    drawn = wait_for(lambda w=w: any(x.startswith("blik: picture drawn") for x in w.out), 60)
                    kb = vmhwm_kb(w.proc.pid) if drawn and w.proc.poll() is None else None
                finally:
                    w.stop()
                if kb is None:
                    failed += 1
                    print(f"FAIL  {b}: run {k}: no picture drawn ({w.out[-2:]}, {w.err[-2:]})")
                    continue
                results.setdefault(str(b), []).append(kb / 1024)
                print(f"      {b} ({version}): run {k}: VmHWM {kb / 1024:.0f} MB")
    finally:
        rig.down(quiet=True)
        server.shutdown()
    print(f"\nbody {body_mb:.1f} MB under [http] max_mb = {CAP_MB}, {SIDE} x {SIDE} RGB "
          f"({SIDE * SIDE * 4 / (1024 * 1024):.1f} MB decoded RGBA)")
    for b, mbs in results.items():
        print(f"median VmHWM {statistics.median(mbs):.0f} MB over {len(mbs)} runs: {b}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
