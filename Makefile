# Everyday tasks for file_sync. Run `make` to see them.

APP := target/release/bundle/osx/file_sync.app
ZIP ?= file_sync.zip

.PHONY: help test zip

help:
	@echo "make test   format check, clippy and tests, as the CI runs them"
	@echo "make zip    build the app, sign it for local use and pack it as $(ZIP)"

# The same three checks, in the same order, as .github/workflows/testing.yml.
test:
	cargo fmt --all --check
	cargo clippy --locked --all-targets --all-features -- -D warnings
	cargo test --locked

# A local build is signed ad hoc and not notarised: fine for this Mac and for
# passing on by USB stick or network share. Anything sent another way should
# be a release from GitHub.
zip:
	cargo bundle --release --format osx
	codesign --force --deep -s - $(APP)
	ditto -c -k --keepParent $(APP) $(ZIP)
