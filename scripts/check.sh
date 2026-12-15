#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

echo "==> formatting"
cargo fmt --all -- --check

echo "==> clippy"
cargo clippy --workspace --all-targets --all-features -- -D warnings

echo "==> web build (D-0058)"
# SQLite's C needs a wasm-capable clang: the dev shell and Linux CI set CC_wasm32_unknown_unknown.
if [ -n "${CC_wasm32_unknown_unknown:-}" ]; then
    # shortcut: check, not clippy: std::fs::File is a no-Drop stub on wasm until M34-004 replaces it.
    cargo check -p app-ui --target wasm32-unknown-unknown
else
    echo "skipped: CC_wasm32_unknown_unknown is not set (Linux CI and the dev shell run it)"
fi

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

echo "==> file seam (D-0058)"
# Crates that run on the web build reach files only through app_core::fs.
# app-git, app-cli and app-sync are desktop-only.
if grep -rn 'std::fs' app-core app-runtime app-projects app-calendar app-ui --include='*.rs' \
    | grep -v '^app-core/src/fs.rs:'; then
    echo "error: use app_core::fs, not std::fs" >&2
    exit 1
fi

echo "all checks passed"
