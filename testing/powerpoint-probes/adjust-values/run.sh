#!/bin/bash
# Usage: ./run.sh <work-dir>. Writes the decks into <work-dir>, opens each in PowerPoint
# through testing/powerpoint-open (which takes the PowerPoint lock itself; do not wrap this in
# lockf) and writes readings.json: each case's result with PowerPoint's build.
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$dir"
python3 -I "$here/make_decks.py" "$dir" || exit 1
start=$(date +%s)
"$here/../../powerpoint-open/run.sh" "$dir/decks.txt" "$dir/report.json" --root "$dir" --batch 25
echo "adjust-values: $(( $(date +%s) - start )) s in PowerPoint"
python3 -I "$here/readings.py" "$dir/report.json" "$here/readings.json"
