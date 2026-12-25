.PHONY: build install test test-format test-cli corpus coverage coverage-html lint fmt bless hooks release

VERSION = $(shell git show HEAD:Cargo.toml | sed -n 's/^version = "\(.*\)"/\1/p')

# Build the release binary.
build:
	cargo build --release

# Install passdown onto PATH (~/.cargo/bin).
install:
	cargo install --locked --path .

# Run everything that needs no network.
test:
	cargo test

# Fixture harness only (tests/fixtures/*).
test-format:
	cargo test --bin passdown format::tests::fixtures

# End-to-end binary tests (exit codes, config handling).
test-cli:
	cargo test --test cli

# Real documents, from the repositories pinned in script/corpus.txt. Needs the
# network the first time.
corpus:
	script/corpus

# Line and region coverage across all tests, printed per file.
coverage:
	cargo llvm-cov --all-targets

# Same, rendered as an annotated HTML report.
coverage-html:
	cargo llvm-cov --all-targets --open

# Clippy across all targets; warnings fail, locally and in CI alike.
lint:
	cargo clippy --all-targets -- --deny warnings

# Format the Rust source.
fmt:
	cargo fmt

# Rewrite tests/fixtures/*/expected.md (and .diags) from current output.
# Review the diff afterwards -- blessing accepts whatever the code produces.
bless:
	PASSDOWN_BLESS=1 cargo test

# Install the git hooks from prek.toml. Run once per checkout.
hooks:
	prek install

# Tag the current commit with the Cargo.toml version and push the tag.
# CI then runs goreleaser and publishes the binaries.
release:
	git tag "v$(VERSION)"
	git push origin "v$(VERSION)"
