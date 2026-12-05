#!/bin/bash
# Usage: ./run.sh <job-dir> <shots-dir> [<scenario>...]. <job-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<name>). Writes the decks,
# then drives the scenarios under the PowerPoint lock (drive.py), bringing PowerPoint to the front
# for the presses. Prints one JSON line per reading and keeps a capture of the main display per
# reading in <shots-dir>. The lock is released only once PowerPoint shows no dialog, modal state
# or window on screen (`powerpoint.py blocked` and `screen` silent), cancelling what is left with
# ../cancel-dialog.applescript.
set -u
dir="$1"
shots="$2"
shift 2
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$dir" "$shots" "$@"
mouse="$here/../../../target/probes/mouse"
if [ ! -x "$mouse" ]; then
  mkdir -p "$(dirname "$mouse")" && swiftc -O -o "$mouse" "$here/../shape-editing/mouse.swift" || exit 1
fi
python3 -I "$here/make_decks.py" "$dir" || exit 1
typeslides_ppt_launch
typeslides_ppt_refuse_if_blocked links.pptx timed.pptx timed-still.pptx timed-control.pptx media.pptx other.pptx other2.pptx other.ppsx third.pptx locked.pptx broken.pptx || exit 3
typeslides_ppt_watch links.pptx timed.pptx timed-still.pptx timed-control.pptx media.pptx other.pptx other2.pptx other.ppsx third.pptx locked.pptx broken.pptx
python3 -I "$here/drive.py" "$dir" "$mouse" "$shots" "$@"
status=$?
typeslides_ppt_close_left || exit 4
for _ in 1 2 3 4 5; do
  left="$(python3 -I "$TYPESLIDES_PPT_LIB/powerpoint.py" blocked 2>&1)$(python3 -I "$TYPESLIDES_PPT_LIB/powerpoint.py" screen 2>&1)"
  [ -z "$left" ] && exit $status
  osascript "$here/../cancel-dialog.applescript" links.pptx >/dev/null 2>&1
  sleep 3
done
echo "NOT CLEAR: $left" >&2
exit 3
