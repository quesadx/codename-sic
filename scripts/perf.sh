#!/usr/bin/env bash
# Measure the numbers in the README's Performance table on the release build.
#
#   scripts/perf.sh [runs]        default 5 runs; prints a Markdown table of medians
#
# Method (docs/RAM.md Run 14): the app runs on a private headless sway, which still uses
# the real GPU and never opens a window on your desktop. Each run has clean state
# directories, the welcome guide dismissed, a 5-note vault and MALLOC_ARENA_MAX=1 (what
# the packaged wrapper sets). Start time is exec to the `first shell render` log line;
# CPU is the first 6 s; RssAnon/RssFile/threads are read 9 s after launch; idle wake-ups
# are context switches of every thread over the next 20 s. Xephyr is no use here: it
# forces llvmpipe. Build first with `cargo build --release -p app-ui` (this does it).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
runs="${1:-5}"
bin="${KSIC_BIN:-$root/target/release/app-ui}"   # KSIC_BIN: compare another build
work="$(mktemp -d "${TMPDIR:-/tmp}/ksic-perf.XXXXXX")"
sway_pid="" app_pid=""
cleanup() {
    [ -z "$app_pid" ] || kill "$app_pid" 2>/dev/null || true
    [ -z "$sway_pid" ] || kill "$sway_pid" 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT

command -v sway >/dev/null || { echo "perf.sh: sway is not installed (nix shell nixpkgs#sway)" >&2; exit 1; }
[ -n "${KSIC_BIN:-}" ] || (cd "$root" && cargo build -q --release -p app-ui)

# A private compositor: its own runtime dir keeps the socket away from yours.
run="$work/run"
mkdir -m 700 "$run"
echo 'output * resolution 1280x720' >"$work/sway.conf"
XDG_RUNTIME_DIR="$run" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 \
    sway -c "$work/sway.conf" >"$work/sway.log" 2>&1 &
sway_pid=$!
sock=""
for _ in $(seq 1 100); do
    for f in "$run"/wayland-*; do case "$f" in *.lock) ;; *) [ -S "$f" ] && sock="$(basename "$f")" ;; esac; done
    [ -z "$sock" ] || break
    sleep 0.1
done
[ -n "$sock" ] || { echo "perf.sh: sway did not start" >&2; exit 1; }

vault="$work/vault"
mkdir -p "$vault"
for n in Welcome Ideas Reading Journal Todo; do printf '# %s\n\nA note.\n' "$n" >"$vault/$n.md"; done

now_ns() { date +%s%N; }
ticks() { awk '{print $14 + $15}' "/proc/$1/stat"; }          # utime + stime, 10 ms each
switches() {                                                  # all context switches, all threads
    cat /proc/"$1"/task/*/status 2>/dev/null |
        awk '/ctxt_switches/ {s += $2} END {print s + 0}'
}
status() { awk -v k="$2:" '$1 == k {print $2}' "/proc/$1/status"; }
median() { sort -n | awk '{a[NR] = $1} END {print a[int((NR + 1) / 2)]}'; }

for f in start cpu anon file threads wake; do : >"$work/$f"; done
for i in $(seq 1 "$runs"); do
    d="$work/r$i"
    mkdir -p "$d/state" "$d/config" "$d/data"
    echo seen >"$d/state/welcome-seen"
    t0="$(now_ns)"
    # VK_ICD_FILENAMES (set by NixOS shells) makes the Vulkan loader open every driver and
    # skips the app's one-vendor pin: +1 MB and a slower start. DISPLAY would pick X11.
    env -u VK_ICD_FILENAMES -u DISPLAY \
        XDG_RUNTIME_DIR="$run" WAYLAND_DISPLAY="$sock" MALLOC_ARENA_MAX=1 \
        KSIC_STATE_DIR="$d/state" KSIC_CONFIG_DIR="$d/config" KSIC_DATA_DIR="$d/data" \
        "$bin" "$vault" >"$d/out.log" 2>&1 &
    app_pid=$!
    sleep 6
    kill -0 "$app_pid" 2>/dev/null || { echo "perf.sh: the app exited early:" >&2; tail -5 "$d/out.log" >&2; exit 1; }
    ticks "$app_pid" >>"$work/cpu"
    sleep 3
    status "$app_pid" RssAnon >>"$work/anon"
    status "$app_pid" RssFile >>"$work/file"
    status "$app_pid" Threads >>"$work/threads"
    a="$(switches "$app_pid")"
    sleep 20
    b="$(switches "$app_pid")"
    echo "$(( (b - a) / 20 ))" >>"$work/wake"
    # The first-render line carries an RFC 3339 timestamp; compare it with the launch time.
    stamp="$(grep -h 'first shell render' "$d"/state/logs/ksic.log.* 2>/dev/null | head -1 | awk '{print $1}' | sed 's/\x1b\[[0-9;]*m//g')"
    [ -n "$stamp" ] || { echo "perf.sh: no 'first shell render' line in the log" >&2; exit 1; }
    t1="$(date -d "$stamp" +%s%N)"
    echo "$(( (t1 - t0) / 1000000 ))" >>"$work/start"
    kill "$app_pid"; wait "$app_pid" 2>/dev/null || true; app_pid=""
done

anon_kb="$(median <"$work/anon")"
file_kb="$(median <"$work/file")"
size_mb="$(strip -o "$work/stripped" "$bin" && stat -c %s "$work/stripped" | awk '{printf "%.1f", $1 / 1000000}')"
cat <<EOF
Release build, private headless sway 1280x720, $runs runs, medians:

| Metric | Value |
|---|---:|
| Launch to first frame | $(median <"$work/start") ms |
| Private memory (RssAnon) | $(awk -v k="$anon_kb" 'BEGIN {printf "%.1f", k / 1000}') MB |
| File-backed memory (RssFile) | $(awk -v k="$file_kb" 'BEGIN {printf "%.1f", k / 1000}') MB |
| Total resident | $(awk -v a="$anon_kb" -v f="$file_kb" 'BEGIN {printf "%.1f", (a + f) / 1000}') MB |
| Threads | $(median <"$work/threads") |
| CPU, first 6 s | $(( $(median <"$work/cpu") * 10 )) ms |
| Idle wake-ups | $(median <"$work/wake") /s |
| Stripped binary | $size_mb MB |

Raw start times (ms): $(tr '\n' ' ' <"$work/start")
Raw RssAnon (KiB): $(tr '\n' ' ' <"$work/anon")
EOF
