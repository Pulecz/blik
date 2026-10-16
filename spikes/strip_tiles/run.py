#!/usr/bin/env python
"""Spike S21 driver (RUN.md): generate the strips, run every variant in bench_kit's private headless
sway (never the owner's screen), capture the seam, print one line per run.

usage (from blik's root, after `cargo build --release --offline` in spikes/strip_tiles):
    python -I ../bench_kit/tools/busy.py -- python -I spikes/strip_tiles/run.py [runs]
"""

import os
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
KIT = Path(os.environ.get("BENCH_KIT", ROOT.parent / "bench_kit"))
SPIKE = ROOT / "spikes" / "strip_tiles" / "target" / "release" / "blik-strip-tiles-spike"
SCRATCH = ROOT / "bench" / "scratch" / "strip_tiles"
PICS = ROOT / "bench" / "images" / "public-strips"
SOURCES = [PICS / "a-strip-5-gutters.png", PICS / "c-strip-10-touching.jpg"]
RUNS = int(sys.argv[1]) if len(sys.argv) > 1 else 3


class Show:
    def __init__(self, env, *args):
        self.out = []
        self.proc = subprocess.Popen([str(SPIKE), "show", *map(str, args)], env=env, cwd=SCRATCH,
                                     stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                     start_new_session=True)
        threading.Thread(target=self._pump, daemon=True).start()

    def _pump(self):
        for line in self.proc.stdout:
            self.out.append(line.rstrip("\n"))

    def line(self, prefix, timeout):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            hit = [x for x in self.out if x.startswith(prefix)]
            if hit:
                return hit[-1]
            if self.proc.poll() is not None:
                time.sleep(0.2)
                hit = [x for x in self.out if x.startswith(prefix)]
                return hit[-1] if hit else None
            time.sleep(0.02)
        return None

    def stop(self):
        """By the recorded pid only (never by name)."""
        if self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(5)


def gen(name, height):
    out = SCRATCH / name
    if not out.exists():
        subprocess.run([str(SPIKE), "gen", str(out), str(height), *map(str, SOURCES)], check=True)
    return out


def main():
    if not SPIKE.exists():
        print(f"no {SPIKE}: build the spike first", file=sys.stderr)
        return 2
    SCRATCH.mkdir(parents=True, exist_ok=True)
    s8192 = gen("s8192.png", 8192)
    strips = [gen("s32000.png", 32000), gen("s65000.png", 65000)]
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    rig = kit_rig.Rig("blik-s21", SCRATCH / "rig")
    rig.up(gui=True)
    try:
        env = rig.env_for("blik-s21", fresh=True)
        drv = rig.driver_env()
        variants = [("single", []), ("all", []), ("all", ["--overlap", 1]), ("lazy", []),
                    ("lazy", ["--overlap", 1])]
        for strip in strips:
            for mode, extra in variants:
                for n in range(RUNS):
                    s = Show(env, mode, strip, *extra, "--scroll", 40)
                    try:
                        ready = s.line("ready", 60)
                        done = s.line("scroll", 180)
                    finally:
                        s.stop()
                    tag = f"{strip.stem} {mode}{' ov1' if extra else ''} run {n + 1}"
                    print(f"PERF {tag} | {ready} | {done}", flush=True)
                    if not done:
                        print("\n".join(s.out[-5:]), flush=True)
        # The seam: the 8192 strip fits one texture whole, so `single` is the reference; the tiled
        # draws put the 4096 seam 200 source rows below the window's top.
        shots = {}
        for mode, extra in [("single", []), ("all", []), ("all", ["--overlap", 1])]:
            name = f"seam-{mode}{'-ov1' if extra else ''}.png"
            s = Show(env, mode, s8192, *extra, "--at", 3896, "--hold")
            try:
                ready = s.line("ready", 60)
                time.sleep(0.5)
                subprocess.run(["grim", str(SCRATCH / name)], env=drv, check=True)
            finally:
                s.stop()
            shots[name] = ready
            print(f"SEAM {name} | {ready}", flush=True)
        for other in ("seam-all.png", "seam-all-ov1.png"):
            r = subprocess.run([str(SPIKE), "diff", str(SCRATCH / "seam-single.png"), str(SCRATCH / other)],
                               capture_output=True, text=True, check=True)
            print(f"DIFF single vs {other}: {r.stdout.strip()}", flush=True)
    finally:
        rig.down(quiet=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
