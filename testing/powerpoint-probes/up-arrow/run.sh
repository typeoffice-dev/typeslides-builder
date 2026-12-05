#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside
# PowerPoint's container (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...), which
# the sandboxed app can write. Writes the deck, has PowerPoint save it as PDF, and reads every
# page's filled path into readings.json. A deck PowerPoint asks to repair is saved as no PDF:
# the run then stops and leaves the dialog for a person to read. The run holds the PowerPoint
# lock and closes the deck on every way out (../lib/powerpoint.sh).
set -u
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
typeslides_ppt_lock "$@"
dir="$1"
. "$probes/wait-written.sh"
mkdir -p "$dir"
python3 -I "$here/make_decks.py" "$dir" || exit 1
start=$(date +%s)
typeslides_ppt_launch
typeslides_ppt_refuse_if_blocked up-arrow.pptx || exit 3
typeslides_ppt_watch up-arrow.pptx
TYPESLIDES_PPT_PENDING_OUTPUT="$dir/up-arrow.pdf" typeslides_ppt_osascript 120 "$dir/save.out" \
  "$here/save_pdf.applescript" "$dir/up-arrow.pptx" "$dir/up-arrow.pdf" "up-arrow.pptx"
status=$?
cat "$dir/save.out"
if [ $status -eq 124 ]; then
  echo "TIMEOUT (a dialog may be open in PowerPoint)"
  exit 1
fi
[ $status -eq 0 ] || exit 1
echo "up-arrow: $(( $(date +%s) - start )) s in PowerPoint"
wait_written "$dir/up-arrow.pdf" || { echo "no PDF was written; job folder kept: $dir"; exit 1; }
typeslides_ppt_close_left || exit 4
if [ ! -s "$dir/up-arrow.pdf" ]; then
  echo "no PDF was written; PowerPoint may be showing a dialog about up-arrow.pptx"
  exit 1
fi
plist="/Applications/Microsoft PowerPoint.app/Contents/Info.plist"
version="$(defaults read "$plist" CFBundleShortVersionString) (build $(defaults read "$plist" CFBundleVersion))"
python3 -I "$here/read_pdf.py" "$dir/manifest.json" "$dir/up-arrow.pdf" "$version" "$here/readings.json"
