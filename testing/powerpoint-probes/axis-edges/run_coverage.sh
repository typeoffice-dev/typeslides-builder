#!/bin/bash
# Usage: ./run_coverage.sh <out-dir>. Writes the coverage probe deck, has PowerPoint save
# it as PDF and the group on each of its slides as a PNG picture under the PowerPoint lock in a job folder inside
# its container, copies them into <out-dir>/coverage-png and reads them into
# coverage-readings.json beside TypeSlides's slides at 330 dpi ($TYPESLIDES_CLI, default
# target/release/typeslides). TYPESLIDES_CANCEL_DIALOG names another cancel-dialog script than the one beside
# this folder.
set -u
out="$1"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
job="axis-coverage-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
slides=2
mkdir -p "$dir" "$out"
python3 -I "$here/make_coverage.py" "$dir" || exit 1
cp "$dir/coverage.json" "$dir/coverage.pptx" "$out/"
# After an export that errors or times out, the prompt it left is cancelled and the deck closed by
# name while the lock is still held, so no other agent's open meets either.
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked coverage.pptx || exit 3
  typeslides_ppt_watch coverage.pptx
  mkdir -p "$2/png"
  osascript "$1" "$2/coverage.pptx" "$2/coverage.pdf" "$2/png" "$3" "$5" 2> "$2/coverage.err" && exit 0
  status=$?
  cat "$2/coverage.err" >&2
  grep -q -e -1712 "$2/coverage.err" && typeslides_ppt_pending "$2/coverage.pdf"
  osascript "$4" coverage.pptx
  exit $status
' _ "$here/export_outlines.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}" "$slides"
status=$?
[ $status -eq 0 ] || { echo "export failed ($status); job folder kept: $dir"; exit $status; }
# PowerPoint finishes writing an export after the command returns.
. "$probes/wait-written.sh"
wait_written "$dir/coverage.pdf" $(seq -f "$dir/png/group-%g.png" 1 $slides) || { echo "job folder kept: $dir"; exit 1; }
[ -s "$dir/coverage.pdf" ] || { echo "no PDF"; exit 1; }
cp "$dir/coverage.pdf" "$out/"
rm -rf "$out/coverage-png"
cp -R "$dir/png" "$out/coverage-png" || exit 1
for n in $(seq 1 $slides); do
  [ -s "$out/coverage-png/group-$n.png" ] || { echo "no picture of coverage slide $n"; exit 1; }
done
rm -rf "$dir"
# TypeSlides's slides at the pictures' 330 dpi (3.4375 device pixels a slide pixel), read beside them.
root="$(cd "$probes/../.." && pwd)"
cli="${TYPESLIDES_CLI:-$root/target/release/typeslides}"
rm -rf "$out/typeslides-png" && mkdir -p "$out/typeslides-png"
"$cli" render "$out/coverage.pptx" --out "$out/typeslides-png" --format png --scale 3.4375 || exit 1
for n in $(seq 1 $slides); do mv "$out/typeslides-png/slide-$n.png" "$out/typeslides-png/group-$n.png" || exit 1; done
python3 -I "$here/read_remaining.py" "$out/coverage.json" "$out/coverage-png" "$here/coverage-readings.json" "$out/typeslides-png"
