# blik - self-documenting Makefile. Bare `make` prints help and NEVER builds or runs.
.DEFAULT_GOAL := help

PKGNAME := blik
PKGVER  := $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1 | tr -d -)
DIST    := dist
TARBALL := $(DIST)/$(PKGNAME)-$(PKGVER).tar.gz

# llm_vibecoding_standard v2.2.0: `make docs-check` = the docs consistency check (docs only;
# never chain code checks into it). `make check` is blik's own cargo check.
# vendor/eframe is upstream code (O-7): its unicode is not ours to fix.
STANDARD_SKIP := vendor/eframe/
include standard.mk

help: ## Show this help
	@grep -hE '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) \
		| awk 'BEGIN{FS=":.*?## "}{printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2}'

check: ## cargo check the whole workspace
	cargo check --workspace

test: ## run the workspace tests (with the heif + libwebp features the package ships)
	cargo test --workspace --features blik/heif,blik/libwebp

test-minimal: ## run the workspace tests of the minimal build (no turbo / avif-out / heif / libwebp, D-087)
	cargo test --workspace --no-default-features

test-features: ## each feature alone (needs cargo-hack: pacman -S cargo-hack); a release runs all three
	@command -v cargo-hack >/dev/null || { echo "cargo-hack is not installed (pacman -S cargo-hack)"; exit 1; }
	cargo hack test --workspace --each-feature

fmt: ## format all Rust code
	cargo fmt --all

fmt-check: ## verify formatting without changing files
	cargo fmt --all -- --check

clean: ## cargo clean the workspace AND every spike's own target/ (they are separate workspaces)
	cargo clean
	@for d in spikes/*/Cargo.toml; do \
		(cd $$(dirname $$d) && cargo clean); \
	done

ascii-check: ## fail if any non-ASCII byte is in tracked *.rs / *.md / *.toml
	@if grep -RInP '[^\x00-\x7F]' \
		--include='*.rs' --include='*.md' --include='*.toml' \
		--exclude-dir=target --exclude-dir=reference --exclude-dir=vendor --exclude-dir=dist --exclude-dir=.git .; then \
		echo "non-ASCII found (see above)"; exit 1; \
	else echo "ASCII clean"; fi

# --- packaging (a packaging standard: stage into dist/, print pacman commands) ---
dist: check-pkgver ## stage the committed tree into dist/<pkg>-<ver>.tar.gz (ALLOW_DIRTY=1: uncommitted)
	@# The tarball is the WORKING tree's tracked files, so an uncommitted edit would ship in a
	@# package no commit describes. Refuse unless tracked files equal HEAD; untracked files
	@# never block (they are not in `git ls-files`). Rebuilt every run: a stale tarball of the
	@# same version must not survive a later commit (make-dist.md 8, journal 0040).
	@if [ -z "$(ALLOW_DIRTY)" ] && ! git diff --quiet HEAD --; then \
		echo "ERROR: tracked files differ from HEAD - commit first, or make dist ALLOW_DIRTY=1:"; \
		git diff --name-only HEAD -- | sed 's/^/  /'; \
		exit 1; \
	fi
	@mkdir -p $(DIST)
	git ls-files -z | tar --null --files-from=- --transform 's,^,$(PKGNAME)-$(PKGVER)/,' -czf $(TARBALL)
	@echo "wrote $(TARBALL); build + install: cd $(DIST) && makepkg -sircf"

check-pkgver:
	@grep -qx 'pkgver=$(PKGVER)' $(DIST)/PKGBUILD || { \
		echo "ERROR: Cargo.toml version ($(PKGVER)) != dist/PKGBUILD pkgver - bump both."; exit 1; }

build: dist ## OWNER's: build the package with makepkg inside dist/ (the agent only runs dist, D-052)
	cd $(DIST) && makepkg -f -C

install: build ## build, then PRINT the pacman install command (never runs sudo)
	@echo; echo "built. install it with:"; \
	echo "  sudo pacman -U $(DIST)/$(PKGNAME)-$(PKGVER)-*.pkg.tar.zst"

uninstall: ## PRINT the pacman remove command
	@echo "remove it with:  sudo pacman -R $(PKGNAME)"

bench: ## PRINT the cross-viewer benchmark commands (bench/README.md; never runs on its own)
	@echo "regression preset (blik + swayimg + qview, ~3 min, before a feature lands; the display is taken):"; \
	echo "  python bench/bench.py --quick"; \
	echo "cross-viewer benchmark (sway only; takes the display for ~45 min with twelve viewers, hands off):"; \
	echo "  cargo build --release -p blik"; \
	echo "  python bench/bench.py --preflight"; \
	echo "  python bench/bench.py --calibrate"; \
	echo "  python bench/bench.py --runs 20 --cold --cold-runs 10 --next --idle --occluded"; \
	echo "  python bench/plot.py bench/results/<date>-<host>.csv --table bench/results/<date>-<host>.md"; \
	echo "second image set (tall PNG + small PNG + WebP; bench/images/pics2/SET.toml):"; \
	echo "  python bench/bench.py --set pics2 --runs 10 --next"; \
	echo "images live in bench/images/<set>/ (gitignored), copies + viewer configs in bench/scratch/ (gitignored)"

.PHONY: help check test fmt fmt-check ascii-check dist check-pkgver build install uninstall bench
