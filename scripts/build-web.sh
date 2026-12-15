#!/usr/bin/env bash
# Build the browser bundle into target/web (D-0058). Usage: build-web.sh [--release]
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

profile=debug
# Dev: no debug info and a light optimiser. Unoptimised wasm with DWARF is 925 MB and
# wasm-bindgen alone takes 11 s on it; this is 58 MB and a 6 s rebuild (measured). Scoped to
# this script, so desktop dev builds keep their debug info.
flags=(--config profile.dev.debug=0 --config profile.dev.opt-level=1)
if [ "${1:-}" = "--release" ]; then
    profile=release
    flags=(--release)
fi
out=target/web

# The 8 MiB stack matches gpui-kit's own web build: the render tree recurses deeply.
cargo rustc -p app-web --target wasm32-unknown-unknown "${flags[@]}" \
    -- -C link-arg=-zstack-size=8388608

rm -rf "$out"
mkdir -p "$out/assets"
wasm-bindgen --target web --no-typescript --out-dir "$out/pkg" --out-name ksic \
    "target/wasm32-unknown-unknown/$profile/app_web.wasm"
cp app-web/www/index.html "$out/"

# The kit's icons are fetched one by one at run time, not embedded.
# shortcut: copies every icon (~7 MB, fetched on demand), ship only the used ones when size matters.
kit=$(cargo metadata --format-version 1 --filter-platform wasm32-unknown-unknown \
    | jq -r '.packages[] | select(.name == "gpui-kit-assets") | .manifest_path | rtrimstr("/Cargo.toml")')
cp -r "$kit/assets/icons" "$out/assets/icons"

echo "web bundle in $out ($(du -sh "$out/pkg" | cut -f1) of wasm and js)"
