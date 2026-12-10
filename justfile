# Common commands. `just` is optional: every recipe wraps a cargo command
# that works on its own. Run `just` to list them.

default:
    @just --list

# Run KEMXTRI Studio (GPUI shell).
run:
    cargo run -p kemxtri-gpui

# Build the release binary.
build:
    cargo build --release -p kemxtri-gpui

# The full gate: rustfmt check, Clippy with warnings as errors, and tests.
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace --locked -j 1

# Rust tests for the workspace.
test:
    cargo test --workspace --locked -j 1

# Format all Rust sources.
fmt:
    cargo fmt --all
