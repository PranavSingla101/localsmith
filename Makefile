# One command each. None of these needs a real model, so CI runs them all except `build`'s signing.
#   make build    the core, the app, and build/Localsmith.app signed with your Apple Development certificate
#   make check    everything before a commit, side by side: lint, all tests, the attack suite
#   make test     Rust, Swift and script tests
#   make lint     formatting, Clippy, swift-format, and the code-shape check (scripts/shape.py)
#   make attack   the guardrail attack suite (attack-suite/run.py)
#   make deps     licences and known problems of the Rust libraries (asks osv.dev)
#   make secrets  secrets in tracked files; `make secrets-history` reads every commit
#   make removals        every safety rule turned off once (long); removals-new: only new ones
#   make ci       what CI runs: check, deps, secrets-history, and an unsigned build

CARGO := cargo --locked
CORE := --manifest-path core/Cargo.toml
APP := --package-path app

.PHONY: build check test lint attack removals removals-new deps secrets secrets-history ci clean

build:
	$(CARGO) build --release $(CORE)
	swift build -c release $(APP)
	scripts/bundle.sh

check:
	python3 scripts/check.py

test:
	$(CARGO) test $(CORE)
	swift test $(APP)
	python3 -m unittest scripts/test_scripts.py

lint:
	cargo fmt $(CORE) --check
	$(CARGO) clippy $(CORE) --all-targets -- -D warnings
	swift format lint --strict --recursive app/Package.swift app/Sources app/Tests
	python3 scripts/shape.py

attack:
	python3 attack-suite/run.py

removals:
	python3 attack-suite/removals.py

removals-new:
	python3 attack-suite/removals.py --new

deps:
	python3 scripts/deps.py

secrets:
	python3 scripts/secrets.py

secrets-history:
	python3 scripts/secrets.py --history

ci: check deps secrets-history
	SIGN=none $(MAKE) build

clean:
	cargo clean $(CORE)
	swift package clean $(APP)
	rm -rf build
