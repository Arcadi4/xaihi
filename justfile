default:
    @just --list

build:
    cargo build -p xaihi-cli

release:
    cargo build --release -p xaihi-cli

lab:
    cargo build --release -p xaihi-cli --features lab --target-dir target/lab

fmt:
    cargo fmt --all

lint:
    cargo clippy --all-targets
    cargo clippy --workspace --all-targets --all-features

test:
    cargo test
    cargo test --workspace --all-features

# Check formatting, lint all targets, and run workspace tests.
check: fmt-check lint test

[private]
fmt-check:
    cargo fmt --all -- --check

# Forward arguments unchanged to xaihi.
[positional-arguments]
run *args:
    cargo run -p xaihi-cli -- "$@"

# Validate an axis against the fixture packs.
validate axis='fixtures/axis/acceptance.xai':
    cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs validate --axis {{quote(axis)}}

# Print a simulation summary for an axis.
simulate axis='fixtures/axis/acceptance.xai':
    cargo run -p xaihi-cli --features lab -- --pack-dir fixtures/packs simulate --axis {{quote(axis)}} --summary
