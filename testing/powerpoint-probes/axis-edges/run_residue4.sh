#!/bin/bash
# Usage: ./run_residue4.sh <out-dir>. Writes the sixth residue probe deck, has PowerPoint save
# it as PDF and the group on each of its slides as a PNG picture under the PowerPoint lock in a job folder inside
# its container, copies them into <out-dir>/residue4-png and reads them into
# residue4-readings.json beside TypeSlides's slides at 330 dpi ($TYPESLIDES_CLI, default
# target/release/typeslides). TYPESLIDES_CANCEL_DIALOG names another cancel-dialog script than the one beside
# this folder.
set -u
out="$1"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
job="axis-residue4-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
slides=3
mkdir -p "$dir" "$out"
python3 -I "$here/make_residue4.py" "$dir" || exit 1
cp "$dir/residue4.json" "$dir/residue4.pptx" "$out/"
# After an export that errors or times out, the prompt it left is cancelled and the deck closed by
# name while the lock is still held, so no other agent's open meets either.
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked residue4.pptx || exit 3
  typeslides_ppt_watch residue4.pptx
  mkdir -p "$2/png"
  osascript "$1" "$2/residue4.pptx" "$2/residue4.pdf" "$2/png" "$3" "$5" 2> "$2/residue4.err" && exit 0
  status=$?
  cat "$2/residue4.err" >&2
  grep -q -e -1712 "$2/residue4.err" && typeslides_ppt_pending "$2/residue4.pdf"
  osascript "$4" residue4.pptx
  exit $status
' _ "$here/export_outlines.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}" "$slides"
status=$?
[ $status -eq 0 ] || { echo "export failed ($status); job folder kept: $dir"; exit $status; }
# PowerPoint finishes writing an export after the command returns.
. "$probes/wait-written.sh"
wait_written "$dir/residue4.pdf" $(seq -f "$dir/png/group-%g.png" 1 $slides) || { echo "job folder kept: $dir"; exit 1; }
[ -s "$dir/residue4.pdf" ] || { echo "no PDF"; exit 1; }
cp "$dir/residue4.pdf" "$out/"
rm -rf "$out/residue4-png"
cp -R "$dir/png" "$out/residue4-png" || exit 1
for n in $(seq 1 $slides); do
  [ -s "$out/residue4-png/group-$n.png" ] || { echo "no picture of residue4 slide $n"; exit 1; }
done
rm -rf "$dir"
# TypeSlides's slides at the pictures' 330 dpi (3.4375 device pixels a slide pixel), read beside them.
root="$(cd "$probes/../.." && pwd)"
cli="${TYPESLIDES_CLI:-$root/target/release/typeslides}"
rm -rf "$out/typeslides-png" && mkdir -p "$out/typeslides-png"
"$cli" render "$out/residue4.pptx" --out "$out/typeslides-png" --format png --scale 3.4375 || exit 1
for n in $(seq 1 $slides); do mv "$out/typeslides-png/slide-$n.png" "$out/typeslides-png/group-$n.png" || exit 1; done
python3 -I "$here/read_residue4.py" "$out/residue4.json" "$out/residue4-png" "$here/residue4-readings.json" "$out/typeslides-png"
