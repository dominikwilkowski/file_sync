# Everyday tasks for file_sync. Run `make` to see them.

APP := target/release/bundle/osx/file_sync.app
ZIP ?= file_sync.zip

.PHONY: help test zip

help:
	@echo "make test   format check, clippy and tests, as the CI runs them"
	@echo "make zip    build the app, sign it for local use and pack it as $(ZIP)"

# The checks the CI runs: .github/workflows/testing.yml calls this target.
# The app is linted twice. The first run is the app as it ships, which is
# where the compiler reports code that only tests or the screenshot tool
# use. The second adds those two.
test:
	cargo fmt --all --check
	cargo clippy --locked -- -D warnings
	cargo clippy --locked --all-targets --all-features -- -D warnings
	cargo test --locked

# A local build is signed ad hoc and not notarised: fine for this Mac and for
# passing on by USB stick or network share. Anything sent another way should
# be a release from GitHub.
zip:
	cargo bundle --release --format osx
	codesign --force --deep -s - $(APP)
	ditto -c -k --keepParent $(APP) $(ZIP)
