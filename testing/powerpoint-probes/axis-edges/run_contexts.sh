#!/bin/bash
# Usage: ./run_contexts.sh <out-dir>. Writes the outline-context probe deck (make_contexts.py, built
# with `typeslides export`: $TYPESLIDES_CLI or target/release/typeslides, TYPECORE_FONTS set), has PowerPoint save it as PDF
# and shape 1 of each slide (the chart frame, the groups, the diagram frame) as a PNG picture under
# the PowerPoint lock in a job folder inside its container, copies them into <out-dir>/contexts-png
# and reads them into contexts-readings.json. TYPESLIDES_CANCEL_DIALOG names another cancel-dialog script
# than the one beside this folder.
set -u
out="$(mkdir -p "$1" && cd "$1" && pwd)"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
root="$(cd "$probes/../.." && pwd)"
cli="${TYPESLIDES_CLI:-$root/target/release/typeslides}"
deck_src="$root/testing/feature-deck/deck"
job="axis-contexts-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
slides=4
stage="$out/stage"
rm -rf "$stage" && mkdir -p "$stage" "$dir" || exit 1
cp "$deck_src/theme.ts" "$deck_src/check.tsx" "$stage/" && cp -R "$deck_src/masters" "$stage/masters" || exit 1
python3 -I "$here/make_contexts.py" "$deck_src" "$stage" || exit 1
"$cli" export "$stage" "$dir/contexts.pptx" || exit 1
cp "$stage/contexts.json" "$dir/contexts.pptx" "$out/"
# After an export that errors or times out, the prompt it left is cancelled and the deck closed by
# name while the lock is still held, so no other agent's open meets either.
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked contexts.pptx || exit 3
  typeslides_ppt_watch contexts.pptx
  mkdir -p "$2/png"
  osascript "$1" "$2/contexts.pptx" "$2/contexts.pdf" "$2/png" "$3" "$5" 2> "$2/contexts.err" && exit 0
  status=$?
  cat "$2/contexts.err" >&2
  grep -q -e -1712 "$2/contexts.err" && typeslides_ppt_pending "$2/contexts.pdf"
  osascript "$4" contexts.pptx
  exit $status
' _ "$here/export_outlines.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}" "$slides"
status=$?
[ $status -eq 0 ] || { echo "export failed ($status); job folder kept: $dir"; exit $status; }
# PowerPoint finishes writing an export after the command returns.
. "$probes/wait-written.sh"
wait_written "$dir/contexts.pdf" $(seq -f "$dir/png/group-%g.png" 1 $slides) || { echo "job folder kept: $dir"; exit 1; }
[ -s "$dir/contexts.pdf" ] || { echo "no PDF; job folder kept: $dir"; exit 1; }
cp "$dir/contexts.pdf" "$out/"
rm -rf "$out/contexts-png"
cp -R "$dir/png" "$out/contexts-png" || exit 1
for n in $(seq 1 $slides); do
  [ -s "$out/contexts-png/group-$n.png" ] || { echo "no picture of contexts slide $n; job folder kept: $dir"; exit 1; }
done
rm -rf "$dir"
python3 -I "$here/read_contexts.py" "$out/contexts.json" "$out/contexts-png" "$here/contexts-readings.json"
