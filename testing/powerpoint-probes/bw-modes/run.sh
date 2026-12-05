#!/bin/bash
# Usage: ./run.sh <out-dir>. Writes the probe deck and, under the PowerPoint lock, shows each slide
# in PowerPoint's document window in black and white and in colour, brought to the front for the
# burst and hidden after, captured from the window server (`screencapture -l`) into
# <out-dir>/bw-<n>.png and <out-dir>/colour-<n>.png.
set -u
out="$1"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
job="bw-modes-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
mkdir -p "$dir" "$out"
python3 -I "$here/make_decks.py" "$dir" || exit 1
cp "$dir/cases.json" "$out/"
swiftc -O -o "$dir/window-id" "$probes/axis-edges/window-id.swift" || exit 1
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked bw.pptx || exit 3
  typeslides_ppt_watch bw.pptx
  status=0
  osascript -e "tell application \"Microsoft PowerPoint\" to activate"
  for mode in bw colour; do
    for n in 1 2 3 4 5 6 7; do
      osascript "$1" "$2/bw.pptx" "$3" "$n" "$mode" >/dev/null || { status=1; break 2; }
      sleep 2
      id=$("$2/window-id" bw | head -1)
      [ -n "$id" ] && screencapture -l"$id" -x -o "$5/$mode-$n.png" || { status=1; break 2; }
    done
  done
  osascript -e "tell application \"System Events\" to set visible of process \"Microsoft PowerPoint\" to false"
  [ $status -eq 0 ] || osascript "$4" bw.pptx
  typeslides_ppt_close_left || status=4
  exit $status
' _ "$here/show.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}" "$out"
status=$?
echo "capture: status $status"
[ $status -eq 0 ] && rm -rf "${dir:?}"
exit $status
