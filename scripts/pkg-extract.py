"""T-466: extract this version's package from dist/ into bench/scratch/pkg-VERSION for `just installed-test`,
then remove every older extracted package there but the newest two.

  python -I scripts/pkg-extract.py VERSION        (just pkg-extract: VERSION is Cargo.toml's)
  python -I scripts/pkg-extract.py --selftest     (a scratch tree: what is extracted, removed and kept)

A release extracted its package by a hand `bsdtar` line, and nothing removed the older ones: eleven of them,
about 530 MB, by 0.6.137. The newest two stay: the one under test and the one before, for a FAIL that compares.
Only `pkg-<x.y.z>[letters]` directories directly in the scratch folder are this script's to remove; a symlink
of that name, any other name and the folder itself are left alone (python_lesson_learned: remove only the
directory your program owns). The package of VERSION is the one of the highest pkgrel; none is an error.
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KEEP = 2
NAME = re.compile(r"pkg-(\d+)\.(\d+)\.(\d+)([a-z]*)")


def log(msg):
    print(f"pkg-extract: {msg}", flush=True)


def package_of(dist, version):
    """dist's package of `version` with the highest pkgrel (blik-X.Y.Z-R-x86_64.pkg.tar.zst)."""
    pat = re.compile(rf"blik-{re.escape(version)}-(\d+)-x86_64\.pkg\.tar\.zst")
    found = [(int(m.group(1)), p) for p in dist.iterdir() if (m := pat.fullmatch(p.name))]
    if not found:
        raise SystemExit(f"pkg-extract: no {dist}/blik-{version}-*-x86_64.pkg.tar.zst (just build first)")
    return max(found)[1]


def extract(package, scratch, version):
    """`package` unpacked fresh into scratch/pkg-VERSION; a dir of that name from an earlier build goes first."""
    dest = scratch / f"pkg-{version}"
    part = scratch / f".pkg-{version}.part-{os.getpid()}"
    part.mkdir(parents=True)
    try:
        subprocess.run(["bsdtar", "-xf", str(package), "-C", str(part)], check=True)
        if dest.is_dir() and not dest.is_symlink():
            shutil.rmtree(dest)
        part.rename(dest)
    finally:
        if part.exists():
            shutil.rmtree(part)
    return dest


def prune(scratch, keep=KEEP):
    """Every `pkg-<version>` directory in `scratch` but the newest `keep`, removed; returns (removed, kept)."""
    owned = []
    for p in scratch.iterdir():
        m = NAME.fullmatch(p.name)
        if m and p.is_dir() and not p.is_symlink():
            owned.append(((int(m.group(1)), int(m.group(2)), int(m.group(3)), m.group(4)), p))
    owned.sort()
    old, kept = owned[:-keep] if keep else owned, owned[-keep:] if keep else []
    for _, p in old:
        shutil.rmtree(p)
    return [p.name for _, p in old], [p.name for _, p in kept]


def run(version, dist, scratch):
    package = package_of(dist, version)
    scratch.mkdir(parents=True, exist_ok=True)
    dest = extract(package, scratch, version)
    removed, kept = prune(scratch)
    log(f"{package.name} -> {dest}")
    log(f"removed {', '.join(removed) or 'none'}; kept {', '.join(kept)}")
    blik = dest / "usr" / "bin" / "blik"
    if not blik.is_file():
        raise SystemExit(f"pkg-extract: {blik} is not in the package")
    print(blik)
    return dest


def selftest():
    """A scratch tree: an older build of the version's dir is replaced, the newest two pkg dirs stay (numeric
    order, a letter after its number), a symlink, a file and another dir of the same folder stay."""
    base = Path(tempfile.mkdtemp(prefix="pkg-extract-selftest-"))
    try:
        dist, scratch, src, elsewhere = base / "dist", base / "scratch", base / "src", base / "elsewhere"
        for d in (dist, scratch, src, elsewhere):
            d.mkdir()
        (src / "usr" / "bin").mkdir(parents=True)
        for rel in (1, 2):
            (src / "usr" / "bin" / "blik").write_text(f"pkgrel {rel}\n")
            subprocess.run(["bsdtar", "--zstd", "-cf", str(dist / f"blik-0.6.10-{rel}-x86_64.pkg.tar.zst"),
                            "-C", str(src), "usr"], check=True)
        for name in ("pkg-0.6.8", "pkg-0.6.9", "pkg-0.6.9b", "pkg-0.6.10", "replay"):
            (scratch / name).mkdir()
        (scratch / "pkg-0.6.10" / "stale").write_text("an earlier build's leftover\n")
        (scratch / "pkg-notes.txt").write_text("the owner's\n")
        (scratch / "pkg-0.6.1").symlink_to(elsewhere, target_is_directory=True)
        dest = run("0.6.10", dist, scratch)
        assert (dest / "usr" / "bin" / "blik").read_text() == "pkgrel 2\n", "the highest pkgrel"
        assert not (dest / "stale").exists(), "an earlier build's dir is replaced, not merged"
        left = sorted(p.name for p in scratch.iterdir())
        assert left == ["pkg-0.6.1", "pkg-0.6.10", "pkg-0.6.9b", "pkg-notes.txt", "replay"], left
        assert elsewhere.is_dir(), "a symlink's target is never touched"
        try:
            run("0.6.11", dist, scratch)
        except SystemExit as e:
            assert "no " in str(e), e
        else:
            raise AssertionError("a version without a package must fail")
    finally:
        shutil.rmtree(base)
    print("pkg-extract selftest: ok")


def main():
    args = sys.argv[1:]
    if args == ["--selftest"]:
        selftest()
        return
    if len(args) != 1 or not re.fullmatch(r"\d+\.\d+\.\d+", args[0]):
        raise SystemExit(__doc__)
    run(args[0], ROOT / "dist", ROOT / "bench" / "scratch")


if __name__ == "__main__":
    main()
