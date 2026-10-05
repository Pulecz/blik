# standard.mk - llm_vibecoding_standard targets. `include standard.mk` from the project
# Makefile. Sets no default goal: the project's own `help` stays the default.
# STANDARD_SKIP: fork only - upstream-owned docs the check never reads (README section
# "Adopting in a FORK"). Set it in the project Makefile; leave it empty everywhere else.
STANDARD_SKIP ?=
.PHONY: check
check: ## docs consistency per llm_vibecoding_standard (fails loudly)
	@STANDARD_SKIP='$(STANDARD_SKIP)' sh scripts/check-standard.sh
