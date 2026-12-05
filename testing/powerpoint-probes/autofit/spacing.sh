#!/bin/bash
# Usage: ./spacing.sh <out-dir>. Writes the spacing set of the probe deck, has PowerPoint save it
# as PDF under the PowerPoint lock (canvas-text-box/export.applescript: open, save as PDF, close)
# and writes each slide's line baselines from `pdftotext -bbox` into <out-dir>/spacing.tsv.
set -u
out="$1"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
job="autofit-spacing-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
mkdir -p "$dir" "$out"
python3 -I "$here/make_decks.py" "$dir" spacing || exit 1
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked fit.pptx || exit 3
  typeslides_ppt_watch fit.pptx
  osascript "$1" "$2/fit.pptx" "$2/fit.pdf" "$3" 2> "$2/export.err" && exit 0
  status=$?
  cat "$2/export.err" >&2
  grep -q -e -1712 "$2/export.err" && typeslides_ppt_pending "$2/fit.pdf"
  osascript "$4" fit.pptx
  exit $status
' _ "$probes/canvas-text-box/export.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}"
status=$?
[ $status -eq 0 ] || { echo "export failed ($status); job folder kept: $dir"; exit $status; }
. "$probes/wait-written.sh"
wait_written "$dir/fit.pdf" || { echo "job folder kept: $dir"; exit 1; }
cp "$dir/fit.pdf" "$dir/cases.json" "$out/"
rm -rf "${dir:?}"
python3 -I "$here/read_spacing.py" "$out"
