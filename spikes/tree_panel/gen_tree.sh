#!/usr/bin/env bash
# THROWAWAY synthetic directory tree for the S6 tree-panel spike. Never points at real photos; every
# file is EMPTY (the spike never decodes). Put it on tmpfs (the scratchpad under /tmp) so numbers are
# about the tree, not the disk.
#
# usage: gen_tree.sh DIR [WIDE=10000] [FILES=50] [DEPTH=12]
#   DIR/deep/level1/.../level<DEPTH>/leaf.jpg   - the reveal-to-depth chain
#   DIR/wide/dir0..dir<WIDE-1>/img0..img<FILES-1>.jpg - the 10k-subdir expand / flatten / counts case
#   DIR/natural/{img1,img2,img10,IMG3,img20,a01,a1}    - natural-sort check
#   DIR/.hidden, DIR/locked (chmod 000), DIR/loop -> .. (symlink loop), DIR/link_to_natural
set -eu
dir=${1:?usage: gen_tree.sh DIR [WIDE] [FILES] [DEPTH]}
wide=${2:-10000}
files=${3:-50}
depth=${4:-12}

mkdir -p "$dir"
chain="$dir/deep"
for i in $(seq 1 "$depth"); do chain="$chain/level$i"; done
mkdir -p "$chain"
: > "$chain/leaf.jpg"

python3 - "$dir/wide" "$wide" "$files" <<'EOF'
import os, sys
root, n, files = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
os.makedirs(root, exist_ok=True)
for i in range(n):
    d = os.path.join(root, f"dir{i}")   # unpadded on purpose: natural sort must order dir2 < dir10
    os.makedirs(d, exist_ok=True)
    for f in range(files):
        open(os.path.join(d, f"img{f}.jpg"), "a").close()
EOF

mkdir -p "$dir/natural"/{img1,img2,img10,IMG3,img20,a01,a1}
mkdir -p "$dir/.hidden" "$dir/locked"
chmod 000 "$dir/locked"
ln -sfn .. "$dir/loop"
ln -sfn "$dir/natural" "$dir/link_to_natural"
echo "wrote $dir: deep chain depth=$depth, wide=$wide dirs x $files files, natural/, .hidden/, locked/ (000), loop -> .., link_to_natural"
