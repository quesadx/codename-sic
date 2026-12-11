#!/usr/bin/env bash
# Install, update or remove the ksic desktop app for the current user.
#
# install/update: build the Nix package and point ~/.local/bin/ksic at it. The
# build lives under the data dir as a GC root, so garbage collection cannot
# break the installed copy. Running install again overwrites the old one.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

bin_dir="${XDG_BIN_HOME:-$HOME/.local/bin}"
data_dir="${XDG_DATA_HOME:-$HOME/.local/share}/ksic"
bin="$bin_dir/ksic"

case "${1:-install}" in
install | update)
    mkdir -p "$bin_dir" "$data_dir"
    nix build .# --out-link "$data_dir/result"
    ln -sfn "$data_dir/result/bin/ksic" "$bin"
    echo "installed $bin; run 'ksic ~/notes' (update by running install again)"
    ;;
uninstall)
    rm -f "$bin"
    rm -rf "$data_dir"
    echo "removed $bin"
    ;;
*)
    echo "usage: $0 [install|update|uninstall]" >&2
    exit 2
    ;;
esac
