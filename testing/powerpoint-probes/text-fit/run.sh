#!/bin/bash
# Usage: run.sh <out-dir>. Writes the deck with PowerPoint's own Calibri, reads it in
# PowerPoint, stops the read after 120 s, and joins the reading with the manifest. The run holds
# the PowerPoint lock and closes the deck on every way out (../lib/powerpoint.sh).
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
dir="$1"
font="/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts/Calibri.ttf"
mkdir -p "$dir"
python3 -I "$here/make_cases.py" "$font" Calibri "$dir/text-fit.pptx" "$dir/manifest.json"
typeslides_ppt_launch
typeslides_ppt_refuse_if_blocked text-fit.pptx || exit 3
typeslides_ppt_watch text-fit.pptx
typeslides_ppt_osascript 120 "$dir/lines.txt" "$here/read_lines.applescript" "$dir/text-fit.pptx" text-fit.pptx
if [ $? -eq 124 ]; then echo "TIMEOUT (a dialog may be open in PowerPoint)"; exit 1; fi
typeslides_ppt_close_left || exit 4
python3 -I "$here/report.py" "$dir/manifest.json" "$dir/lines.txt" "$here/readings.tsv"
