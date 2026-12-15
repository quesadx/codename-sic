#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

echo "==> formatting"
cargo fmt --all -- --check

echo "==> clippy"
cargo clippy --workspace --all-targets --all-features -- -D warnings

echo "==> tests"
# All features: dormant code (D-0034) is off by default but stays compiled and tested.
cargo nextest run --workspace --all-features --no-fail-fast

echo "==> doctests"
cargo test --doc --workspace --all-features

echo "==> unused dependencies"
cargo machete

echo "==> licences and advisories"
cargo deny check

echo "==> unmaintained advisories (warn only)"
cargo audit

echo "==> task board"
./scripts/status.sh >/dev/null

echo "==> dependency policy"
for crate in openssl-sys aws-lc-sys; do
    # A crate can sit in Cargo.lock as a disabled optional dependency; `cargo tree
    # -i` then exits 0 with "nothing to print", so match the actual tree output.
    if cargo tree --workspace --all-features -i "$crate" 2>/dev/null | grep -q "$crate"; then
        echo "error: $crate is in the dependency tree" >&2
        exit 1
    fi
done

echo "all checks passed"
