#!/usr/bin/env python
"""Run a named bench run from bench/matrix.toml in chunks of about 30 minutes (journal 0097, D-113).

usage: python -I bench/chunks.py --status RUN
       python -I bench/chunks.py --run RUN [--only ID,ID] [--redo]

--run runs the chunks not done yet (or only the listed ones), one bench.py call each, tag RUN-ID:
its own CSV + rig manifest in bench/results/. Done chunks are recorded in
bench/results/RUN.state.json, so a crashed chunk reruns alone (--redo runs done ones again).

Before EVERY chunk it checks, and refuses with the fix printed:
  - the CPU governor is `performance` on every CPU (the owner runs the sudo line; owner 2026-10-08)
  - the running kernel is the installed one (else: reboot first)
  - load1 is under 1.5 (waits up to 5 minutes for it)
  - DP-1 is active at 3440x1440
  - no other bench.py is running
After the last chunk it prints the line that puts the governor back to powersave.
Every display-taking run needs the owner's go (CLAUDE.md): this script is started only after it.
"""

import argparse
import json
import subprocess
import sys
import time
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"
sys.path.insert(0, str(HERE))
import manifest  # noqa: E402 - sibling module

GOV_ON = "sudo cpupower frequency-set -g performance"
GOV_OFF = "sudo cpupower frequency-set -g powersave"


def log(msg):
    print(f"chunks: {msg}", flush=True)


def load_run(name):
    matrix = tomllib.loads((HERE / "matrix.toml").read_text())
    if name not in matrix:
        raise SystemExit(f"chunks: no run {name!r} in matrix.toml (have {', '.join(matrix)})")
    return matrix[name]


def state_path(name):
    return RESULTS / f"{name}.state.json"


def load_state(name):
    p = state_path(name)
    return json.loads(p.read_text()) if p.exists() else {}


def save_state(name, state):
    state_path(name).write_text(json.dumps(state, indent=1, sort_keys=True) + "\n")


def problems():
    """What stops a chunk now, each with its fix; [] = ready."""
    out = []
    gov = manifest.cpu_state()["governor"]
    if gov != "performance":
        out.append(f"CPU governor is {gov!r}: run  {GOV_ON}  then tell the LLM")
    k = manifest.kernel()
    if not k["match"]:
        out.append(f"running kernel {k['running']} is not the installed {k['installed']}: reboot first")
    outs = manifest._outputs()
    dp1 = [o for o in outs if isinstance(o, dict) and o.get("name") == "DP-1" and o.get("active")] if isinstance(outs, list) else []
    if not dp1 or not str(dp1[0].get("mode", "")).startswith("3440x1440@"):
        out.append("DP-1 is not active at 3440x1440")
    ps = subprocess.run(["ps", "-eo", "args", "--no-headers"], capture_output=True, text=True).stdout.splitlines()
    if any("bench/bench.py" in a and a.split()[0].endswith("python") for a in ps):
        out.append("another bench.py is running")
    return out


def wait_for_load(limit=1.5, max_wait=300):
    t_end = time.monotonic() + max_wait
    while True:
        load1 = float(Path("/proc/loadavg").read_text().split()[0])
        if load1 < limit:
            return load1
        if time.monotonic() > t_end:
            raise SystemExit(f"chunks: load1 {load1:.2f} still over {limit} after {max_wait // 60} min; "
                             f"top now: {', '.join(manifest._top_processes(5))}")
        log(f"load1 {load1:.2f} - waiting for it to fall under {limit}")
        time.sleep(15)


def status(name, run, state):
    chunks = run["chunk"]
    left = [c for c in chunks if c["id"] not in state]
    print(f"{name}: {run.get('note', '')}")
    for c in chunks:
        s = state.get(c["id"])
        print(f"  {c['id']:14} {'done ' + s['finished'] + ', ' + str(s['minutes']) + ' min' if s else 'left, ~' + str(c['estimate_min']) + ' min'}")
    print(f"  {len(left)} left, about {sum(c['estimate_min'] + c.get('pause_before_min', 0) for c in left)} min")


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--status", metavar="RUN")
    ap.add_argument("--run", metavar="RUN")
    ap.add_argument("--only", default="", help="comma list of chunk ids")
    ap.add_argument("--redo", action="store_true", help="also run chunks already done")
    args = ap.parse_args()
    name = args.status or args.run
    if not name:
        ap.print_help()
        return 2
    run = load_run(name)
    state = load_state(name)
    if args.status:
        status(name, run, state)
        return 0
    only = set(args.only.split(",")) if args.only else None
    todo = [c for c in run["chunk"] if (only is None or c["id"] in only) and (args.redo or c["id"] not in state)]
    if not todo:
        log("nothing left to run")
        status(name, run, state)
        return 0
    for c in todo:
        if c.get("pause_before_min"):
            log(f"chunk {c['id']}: pausing {c['pause_before_min']} min first (matrix.toml)")
            time.sleep(c["pause_before_min"] * 60)
        bad = problems()
        if bad:
            for b in bad:
                log("NOT READY: " + b)
            return 3
        load1 = wait_for_load()
        tag = f"{name}-{c['id']}"
        argv = [sys.executable, "-I", str(HERE / "bench.py"), *c["args"], "--tag", tag]
        log(f"chunk {c['id']} (~{c['estimate_min']} min, load1 {load1:.2f}): {' '.join(argv[2:])}")
        t0 = time.monotonic()
        rc = subprocess.run(argv).returncode
        minutes = round((time.monotonic() - t0) / 60, 1)
        if rc != 0:
            log(f"chunk {c['id']} FAILED (exit {rc}) after {minutes} min - not recorded; rerun with --only {c['id']}")
            return rc
        csvs = sorted(str(p.relative_to(HERE.parent)) for p in RESULTS.glob(f"*-{tag}.csv"))
        state[c["id"]] = {"finished": time.strftime("%Y-%m-%d %H:%M"), "minutes": minutes, "csv": csvs}
        save_state(name, state)
        log(f"chunk {c['id']} done in {minutes} min: {', '.join(csvs)}")
    status(name, run, state)
    log(f"all asked chunks done - the owner may now run:  {GOV_OFF}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
