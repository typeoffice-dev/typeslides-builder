#!/bin/bash
# Usage: run_case.sh <dir> <case-basename-without-ext>; stops osascript after 60 s. The run holds
# the PowerPoint lock and closes the case's decks on every way out (../lib/powerpoint.sh).
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
dir="$1"; name="$2"
typeslides_ppt_launch
typeslides_ppt_refuse_if_blocked "$name.pptx" "out_$name.pptx" || exit 3
typeslides_ppt_watch "$name.pptx" "out_$name.pptx"
start=$(date +%s)
typeslides_ppt_osascript 60 "$dir/$name.report.txt" "$here/inspect.applescript" "$dir/$name.pptx" "$dir/out_$name.pptx" "$name.pptx" "out_$name.pptx"
status=$?
if [ $status -eq 124 ]; then
  echo "TIMEOUT after 60s (a dialog may be open in PowerPoint)"
else
  echo "exit=$status after $(( $(date +%s) - start ))s"
fi
cat "$dir/$name.report.txt"
