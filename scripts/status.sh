#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
shopt -s nullglob
files=("$root"/docs/tasks/M*-*.md)

if ((${#files[@]} == 0)); then
    echo "no task files found in docs/tasks/" >&2
    exit 1
fi

field() {
    awk -v key="$1" '
        /^---$/ { fence++; next }
        fence == 1 {
            prefix = key ":"
            if (index($0, prefix) == 1) {
                sub("^[^:]*:[[:space:]]*", "")
                print
                exit
            }
        }
    ' "$2"
}

fail=0
declare -A seen=()
rows=()
counts=(0 0 0 0)

for file in "${files[@]}"; do
    id="$(field id "$file")"
    title="$(field title "$file")"
    phase="$(field phase "$file")"
    status="$(field status "$file")"
    branch="$(field branch "$file")"
    branch="${branch%\"}"
    branch="${branch#\"}"

    for pair in "id:$id" "title:$title" "phase:$phase" "status:$status"; do
        if [[ -z "${pair#*:}" ]]; then
            echo "invalid task ${file#"$root"/}: missing ${pair%%:*}" >&2
            fail=1
        fi
    done
    [[ -z "$id" ]] && continue

    if [[ -n "${seen[$id]:-}" ]]; then
        echo "duplicate task id: $id" >&2
        fail=1
    fi
    seen[$id]=1

    case "$status" in
        todo) counts[0]=$((counts[0] + 1)) ;;
        doing) counts[1]=$((counts[1] + 1)) ;;
        blocked) counts[2]=$((counts[2] + 1)) ;;
        done) counts[3]=$((counts[3] + 1)) ;;
        *)
            echo "invalid status for $id: $status" >&2
            fail=1
            ;;
    esac

    rows+=("$(printf '%s\t%s\t%s\t%s\t%s' "$id" "$phase" "$status" "$title" "$branch")")
done

printf '%-8s %-5s %-8s %-44s %s\n' ID PHASE STATUS TITLE BRANCH
while IFS=$'\t' read -r id phase status title branch; do
    printf '%-8s %-5s %-8s %-44s %s\n' "$id" "$phase" "$status" "$title" "$branch"
done < <(printf '%s\n' "${rows[@]}" | sort)

echo
echo "tasks: ${#files[@]}  todo: ${counts[0]}  doing: ${counts[1]}  blocked: ${counts[2]}  done: ${counts[3]}"

if ((fail != 0)); then
    exit 1
fi
