#!/bin/bash
# Usage: ./run.sh <out-dir> [first|steps|nowrap|verts|lattice|styled]. Writes the probe deck, has PowerPoint save it twice under the
# PowerPoint lock in a job folder inside its container (as opened, and after a text change in
# every box), and copies both saves and the cases into <out-dir>; read.py reports them.
set -u
out="$1"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
job="autofit-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
mkdir -p "$dir" "$out"
python3 -I "$here/make_decks.py" "$dir" "${2:-first}" || exit 1
cp "$dir/fit.pptx" "$dir/fit2.pptx"
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked fit.pptx fit2.pptx opened.pptx edited.pptx || exit 3
  typeslides_ppt_watch fit.pptx fit2.pptx opened.pptx edited.pptx
  for step in "fit.pptx opened" "fit2.pptx edited"; do
    set -- "$1" "$2" "$3" "$4" $step
    osascript "$1" "$2/$5" "$2/$6.pptx" "$3" "$6" 2> "$2/$6.err" && continue
    status=$?
    cat "$2/$6.err" >&2
    grep -q -e -1712 "$2/$6.err" && typeslides_ppt_pending "$2/$6.pptx"
    osascript "$4" "$5"
    exit $status
  done
' _ "$here/save.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}"
status=$?
[ $status -eq 0 ] || { echo "save failed ($status); job folder kept: $dir"; exit $status; }
. "$probes/wait-written.sh"
for f in opened edited; do
  wait_written "$dir/$f.pptx" || { echo "job folder kept: $dir"; exit 1; }
done
cp "$dir/fit.pptx" "$dir/opened.pptx" "$dir/edited.pptx" "$dir/cases.json" "$out/"
rm -rf "${dir:?}"
python3 -I "$here/read.py" "$out"
