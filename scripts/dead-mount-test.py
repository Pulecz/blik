#!/usr/bin/env python
"""T-162: blik's Delete and undo with a dead mount on the machine (a network mount whose server went
away). A FUSE filesystem that answers the kernel's INIT and never anything else is mounted under
bench/scratch/deadmount, so every stat of its mountpoint waits for good, as on a stalled sshfs. Then:

  python -I scripts/dead-mount-test.py            (or: just dead-mount-test)

1. each probe of crates/blik-core/tests/trash_dead_mount_probes.rs runs in its own process with a
   5 s limit: the `trash` crate's `trash_folders()`, `list()`, `delete()`, and blik's own trash +
   restore and untrash; a probe still running at the limit is a hang;
2. blik's two real-trash tests (cull and edit undo) run the same way, 15 s each.

The crate's `trash_folders()` and `list()` are expected to hang (they stat every mount; that is
the crate's, recorded, not a FAIL); every blik probe and both tests must finish. Exit 0 when they do.

Only the user's own `fusermount3` (fuse3, setuid): no root. Each run gets its own mount, so the
dead mount is up for one limit at most (every program on the machine that stats all mounts waits
on it meanwhile): at the limit the connection is aborted, which ends the waiting process, and the
mount removed in a `finally` (`fusermount3 -u -z`); SIGTERM runs it too, and `auto_unmount` takes
the mount away if this process is killed. A mount a killed run left under the scratch dir is
removed first. Every test process is started here and stopped by its recorded pid.
"""
import errno
import json
import os
import re
import signal
import socket
import struct
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRATCH = ROOT / "bench" / "scratch" / "deadmount"
MNT = SCRATCH / "mnt"
FSNAME = "blikdead"
PROBE_LIMIT, TEST_LIMIT = 5.0, 15.0
IN_HDR = struct.Struct("<IIQQIIIHH")  # len, opcode, unique, nodeid, uid, gid, pid, total_extlen, padding
OUT_HDR = struct.Struct("<IiQ")  # len, error, unique
INIT_IN = struct.Struct("<IIII")  # major, minor, max_readahead, flags
INIT_OUT = struct.Struct("<IIIIHHIIHHII24x")
FUSE_INIT = 26
PROBES = [  # (name, a hang expected: the crate's own calls that visit every mount)
    ("crate_trash_folders", True),
    ("crate_list", True),
    ("crate_delete", False),
    ("blik_trash_and_restore", False),
    ("blik_untrash", False),
]
TESTS = ["cull_undo_system_trash", "edit_undo_system_trash"]
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    print(f"{'PASS' if ok else 'FAIL'}  {name}" + (f"  ({detail})" if detail and not ok else ""), flush=True)
    return ok


def fusermount(*args):
    """`fusermount3 ARGS...`, true on success; 10 s at most."""
    try:
        r = subprocess.run(["fusermount3", *map(str, args)], stdin=subprocess.DEVNULL, capture_output=True,
                           check=False, cwd="/", timeout=10)
    except subprocess.TimeoutExpired:
        return False
    return r.returncode == 0


def our_mounts():
    """(mountpoint, connection id) of this user's blikdead mounts under SCRATCH, read from
    /proc/self/mountinfo alone: a stat of a dead mount would hang."""
    out = []
    with open("/proc/self/mountinfo") as f:
        for line in f:
            left, _, right = line.partition(" - ")
            fields, tail = left.split(), right.split()
            if len(tail) >= 3 and tail[0] == f"fuse.{FSNAME}" and f"user_id={os.getuid()}" in tail[2].split(","):
                path = Path(re.sub(r"\\([0-7]{3})", lambda m: chr(int(m.group(1), 8)), fields[4]))
                if path.is_relative_to(SCRATCH):
                    out.append((path, int(fields[2].split(":")[1])))
    return out


def abort(conn):
    """End FUSE connection `conn` (the file belongs to the user who mounted): waiting requests fail."""
    try:
        with open(f"/sys/fs/fuse/connections/{conn}/abort", "w") as f:
            f.write("1")
    except OSError:
        pass


def remove(mountpoint, conn):
    abort(conn)
    fusermount("-u", "-z", mountpoint)


class DeadFs:
    """A FUSE mount that answers INIT and nothing else: each other request waits for good."""

    def __init__(self):
        self.fd = self.sock = self.helper = self.thread = self.conn = None
        self.asked = {}

    def mount(self):
        MNT.mkdir(parents=True, exist_ok=True)
        ours, theirs = socket.socketpair(socket.AF_UNIX, socket.SOCK_STREAM)
        env = dict(os.environ, _FUSE_COMMFD=str(theirs.fileno()))
        opts = f"nosuid,nodev,auto_unmount,fsname={FSNAME},subtype={FSNAME}"
        self.helper = subprocess.Popen(["fusermount3", "-o", opts, "--", str(MNT)], env=env,
                                       pass_fds=[theirs.fileno()], stdin=subprocess.DEVNULL,
                                       stderr=subprocess.PIPE, cwd="/")
        theirs.close()
        self.sock = ours
        _, fds, _, _ = socket.recv_fds(ours, 1, 1)
        if not fds:
            raise RuntimeError(f"fusermount3 did not mount: {self.helper.stderr.read().decode(errors='replace')}")
        self.fd = fds[0]
        os.set_inheritable(self.fd, False)  # no test process may hold the connection
        self.thread = threading.Thread(target=self._serve, daemon=True)
        self.thread.start()
        self.conn = next((c for m, c in our_mounts() if m == MNT), None)
        if self.conn is None:
            raise RuntimeError("the mount is not in /proc/self/mountinfo")

    def _serve(self):
        while True:
            try:
                buf = os.read(self.fd, 1 << 20)
            except OSError as e:
                if e.errno in (errno.ENOENT, errno.EINTR, errno.EAGAIN):
                    continue
                return  # ENODEV: unmounted / aborted
            _len, opcode, unique, *_ = IN_HDR.unpack_from(buf)
            self.asked[opcode] = self.asked.get(opcode, 0) + 1
            if opcode == FUSE_INIT:
                _major, _minor, readahead, _flags = INIT_IN.unpack_from(buf, IN_HDR.size)
                body = INIT_OUT.pack(7, 31, readahead, 0, 16, 12, 128 * 1024, 1, 0, 0, 0, 0)
                os.write(self.fd, OUT_HDR.pack(OUT_HDR.size + len(body), 0, unique) + body)
            # everything else: never answered

    def close(self):
        """Abort the connection (every waiting request fails), detach the mount, then the fd, the
        socket and the helper, in that order (python_lesson_learned: unmount before the socket)."""
        if self.conn is not None:
            remove(MNT, self.conn)
        if self.thread is not None:
            self.thread.join(5)
        if self.fd is not None:
            os.close(self.fd)
        if self.sock is not None:
            self.sock.close()
        if self.helper is not None:
            try:
                self.helper.wait(5)
            except subprocess.TimeoutExpired:
                self.helper.kill()  # our own child, by its Popen
                self.helper.wait(5)


def test_binaries():
    """The blik-core integration test executables, built (the package's features) and named by cargo."""
    r = subprocess.run(["cargo", "test", "-p", "blik-core", "--no-run", "--message-format=json", "--test",
                        "trash_dead_mount_probes", *sum((["--test", t] for t in TESTS), [])],
                       cwd=ROOT, capture_output=True, text=True, stdin=subprocess.DEVNULL, check=True)
    out = {}
    for line in r.stdout.splitlines():
        msg = json.loads(line)
        if msg.get("reason") == "compiler-artifact" and msg.get("executable") and "test" in msg["target"]["kind"]:
            out[msg["target"]["name"]] = msg["executable"]
    return out


def run_dead(argv, env, limit):
    """(finished, seconds, last lines): `argv` with a fresh dead mount present, at most `limit` seconds.
    At the limit the connection is ABORTED first: a process whose request the server has read cannot die
    on SIGKILL (the kernel waits for the answer uninterruptibly), and every other program on the machine
    that stats all mounts waits on the mount too. Then its group (started here) is killed by its pid."""
    fs = DeadFs()
    try:
        fs.mount()
        t0 = time.monotonic()
        p = subprocess.Popen(argv, env=env, cwd=ROOT, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                             stderr=subprocess.STDOUT, text=True, start_new_session=True)
        try:
            out, _ = p.communicate(timeout=limit)
            return p.returncode == 0, time.monotonic() - t0, out.strip().splitlines()[-3:]
        except subprocess.TimeoutExpired:
            secs = time.monotonic() - t0
            abort(fs.conn)
            os.killpg(p.pid, signal.SIGKILL)
            p.communicate(timeout=10)
            return None, secs, []
    finally:
        fs.close()


def main():
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))  # SIGTERM runs the finally
    for mountpoint, conn in our_mounts():
        print(f"removing a mount a killed run left ({mountpoint.name})")
        remove(mountpoint, conn)
    bins = test_binaries()
    env = dict(os.environ)
    print(f"each run with a fresh dead FUSE mount at {MNT.relative_to(ROOT)}")
    try:
        for name, hang_expected in PROBES:
            probe_dir = SCRATCH / "probe" / name
            data = SCRATCH / "probe" / f"{name}-xdg-data"
            for d in (probe_dir, data):
                d.mkdir(parents=True, exist_ok=True)
            penv = dict(env, BLIK_PROBE_DIR=str(probe_dir), XDG_DATA_HOME=str(data))
            ok, secs, tail = run_dead([bins["trash_dead_mount_probes"], "--ignored", "--exact", name],
                                      penv, PROBE_LIMIT)
            state = "hangs" if ok is None else ("returns" if ok else "fails")
            if hang_expected:
                print(f"note  {name}: {state} ({secs:.1f} s; the crate's own call, it visits every mount)")
            else:
                check(f"{name} returns with the dead mount present", ok, f"{state} after {secs:.1f} s {tail}")
        for t in TESTS:
            ok, secs, tail = run_dead([bins[t]], env, TEST_LIMIT)
            check(f"{t} passes with the dead mount present ({secs:.1f} s)", ok,
                  "hangs" if ok is None else str(tail))
    finally:
        for mountpoint, conn in our_mounts():
            remove(mountpoint, conn)
    check("the dead mount is gone", not our_mounts())
    failed = [n for n, ok in RESULTS if not ok]
    print(f"\n{len(RESULTS) - len(failed)}/{len(RESULTS)} checks PASS" + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
