#!/usr/bin/env python
"""T-348 (D-338): does a pending upgrade remove a library blik needs?

blik links some libraries (readelf's NEEDED list) and opens others at run time (libmpv, libarchive,
the window system's, and its own JPEG XL module libblik_jxl.so, whose NEEDED list is read too: T-347,
D-338). A library whose soname moves in an upgrade (libjxl 0.12 -> 0.13 on 2026-11-20)
stops the linked blik before its first line, or pauses what the opened one serves. This reads
`checkupdates`' pending upgrades and, for each soname blik needs, the package that owns it now and
the soname that package provides after its upgrade. A soname the upgrade would remove, or one that is
already missing, prints a FAIL line and the exit code is 1. No root: checkupdates syncs a database of
its own.

Run before `sudo pacman -Syu`, from the repo root:
    python -I scripts/soname-watch.py [/usr/bin/blik]
    python -I scripts/soname-watch.py --selftest      (fake checkupdates / pacman / readelf, no system)
"""

import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

# blik opens these with dlopen (PKGBUILD's depends comment, D-214, T-086): not in readelf's list
OPENED = ["libmpv.so.2", "libarchive.so.13", "libwayland-client.so.0", "libwayland-egl.so.1",
          "libxkbcommon.so.0", "libvulkan.so.1", "libEGL.so.1"]
# the C runtime and the loader move with glibc / gcc, which a rebuild never answers
SKIP = re.compile(r"^(libc|libm|libgcc_s|ld-linux-x86-64|libdl|libpthread|librt)\.so")
LIBDIRS = [Path("/usr/lib"), Path("/usr/lib64")]
MODULE = "libblik_jxl.so"


def modules(binary):
    """blik's own modules for `binary` (crates/blik-core/src/jxl.rs's places): /usr/lib/blik for the
    package's /usr/bin/blik, beside a dev binary; only the ones that exist."""
    here = Path("/usr/lib/blik") if str(binary) == "/usr/bin/blik" else Path(binary).parent
    return [p for p in [here / MODULE] if p.exists()]


def run(argv, env=None):
    """argv's (exit code, stdout); stdin closed, stderr kept out of the report."""
    p = subprocess.run(argv, stdin=subprocess.DEVNULL, capture_output=True, text=True, env=env, check=False)
    return p.returncode, p.stdout


def needed(binary, env=None):
    """The sonames in binary's NEEDED list, from readelf."""
    code, out = run(["readelf", "-d", str(binary)], env)
    if code != 0:
        sys.exit(f"FAIL: readelf -d {binary} exited {code}")
    return re.findall(r"\(NEEDED\)\s+Shared library: \[([^\]]+)\]", out)


def split_soname(soname):
    """libjxl.so.0.12 -> ("libjxl.so", "0.12"); libfoo.so (no version) -> ("libfoo.so", "")."""
    base, _, ver = soname.partition(".so")
    return base + ".so", ver.lstrip(".")


def find_lib(soname, libdirs):
    for d in libdirs:
        if (d / soname).exists():
            return d / soname
    return None


def owner(path, env=None):
    """The package that owns path, from `pacman -Qo` ("... is owned by NAME VERSION")."""
    code, out = run(["pacman", "-Qo", str(path)], env)
    m = re.search(r" is owned by (\S+) (\S+)", out)
    return m.group(1) if code == 0 and m else None


def pending(env):
    """{package: new version} of checkupdates' list; exit 2 means none, 1 an error (it says why)."""
    code, out = run(["checkupdates"], env)
    if code == 2:
        return {}
    if code != 0:
        sys.exit(f"FAIL: checkupdates exited {code} (no network, or its database is locked)")
    ups = {}
    for line in out.splitlines():
        m = re.match(r"^(\S+) \S+ -> (\S+)$", line.strip())
        if m:
            ups[m.group(1)] = m.group(2)
    return ups


def provides_after(pkg, dbpath, env):
    """The `Provides` names of pkg's next version, from checkupdates' synced database."""
    code, out = run(["pacman", "-Si", "--dbpath", dbpath, pkg], env)
    if code != 0:
        return None
    m = re.search(r"^Provides\s*:[ \t]*(.*(?:\n[ \t]+.*)*)", out, re.M)
    if not m or m.group(1).strip() == "None":
        return []
    return m.group(1).split()


def own_db(env):
    """The folder of checkupdates' database: the user's cache, since in /tmp anybody could have made it first (T-576)."""
    cache = Path(env.get("XDG_CACHE_HOME") or Path(env["HOME"], ".cache")) / "blik"
    cache.mkdir(parents=True, exist_ok=True)
    return cache / "checkup-db"


def watch(binary, env=None, libdirs=None):
    """The report lines and the exit code (0 nothing removed, 1 a FAIL)."""
    libdirs = libdirs or LIBDIRS
    env = dict(os.environ if env is None else env)
    env.setdefault("CHECKUPDATES_DB", str(own_db(env)))
    linked = needed(binary, env)
    for m in modules(binary):
        linked += [n for n in needed(m, env) if n not in linked]
    names = [n for n in linked + OPENED if not SKIP.match(n)]
    ups = pending(env)
    lines, fails = [], 0
    for soname in names:
        path = find_lib(soname, libdirs)
        if path is None:
            lines.append(f"FAIL: {soname} is missing now: blik cannot start (linked) or that feature is off "
                         "(opened); rebuild blik against what is installed")
            fails += 1
            continue
        pkg = owner(path, env)
        if pkg is None or pkg not in ups:
            continue
        base, ver = split_soname(soname)
        after = provides_after(pkg, env["CHECKUPDATES_DB"], env)
        vers = [p.split("=", 1)[1].rsplit("-", 1)[0] for p in (after or []) if p.startswith(base + "=")]
        if not vers:
            lines.append(f"WARN: {pkg} {ups[pkg]} names no {base} in its Provides; check {soname} after the upgrade")
        elif ver not in vers:
            lines.append(f"FAIL: {pkg} {ups[pkg]} replaces {soname} with {base}.{vers[0]}: rebuild blik with the "
                         "upgrade, or hold the package")
            fails += 1
    lines.append(f"soname-watch: {len(names)} sonames, {len(ups)} pending upgrades, {fails} FAIL")
    return lines, 1 if fails else 0


FAKE_READELF = """#!/bin/sh
# blik links libheif; its JPEG XL module links libjxl (T-347)
case "$2" in
    *libblik_jxl.so) echo ' 0x0000000000000001 (NEEDED)             Shared library: [libjxl.so.0.13]' ;;
    *) echo ' 0x0000000000000001 (NEEDED)             Shared library: [libheif.so.1]' ;;
esac
echo ' 0x0000000000000001 (NEEDED)             Shared library: [libc.so.6]'
"""
FAKE_PACMAN = """#!/bin/sh
case "$1" in
    -Qo) case "$2" in
             *libjxl*) echo "$2 is owned by libjxl 0.13.0-1" ;;
             *libheif*) echo "$2 is owned by libheif 1.23.7-1" ;;
             *libmpv*) echo "$2 is owned by mpv 1:0.42.0-3" ;;
             *) echo "$2 is owned by other 1-1" ;;
         esac ;;
    -Si) case "$4" in
             libjxl) printf 'Name            : libjxl\\nProvides        : libjxl.so=%s-64  libjxl_threads.so=%s-64\\n' "$JXL" "$JXL" ;;
             libheif) printf 'Name            : libheif\\nProvides        : libheif.so=1-64\\n' ;;
             mpv) printf 'Name            : mpv\\nProvides        : libmpv.so=2-64\\n' ;;
         esac ;;
esac
"""
FAKE_CHECKUPDATES = """#!/bin/sh
[ -z "$UPS" ] && exit 2
printf '%b' "$UPS"
"""


def selftest():
    """Three cases on fake tools: a libjxl soname bump FAILs (libjxl read from the module beside the binary),
    a soname-stable upgrade passes, a soname that is already missing FAILs (the 2026-11-20 case)."""
    with tempfile.TemporaryDirectory() as d:
        root = Path(d)
        tools, lib = root / "bin", root / "lib"
        tools.mkdir()
        lib.mkdir()
        for name, text in (("readelf", FAKE_READELF), ("pacman", FAKE_PACMAN), ("checkupdates", FAKE_CHECKUPDATES)):
            # created executable (the mode at creation, the test's own new files): no chmod of anything
            fd = os.open(tools / name, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o755)
            with os.fdopen(fd, "w") as f:
                f.write(text)
        for so in ["libjxl.so.0.13", "libheif.so.1", "libc.so.6"] + OPENED:
            (lib / so).write_text("")
        base = dict(os.environ, PATH=f"{tools}:{os.environ['PATH']}", CHECKUPDATES_DB=str(root / "db"))
        app = root / "app"
        app.mkdir()
        (app / MODULE).write_text("")  # the module beside the fake binary: its NEEDED is read
        blik = app / "blik"
        cases = [
            ("libjxl 0.13 -> 0.14 FAILs", dict(base, UPS="libjxl 0.13.0-1 -> 0.14.0-1\\n", JXL="0.14"), 1,
             "replaces libjxl.so.0.13 with libjxl.so.0.14"),
            ("libheif 1.23.7 -> 1.23.8 and mpv 0.42.0 -> 0.42.1 pass",
             dict(base, UPS="libheif 1.23.7-1 -> 1.23.8-1\\nmpv 1:0.42.0-3 -> 1:0.42.1-1\\n", JXL="0.13"), 0, None),
            ("no upgrade pending passes", dict(base, UPS="", JXL="0.13"), 0, None),
        ]
        bad = 0
        for what, env, want_code, want_text in cases:
            lines, code = watch(blik, env, [lib])
            ok = code == want_code and (want_text is None or any(want_text in x for x in lines)) \
                and (want_code == 1 or not any(x.startswith("FAIL") for x in lines))
            print(f"CHECK {'ok' if ok else 'FAIL'}: {what} (exit {code})")
            bad += not ok
        (lib / "libjxl.so.0.13").unlink()
        lines, code = watch(blik, dict(base, UPS="", JXL="0.13"), [lib])
        ok = code == 1 and any(x.startswith("FAIL: libjxl.so.0.13 is missing now") for x in lines)
        print(f"CHECK {'ok' if ok else 'FAIL'}: a soname missing now FAILs (exit {code})")
        bad += not ok
    return 1 if bad else 0


def main(argv):
    if argv[1:] == ["--selftest"]:
        return selftest()
    binary = argv[1] if len(argv) > 1 else "/usr/bin/blik"
    lines, code = watch(binary)
    print("\n".join(lines))
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv))
