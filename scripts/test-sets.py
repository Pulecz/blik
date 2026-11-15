#!/usr/bin/env python
"""The unit tests' local copy of the CC0 RAW set (T-325, D-327): bench/local/public-raw on this disk, so `just test`
never reads bench/images on the NAS (its RAW test read nine files there for 927.77 s on 2026-11-15).

Each file of bench/sets/SOURCES-raw.toml ends up in bench/local/public-raw with the SHA-256 that list pins:
- a file already there and matching is kept;
- else it is copied from bench/images/public-raw when the NAS has it (a copy that fails, or does not match, is
  dropped and the file is downloaded instead);
- else `bench/fetch.py --dest bench/local/public-raw` downloads it from raw.pixls.us.
A file that still does not match stops the run (exit 1). One line per file, one line at the end.

usage: python -I scripts/test-sets.py
"""

import hashlib
import os
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "bench" / "sets" / "SOURCES-raw.toml"
NAS = ROOT / "bench" / "images" / "public-raw"
LOCAL = ROOT / "bench" / "local" / "public-raw"


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while chunk := f.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


def from_nas(name, want):
    """True when NAS/NAME was copied into LOCAL and matches WANT; a partial or wrong copy is removed."""
    src, part = NAS / name, LOCAL / f".{name}.{os.getpid()}.part"
    try:
        shutil.copyfile(src, part)
    except OSError as e:
        print(f"test-sets: {name}: not copied from the NAS ({e.strerror or e})", flush=True)
        part.unlink(missing_ok=True)
        return False
    if sha256(part) != want:
        print(f"test-sets: {name}: the NAS copy does not match SOURCES-raw.toml's sha256", flush=True)
        part.unlink()
        return False
    os.replace(part, LOCAL / name)
    return True


def main():
    entries = tomllib.loads(MANIFEST.read_text())["file"]
    LOCAL.mkdir(parents=True, exist_ok=True)
    kept = copied = fetched = 0
    for e in entries:
        name, want = e["name"], e["sha256"]
        dest = LOCAL / name
        if dest.exists():
            if sha256(dest) == want:
                kept += 1
                continue
            print(f"test-sets: {name}: the local copy does not match, made again", flush=True)
            dest.unlink()
        if from_nas(name, want):
            copied += 1
            print(f"test-sets: {name}: copied from the NAS", flush=True)
            continue
        # fetch.py downloads to .part, checks the pinned hashes and renames; it exits non-zero on a mismatch
        r = subprocess.run([sys.executable, "-I", str(ROOT / "bench" / "fetch.py"), "--manifest", str(MANIFEST),
                            "--only", name, "--pause", "0", "--dest", str(LOCAL)],
                           cwd=ROOT, stdin=subprocess.DEVNULL, check=False)
        if r.returncode != 0 or not dest.exists() or sha256(dest) != want:
            print(f"test-sets: {name}: download failed (fetch.py exit {r.returncode})", flush=True)
            return 1
        fetched += 1
    print(f"test-sets: public-raw: {len(entries)} files checked in {LOCAL.relative_to(ROOT)}: {kept} kept, "
          f"{copied} copied from the NAS, {fetched} downloaded")
    return 0


if __name__ == "__main__":
    sys.exit(main())
