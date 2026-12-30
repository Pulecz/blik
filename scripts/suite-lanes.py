#!/usr/bin/env python
"""T-276 (D-314): the headless suites but the video one, side by side. Each suite runs on one of the lanes
(one per 5 CPU threads and four at most: 4 on desktop, 3 on testpc, T-631; LANES=N sets it), the longest
budget first onto the lane with the fewest seconds so far; a lane runs its suites one after another. A
suite's output goes to
bench/scratch/installed-test-SUITE.out, and when the suite ends its PASS / FAIL / NOTE / launches lines are
printed whole, with its seconds and the phase's seconds so far. The suites with timing checks (TIMED) run
them with SUITE_TIMED=skip side by side, then alone, one after another, with SUITE_TIMED=only (-timed.out). A suite that
loads the box by itself (ALONE) runs only there.
Then each suite's seconds (side by side plus alone) against its budget and the phase's wall time against
the `lanes` row (scripts/suite-budgets.txt, T-238; BUDGET=N sets every budget). Every wait is a process's
exit; nothing sleeps.

A rig refuses to start above 1.5 busy cores that are not its own, and the suites of the other lanes are not its own:
two of them pass that bar in 5 of 43 readings (testpc, 2026-12-31). The box was looked at before the lanes start, so a
suite refused before its first check is started again (TRIES at most), and a NOTE says how often.

usage, from the repo root: [LANES=N] [BUDGET=N] python -I scripts/suite-lanes.py BLIK SINCE SUITE...   (exit 1 on a FAIL)"""

import os
import re
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TIMED = ("plugin", "collage")  # the suites whose timing checks run alone (plugin X, collage's CPU share)
ALONE = ("answer",)  # several windows at a time: beside it the other lanes' rigs would find the box busy
SUMMARY = re.compile(r"^(\d+)/(\d+) checks PASS$")
SHOWN = re.compile(r"^(PASS|FAIL|NOTE|launches) ")
REFUSED = "rig: refusing to start, the box is busy"  # bench_kit/loadcheck.py, refuse_above
TRIES = 8  # each reads the box for a second first


def budget(host, name):
    """`name`'s seconds on `host` from scripts/suite-budgets.txt (BUDGET=N for all), None without a row."""
    if os.environ.get("BUDGET"):
        return int(os.environ["BUDGET"])
    for line in (ROOT / "scripts" / "suite-budgets.txt").read_text().splitlines():
        f = line.split()
        if len(f) == 3 and not line.startswith("#") and f[0] == host and f[1] == name:
            return int(f[2])
    return None


def lanes_for(suites, n, weights):
    """The suites over `n` lanes: the longest first onto the lane with the fewest seconds so far."""
    loads, lanes = [0] * n, [[] for _ in range(n)]
    for s in sorted(suites, key=lambda s: -weights[s]):
        k = loads.index(min(loads))
        lanes[k].append(s)
        loads[k] += weights[s]
    return [lane for lane in lanes if lane]


def run_suite(suite, blik, since, timed, out):
    """One suite to its exit: (passed, total, ok, seconds); its whole output in `out`. Started again when its rig was
    refused beside the other lanes and nothing was checked yet."""
    for refused in range(TRIES):
        res = run_once(suite, blik, since, timed, out)
        text = out.read_text(errors="replace")
        if res[2] or REFUSED not in text or re.search(r"^(PASS|FAIL) ", text, re.M):
            break
    else:
        refused = TRIES
    if refused:
        end = "never started" if refused == TRIES else "then started"
        out.write_text(f"NOTE  its rig was refused {refused} times beside the other lanes, {end}\n" + text)
    return res


def run_once(suite, blik, since, timed, out):
    """One start of a suite to its exit, as run_suite gives it."""
    env = dict(os.environ, BLIK=blik, BLIK_OLD="none", SINCE=since)
    env.pop("SUITE_TIMED", None)
    if timed:
        env["SUITE_TIMED"] = timed
    t0 = time.monotonic()
    with out.open("w") as f:
        p = subprocess.Popen([sys.executable, "-I", "-u", str(ROOT / "scripts" / f"{suite}-test.py")], cwd=ROOT,
                             env=env, stdin=subprocess.DEVNULL, stdout=f, stderr=subprocess.STDOUT)
        rc = p.wait()
    secs = time.monotonic() - t0
    lines = out.read_text(errors="replace").splitlines()
    m = SUMMARY.match(lines[-1]) if lines else None
    passed, total = (int(m.group(1)), int(m.group(2))) if m else (0, 0)
    return passed, total, rc == 0 and m is not None and passed == total, secs


def block(suite, version, label, out, res):
    """The suite's lines as installed-test prints them, its CHECK line and its seconds."""
    passed, total, ok, secs = res
    lines = out.read_text(errors="replace").splitlines()
    shown = [f"  {re.sub(r' -- .*', '', x)}" for x in lines if SHOWN.match(x)]
    last = lines[-1] if lines else "no output"
    head = f"== {suite}-test (blik {version}) {label}"
    tail = (f"CHECK ok: {suite}-test ({passed}/{total} checks PASS, {secs:.0f} s)" if ok else
            f"CHECK FAIL: {suite}-test ({last}, {secs:.0f} s)")
    return "\n".join([head, *shown, tail])


def main(argv):
    if len(argv) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    blik, since, suites = argv[0], argv[1], argv[2:]
    n = max(1, int(os.environ.get("LANES") or min(4, (os.cpu_count() or 8) // 5)))
    host = os.uname().nodename
    version = subprocess.run([blik, "--version"], capture_output=True, text=True, check=True).stdout.split()[1]
    weights = {s: budget(host, s) for s in suites}
    phase_budget = budget(host, "lanes")
    missing = [s for s, b in weights.items() if b is None] + ([] if phase_budget is not None else ["lanes"])
    if missing:
        print(f"CHECK FAIL: no budget for {' '.join(missing)} on {host} in scripts/suite-budgets.txt (T-238, D-314)")
        return 2
    lanes = lanes_for([s for s in suites if s not in ALONE], n, weights)
    print(f"lanes: {len(lanes)} ({', '.join(' '.join(lane) for lane in lanes)}); alone after: "
          f"{' '.join(s for s in suites if s in TIMED + ALONE) or 'none'}", flush=True)
    t0 = time.monotonic()
    lock = threading.Lock()
    results = {}

    def lane(k, names):
        for s in names:
            out = ROOT / "bench" / "scratch" / f"installed-test-{s}.out"
            res = run_suite(s, blik, since, "skip" if s in TIMED else None, out)
            with lock:
                results[s] = res
                print(block(s, version, f"[lane {k}]", out, res), flush=True)
                print(f"  {res[3]:.0f} s on lane {k}; the phase {time.monotonic() - t0:.0f} s so far", flush=True)

    threads = [threading.Thread(target=lane, args=(k, names)) for k, names in enumerate(lanes, 1)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    alone = {}
    for s in (s for s in suites if s in TIMED):
        out = ROOT / "bench" / "scratch" / f"installed-test-{s}-timed.out"
        alone[s] = run_suite(s, blik, since, "only", out)
        print(block(s, version, "[timing checks alone]", out, alone[s]), flush=True)
    for s in (s for s in suites if s in ALONE):
        out = ROOT / "bench" / "scratch" / f"installed-test-{s}.out"
        results[s] = run_suite(s, blik, since, None, out)
        print(block(s, version, "[alone]", out, results[s]), flush=True)
    wall = time.monotonic() - t0
    fail = False
    for s in suites:
        res, solo = results[s], alone.get(s)
        secs = res[3] + (solo[3] if solo else 0)
        fail = fail or not res[2] or (solo is not None and not solo[2])
        extra = f" (+{solo[3]:.0f} s alone)" if solo else ""
        if secs > weights[s]:
            print(f"CHECK FAIL: {s}-test took {secs:.0f} s{extra}, past its budget of {weights[s]} s on {host} (T-238)")
            fail = True
        else:
            print(f"  budget: {s} {res[3]:.0f} s{extra} of {weights[s]} s on {host}")
    checks = sum(r[1] for r in results.values()) + sum(r[1] for r in alone.values())
    if wall > phase_budget:
        print(f"CHECK FAIL: the lanes took {wall:.0f} s, past their budget of {phase_budget} s on {host} (D-314)")
        fail = True
    else:
        print(f"  lanes: {wall:.0f} s of {phase_budget} s on {host}, {checks} checks in {len(suites)} suites")
    return 1 if fail else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
