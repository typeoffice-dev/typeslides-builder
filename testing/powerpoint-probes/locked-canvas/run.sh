#!/bin/bash
# Usage: ./run.sh <out-dir>. Writes the probe deck, has PowerPoint save it as PDF under the
# PowerPoint lock in a job folder inside its container, and copies the PDF, the cases and
# `pdfimages -list` of the PDF (each canvas picture's pixels and its pixels per inch on the page)
# into <out-dir>.
set -u
out="$1"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
job="locked-canvas-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
mkdir -p "$dir" "$out"
python3 -I "$here/make_decks.py" "$dir" || exit 1
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked canvas.pptx || exit 3
  typeslides_ppt_watch canvas.pptx
  osascript "$1" "$2/canvas.pptx" "$2/canvas.pdf" "$3" 2> "$2/export.err" && exit 0
  status=$?
  cat "$2/export.err" >&2
  grep -q -e -1712 "$2/export.err" && typeslides_ppt_pending "$2/canvas.pdf"
  osascript "$4" canvas.pptx
  exit $status
' _ "$here/export.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}"
status=$?
[ $status -eq 0 ] || { echo "export failed ($status); job folder kept: $dir"; exit $status; }
. "$probes/wait-written.sh"
wait_written "$dir/canvas.pdf" || { echo "job folder kept: $dir"; exit 1; }
cp "$dir/canvas.pdf" "$dir/cases.json" "$out/"
pdfimages -list "$out/canvas.pdf" > "$out/images.txt"
rm -rf "${dir:?}"
