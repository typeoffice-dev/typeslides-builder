#!/bin/bash
# Usage: ./run_outlines.sh <out-dir>. Writes the second outline-kind probe deck, has PowerPoint save
# it as PDF and the group on each of its slides as a PNG picture under the PowerPoint lock in a job folder inside
# its container, copies them into <out-dir>/outlines-png and reads them into
# outlines-readings.json. TYPESLIDES_CANCEL_DIALOG names another cancel-dialog script than the one beside
# this folder.
set -u
out="$1"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
job="axis-outlines-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
slides=7
mkdir -p "$dir" "$out"
python3 -I "$here/make_outlines.py" "$dir" || exit 1
cp "$dir/outlines.json" "$dir/outlines.pptx" "$out/"
# After an export that errors or times out, the prompt it left is cancelled and the deck closed by
# name while the lock is still held, so no other agent's open meets either.
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked outlines.pptx || exit 3
  typeslides_ppt_watch outlines.pptx
  mkdir -p "$2/png"
  osascript "$1" "$2/outlines.pptx" "$2/outlines.pdf" "$2/png" "$3" "$5" 2> "$2/outlines.err" && exit 0
  status=$?
  cat "$2/outlines.err" >&2
  grep -q -e -1712 "$2/outlines.err" && typeslides_ppt_pending "$2/outlines.pdf"
  osascript "$4" outlines.pptx
  exit $status
' _ "$here/export_outlines.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}" "$slides"
status=$?
[ $status -eq 0 ] || { echo "export failed ($status); job folder kept: $dir"; exit $status; }
# PowerPoint finishes writing an export after the command returns.
. "$probes/wait-written.sh"
wait_written "$dir/outlines.pdf" $(seq -f "$dir/png/group-%g.png" 1 $slides) || { echo "job folder kept: $dir"; exit 1; }
[ -s "$dir/outlines.pdf" ] || { echo "no PDF"; exit 1; }
cp "$dir/outlines.pdf" "$out/"
rm -rf "$out/outlines-png"
cp -R "$dir/png" "$out/outlines-png" || exit 1
for n in $(seq 1 $slides); do
  [ -s "$out/outlines-png/group-$n.png" ] || { echo "no picture of outlines slide $n"; exit 1; }
done
rm -rf "$dir"
python3 -I "$here/read_outlines.py" "$out/outlines.json" "$out/outlines-png" "$here/outlines-readings.json"
# The PDF rasterized at the pictures' 330 dpi, read the same way.
rm -rf "$out/outlines-pdf-png" && mkdir -p "$out/outlines-pdf-png"
pdftocairo -r 330 -png "$out/outlines.pdf" "$out/outlines-pdf-png/p" || exit 1
for f in "$out"/outlines-pdf-png/p-*.png; do
  n=$(basename "$f" .png); n=${n#p-}; mv "$f" "$out/outlines-pdf-png/group-$((10#$n)).png"
done
python3 -I "$here/read_outlines.py" "$out/outlines.json" "$out/outlines-pdf-png" "$here/outlines-pdf-readings.json" > /dev/null
