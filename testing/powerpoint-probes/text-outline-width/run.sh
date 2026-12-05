#!/bin/bash
# Usage: ./run.sh [<copy-dir>]. Writes the probe deck, has PowerPoint save each text box as a PNG
# picture under the PowerPoint lock in a job folder inside its container, and reads the ink of each
# outline into readings.json; with <copy-dir>, the pictures are also copied there.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
job="text-outline-width-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
mkdir -p "$dir/pictures"
python3 -I "$here/make_deck.py" "$dir" || exit 1
count=$(python3 -I -c 'import json,sys; print(len(json.load(open(sys.argv[1]))))' "$dir/cases.json")
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_launch
  typeslides_ppt_refuse_if_blocked outline.pptx || exit 3
  typeslides_ppt_watch outline.pptx
  osascript "$1" "$2/outline.pptx" "$2/pictures" "$3" "$5" 2> "$2/export.err" && exit 0
  status=$?
  cat "$2/export.err" >&2
  osascript "$4" outline.pptx
  exit $status
' _ "$here/export.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}" "$count"
status=$?
[ $status -eq 0 ] || { echo "export failed ($status); job folder kept: $dir"; exit $status; }
. "$probes/wait-written.sh"
for n in $(seq 1 "$count"); do
  wait_written "$dir/pictures/shape-$n.png" || { echo "job folder kept: $dir"; exit 1; }
done
[ -n "${1:-}" ] && mkdir -p "$1" && cp "$dir"/pictures/*.png "$1/"
python3 -I "$here/read.py" "$dir/cases.json" "$dir/pictures" "$here/readings.json" || exit 1
rm -rf "${dir:?}"
