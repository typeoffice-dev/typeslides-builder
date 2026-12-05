#!/bin/bash
# Usage: run.sh <out-dir>. Writes the deck and reads it in PowerPoint, stopping the read after
# 90 s. The run holds the PowerPoint lock and closes the deck on every way out
# (../lib/powerpoint.sh).
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
dir="$1"
mkdir -p "$dir"
python3 -I "$here/make_cases.py" "$dir/table-vertical-cells.pptx"
typeslides_ppt_launch
typeslides_ppt_refuse_if_blocked table-vertical-cells.pptx || exit 3
typeslides_ppt_watch table-vertical-cells.pptx
typeslides_ppt_osascript 90 "$dir/rows.txt" "$here/read_rows.applescript" "$dir/table-vertical-cells.pptx" table-vertical-cells.pptx
if [ $? -eq 124 ]; then echo "TIMEOUT (a dialog may be open in PowerPoint)"; exit 1; fi
typeslides_ppt_close_left || exit 4
cat "$dir/rows.txt"
(printf '# vert\tmargins\trow_cm100\tpowerpoint_row_pt\n'; awk -F'\t' 'NF==2 {split($1,a,"-"); print a[1]"\t"a[2]"\t"a[3]"\t"$2}' "$dir/rows.txt") > "$here/readings.tsv"
