#!/bin/bash
# Usage: ./run_residue3.sh <out-dir>. Writes the sixth outline-kind probe deck, has PowerPoint save
# it as PDF and the group on each of its slides as a PNG picture under the PowerPoint lock in a job folder inside
# its container, copies them into <out-dir>/residue3-png and reads them into
# residue3-readings.json beside TypeSlides's slides at 330 dpi ($TYPESLIDES_CLI, default
# target/release/typeslides). TYPESLIDES_CANCEL_DIALOG names another cancel-dialog script than the one beside
# this folder.
set -u
out="$1"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
job="axis-residue3-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
slides=2
mkdir -p "$dir" "$out"
python3 -I "$here/make_residue3.py" "$dir" || exit 1
cp "$dir/residue3.json" "$dir/residue3.pptx" "$out/"
# After an export that errors or times out, the prompt it left is cancelled and the deck closed by
# name while the lock is still held, so no other agent's open meets either.
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked residue3.pptx || exit 3
  typeslides_ppt_watch residue3.pptx
  mkdir -p "$2/png"
  osascript "$1" "$2/residue3.pptx" "$2/residue3.pdf" "$2/png" "$3" "$5" 2> "$2/residue3.err" && exit 0
  status=$?
  cat "$2/residue3.err" >&2
  grep -q -e -1712 "$2/residue3.err" && typeslides_ppt_pending "$2/residue3.pdf"
  osascript "$4" residue3.pptx
  exit $status
' _ "$here/export_outlines.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}" "$slides"
status=$?
[ $status -eq 0 ] || { echo "export failed ($status); job folder kept: $dir"; exit $status; }
# PowerPoint finishes writing an export after the command returns.
. "$probes/wait-written.sh"
wait_written "$dir/residue3.pdf" $(seq -f "$dir/png/group-%g.png" 1 $slides) || { echo "job folder kept: $dir"; exit 1; }
[ -s "$dir/residue3.pdf" ] || { echo "no PDF"; exit 1; }
cp "$dir/residue3.pdf" "$out/"
rm -rf "$out/residue3-png"
cp -R "$dir/png" "$out/residue3-png" || exit 1
for n in $(seq 1 $slides); do
  [ -s "$out/residue3-png/group-$n.png" ] || { echo "no picture of residue3 slide $n"; exit 1; }
done
rm -rf "$dir"
# TypeSlides's slides at the pictures' 330 dpi (3.4375 device pixels a slide pixel), read beside them.
root="$(cd "$probes/../.." && pwd)"
cli="${TYPESLIDES_CLI:-$root/target/release/typeslides}"
rm -rf "$out/typeslides-png" && mkdir -p "$out/typeslides-png"
"$cli" render "$out/residue3.pptx" --out "$out/typeslides-png" --format png --scale 3.4375 || exit 1
for n in $(seq 1 $slides); do mv "$out/typeslides-png/slide-$n.png" "$out/typeslides-png/group-$n.png" || exit 1; done
python3 -I "$here/read_remaining.py" "$out/residue3.json" "$out/residue3-png" "$here/residue3-readings.json" "$out/typeslides-png"
