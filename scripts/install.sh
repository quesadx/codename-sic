#!/usr/bin/env bash
# Install, update or remove the ksic desktop app for the current user.
#
# install/update: build the Nix package and point ~/.local/bin/ksic at it. The
# build lives under the data dir as a GC root, so garbage collection cannot
# break the installed copy. Running install again overwrites the old one.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

bin_dir="${XDG_BIN_HOME:-$HOME/.local/bin}"
share_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
# The data dir also holds ksic's search indexes; only `result` belongs to this script.
data_dir="$share_dir/ksic"
bin="$bin_dir/ksic"
desktop="$share_dir/applications/ksic.desktop"
icon="$share_dir/icons/hicolor/scalable/apps/ksic.svg"

case "${1:-install}" in
install | update)
    mkdir -p "$bin_dir" "$data_dir" "$(dirname "$desktop")" "$(dirname "$icon")"
    nix build .# --out-link "$data_dir/result"
    ln -sfn "$data_dir/result/bin/ksic" "$bin"
    # Launchers often lack ~/.local/bin on PATH, so the entry names the binary in full.
    sed "s|^Exec=ksic|Exec=$bin|" "$data_dir/result/share/applications/ksic.desktop" >"$desktop"
    ln -sfn "$data_dir/result/share/icons/hicolor/scalable/apps/ksic.svg" "$icon"
    echo "installed $bin; run 'ksic ~/notes' (update by running install again)"
    ;;
uninstall)
    rm -f "$bin" "$desktop" "$icon" "$data_dir/result"
    echo "removed $bin"
    ;;
*)
    echo "usage: $0 [install|update|uninstall]" >&2
    exit 2
    ;;
esac
