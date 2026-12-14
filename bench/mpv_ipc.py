"""mpv JSON IPC and process helpers shared by scripts/video-test.py and bench/video-bench.py (T-130).

Both talk to blik's socket and mpv's the same way (blik passes a video's properties to libmpv), so one
client reads both players. Every event is kept with its arrival time (monotonic s). A process is stopped
by its recorded pid only, never by name (the owner's rule, journal 0098).

    from mpv_ipc import Ipc, Proc, wait_for, cpu_ticks   # with bench/ on sys.path
"""

import json
import signal
import socket
import subprocess
import threading
import time
from pathlib import Path


def wait_for(pred, timeout=10.0, period=0.02):
    """The first truthy `pred()` within `timeout` s, polled every `period` s; else the last value."""
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        v = pred()
        if v:
            return v
        time.sleep(period)
    return pred()


def one_shot(path, lines, timeout=5.0):
    """`echo LINES | socat - SOCK` (mpv's manual, T-408): one connection, every line, the sending side
    closed, then the replies until the player closes the connection (or `timeout` passes). Returns
    (the reply objects, closed): closed is False when `timeout` ended the read."""
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.connect(str(path))
    s.sendall("".join(f"{ln}\n" for ln in lines).encode())
    s.shutdown(socket.SHUT_WR)
    s.settimeout(timeout)
    got, closed = b"", False
    try:
        while chunk := s.recv(65536):
            got += chunk
        closed = True
    except TimeoutError:
        pass
    s.close()
    return [json.loads(x) for x in got.decode(errors="replace").splitlines() if x.strip()], closed


def cpu_ticks(pid):
    """utime + stime of `pid` (clock ticks), from /proc/<pid>/stat."""
    f = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return int(f[11]) + int(f[12])


class Ipc:
    """An mpv JSON IPC client (blik's socket or mpv's). `events` holds the property-change messages,
    `timed` every event as (arrival time, message)."""

    def __init__(self, path, timeout=15):
        end = time.monotonic() + timeout
        while True:
            try:
                self.s = socket.socket(socket.AF_UNIX)
                self.s.connect(str(path))
                break
            except OSError:
                self.s.close()
                if time.monotonic() > end:
                    raise
                time.sleep(0.01)
        self.replies = {}
        self.events = []
        self.timed = []
        self.lock = threading.Lock()
        self.rid = 0
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        buf = b""
        while True:
            try:
                chunk = self.s.recv(65536)
            except OSError:
                return
            if not chunk:
                return
            buf += chunk
            while b"\n" in buf:
                line, buf = buf.split(b"\n", 1)
                t = time.monotonic()
                try:
                    msg = json.loads(line)
                except ValueError:
                    continue
                with self.lock:
                    if "event" in msg:
                        self.timed.append((t, msg))
                        if msg["event"] == "property-change":
                            self.events.append(msg)
                    elif "request_id" in msg:
                        self.replies[msg["request_id"]] = msg

    def cmd(self, *args, timeout=5):
        self.rid += 1
        rid = self.rid
        self.s.sendall(json.dumps({"command": list(args), "request_id": rid}).encode() + b"\n")
        return wait_for(lambda: self.replies.get(rid), timeout, 0.002) or {"error": "no reply"}

    def burst(self, commands, timeout=5):
        """`commands` (each a list of words) in one write, as a controller sends a batch; their replies in
        order, `{"error": "no reply"}` for one that did not come within `timeout`."""
        ids = []
        lines = b""
        for c in commands:
            self.rid += 1
            ids.append(self.rid)
            lines += json.dumps({"command": list(c), "request_id": self.rid}).encode() + b"\n"
        self.s.sendall(lines)
        wait_for(lambda: all(i in self.replies for i in ids), timeout, 0.002)
        return [self.replies.get(i) or {"error": "no reply"} for i in ids]

    def get(self, name):
        r = self.cmd("get_property", name)
        return r.get("data") if r.get("error") == "success" else None

    def event_after(self, t0, name, timeout=10.0):
        """The arrival time of the first `name` event at or after `t0`, or None."""
        def hit():
            with self.lock:
                return next((t for t, e in self.timed if t >= t0 and e.get("event") == name), None)
        return wait_for(hit, timeout, 0.001)

    def close(self):
        self.s.close()


class Proc:
    """A player process in its own session; its output lines kept in `out`."""

    def __init__(self, argv, env, cwd=None):
        self.out = []
        self.t0 = time.monotonic()
        self.proc = subprocess.Popen(argv, env=env, cwd=cwd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True, start_new_session=True)
        threading.Thread(target=self._pump, daemon=True).start()

    def _pump(self):
        for line in self.proc.stdout:
            self.out.append(line.rstrip("\n"))

    def lines(self, prefix):
        return [x for x in self.out if x.startswith(prefix)]

    def stop(self):
        """By the recorded pid only (never by name)."""
        if self.proc.poll() is None:
            self.proc.send_signal(signal.SIGTERM)
            try:
                self.proc.wait(5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(5)
