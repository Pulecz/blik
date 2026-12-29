"""The headless suites' waits (D-290, T-235, T-237): a check waits on the event it reads, never a fixed
sleep standing in for it.

- `wait_for` a state (a socket property, a log line, a file): the first truthy answer, else the last one;
- `key_taken` / `key_done` / `frames_after`: blik's `--verbose` frame line (T-187), printed as each window
  frame starts; a frame with keys >= 1 took a key, the frame line after it means that frame ran to its end;
- `drawing_stopped`: no frame line for a while (an idle or hidden window);
- `grab_until` a screen grab that meets the check's own threshold, `settled` two grabs alike;
- `never(pred, secs, "measured: ...")`: `pred` stayed false for `secs` s, for a check that something does not
  happen (a `wait_for` that runs out says so, T-503);
- `hold(secs, "measured: ...")`, the one plain sleep, for a duration the check itself measures.

`sleep_guard(src)` names every sleep in a suite's source and every hold without a 'measured: ' literal
reason; each suite refuses to start on one and tests the guard in its SELFTEST. The polls below are the
only sleeps the suites have.
"""

import ast
import re
import sys
import time
from pathlib import Path

FRAME = re.compile(r"blik: frame unix_ms=\d+ since_ms=[\d.]+ keys=(\d+) repeats=(\d+)$")


def wait_for(pred, timeout=10.0, period=0.02):
    """The first truthy `pred()` within `timeout` s, polled every `period` s; else its last value."""
    end = time.monotonic() + timeout
    while True:
        v = pred()
        if v:
            return v
        if time.monotonic() >= end:
            if timeout >= RAN_OUT_S:
                ran_out(timeout)
            return v
        time.sleep(period)  # poll: the predicate is the wait


RAN_OUT_S = 1.0


def ran_out(timeout):
    """Say which line of a suite paid a whole wait (T-503): its check may PASS all the same, as the one of
    collagevideo that waited 15 s in every run for a line its window never prints."""
    f = sys._getframe(2)
    while f.f_back and (f.f_code.co_filename == __file__ or f.f_code.co_name == "wait_for"):
        f = f.f_back
    print(f"NOTE  a wait ran out: {timeout:g} s, {Path(f.f_code.co_filename).name}:{f.f_lineno}", flush=True)


def _lines(b):
    return b.out if hasattr(b, "out") else b


def key_taken(b, n0, timeout):
    """True once a window frame after line `n0` of `b`'s output (a process with `.out`, or the list) took
    a key."""
    out = _lines(b)

    def taken():
        return any((m := FRAME.match(x)) and int(m.group(1)) + int(m.group(2)) >= 1 for x in out[n0:])

    return wait_for(taken, timeout)


def keys_done(b, n0, count, timeout, period=0.02):
    """True once frames after line `n0` took `count` keys and the frame after the last of them began: the
    keys' frames ran to their end, for keys whose check is that nothing changed."""
    out = _lines(b)

    def done():
        seen, hit = 0, False
        for x in out[n0:]:
            m = FRAME.match(x)
            if not m:
                continue
            if hit:
                return True
            seen += int(m.group(1)) + int(m.group(2))
            hit = seen >= count
        return False

    return wait_for(done, timeout, period)


def key_done(b, n0, timeout, period=0.02):
    """keys_done for one key."""
    return keys_done(b, n0, 1, timeout, period)


def frames_after(b, n0, count, timeout):
    """True once `count` window frames began after line `n0`: the second one means the first was on
    screen."""
    out = _lines(b)
    return wait_for(lambda: sum(1 for x in out[n0:] if FRAME.match(x)) >= count, timeout)


FRAME_MS = re.compile(r"blik: frame unix_ms=(\d+) ")


def drawing_stopped(b, quiet_s, timeout):
    """True once `b`'s window has drawn no frame for `quiet_s` s (its last frame line's unix_ms): idle, or
    hidden. A window that never drew counts as drawing (False)."""
    out = _lines(b)

    def quiet():
        last = next((int(m.group(1)) for x in reversed(out) if (m := FRAME_MS.match(x))), None)
        return last is not None and time.time() * 1000 - last >= quiet_s * 1000

    return wait_for(quiet, timeout)


def grab_until(grab, ok, timeout, period=0.05):
    """`grab()` until `ok(g)` holds or `timeout` s pass; the last grab either way."""
    end = time.monotonic() + timeout
    while True:
        g = grab()
        if ok(g) or time.monotonic() >= end:
            return g
        time.sleep(period)  # poll: the grab itself is the wait


def settled(grab, alike, timeout, step=0.1):
    """The first `grab()` that `alike(it, the one before)` within `timeout` s (a still picture)."""
    end = time.monotonic() + timeout
    prev = grab()
    while True:
        time.sleep(step)  # poll: two grabs apart, the compare is the wait
        cur = grab()
        if alike(cur, prev) or time.monotonic() >= end:
            return cur
        prev = cur


def hold(secs, why):
    """The one plain sleep (D-290): a duration the check itself measures; `why` names it."""
    if not why.startswith("measured: "):
        raise ValueError(f"hold needs 'measured: <what>', got {why!r}")
    time.sleep(secs)


def never(pred, secs, why):
    """True when `pred()` stayed false for `secs` s: the check is that nothing happens; `why` as for `hold`."""
    if not why.startswith("measured: "):
        raise ValueError(f"never needs 'measured: <what>', got {why!r}")
    end = time.monotonic() + secs
    while time.monotonic() < end:
        if pred():
            return False
        time.sleep(0.02)  # poll: the whole duration is the check
    return not pred()


PLACES = re.compile(r"blik: grid places from (\d+): (.+)$")


def grid_places(lines):
    """{index: (x, y, w, h)} of the grid's cells on screen, from blik's last `grid places` line; {} before one"""
    m = next((m for x in reversed(lines) if (m := PLACES.match(x))), None)
    if m is None:
        return {}
    return {int(m[1]) + i: tuple(map(int, p.split(","))) for i, p in enumerate(m[2].split())}


def sleep_guard(src):
    """Every sleep in a suite's source `src` and every `hold` or `never` whose reason is not a 'measured: ...'
    literal, as 'line N: what'. A suite has no sleep of its own: its waits are this module's."""
    bad = []

    def reason(call):
        why = call.args[-1] if len(call.args) > 1 else next((k.value for k in call.keywords if k.arg == "why"), None)
        if isinstance(why, ast.JoinedStr) and why.values:
            why = why.values[0]
        return why.value if isinstance(why, ast.Constant) and isinstance(why.value, str) else ""

    def walk(node, path):
        for ch in ast.iter_child_nodes(node):
            sub = path + (ch.name,) if isinstance(ch, (ast.FunctionDef, ast.AsyncFunctionDef)) else path
            if isinstance(ch, ast.Call):
                f = ch.func
                if (isinstance(f, ast.Attribute) and f.attr == "sleep") or (isinstance(f, ast.Name) and f.id == "sleep"):
                    bad.append(f"line {ch.lineno}: a bare sleep in {'.'.join(path) or 'the module'}")
                if isinstance(f, ast.Name) and f.id in ("hold", "never") and not reason(ch).startswith("measured: "):
                    bad.append(f"line {ch.lineno}: a {f.id} without a 'measured: ...' reason")
            walk(ch, sub)

    walk(ast.parse(src), ())
    return bad


def guard_or_exit(path, arguments=False):
    """At a suite's start: exit naming each bare sleep in its own source (D-290). A suite takes its choices from the
    environment, so a word on its command line stops it before a rig starts: `--help` used to run the whole suite."""
    if sys.argv[1:] and not arguments:
        raise SystemExit(f"{Path(path).name} takes no arguments (got {' '.join(sys.argv[1:])}); its choices are "
                         "environment variables, named at the top of the file")
    bad = sleep_guard(open(path).read())
    if bad:
        raise SystemExit("a check waits on its event, never a fixed sleep (D-290):\n  " + "\n  ".join(bad))


def guard_selftest(path):
    """For a suite's SELFTEST: its own source passes the guard; a planted bare sleep and a hold without its
    reason each fail it. Prints PASS / FAIL lines, returns the FAIL count."""
    src = open(path).read()
    cases = [("this file", src, 0),
             ("a planted bare sleep", src + "\n\ndef planted():\n    time.sleep(0.4)\n", 1),
             ("a hold without its reason", src + "\n\ndef planted2():\n    hold(0.5, 'settle')\n", 1),
             ("a never without its reason", src + "\n\ndef planted3():\n    never(bool, 0.5, 'quiet')\n", 1)]
    failed = 0
    for name, text, want in cases:
        got = sleep_guard(text)
        ok = len(got) == want
        failed += not ok
        print(f"{'PASS' if ok else 'FAIL'}  sleep guard: {name}  -- {got or 'clean'}")
    return failed
