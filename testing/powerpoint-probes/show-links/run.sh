#!/bin/bash
# Usage: ./run.sh <job-dir>. <job-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<name>). Writes the decks,
# then drives links.pptx through the slide show under the PowerPoint lock (drive.py), bringing
# PowerPoint to the front for the clicks. Prints one JSON line per reading.
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
mouse="$here/../../../target/probes/mouse"
if [ ! -x "$mouse" ]; then
  mkdir -p "$(dirname "$mouse")" && swiftc -O -o "$mouse" "$here/../shape-editing/mouse.swift" || exit 1
fi
python3 -I "$here/make_deck.py" "$dir" || exit 1
# The lock is held until no prompt is left up (../lib/powerpoint.sh, which also closes the deck on
# every way out): a prompt PowerPoint draws inside a window and does not list to accessibility
# blocks every other agent's PowerPoint work.
typeslides_ppt_watch links.pptx
python3 -I "$here/drive.py" "$dir" "$mouse"
status=$?
osascript "$here/../cancel-dialog.applescript" links.pptx >/dev/null 2>&1
screen="$here/../../../target/probes/screen-windows"
[ -x "$screen" ] || swiftc -O -o "$screen" "$here/../screen-windows.swift" >/dev/null 2>&1
if [ -n "$(osascript "$here/../hidden-modal.applescript" 2>/dev/null)" ]; then
  pid=$(osascript -e "tell application \"System Events\" to unix id of process \"Microsoft PowerPoint\"")
  osascript -l JavaScript -e "ObjC.import(\"CoreGraphics\"); [true, false].forEach(function (d) { \$.CGEventPostToPid($pid, \$.CGEventCreateKeyboardEvent(null, 53, d)); delay(0.03); });" >/dev/null 2>&1
  sleep 2
  [ -n "$(osascript "$here/../hidden-modal.applescript" 2>/dev/null)" ] && echo "STUCK: a prompt is still up" >&2 && exit 3
fi
exit $status
