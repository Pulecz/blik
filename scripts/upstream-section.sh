#!/bin/sh
# Print one section of a docs/upstream/*.md post, for pasting into an upstream form (H-155):
#   sh scripts/upstream-section.sh FILE HEADING [plain]
# HEADING is the text after "## " (e.g. 'mpv Information'); the section runs to the next "## " line.
# Blank lines at its start and end are dropped; `plain` also drops the ``` fence lines, for a form box
# that renders its content as code itself, or a comment that is one fenced block in the file.
set -e
[ $# -ge 2 ] || { echo "usage: sh scripts/upstream-section.sh FILE HEADING [plain]" >&2; exit 2; }
file=$1 heading=$2 mode=${3:-}
[ -f "$file" ] || { echo "upstream-section: no file $file" >&2; exit 1; }
grep -qx "## $heading" "$file" || { echo "upstream-section: no section '## $heading' in $file" >&2; exit 1; }
awk -v h="## $heading" -v plain="$mode" '
    $0 == h { f = 1; next }
    f && /^## / { exit }
    f && plain == "plain" && /^```/ { next }
    f { line[++n] = $0 }
    END {
        a = 1; while (a <= n && line[a] == "") a++
        b = n; while (b >= a && line[b] == "") b--
        for (i = a; i <= b; i++) print line[i]
    }' "$file"
