"""T-241's launch ledger: every process a suite starts (blik, mpv, a helper blik), the part it ran in,
its seconds from the start to the exit, and the checks that ran while it was up. The inventory of
where a suite's time goes, launch by launch, before checks are merged into fewer launches.

A suite calls `part(name)` as a part begins (a suite without parts: its own name once), `check()` from
its check function, `started(pid, name)` after each launch, and `part_line(name)` / `report(suite)` to
print `launches PART: N, S s, C checks, U while up` and write `SUITE-PID.json` into bench/scratch/launches/ (one
folder every suite and every rig of a parallel run writes, which no suite's cleanup removes;
installed-test empties it as it starts).
The exit is read from a pidfd in a thread of its own, which reaps nothing (Popen still waits for its
child); a launch still up at the report counts to the report's time."""

import json
import os
import select
import threading
import time
from pathlib import Path

DIR = Path(__file__).resolve().parent.parent / "bench" / "scratch" / "launches"
_lock = threading.Lock()
_part = ["-"]
_checks = []
_rows = []
_waiters = []


def part(name):
    """The part the next launches run in."""
    _part[0] = name


def check():
    """A check ran now (called from the suite's check function), in the current part."""
    with _lock:
        _checks.append((time.monotonic(), _part[0]))


def started(pid, name):
    """Process `pid` (`name`: what it is, never a path) was started now; its exit is noted when it comes."""
    row = {"part": _part[0], "name": name, "t0": time.monotonic(), "t1": None}
    with _lock:
        _rows.append(row)
    try:
        fd = os.pidfd_open(pid)
    except OSError:  # gone already: its exit is not known, the report's time stands in
        return

    def wait():
        try:
            select.select([fd], [], [])
            row["t1"] = time.monotonic()
        finally:
            os.close(fd)

    t = threading.Thread(target=wait, daemon=True)
    t.start()
    with _lock:
        _waiters.append(t)


def noted(timeout):
    """Wait until every exit so far is noted, at most `timeout` s (the selftest's; a suite reports as is)."""
    end = time.monotonic() + timeout
    with _lock:
        waiters = list(_waiters)
    for t in waiters:
        t.join(max(0.0, end - time.monotonic()))


def rows():
    """Each launch: part, name, seconds up, checks while up (a launch still up counts to now)."""
    now = time.monotonic()
    with _lock:
        got, checks = [dict(r) for r in _rows], list(_checks)
    for r in got:
        t1 = r["t1"] if r["t1"] is not None else now
        r["s"] = round(t1 - r["t0"], 3)
        r["checks"] = sum(1 for c, _p in checks if r["t0"] <= c <= t1)
        r["up_at_report"] = r["t1"] is None
        del r["t0"], r["t1"]
    return got


def part_checks():
    """Each part's checks, made while it ran (a part that checks after its launches exit counts too)."""
    with _lock:
        got = [p for _c, p in _checks]
    return {p: got.count(p) for p in dict.fromkeys(got)}


def part_line(name):
    """`launches NAME: N, S s, C checks, U while up` for the launches started in part `name` (S: their
    seconds added up, launches that overlap counted each; C: the part's checks; U: those made while one
    of its launches was up)."""
    mine = [r for r in rows() if r["part"] == name]
    s = sum(r["s"] for r in mine)
    u = sum(r["checks"] for r in mine)
    return f"launches {name}: {len(mine)}, {s:.1f} s, {part_checks().get(name, 0)} checks, {u} while up"


def report(suite, folder=DIR):
    """Every part's line, then the suite's file (`write`)."""
    for name in dict.fromkeys(r["part"] for r in rows()):
        print(part_line(name), flush=True)
    write(suite, folder)


def write(suite, folder=DIR):
    """`SUITE-PID.json` in `folder`: the suite's name, the rig slot of a parallel run, every launch's row."""
    Path(folder).mkdir(parents=True, exist_ok=True)
    body = {"suite": suite, "slot": os.environ.get("RIG_SLOT"), "parts": os.environ.get("PARTS"),
            "part_checks": part_checks(), "launches": rows()}
    Path(folder, f"{suite}-{os.getpid()}.json").write_text(json.dumps(body, indent=1) + "\n")


def selftest():
    """Two launches of `sleep` and two checks: the seconds, the checks per launch, the parts and the file."""
    import subprocess  # noqa: PLC0415
    import tempfile  # noqa: PLC0415

    part("a")
    p = subprocess.Popen(["sleep", "0.2"])
    started(p.pid, "sleep")
    check()
    p.wait()
    part("b")
    q = subprocess.Popen(["sleep", "0.05"])
    started(q.pid, "sleep")
    q.wait()
    noted(2.0)
    check()
    got = rows()
    ok = (len(got) == 2 and got[0]["part"] == "a" and got[0]["checks"] == 1 and 0.15 < got[0]["s"] < 1.0
          and got[1]["part"] == "b" and got[1]["checks"] == 0 and not any(r["up_at_report"] for r in got)
          and part_checks() == {"a": 1, "b": 1})
    with tempfile.TemporaryDirectory() as d:
        report("selftest", d)
        ok = ok and json.loads(Path(d, f"selftest-{os.getpid()}.json").read_text())["suite"] == "selftest"
    print("launch_ledger selftest:", "PASS" if ok else f"FAIL {got}")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(selftest())
