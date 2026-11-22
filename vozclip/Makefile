# VozClip — build, verify and install.
# `make verify` is the quality gate: it must pass before every merge.

PREFIX  ?= $(HOME)/.local
DESTDIR ?=
CARGO   ?= cargo
NPM     ?= npm
TAURI_DIR := src-tauri

.PHONY: all verify typecheck lint test rust-fmt rust-lint rust-test version build install uninstall clean

all: build

verify: version typecheck lint test rust-fmt rust-lint rust-test
	@echo "verify: OK"

version:
	node scripts/check-version.mjs

typecheck:
	$(NPM) run --silent typecheck

lint:
	$(NPM) run --silent lint

test:
	$(NPM) run --silent test

rust-fmt:
	cd $(TAURI_DIR) && $(CARGO) fmt --all -- --check

# The Rust build embeds the overlay bundle; build it once on a fresh clone.
dist/dictation.html:
	$(NPM) run --silent build

rust-lint: dist/dictation.html
	cd $(TAURI_DIR) && $(CARGO) clippy --all-targets --all-features -- -D warnings

rust-test: dist/dictation.html
	cd $(TAURI_DIR) && $(CARGO) test --all-features

RELEASE_BIN := $(TAURI_DIR)/target/release/vozclip
BINDIR      := $(DESTDIR)$(PREFIX)/bin
DATADIR     := $(DESTDIR)$(PREFIX)/share
ICON_SIZES  := 32 64 128 256 512

# Release build: the overlay bundle (dist/) is embedded into the binary.
build:
	$(NPM) ci
	$(NPM) run build
	cd $(TAURI_DIR) && $(CARGO) build --release --locked

# Install files only (run `make build` first). PREFIX defaults to ~/.local;
# packaging uses DESTDIR and PREFIX=/usr.
install:
	@test -x $(RELEASE_BIN) || { echo "Missing binary: run 'make build' first."; exit 1; }
	install -Dm755 $(RELEASE_BIN) $(BINDIR)/vozclip
	install -Dm644 packaging/vozclip.desktop $(DATADIR)/applications/vozclip.desktop
	install -Dm644 packaging/icons/vozclip.svg $(DATADIR)/icons/hicolor/scalable/apps/vozclip.svg
	for s in $(ICON_SIZES); do \
		install -Dm644 packaging/icons/vozclip-$$s.png $(DATADIR)/icons/hicolor/$${s}x$${s}/apps/vozclip.png; \
	done
	install -Dm644 LICENSE $(DATADIR)/licenses/vozclip/LICENSE
	@echo "Installed in $(DESTDIR)$(PREFIX). Next: vozclip key set && vozclip setup"

# Remove exactly the installed files. Settings, history and the API key stay.
uninstall:
	rm -f $(BINDIR)/vozclip
	rm -f $(DATADIR)/applications/vozclip.desktop
	rm -f $(DATADIR)/icons/hicolor/scalable/apps/vozclip.svg
	for s in $(ICON_SIZES); do rm -f $(DATADIR)/icons/hicolor/$${s}x$${s}/apps/vozclip.png; done
	rm -f $(DATADIR)/licenses/vozclip/LICENSE
	-rmdir $(DATADIR)/licenses/vozclip 2>/dev/null
	@echo "Uninstalled. Your settings, history and API key were not touched."
	@echo "To remove everything, see the Uninstall section of the README."

clean:
	rm -rf dist
	cd $(TAURI_DIR) && $(CARGO) clean
