#!/bin/sh
# commit-msg.sh - rule 15 bound. A commit whose body says `Tier: 1` touches at most
# STANDARD_TIER1_FILES (3) files and STANDARD_TIER1_LINES (50) added+deleted lines outside
# *.md; more is tier 2 (journal entry) or two commits. Installed as .git/hooks/commit-msg by
# `make hook` / `just hook`; $1 is the message file. Other tiers and tier-less messages pass.
set -u
msg=$1
grep -qE '^Tier: *1([^0-9]|$)' "$msg" || exit 0
FILES=${STANDARD_TIER1_FILES:-3}
LINES=${STANDARD_TIER1_LINES:-50}
stat=$(git diff --cached --numstat \
    | awk '$3 !~ /\.md$/ { f++; if ($1 != "-") n += $1 + $2 } END { printf "%d %d", f + 0, n + 0 }')
f=${stat% *}; n=${stat#* }
if [ "$f" -gt "$FILES" ] || [ "$n" -gt "$LINES" ]; then
    echo "commit-msg: Tier: 1 but $f files / $n changed lines outside *.md (bound $FILES / $LINES, rule 15)." >&2
    echo "commit-msg: this is tier 2 (journal entry), or split the commit." >&2
    exit 1
fi
