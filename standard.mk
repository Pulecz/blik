# standard.mk - llm_vibecoding_standard targets. `include standard.mk` from the project
# Makefile. Sets no default goal: the project's own `help` stays the default. The target
# is `docs-check`, not `check`: it reads docs only and finishes in under a second. Chain it
# into your own `verify` if you like; never chain code checks into it.
# STANDARD_SKIP: fork only - upstream-owned docs the check never reads (README section
# "Adopting in a FORK"). STANDARD_WIDTH: prose width limit, default 128, 0 = off.
# STANDARD_TIER1_FILES / _LINES: rule 15 bound for `Tier: 1` commits (commit-msg hook).
# STANDARD_FORK_BASE: forks only, a git ref; the code-ASCII pass reads lines added since it.
STANDARD_SKIP ?=
STANDARD_WIDTH ?= 128
STANDARD_FORK_BASE ?=
STANDARD_TIER1_FILES ?= 3
STANDARD_TIER1_LINES ?= 50
.PHONY: docs-check hook
docs-check: ## docs consistency per llm_vibecoding_standard; docs only, fails loudly
	@STANDARD_SKIP='$(STANDARD_SKIP)' STANDARD_WIDTH='$(STANDARD_WIDTH)' \
		STANDARD_FORK_BASE='$(STANDARD_FORK_BASE)' sh scripts/check-standard.sh

hook: ## install pre-commit (docs-check) and commit-msg (tier 1 bound) hooks; refuses if one exists
	@test -d .git || { echo "hook: not a git work tree" >&2; exit 1; }
	@for h in pre-commit commit-msg; do test ! -e ".git/hooks/$$h" \
		|| { echo "hook: .git/hooks/$$h exists, merge by hand (scripts/check-standard.sh, scripts/commit-msg.sh)" >&2; \
		     exit 1; }; done
	@printf '#!/bin/sh\n# llm_vibecoding_standard docs-check (installed by make hook)\n' > .git/hooks/pre-commit
	@printf "STANDARD_SKIP='%s' STANDARD_WIDTH='%s' STANDARD_FORK_BASE='%s' exec sh scripts/check-standard.sh\n" \
		'$(STANDARD_SKIP)' '$(STANDARD_WIDTH)' '$(STANDARD_FORK_BASE)' >> .git/hooks/pre-commit
	@printf '#!/bin/sh\n# llm_vibecoding_standard tier 1 bound (installed by make hook)\n' > .git/hooks/commit-msg
	@printf "STANDARD_TIER1_FILES='%s' STANDARD_TIER1_LINES='%s' exec sh scripts/commit-msg.sh \"\$$1\"\n" \
		'$(STANDARD_TIER1_FILES)' '$(STANDARD_TIER1_LINES)' >> .git/hooks/commit-msg
	@chmod +x .git/hooks/pre-commit .git/hooks/commit-msg && echo "hook: installed pre-commit and commit-msg"
