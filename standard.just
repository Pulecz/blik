# standard.just - llm_vibecoding_standard recipes for repos driven by just (Rust per the
# pkgbuild skill). Add `import 'standard.just'` to the project justfile; the project's own
# default recipe (`help`) stays. `docs-check` reads docs only and finishes in under a
# second; chain it into your own `verify`, never chain code checks into it.
# STANDARD_SKIP: fork only, upstream-owned docs the check never reads. STANDARD_WIDTH:
# prose width limit, default 128, 0 = off. STANDARD_TYPOGRAPHY: note (default) or fail
# (dashes, smart quotes, ellipsis, emoji in docs fail; fenced code blocks exempt).
# STANDARD_CODE_UNICODE: code files whose non-ASCII is localized UI text (each with a D-row).
# STANDARD_TIER1_FILES / _LINES: rule 15 bound
# for `Tier: 1` commits. STANDARD_FORK_BASE: forks only, a git ref; the code-ASCII pass
# reads lines added since it. Override any of them in the project justfile.

STANDARD_SKIP := env("STANDARD_SKIP", "")
STANDARD_WIDTH := env("STANDARD_WIDTH", "128")
STANDARD_TYPOGRAPHY := env("STANDARD_TYPOGRAPHY", "note")
STANDARD_CODE_UNICODE := env("STANDARD_CODE_UNICODE", "")
STANDARD_TIER1_FILES := env("STANDARD_TIER1_FILES", "3")
STANDARD_TIER1_LINES := env("STANDARD_TIER1_LINES", "50")
STANDARD_FORK_BASE := env("STANDARD_FORK_BASE", "")

# docs consistency per llm_vibecoding_standard; docs only, fails loudly
docs-check:
    STANDARD_SKIP='{{STANDARD_SKIP}}' STANDARD_WIDTH='{{STANDARD_WIDTH}}' STANDARD_TYPOGRAPHY='{{STANDARD_TYPOGRAPHY}}' \
        STANDARD_CODE_UNICODE='{{STANDARD_CODE_UNICODE}}' STANDARD_FORK_BASE='{{STANDARD_FORK_BASE}}' \
        sh scripts/check-standard.sh

# install pre-commit (docs-check) and commit-msg (tier 1 bound) hooks; refuses if one exists
hook:
    #!/bin/sh
    git rev-parse --is-inside-work-tree >/dev/null 2>&1 || { echo "hook: not a git work tree" >&2; exit 1; }
    hooks=$(git rev-parse --git-path hooks); sub=./$(git rev-parse --show-prefix); mkdir -p "$hooks"
    for h in pre-commit commit-msg; do
        test ! -e "$hooks/$h" || { echo "hook: $hooks/$h exists, merge by hand" >&2; exit 1; }
    done
    fix='case "${GIT_INDEX_FILE:-/}" in /*) ;; *) GIT_INDEX_FILE=$PWD/$GIT_INDEX_FILE; export GIT_INDEX_FILE ;; esac'
    printf '#!/bin/sh\n# llm_vibecoding_standard docs-check (installed by just hook); git runs hooks from the repo root\n%s\n' \
        "$fix" > "$hooks/pre-commit"
    printf "cd '%s' && STANDARD_SKIP='%s' STANDARD_WIDTH='%s' STANDARD_TYPOGRAPHY='%s' %s='%s' STANDARD_FORK_BASE='%s' %s\n" \
        "$sub" '{{STANDARD_SKIP}}' '{{STANDARD_WIDTH}}' '{{STANDARD_TYPOGRAPHY}}' STANDARD_CODE_UNICODE \
        '{{STANDARD_CODE_UNICODE}}' '{{STANDARD_FORK_BASE}}' 'exec sh scripts/check-standard.sh' >> "$hooks/pre-commit"
    printf '#!/bin/sh\n# llm_vibecoding_standard tier 1 bound (installed by just hook)\n%s\n' "$fix" > "$hooks/commit-msg"
    printf 'case "$1" in /*) msg=$1 ;; *) msg=$PWD/$1 ;; esac\n' >> "$hooks/commit-msg"
    printf "cd '%s' && STANDARD_TIER1_FILES='%s' STANDARD_TIER1_LINES='%s' exec sh scripts/commit-msg.sh \"\$msg\"\n" \
        "$sub" '{{STANDARD_TIER1_FILES}}' '{{STANDARD_TIER1_LINES}}' >> "$hooks/commit-msg"
    chmod +x "$hooks/pre-commit" "$hooks/commit-msg" && echo "hook: installed pre-commit and commit-msg in $hooks"
