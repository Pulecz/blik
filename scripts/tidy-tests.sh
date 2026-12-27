#!/bin/sh
# Runs a test command with a temp folder of its own, and fails when the tests leave something in it (T-590): a folder a run
# adds up in /tmp, which is memory. A failed run keeps the folder, it is the evidence.
# usage: sh scripts/tidy-tests.sh COMMAND...
set -u
dir=$(mktemp -d "${TMPDIR:-/tmp}/blik-tests.XXXXXX") || exit 1
TMPDIR=$dir "$@" || { rc=$?; rmdir "$dir" 2>/dev/null || echo "kept: $dir" >&2; exit $rc; }
rmdir "$dir" 2>/dev/null && exit 0
echo "FAIL: the tests left this in their temp folder, $dir:" >&2
ls -A "$dir" >&2
exit 1
