#!/bin/bash
# Usage: ./run.sh <out-dir>. Writes the probe deck, has PowerPoint save it as PDF and the picture on
# each slide as a PNG picture under the PowerPoint lock in a job folder inside its container, and
# copies the deck's sources, the PDF and the pictures into <out-dir>.
set -u
out="$1"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
job="jpeg-ends-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
mkdir -p "$dir" "$out"
python3 -I "$here/make_decks.py" "$dir" || exit 1
count=$(python3 -I -c 'import json, sys; print(len(json.load(open(sys.argv[1]))))' "$dir/cases.json")
start=$(date +%s)
# After an export that errors or times out, the prompt it left is cancelled and the deck closed by
# name while the lock is still held, so no other agent's open meets either.
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked jpeg-ends.pptx || exit 3
  typeslides_ppt_watch jpeg-ends.pptx
  mkdir -p "$2/png"
  osascript "$1" "$2/jpeg-ends.pptx" "$2/jpeg-ends.pdf" "$2/png" "$3" "$5" 2> "$2/export.err" && exit 0
  status=$?
  cat "$2/export.err" >&2
  grep -q -e -1712 "$2/export.err" && typeslides_ppt_pending "$2/jpeg-ends.pdf"
  osascript "$4" jpeg-ends.pptx
  exit $status
' _ "$here/export.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}" "$count"
status=$?
echo "export: status $status, $(( $(date +%s) - start )) s"
[ $status -eq 0 ] || { echo "export failed ($status); job folder kept: $dir"; exit $status; }
# PowerPoint finishes writing an export after the command returns.
. "$probes/wait-written.sh"
pngs=()
for n in $(seq 1 "$count"); do pngs+=("$dir/png/slide-$n.png"); done
wait_written "$dir/jpeg-ends.pdf" "${pngs[@]}" || { echo "job folder kept: $dir"; exit 1; }
cp "$dir/jpeg-ends.pdf" "$dir/cases.json" "$out/"
rm -rf "${out:?}/png" "${out:?}/sources"
cp -R "$dir/png" "$out/png"
cp -R "$dir/sources" "$out/sources"
rm -rf "${dir:?}"
