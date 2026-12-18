#!/usr/bin/env python
"""fuzz/Cargo.lock follows Cargo.lock: every package both locks hold must be at a version the
main lock holds, the workspace crates included. Exit 1 naming each one that lags.

Why: the fuzz crate is a workspace of its own with its own lock (fuzz/Cargo.toml), so a release
bump or a `cargo update` of the main lock leaves it behind unless someone remembers. 0.6.134 did
not: the fuzz lock kept serde_json 1.0.152 under three advisories the main lock had left, and
auditer's `cargo fetch --locked` in fuzz/ stopped on the stale workspace versions (auditer
43300fae58641679, 4c444a824c44cd31, be8f776f31462295; journal 0435). Run by `just deny`.
Fix a lag with `cd fuzz && cargo update -w --offline` (the workspace crates) and
`cargo update -p <name> --precise <version>` for the rest.
"""
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def versions(lock):
    """{package name: set of versions} of a Cargo.lock."""
    out = {}
    for p in tomllib.loads(lock.read_text())["package"]:
        out.setdefault(p["name"], set()).add(p["version"])
    return out


def main():
    main_lock, fuzz_lock = versions(ROOT / "Cargo.lock"), versions(ROOT / "fuzz" / "Cargo.lock")
    lag = []
    for name in sorted(set(main_lock) & set(fuzz_lock)):
        off = sorted(fuzz_lock[name] - main_lock[name])
        if off:
            lag.append(f"{name} {', '.join(off)} (Cargo.lock: {', '.join(sorted(main_lock[name]))})")
    shared = len(set(main_lock) & set(fuzz_lock))
    if lag:
        print(f"lock-follow: FAIL, fuzz/Cargo.lock lags Cargo.lock in {len(lag)} of {shared} shared packages:")
        for line in lag:
            print(f"  {line}")
        return 1
    print(f"lock-follow: ok, {shared} shared packages at the main lock's versions")
    return 0


if __name__ == "__main__":
    sys.exit(main())
