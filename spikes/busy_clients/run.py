#!/usr/bin/env python
"""S16 busy_clients: does a desktop full of other clients delay what the bench's probe sees? See RUN.md.

usage (repo root):  python -I spikes/busy_clients/run.py --clients 60 --tag c60-r1
"""
import argparse
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
sys.path.insert(0, str(REPO / "bench"))
import bench  # noqa: E402

# Each client: a foot terminal that prints a line and sets its own title every 50 ms, as a live terminal
# session might. Its config dir is empty (scratch), never the owner's foot.ini.
LOOP = 'i=0; while :; do i=$((i+1)); printf "\\033]0;busy %s\\007%s\\n" "$i" "$i"; sleep 0.05; done'
BENCH_ARGS = ["--rig", "headless", "--no-net", "--set", "g80-jpeg", "--viewers", "blik,swayimg,qview", "--runs", "15",
              "--next", "--force"]


def busy_windows():
    n, stack = 0, [bench.sway_json("get_tree")]
    while stack:
        node = stack.pop()
        n += node.get("app_id") == "s16-busy"
        for k in ("nodes", "floating_nodes"):
            stack.extend(node.get(k, []))
    return n


class Busy(bench.Bench):
    clients = 0

    def start_headless(self):
        """The rig as bench.py starts it, then the busy clients on their own workspace of the rig's sway (the
        driver's environment points at the rig by now); bench.py's workspace_setup then moves to `bench`,
        so the clients sit hidden, as the owner's terminals do during a DP-1 batch."""
        super().start_headless()
        self.busy = []
        if not self.clients:
            return
        bench.swaymsg("workspace", "busy")
        cfg = self.scratch / "s16-xdg"
        cfg.mkdir(parents=True, exist_ok=True)
        env = {**os.environ, "XDG_CONFIG_HOME": str(cfg)}
        for _ in range(self.clients):
            self.busy.append(subprocess.Popen(["foot", "--app-id", "s16-busy", "sh", "-c", LOOP], env=env,
                                              start_new_session=True, stdout=subprocess.DEVNULL,
                                              stderr=subprocess.DEVNULL))
        deadline, n = time.monotonic() + 30, 0
        while time.monotonic() < deadline and n < self.clients:
            time.sleep(0.2)
            n = busy_windows()
        bench.log(f"S16: {n} of {self.clients} busy clients mapped on workspace busy")
        if n < self.clients:
            self.stop_busy()
            self.kit_rig.down(quiet=True)
            raise SystemExit("S16: not every busy client mapped")

    def stop_busy(self):
        """Only the clients started here, by their own process groups (start_new_session)."""
        for p in getattr(self, "busy", []):
            if p.poll() is None:
                os.killpg(p.pid, signal.SIGTERM)
        for p in getattr(self, "busy", []):
            try:
                p.wait(2)
            except subprocess.TimeoutExpired:
                os.killpg(p.pid, signal.SIGKILL)
                p.wait(2)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--clients", type=int, required=True)
    ap.add_argument("--tag", required=True)
    a = ap.parse_args()
    sys.argv = ["bench.py", *BENCH_ARGS, "--tag", f"s16-{a.tag}"]
    Busy.clients = a.clients
    b = Busy(bench.parse())
    out = HERE / "results"
    out.mkdir(exist_ok=True)
    b.results_dir = out
    b.csv_path = out / b.csv_path.name
    b.proof_dir = out / b.csv_path.stem / "proof"
    b.rig["s16_busy_clients"] = str(a.clients)
    try:
        return b.main()
    finally:
        b.stop_busy()


if __name__ == "__main__":
    sys.exit(main())
