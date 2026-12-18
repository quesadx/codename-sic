#!/usr/bin/env bash
# Drive the real ksic window on a private nested Xephyr display and take screenshots.
# The GNOME/Wayland host blocks grim and key injection, so everything happens inside
# Xephyr (own display, focus and input: parallel agents never collide).
#
#   scripts/ui.sh up [vault]        build, start Xephyr + app, wait for the first frame
#   scripts/ui.sh key ctrl+p        press keys (xdotool names), then settle
#   scripts/ui.sh type "text"       type text
#   scripts/ui.sh click X Y         move and click (add `right` as a third arg)
#   scripts/ui.sh move X Y | drag X1 Y1 X2 Y2 | scroll up|down [N]
#   scripts/ui.sh shot [name.png]   wait for a still frame, save, print the path
#   scripts/ui.sh batch             run one subcommand per stdin line (`#` comments)
#   scripts/ui.sh status | log | down
#
# `up` without a vault opens a scratch copy of examples/vault, so tests never edit it.
# Settings (environment):
#   UI_SESSION   name of this run; defaults to $OPENCODE_SESSION_ID, else "default"
#   UI_SIZE      screen and window size, default 1920x1080
#   UI_ZOOM      UI zoom, default 1.0 (the README shots use 1.5)
#   UI_PROFILE   cargo profile to run, default debug (`release` for speed or realism)
#   UI_NO_BUILD  set to skip `cargo build`
#   UI_SEED      directory copied over the private state dir (zoom, layout...) after the defaults
# `shot name.png` saves under the session's shots/ folder; the path is printed. A name
# with a slash is used as given.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
session="${UI_SESSION:-${OPENCODE_SESSION_ID:-default}}"
S="${XDG_RUNTIME_DIR:-/tmp}/ksic-ui/$session"
size="${UI_SIZE:-1920x1080}"
zoom="${UI_ZOOM:-1.0}"
profile="${UI_PROFILE:-debug}"

die() { echo "ui.sh: $*" >&2; exit 1; }

# Xephyr, ImageMagick and xdotool from nixpkgs when the shell lacks them. The store
# paths are cached; `nix build` only runs again after a garbage collection.
tools() {
    local cache="${XDG_CACHE_HOME:-$HOME/.cache}/ksic-ui-tools" p ok=1 t
    for t in Xephyr magick xdotool; do command -v "$t" >/dev/null 2>&1 || ok=0; done
    [ "$ok" = 1 ] && return
    ok=1
    if [ -s "$cache" ]; then
        while read -r p; do [ -d "$p/bin" ] || ok=0; done <"$cache"
    else ok=0; fi
    if [ "$ok" = 0 ]; then
        mkdir -p "$(dirname "$cache")"
        nix build --no-link --print-out-paths nixpkgs#xorg-server nixpkgs#imagemagick \
            nixpkgs#xdotool >"$cache"
    fi
    while read -r p; do PATH="$p/bin:$PATH"; done <"$cache"
}

load() {
    [ -s "$S/display" ] || die "no session '$session': run 'scripts/ui.sh up' first"
    DISPLAY="$(<"$S/display")"
    export DISPLAY
    tools
    wid="$(<"$S/wid")"
}

grab() { import -window root "$@"; }

# Wait until two frames in a row are identical: animations (150 ms) and cursor blink
# are the usual reasons a shot catches a half state.
settle() {
    local prev="" cur _
    sleep 0.1
    for _ in $(seq 1 40); do
        cur="$(grab -depth 8 rgb:- | md5sum)"
        [ "$cur" = "$prev" ] && return
        prev="$cur"
        sleep 0.12
    done
    echo "ui.sh: the screen never went still (a blinking caret or an animation); shooting anyway" >&2
}

cmd_up() {
    if [ -s "$S/app.pid" ] && kill -0 "$(<"$S/app.pid")" 2>/dev/null; then
        die "session '$session' is already up (scripts/ui.sh down, or set UI_SESSION)"
    fi
    # The app needs the dev shell's native libraries.
    [ -n "${IN_NIX_SHELL:-}" ] || exec nix develop "$root" -c "$0" up "$@"
    tools
    local host="${DISPLAY:-:0}" vault="${1:-}"
    local w="${size%x*}" h="${size#*x}"
    rm -rf "$S"
    mkdir -p "$S/shots" "$S/config" "$S/data" "$S/state"

    if [ -z "${UI_NO_BUILD:-}" ]; then
        local flag=()
        [ "$profile" = release ] && flag=(--release)
        (cd "$root" && cargo build -q -p app-ui "${flag[@]}") || die "cargo build failed"
    fi
    local bin="$root/target/$profile/app-ui"
    [ -x "$bin" ] || die "$bin is missing: build it, or set UI_PROFILE"

    if [ -z "$vault" ]; then
        vault="$S/vault"
        cp -r "$root/examples/vault" "$vault"
        rm -rf "$vault/.ksic/workspace.json"   # the shipped tab list would be stale
    fi

    # Defaults that make a run repeatable: window size, zoom, no welcome guide, no wind.
    echo "windowed 0 0 $w $h" >"$S/state/window"
    echo "$zoom" >"$S/state/zoom"
    echo seen >"$S/state/welcome-seen"
    printf 'sidebar=1\nstatus_bar=1\nreadable_width=1\nright_panel=0\nprops_open=0\nsmooth_scroll=0\nshow_extensions=1\ngarden_wind=0\nsidebar_side=left\n' >"$S/state/layout"
    [ -z "${UI_SEED:-}" ] || cp -r "$UI_SEED"/. "$S/state/"

    # -displayfd lets the server pick a free display number.
    DISPLAY="$host" setsid Xephyr -displayfd 3 -screen "$size" -ac -noreset \
        3>"$S/display.raw" >"$S/xephyr.log" 2>&1 &
    echo $! >"$S/xephyr.pid"
    local _
    for _ in $(seq 1 100); do [ -s "$S/display.raw" ] && break; sleep 0.1; done
    [ -s "$S/display.raw" ] || die "Xephyr did not start: $(tail -3 "$S/xephyr.log")"
    echo ":$(tr -d '\n' <"$S/display.raw")" >"$S/display"
    DISPLAY="$(<"$S/display")"
    export DISPLAY

    env -u WAYLAND_DISPLAY KSIC_CONFIG_DIR="$S/config" KSIC_DATA_DIR="$S/data" \
        KSIC_STATE_DIR="$S/state" setsid "$bin" "$vault" >"$S/app.log" 2>&1 &
    echo $! >"$S/app.pid"

    local wid
    wid="$(timeout 30 xdotool search --sync --onlyvisible --name 'ksic$' | head -1)" || true
    if [ -z "$wid" ]; then
        tail -5 "$S/app.log" >&2
        cmd_down
        die "the ksic window never appeared"
    fi
    echo "$wid" >"$S/wid"
    xdotool windowmove "$wid" 0 0 windowsize "$wid" "$w" "$h" windowfocus --sync "$wid" || true
    # A click on the blank middle of the status bar gives key events real focus and
    # leaves the pointer parked where it hovers nothing.
    xdotool mousemove "$((w / 2))" "$((h - 8))" click 1 2>/dev/null || true
    settle
    echo "up: session $session on $DISPLAY, ${size}, zoom $zoom, vault $vault"
}

cmd_down() {
    local f
    for f in app xephyr; do
        [ -s "$S/$f.pid" ] || continue
        kill "$(<"$S/$f.pid")" 2>/dev/null || true
    done
    # setsid made each a group leader; the app may have spawned helpers.
    sleep 0.2
    for f in app xephyr; do
        [ -s "$S/$f.pid" ] && kill -9 "-$(<"$S/$f.pid")" 2>/dev/null || true
    done
    rm -rf "$S"
    echo "down: session $session"
}

cmd_status() {
    if [ -s "$S/app.pid" ] && kill -0 "$(<"$S/app.pid")" 2>/dev/null; then
        echo "up: session $session on $(<"$S/display"), app pid $(<"$S/app.pid"), dir $S"
    else
        echo "down: session $session"
        return 1
    fi
}

cmd_shot() {
    load
    local name="${1:-shot-$(date +%H%M%S).png}" crop="${2:-}" out
    case "$name" in */*) out="$name" ;; *) out="$S/shots/$name" ;; esac
    mkdir -p "$(dirname "$out")"
    settle
    local args=(-depth 8 -define png:compression-level=9 -define png:exclude-chunk=all)
    [ -z "$crop" ] || args+=(-crop "$crop" +repage)
    grab "${args[@]}" "$out"
    echo "$out"
}

cmd_batch() {
    local line
    while IFS= read -r line; do
        case "$line" in '' | '#'*) continue ;; esac
        # A line is `subcommand args`, quoted as in a shell, hence the eval.
        eval "main $line"
    done
}

main() {
    local c="${1:-}"
    shift || true
    case "$c" in
        up) cmd_up "$@" ;;
        down) cmd_down ;;
        status) cmd_status ;;
        shot) cmd_shot "$@" ;;
        batch) cmd_batch ;;
        log) tail -n "${1:-40}" "$S/app.log" ;;
        key) load; xdotool key --delay 40 "$@"; settle ;;
        type) load; xdotool type --delay 30 -- "$*"; settle ;;
        click)
            load
            xdotool mousemove "$1" "$2"
            sleep 0.1
            xdotool click "$([ "${3:-}" = right ] && echo 3 || echo 1)"
            settle
            ;;
        move) load; xdotool mousemove "$1" "$2"; settle ;;
        drag)
            load
            xdotool mousemove "$1" "$2" mousedown 1
            xdotool mousemove_relative --sync 1 1
            xdotool mousemove "$3" "$4"
            sleep 0.1
            xdotool mouseup 1
            settle
            ;;
        scroll)
            load
            xdotool click --repeat "${2:-3}" --delay 40 "$([ "${1:-down}" = up ] && echo 4 || echo 5)"
            settle
            ;;
        wait) sleep "${1:-0.5}" ;;
        *) sed -n '2,24p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; [ -z "$c" ] || exit 1 ;;
    esac
}

main "$@"
