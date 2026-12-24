#!/usr/bin/env bash
# Generate a THROWAWAY cull sandbox: dummy PNGs plus a .blik-cull-sandbox sentinel file that
# `blik --selftest-cull` (and, later, any guarded cull run) requires before it will trash or move anything.
#
# NEVER point blik's cull at real photos. This script exists so a destructive test has a safe target.
#
# Usage:  scripts/gen_cull_sandbox.sh <dir> [count]
set -euo pipefail
dir="${1:?usage: gen_cull_sandbox.sh <dir> [count]}"
count="${2:-12}"
mkdir -p "$dir"
# a folder that holds something and was not made here is somebody's: the sentinel would allow a cull there (T-576)
if [ ! -f "$dir/.blik-cull-sandbox" ] && [ -n "$(ls -A "$dir")" ]; then
    echo "$dir is not empty and has no .blik-cull-sandbox: name a new folder" >&2
    exit 1
fi
touch "$dir/.blik-cull-sandbox"
python - "$dir" "$count" <<'PY'
import sys, zlib, struct, os
d, n = sys.argv[1], int(sys.argv[2])
def png(path, w, h, rgb):
    def chunk(typ, data):
        c = typ + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c) & 0xffffffff)
    raw = (b"\x00" + bytes(rgb) * w) * h
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n"
                + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(raw, 9))
                + chunk(b"IEND", b""))
for i in range(n):
    png(os.path.join(d, f"img_{i:03}.png"), 64, 64, [(i * 30) % 256, (i * 70) % 256, (i * 110) % 256])
print(f"wrote {n} dummy pngs + .blik-cull-sandbox sentinel to {d}")
PY
echo "sandbox ready: $dir"
echo "run:  cargo run -p blik -- --selftest-cull $dir"
