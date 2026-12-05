#!/bin/sh
# Scores finished task folders as typeslides-eval scores a run's last deck, with the task's acceptance:
# one line per task, and <task-dir>/score.json.
#   score.sh <pilot folder> <task-dir>...
set -eu
: "${TYPECORE_FONTS:?set TYPECORE_FONTS to the fetched app font set}"
[ "$#" -gt 1 ] || { echo "score.sh <pilot folder> <task-dir>..." >&2; exit 2; }
pilot=$(cd "$1" && pwd)
shift
for dir in "$@"; do
  task=$(cat "$dir/TASK")
  "$pilot/scorer/typeslides-eval" score-deck "$task" "$dir/deck" --out "$dir/score.json"
done
