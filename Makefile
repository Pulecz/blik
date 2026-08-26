# blik - self-documenting Makefile. Bare `make` prints help and NEVER builds or runs.
.DEFAULT_GOAL := help

help: ## Show this help
	@grep -hE '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) \
		| awk 'BEGIN{FS=":.*?## "}{printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2}'

check: ## cargo check the whole workspace
	cargo check --workspace

test: ## run the workspace tests
	cargo test --workspace

fmt: ## format all Rust code
	cargo fmt --all

fmt-check: ## verify formatting without changing files
	cargo fmt --all -- --check

ascii-check: ## fail if any non-ASCII byte is in tracked *.rs / *.md / *.toml
	@if grep -RInP '[^\x00-\x7F]' \
		--include='*.rs' --include='*.md' --include='*.toml' \
		--exclude-dir=target --exclude-dir=reference --exclude-dir=vendor --exclude-dir=.git .; then \
		echo "non-ASCII found (see above)"; exit 1; \
	else echo "ASCII clean"; fi

.PHONY: help check test fmt fmt-check ascii-check
