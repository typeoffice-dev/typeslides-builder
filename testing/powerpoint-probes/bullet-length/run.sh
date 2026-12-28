#!/bin/bash
# Usage: ./run.sh <out-dir>. Writes the probe deck, has PowerPoint save it as PDF under the
# PowerPoint lock in a job folder inside its container, and copies the PDF, the cases and
# the word boxes of the PDF (`pdftotext -bbox`, in points)
# into <out-dir>.
set -u
out="$1"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
job="bullet-length-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
mkdir -p "$dir" "$out"
python3 -I "$here/make_decks.py" "$dir" || exit 1
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  # PowerPoint gives no answer while it still works for the run before: it is asked once more.
  typeslides_ppt_refuse_if_blocked bullets.pptx || {
    sleep 25
    typeslides_ppt_refuse_if_blocked bullets.pptx || exit 3
  }
  typeslides_ppt_watch bullets.pptx
  osascript "$1" "$2/bullets.pptx" "$2/bullets.pdf" "$3" 2> "$2/export.err" && exit 0
  status=$?
  cat "$2/export.err" >&2
  grep -q -e -1712 "$2/export.err" && typeslides_ppt_pending "$2/bullets.pdf"
  osascript "$4" bullets.pptx
  exit $status
' _ "$here/export.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}"
status=$?
[ $status -eq 0 ] || { echo "export failed ($status); job folder kept: $dir"; exit $status; }
. "$probes/wait-written.sh"
wait_written "$dir/bullets.pdf" || { echo "job folder kept: $dir"; exit 1; }
cp "$dir/bullets.pdf" "$dir/cases.json" "$out/"
pdftotext -bbox "$out/bullets.pdf" "$out/words.html"
rm -rf "${dir:?}"
