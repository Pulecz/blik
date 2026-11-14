#!/usr/bin/env python
"""T-064 acceptance test: blik's https:// pictures (D-134).

Runs blik (target/release/blik) in bench_kit's private headless sway - its own Wayland socket on
the GPU, never the owner's screen - against a loopback https server whose certificate comes from a
throwaway test CA (made here with openssl; blik trusts it through SSL_CERT_FILE, for this run only):

  python -I scripts/url-test.py            (or: just url-test)

Checks (T-064's done-when): a JPEG, a PNG, a redirect and a slow reply are shown; a 404, a
non-picture and a reply over the configured cap (`[http] max_mb = 50`) are errors on the canvas and
blik keeps running; blik answers its socket while the slow reply is on the way; a riffle (playlist-next)
across three URLs and a local file; Delete and alt+r on a URL picture change nothing (view-only);
no file blik's run writes under the scratch HOME holds a picture's bytes or the URL; without the test CA the certificate is refused;
`[plugins] http = false` refuses URLs. blik's IPC socket answers which picture is shown and guards
focus before every key. Prints PASS / FAIL per check and exits non-zero on any FAIL.

Every blik is started here and stopped by its recorded pid; the rig stops what it started.
"""

import http.server
import importlib.util
import os
import re
import ssl
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.dont_write_bytecode = True  # importing ipc-test's helpers leaves no __pycache__ in scripts/
_spec = importlib.util.spec_from_file_location("ipc_test", Path(__file__).with_name("ipc-test.py"))
it = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(it)
check, wait_for, Blik, Client = it.check, it.wait_for, it.Blik, it.Client
suite_waits = it.suite_waits
from suite_waits import hold, key_done  # noqa: E402 (ipc-test put scripts/ on the path)

ROOT = it.ROOT
KIT = it.KIT
SCRATCH = ROOT / "bench" / "scratch" / "url"
SLOW_S = 3.0


def make_ca(d):
    """A throwaway CA and a server certificate for 127.0.0.1 (EC P-256, valid two days)."""
    d.mkdir(parents=True, exist_ok=True)
    ec = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes"]
    run = lambda *a: subprocess.run(["openssl", *a], cwd=d, check=True, capture_output=True)  # noqa: E731
    run("req", "-x509", *ec, "-keyout", "ca.key", "-out", "ca.pem", "-days", "2", "-subj", "/CN=blik test CA")
    run("req", *ec, "-keyout", "srv.key", "-out", "srv.csr", "-subj", "/CN=127.0.0.1")
    (d / "ext.cnf").write_text("subjectAltName=IP:127.0.0.1\nbasicConstraints=CA:FALSE\n"
                               "keyUsage=digitalSignature\nextendedKeyUsage=serverAuth\n")
    run("x509", "-req", "-in", "srv.csr", "-CA", "ca.pem", "-CAkey", "ca.key", "-CAcreateserial",
        "-out", "srv.pem", "-days", "2", "-extfile", "ext.cnf")
    return d / "ca.pem", d / "srv.pem", d / "srv.key"


class Pages(http.server.BaseHTTPRequestHandler):
    files = {}
    log = []

    def do_GET(self):
        Pages.log.append(self.path)
        if self.path in Pages.files:
            body, ctype = Pages.files[self.path]
            if self.path == "/slow.jpg":
                hold(SLOW_S, "measured: the slow server's delay before its reply")
            return self._send(200, body, ctype)
        if self.path == "/redirect":
            self.send_response(302)
            self.send_header("Location", "/moved.jpg")
            self.send_header("Content-Length", "0")
            self.end_headers()
            return None
        if self.path == "/text":
            return self._send(200, b"this is not a picture\n", "text/plain")
        if self.path == "/big":
            self.send_response(200)
            self.send_header("Content-Type", "image/jpeg")
            self.send_header("Content-Length", str(51 * 1024 * 1024))
            self.end_headers()
            try:
                self.wfile.write(b"\xff\xd8\xff" + b"\0" * 1021)
            except OSError:
                pass
            return None
        return self._send(404, b"no such picture\n", "text/plain")

    def _send(self, code, body, ctype):
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *a):
        pass


def disk_leaks(home, before, base):
    """The files the run added under HOME (the GPU driver's shader cache and blik's own state among
    them) that hold a served picture's bytes or the server's URL: D-134's 'bytes in memory only'."""
    needles = [body for body, _ in Pages.files.values()] + [base.encode()]
    out = []
    for rel in sorted(set(it.files_under(home)) - set(before)):
        f = home / rel
        if f.stat().st_size > 64 * 1024 * 1024:
            continue
        data = f.read_bytes()
        if any(n in data for n in needles):
            out.append(rel)
    return out


def run(rig, kb):
    env = rig.env_for("blik", fresh=True)
    rt = Path(env["XDG_RUNTIME_DIR"])
    pics, png = it.make_pictures(SCRATCH / "pics")
    ca, cert, key = make_ca(SCRATCH / "tls")
    cfg = SCRATCH / "config.toml"
    cfg.write_text("[http]\nmax_mb = 50\n")
    off = SCRATCH / "off.toml"
    off.write_text("[plugins]\nhttp = false\n")
    Pages.files = {"/a.jpg": (pics[0].read_bytes(), "image/jpeg"), "/b.png": (png.read_bytes(), "image/png"),
                   "/c.jpg": (pics[2].read_bytes(), "image/jpeg"), "/moved.jpg": (pics[3].read_bytes(), "image/jpeg"),
                   "/slow.jpg": (pics[4].read_bytes(), "image/jpeg")}
    # T-297: a picture bigger than the window, so it paints from a fit copy and a zoom decodes it in full
    from PIL import Image  # noqa: PLC0415 (only the test needs it)
    zoom = SCRATCH / "pics" / "zoom-4000.jpg"
    Image.radial_gradient("L").resize((4000, 2500)).convert("RGB").save(zoom, quality=90)
    Pages.files["/zoom.jpg"] = (zoom.read_bytes(), "image/jpeg")
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Pages)
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(cert, key)
    srv.socket = ctx.wrap_socket(srv.socket, server_side=True)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    base = f"https://127.0.0.1:{srv.server_address[1]}"
    local = str(pics[1])
    urls = [f"{base}/a.jpg", f"{base}/b.png", f"{base}/c.jpg", local, f"{base}/redirect",
            f"{base}/missing", f"{base}/text", f"{base}/big", f"{base}/slow.jpg"]
    tls_env = dict(env, SSL_CERT_FILE=str(ca))
    started = []

    def start(sock, *args, e=tls_env):
        b = Blik(e, sock, *args)
        started.append(b)
        return b

    try:
        home_before = it.files_under(env["HOME"])
        sock = rt / "blik-url.sock"
        b = start(sock, "--config", str(cfg), *urls)
        cl = Client(sock)
        check("https: a JPEG from the command line is shown", wait_for(lambda: b.showing(urls[0])), str(b.err[-3:]))
        check("a list of nine (eight URLs and a local file)", cl.cmd("get_property", "playlist-count").get("data") == 9)
        # riffle across three URLs and a local file
        for i in (1, 2, 3):
            cl.ok(f"riffle: playlist-next to {i}", "playlist-next")
            check(f"riffle: item {i} is shown ({'local file' if i == 3 else 'https'})",
                  wait_for(lambda u=urls[i]: b.showing(u)), str(b.err[-3:]))
        cl.ok("redirect: go to it", "set_property", "playlist-pos", 4)
        check("a redirect (302) is followed and its picture shown",
              wait_for(lambda: b.showing(urls[4])) and "/moved.jpg" in Pages.log, str(Pages.log))
        for pos, want in ((5, "404"), (6, ""), (7, "more than the 50 MB cap")):
            cl.ok(f"go to {pos}", "set_property", "playlist-pos", pos)
            line = wait_for(lambda u=urls[pos]: b.failed(u))
            check(f"{urls[pos].rsplit('/', 1)[1]}: an error on the canvas ({want or 'not a picture'})",
                  line and want in line, str(line))
        t0 = time.monotonic()
        cl.ok("slow reply: go to it", "set_property", "playlist-pos", 8)
        r = cl.cmd("get_property", "playlist-count")
        check("blik answers its socket while the slow reply is on the way",
              r.get("data") == 9 and time.monotonic() - t0 < SLOW_S - 1, f"{r} after {time.monotonic() - t0:.1f}s")
        check(f"a slow reply ({SLOW_S:.0f} s) is shown when it arrives",
              wait_for(lambda: b.showing(urls[8]), timeout=SLOW_S + 10), str(b.err[-3:]))

        # view-only: cull and edit keys change nothing on a URL picture
        cl.ok("back to the first URL", "set_property", "playlist-pos", 0)
        wait_for(lambda: b.showing(urls[0]))
        if not check("focus guard before keys", wait_for(lambda: cl.cmd("get_property", "focused").get("data") is True)):
            raise RuntimeError("blik is not focused - no key sent")
        for k in ("Delete", "alt+r"):
            if cl.cmd("get_property", "focused").get("data") is not True:
                raise RuntimeError(f"focus lost before {k}")
            n0 = len(b.out)
            kb.tap(k)
            key_done(b, n0, 1.5)  # the key's frame ran
            hold(0.5, "measured: 0.5 s after the key in which no file work may change the list (a worker, D-107)")
            check(f"{k} on a URL picture: still nine items, still at the first",
                  cl.cmd("get_property", "playlist-count").get("data") == 9
                  and cl.cmd("get_property", "playlist-pos").get("data") == 0)
        check("the local file is untouched", Path(local).read_bytes() == pics[1].read_bytes() and Path(local).exists())
        leaks = disk_leaks(Path(env["HOME"]), home_before, base)
        check("no picture bytes and no URL in any file blik's run wrote under the scratch HOME",
              not leaks, str(leaks))
        cl.ok("quit", "quit")
        check("blik exits", wait_for(lambda: b.proc.poll() is not None, timeout=5))

        # T-297: the fit copy, then the full frame of one URL picture come from a single GET
        sock_z = rt / "blik-url-z.sock"
        zurl = f"{base}/zoom.jpg"
        z = start(sock_z, "--config", str(cfg), zurl)
        cz = Client(sock_z)
        check("Z: the big https JPEG is shown", wait_for(lambda: z.showing(zurl), timeout=20), str(z.err[-3:]))
        first = next((x for x in z.out if x.startswith(f"blik: showing {zurl} ")), "")
        m_tex = re.search(r" texture (\d+)x(\d+) (fit|full)", first)
        check("Z: its first paint is a fit copy, not the full 4000x2500",
              bool(m_tex) and m_tex.group(3) == "fit" and int(m_tex.group(1)) < 4000, first)
        if not check("Z: focus guard before keys", wait_for(lambda: cz.cmd("get_property", "focused").get("data") is True)):
            raise RuntimeError("blik Z is not focused - no key sent")
        for _ in range(2):
            if cz.cmd("get_property", "focused").get("data") is not True:
                raise RuntimeError("focus lost before equal")
            kb.tap("equal")
        check("Z: zooming in brings the full frame (texture 4000x2500)",
              wait_for(lambda: any(x.startswith(f"blik: full {zurl} texture 4000x2500") for x in z.out), timeout=20),
              str([x for x in z.out if x.startswith("blik: full")][-1:]))
        gets = Pages.log.count("/zoom.jpg")
        check("Z: one GET for the fit copy and the full frame (T-297)", gets == 1, f"{gets} GETs")
        cz.ok("Z: quit", "quit")
        check("Z: exits", wait_for(lambda: z.proc.poll() is not None, timeout=5))

        # without the test CA the server's certificate is refused (the system's certificates only)
        sock2 = rt / "blik-url2.sock"
        b2 = start(sock2, urls[0], e=env)
        line = wait_for(lambda: b2.failed(urls[0]))
        check("without the test CA: the certificate is refused, an error on the canvas",
              line and "certificate" in line.lower(), str(line))
        Client(sock2).ok("quit (no CA)", "quit")

        # [plugins] http = false refuses URLs
        sock3 = rt / "blik-url3.sock"
        n = len(Pages.log)
        b3 = start(sock3, "--config", str(off), urls[0])
        line = wait_for(lambda: b3.failed(urls[0]))
        check("[plugins] http = false: the URL is refused with the setting named",
              line and "[plugins] http = false" in line, str(line))
        check("[plugins] http = false: no request reached the server", len(Pages.log) == n, str(Pages.log[n:]))
        Client(sock3).ok("quit (plugins off)", "quit")
    finally:
        for b in started:
            b.stop()
        srv.shutdown()


def main():
    if os.environ.get("SELFTEST"):  # D-290's guard, watched failing on planted sleeps
        return 1 if suite_waits.guard_selftest(__file__) else 0
    suite_waits.guard_or_exit(__file__)
    if not it.BLIK.exists():
        print(f"no {it.BLIK}: run `cargo build --release` first", file=sys.stderr)
        return 2
    sys.path.insert(0, str(KIT))
    from bench_kit import rig as kit_rig  # noqa: PLC0415
    from bench_kit.vkbd import VirtualKeyboard  # noqa: PLC0415
    SCRATCH.mkdir(parents=True, exist_ok=True)
    rig = kit_rig.Rig("blik-url", SCRATCH / "rig")
    rig.up(gui=True)
    kb = None
    try:
        kb = VirtualKeyboard(rig.driver_env())
        run(rig, kb)
    except Exception as e:  # noqa: BLE001 - reported as a FAIL, the rig still goes down
        check("the test ran to the end", False, f"{type(e).__name__}: {e}")
    finally:
        if kb:
            kb.close()
        rig.down(quiet=True)
    failed = [n for n, ok in it.RESULTS if not ok]
    print(f"\n{len(it.RESULTS) - len(failed)}/{len(it.RESULTS)} checks PASS"
          + (f"; FAIL: {len(failed)}" if failed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
