#!/bin/bash
# Usage: ./run.sh [<copy-dir>]. Writes the probe deck, has PowerPoint save it as PDF under the PowerPoint lock in
# a job folder inside its container, copies the PDF beside this script's readings and reads the
# stroke widths into readings.json; with <copy-dir>, the PDF is also copied there.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
job="unstated-line-width-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
mkdir -p "$dir"
python3 -I "$here/make_deck.py" "$dir" || exit 1
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_launch
  typeslides_ppt_refuse_if_blocked lines.pptx || exit 3
  typeslides_ppt_watch lines.pptx
  osascript "$1" "$2/lines.pptx" "$2/lines.pdf" "$3" 2> "$2/export.err" && exit 0
  status=$?
  cat "$2/export.err" >&2
  grep -q -e -1712 "$2/export.err" && typeslides_ppt_pending "$2/lines.pdf"
  osascript "$4" lines.pptx
  exit $status
' _ "$probes/canvas-text-box/export.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}"
status=$?
[ $status -eq 0 ] || { echo "export failed ($status); job folder kept: $dir"; exit $status; }
. "$probes/wait-written.sh"
wait_written "$dir/lines.pdf" || { echo "job folder kept: $dir"; exit 1; }
[ -n "${1:-}" ] && mkdir -p "$1" && cp "$dir/lines.pdf" "$1/"
python3 -I "$here/read.py" "$dir/cases.json" "$dir/lines.pdf" "$here/readings.json" || exit 1
rm -rf "${dir:?}"
