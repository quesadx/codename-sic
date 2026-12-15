#!/usr/bin/env bash
# Back-date the example vault's notes so the Garden has something to show: fresh green
# plants, plants fading to gray, and whole folders resting as pines.
#
# Git does not keep modification times, so run this after cloning or copying, before
# opening the vault. It is safe to run again; ages are counted from now.
#
#   examples/age-vault.sh [vault]        (default: examples/vault)
set -eu

vault=${1:-"$(dirname "$0")/vault"}
now=$(date +%s)

# stamp FILE DAYS: set FILE's modification time to DAYS days ago (GNU or BSD date).
stamp() {
  local t=$((now - $2 * 86400)) s
  s=$(date -d "@$t" +%Y%m%d%H%M 2>/dev/null || date -r "$t" +%Y%m%d%H%M)
  touch -t "$s" "$1"
}

# gradient DIR BASE STEP: the notes of DIR (not its subfolders), by name, are BASE days
# old, then BASE+STEP, BASE+2*STEP, ... A folder whose newest note is over 30 days old
# grows a pine; a note over 30 days old is gray.
gradient() {
  local i=0 f age
  while IFS= read -r f; do
    age=$(($2 + i * $3))
    ((age < 0)) && age=0
    stamp "$f" "$age"
    i=$((i + 1))
  done < <(find "$vault/$1" -maxdepth 1 -name '*.md' | sort)
}

# Resting folders (pines): nothing in them touched for over a month.
gradient "Uni/2026-spring/CS100 Intro to Programming" 165 3
gradient "Uni/2026-spring/MATH101 Calculus I" 150 4
gradient "Archive" 380 25
gradient "Journal/2025" 220 12
gradient "Travel/Japan 2025" 330 9
gradient "Ideas" 35 20
gradient "Finance" 40 25
gradient "Projects/Open Source" 40 8

# Mixed folders: green notes beside fading and gray ones.
gradient "Reading/Books" 3 11
gradient "Reading/Papers" 6 9
gradient "Recipes" 8 6
gradient "Reference" 18 12
gradient "Health" 5 15
gradient "People" 20 30
gradient "Journal/2026" 12 14
gradient "Uni/Admin" 25 20
# Lectures count down, so the first is the oldest.
gradient "Uni/2026-fall/CS101 Algorithms" 40 -4
gradient "Uni/2026-fall/MATH201 Linear Algebra" 32 -4

# The notes in use right now stay fresh.
for f in \
  "Uni/2026-fall/CS101 Algorithms/Assignment 3.md" \
  "Uni/2026-fall/CS101 Algorithms/Exam prep.md" \
  "Uni/2026-fall/MATH201 Linear Algebra/Problem set 2.md"; do
  stamp "$vault/$f" 0
done
