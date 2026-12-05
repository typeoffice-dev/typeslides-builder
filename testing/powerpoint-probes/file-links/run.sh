#!/bin/bash
# Usage: ./run.sh <job-dir> [<kind>...]. <job-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<name>). Writes the deck
# and its files, then presses each file link in the slide show under the PowerPoint lock
# (press.py), bringing PowerPoint to the front for the presses. Prints one JSON line per kind.
# The lock is released only once PowerPoint shows no dialog, modal state or window on screen
# (`powerpoint.py blocked` and `screen` silent), cancelling what is left with
# ../cancel-dialog.applescript.
set -u
dir="$1"
shift
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$dir" "$@"
mouse="$here/../../../target/probes/mouse"
if [ ! -x "$mouse" ]; then
  mkdir -p "$(dirname "$mouse")" && swiftc -O -o "$mouse" "$here/../shape-editing/mouse.swift" || exit 1
fi
python3 -I "$here/make_deck.py" "$dir" || exit 1
typeslides_ppt_launch
typeslides_ppt_refuse_if_blocked files.pptx || exit 3
typeslides_ppt_watch files.pptx
python3 -I "$here/press.py" "$dir" "$mouse" "$@"
status=$?
typeslides_ppt_close_left || exit 4
for _ in 1 2 3 4 5; do
  left="$(python3 -I "$TYPESLIDES_PPT_LIB/powerpoint.py" blocked 2>&1)$(python3 -I "$TYPESLIDES_PPT_LIB/powerpoint.py" screen 2>&1)"
  [ -z "$left" ] && exit $status
  osascript "$here/../cancel-dialog.applescript" files.pptx >/dev/null 2>&1
  sleep 3
done
echo "NOT CLEAR: $left" >&2
exit 3
