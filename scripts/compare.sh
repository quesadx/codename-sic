#!/usr/bin/env bash
# Scenario harness (M59-001): ksic by default; other installed editors only if you ask.
# The user dropped the head-to-head campaign, so this is for ksic scenario CPU and memory.
#
#   scripts/compare.sh [runs]        default 5; prints a Markdown table of medians
#   COMPARE_APPS=ksic,zed scripts/compare.sh 3      add installed editors (ksic vscode zed)
#   KSIC_BIN=path/to/app-ui ...                       compare another ksic build
#   COMPARE_MAX_BUSY=4                                host busy % allowed before a run starts
#
# Method (docs/PERFORMANCE.md, Run 23): every app runs on the same private headless sway
# (1280x720, real GPU, nothing on your desktop), opening the same 5,000-note vault with a
# 1 MB and a 200 KB note in it, driven by the same keys (ctrl+p, ctrl+shift+f, typing,
# Down) through wtype and watched through grim. Memory, CPU and context switches are
# summed over the app's whole process tree from /proc, so Electron's helpers count.
# Each app gets one discarded warm-up launch, then every measured run restarts from that
# snapshot: warm caches and index, no open tabs. Competitors run with defaults, no
# extensions, telemetry and updates off. A step whose effect is not seen on screen is
# reported "unverified", never as a number. Run it when nothing else is using the machine;
# the harness waits for a quiet host and prints how busy it was. Not installed means
# skipped: Obsidian and Logseq are not on this host and need a GUI folder picker.
# Fixtures are generated once into $COMPARE_FIXTURES (default /tmp/ksic-compare); raw
# results and screenshots go to target/compare/<time>/.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
runs="${1:-5}"

# wtype types for us; fetch it once with nix if the host has none.
if ! command -v wtype >/dev/null && [ -z "${COMPARE_IN_NIX:-}" ]; then
    exec env COMPARE_IN_NIX=1 nix shell nixpkgs#wtype -c "$0" "$@"
fi
for tool in sway grim wtype python3; do
    command -v "$tool" >/dev/null || { echo "compare.sh: $tool is not installed" >&2; exit 1; }
done

export KSIC_BIN="${KSIC_BIN:-$root/target/release/app-ui}"
if [ "$KSIC_BIN" = "$root/target/release/app-ui" ]; then (cd "$root" && cargo build -q --release -p app-ui); fi

fixtures="${COMPARE_FIXTURES:-/tmp/ksic-compare}"
export COMPARE_FIXTURE="$fixtures/vault5k"
# 50 folders, 2 big notes, the marker: anything more means an app was pointed at it and wrote.
if [ ! -f "$COMPARE_FIXTURE/.complete" ] || [ "$(ls -A "$COMPARE_FIXTURE" | wc -l)" != 53 ]; then
    rm -rf "$COMPARE_FIXTURE"
    python3 "$root/scripts/compare.py" fixture "$COMPARE_FIXTURE"
    touch "$COMPARE_FIXTURE/.complete"
fi

stamp="$(date +%Y%m%d-%H%M%S)"
export COMPARE_OUT="$root/target/compare/$stamp"
mkdir -p "$COMPARE_OUT"
work="$(mktemp -d "${TMPDIR:-/tmp}/ksic-compare-run.XXXXXX")"
export COMPARE_WORK="$work"
sway_pid=""
cleanup() {
    [ -z "$sway_pid" ] || kill "$sway_pid" 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT

# A private compositor: its own runtime dir keeps the socket away from yours.
run="$work/run"
mkdir -m 700 "$run"
printf 'output * resolution 1280x720\ndefault_border none\n' >"$work/sway.conf"
XDG_RUNTIME_DIR="$run" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 \
    sway -c "$work/sway.conf" >"$work/sway.log" 2>&1 &
sway_pid=$!
sock="" ipc=""
for _ in $(seq 1 100); do
    for f in "$run"/wayland-*; do case "$f" in *.lock) ;; *) [ -S "$f" ] && sock="$(basename "$f")" ;; esac; done
    for f in "$run"/sway-ipc.*.sock; do [ -S "$f" ] && ipc="$f"; done
    [ -n "$sock" ] && [ -n "$ipc" ] && break
    sleep 0.1
done
[ -n "$sock" ] && [ -n "$ipc" ] || { echo "compare.sh: sway did not start" >&2; exit 1; }
export XDG_RUNTIME_DIR="$run" WAYLAND_DISPLAY="$sock" SWAYSOCK="$ipc"

{
    echo "Host: $(uname -srm); $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | xargs); $(awk '/MemTotal/ {printf "%.0f GB RAM", $2 / 1e6}' /proc/meminfo)"
    echo "Sway: $(sway --version); load before start: $(cut -d' ' -f1-3 /proc/loadavg)"
} >&2
python3 "$root/scripts/compare.py" "$runs" | tee "$COMPARE_OUT/report.md"
echo "raw numbers and screenshots: $COMPARE_OUT" >&2
