#!/usr/bin/env bash
# Regenerate the README screenshots (docs/screenshots/*.png, 1920x1080) from the real app.
#
#   scripts/screenshots.sh              rebuild every shot
#   scripts/screenshots.sh garden math  only the scenes named (see `scenes` below)
#   UI_PROFILE=release scripts/screenshots.sh     use the release binary
#   SHOTS_OUT=/tmp/try scripts/screenshots.sh     write somewhere else (nothing in the repo moves)
#
# How it stays repeatable: every scene gets a fresh scratch copy of examples/vault (so the
# repo is never edited), its own tab strip, theme, Garden hour and zoom, and a new app on
# a private Xephyr display (scripts/ui.sh). Nothing depends on what an earlier scene did.
# New files replace the old ones only after every scene succeeded.
#
# Pixel clicks are the fragile part and live in the CLICK_* constants below. A scene that
# produces the same picture as the one before it (a click that missed) fails the run.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ui="$root/scripts/ui.sh"
out="${SHOTS_OUT:-$root/docs/screenshots}"
stage="$(mktemp -d "${TMPDIR:-/tmp}/ksic-shots.XXXXXX")"
export UI_SESSION="readme-shots"
export UI_SIZE=1920x1080
export UI_ZOOM=1.5          # 150%: the text stays readable when GitHub shrinks the image
export UI_PROFILE="${UI_PROFILE:-debug}"
trap '"$ui" down >/dev/null 2>&1 || true; rm -rf "$stage"' EXIT

NOTE="Uni/2026-fall/MATH201 Linear Algebra/Formula sheet.md"
DRAWING="Drawings/Showcase.svg"
CLICK_FORMULA="1170 857"    # the display formula in Formula sheet, opens the math editor
CLICK_MENU="24 23"          # the hamburger in the top bar
CLICK_VIEW="160 23"         # "View" in the opened menu bar

# Folders left open in the tree (each scene sets its own); every other folder is
# collapsed so the sidebar reads as a tidy outline instead of 150 notes.
OPEN=()

die() { echo "screenshots.sh: $*" >&2; exit 1; }

# prep_vault DIR ACTIVE GARDEN_TIME  -> DIR is a clean vault whose tab strip is the same in
# every scene and whose active tab is ACTIVE (`home`, `calendar`, `garden`, `drawing` or a
# note path).
prep_vault() {
    local dir="$1" active="$2" hour="$3" d rel keep o
    rm -rf "$dir"
    cp -r "$root/examples/vault" "$dir"
    # A fresh layout is the app's own placement; the shipped one has drifted into overlaps.
    rm -f "$dir/.ksic/garden.json" "$dir/.ksic/workspace.json"
    printf '{"theme":"dark","daily_folder":"Daily","garden_time":"%s"}\n' "$hour" \
        >"$dir/.ksic/settings.json"

    local collapsed="" tab_active
    while IFS= read -r d; do
        rel="${d#"$dir"/}"
        keep=0
        for o in "${OPEN[@]}"; do [ "$rel" = "$o" ] && keep=1; done
        [ "$keep" = 1 ] || collapsed+="${collapsed:+,}$(printf '"%s"' "$rel")"
    done < <(find "$dir" -mindepth 1 -type d -not -path '*/.*' | sort)

    local drawing_tab="{\"view\":\"drawing\",\"path\":\"$DRAWING\"}"
    case "$active" in
        home | calendar | garden) tab_active="{\"view\":\"$active\"}" ;;
        drawing) tab_active="$drawing_tab" ;;
        *) tab_active="\"$active\"" ;;
    esac
    cat >"$dir/.ksic/workspace.json" <<EOF
{"tabs":[{"view":"home"},"$NOTE",$drawing_tab,{"view":"calendar"},{"view":"garden"}],
 "active":$tab_active,"collapsed":[$collapsed]}
EOF
}

# scene NAME ACTIVE HOUR SIDEBAR [PROPS]  -- starts the app; the caller feeds steps on
# stdin. PROPS=1 opens the drawing inspector.
scene() {
    local name="$1" active="$2" hour="$3" sidebar="$4" props="${5:-0}" seed="$stage/seed-$1"
    echo "== $name"
    local vault="$stage/$name/vault"   # the folder name is the title bar's vault label
    mkdir -p "$stage/$name"
    prep_vault "$vault" "$active" "$hour"
    mkdir -p "$seed"
    printf 'sidebar=%s\nstatus_bar=1\nreadable_width=1\nright_panel=0\nprops_open=%s\nsmooth_scroll=0\nshow_extensions=0\ngarden_wind=0\nsidebar_side=left\n' \
        "$sidebar" "$props" >"$seed/layout"
    UI_SEED="$seed" "$ui" up "$vault" >/dev/null
    "$ui" batch >/dev/null
    "$ui" down >/dev/null
}

# A shot is wrong if it equals the last one: the click or key that should have changed
# the screen did nothing.
last=""
keep() {
    local file="$stage/$1.png" sum
    [ -s "$file" ] || die "$1: no picture was taken"
    sum="$(md5sum <"$file")"
    [ "$sum" != "$last" ] || die "$1 is identical to the previous shot: a step did nothing"
    last="$sum"
}

cmd() { printf 'key ctrl+shift+p\ntype %s\nkey Return\n' "$1"; }   # a palette command

scene_home() {
    OPEN=("Uni" "Uni/2026-fall")
    scene home home day 1 <<EOF
shot $stage/home.png
EOF
    keep home
}

scene_math() {
    OPEN=("Uni" "Uni/2026-fall" "Uni/2026-fall/MATH201 Linear Algebra")
    # Open the note through the palette so its editor has the keyboard, then jump to the
    # end: the caret leaves the front matter and the note shows as it reads.
    scene math "$NOTE" day 1 <<EOF
key ctrl+p
type Formula sheet
key Return
key ctrl+End
shot $stage/math.png
click $CLICK_FORMULA
shot $stage/math-editor.png
EOF
    keep math
    keep math-editor
}

scene_calendar() {
    OPEN=()
    scene calendar calendar day 0 <<EOF
shot $stage/calendar.png
$(cmd "new calendar event")
type Thesis outline review
key Tab Tab
type 14:00
key Tab
type 15:30
key Tab Tab Tab
type School, Thesis
key Tab Tab
type Library, level 3
shot $stage/calendar-event.png
EOF
    keep calendar
    keep calendar-event
}

scene_drawing() {
    OPEN=("Drawings")
    scene drawing drawing day 0 1 <<EOF
key minus
key h
drag 900 900 1000 900
key p
shot $stage/drawing.png
click $CLICK_MENU
click $CLICK_VIEW
shot $stage/drawing-menu.png
EOF
    keep drawing
    keep drawing-menu
}

scene_garden() {
    OPEN=()
    scene garden garden day 0 <<EOF
key minus
key shift+Up
shot $stage/garden.png
key m
shot $stage/garden-arrange.png
EOF
    keep garden
    keep garden-arrange
    scene garden-dusk garden dusk 0 <<EOF
key minus
key shift+Up
shot $stage/garden-dusk.png
EOF
    keep garden-dusk
}

scenes=(home math calendar drawing garden)
[ "$#" -gt 0 ] && scenes=("$@")
for s in "${scenes[@]}"; do
    declare -F "scene_$s" >/dev/null || die "no scene '$s' (have: home math calendar drawing garden)"
    "scene_$s"
done

mkdir -p "$out"
for f in "$stage"/*.png; do mv -f "$f" "$out/$(basename "$f")"; done
echo "wrote the scenes (${scenes[*]}) to $out"
