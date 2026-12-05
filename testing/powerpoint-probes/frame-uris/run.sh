#!/bin/bash
# Usage: ./run.sh <work-dir> [<tries>] [<case>...]
# <work-dir> is inside PowerPoint's container (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...).
# Writes the decks and opens each case's deck <tries> times (3 by default) through ../open/run.sh,
# which takes the PowerPoint lock for each open, cancels a repair prompt and closes the deck on
# every way out. Prints one line per open: the case, the try and the open probe's answer, and
# writes them to <work-dir>/opens.tsv.
set -u
dir="$1"
tries="${2:-3}"
shift
[ $# -gt 0 ] && shift
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$dir/decks"
python3 -I "$here/make_decks.py" "$dir/decks" || exit 1
cases=()
if [ $# -eq 0 ]; then
  for deck in "$dir"/decks/*.pptx; do cases+=("$(basename "$deck" .pptx)"); done
else
  cases=("$@")
fi
: > "$dir/opens.tsv"
for try in $(seq 1 "$tries"); do
  for case in "${cases[@]}"; do
    answer="$("$here/../open/run.sh" "$dir/decks/$case.pptx" 2>&1 | tail -1)"
    printf '%s\t%s\t%s\n' "$case" "$try" "$answer" | tee -a "$dir/opens.tsv"
    case "$answer" in STUCK*|BLOCKED*) echo "stopped: $answer"; exit 3;; esac
  done
done
