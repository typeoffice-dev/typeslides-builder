#!/bin/bash
# Usage: ./run.sh <out-dir>. Writes the probe deck, has PowerPoint save it as PDF and its grouped
# slides as PNG pictures under the PowerPoint lock in a job folder inside its container, copies
# them into <out-dir>, captures PowerPoint's window showing slide 1 and reads all of it into
# readings.json. TYPESLIDES_CANCEL_DIALOG names another
# cancel-dialog script than the one beside this folder.
set -u
out="$1"
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
job="axis-edges-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
mkdir -p "$dir" "$out"
python3 -I "$here/make_decks.py" "$dir" || exit 1
cp "$dir/boxes.json" "$out/"
# After an export that errors or times out, the prompt it left is cancelled and the deck closed by
# name while the lock is still held, so no other agent's open meets either.
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked edges.pptx || exit 3
  typeslides_ppt_watch edges.pptx
  mkdir -p "$2/png"
  osascript "$1" "$2/edges.pptx" "$2/edges.pdf" "$2/png" "$3" 2> "$2/edges.err" && exit 0
  status=$?
  cat "$2/edges.err" >&2
  grep -q -e -1712 "$2/edges.err" && typeslides_ppt_pending "$2/edges.pdf"
  osascript "$4" edges.pptx
  exit $status
' _ "$here/export.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}"
status=$?
[ $status -eq 0 ] || { echo "export failed ($status); job folder kept: $dir"; exit $status; }
# PowerPoint finishes writing an export after the command returns.
. "$probes/wait-written.sh"
wait_written "$dir/edges.pdf" "$dir"/png/group-{4,5,6}.png || { echo "job folder kept: $dir"; exit 1; }
cp "$dir/edges.pdf" "$out/"
rm -rf "$out/png"
cp -R "$dir/png" "$out/png" 2>/dev/null || { echo "no PNG folder"; ls -la "$dir"; exit 1; }
for n in 4 5 6; do
  [ -s "$out/png/group-$n.png" ] || { echo "no picture of slide $n"; exit 1; }
done
# PowerPoint's window showing slide 1 at 100 %, read from the window server by `screencapture -l`
# without activating PowerPoint or raising the window (Screen Recording permission for the
# terminal). The deck is closed by name inside the same lock hold.
swiftc -O -o "$dir/window-id" "$here/window-id.swift" || exit 1
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked edges.pptx || exit 3
  typeslides_ppt_watch edges.pptx
  osascript "$1" "$2/edges.pptx" "$3" 1 100 >/dev/null
  status=$?
  sleep 2
  id=$("$2/window-id" edges | head -1)
  if [ $status -eq 0 ] && [ -n "$id" ]; then screencapture -l"$id" -x -o "$5/screen-1.png" || status=1; else status=1; fi
  [ $status -eq 0 ] || osascript "$4" edges.pptx
  typeslides_ppt_close_left || status=4
  exit $status
' _ "$here/show.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}" "$out"
# The window is readable only while PowerPoint shows it on screen (not hidden, on this desktop);
# without it the pictures and the PDF are still read.
[ $? -eq 0 ] && [ -s "$out/screen-1.png" ] || echo "no window capture of edges.pptx (PowerPoint shows no window on screen)"
# The kinds deck: its PDF, the pictures of its grouped slides and of each shape of slides 3 and 4
# alone, and the window showing slide 3 at 100 %.
python3 -I "$here/make_kinds.py" "$dir" || exit 1
cp "$dir/kinds.json" "$out/"
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked kinds.pptx || exit 3
  typeslides_ppt_watch kinds.pptx
  mkdir -p "$2/kinds-png"
  osascript "$1" "$2/kinds.pptx" "$2/kinds.pdf" "$2/kinds-png" "$3" > "$2/kinds-export.txt" 2> "$2/kinds.err" && exit 0
  status=$?
  cat "$2/kinds.err" >&2
  grep -q -e -1712 "$2/kinds.err" && typeslides_ppt_pending "$2/kinds.pdf"
  osascript "$4" kinds.pptx
  exit $status
' _ "$here/export_kinds.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}"
status=$?
[ $status -eq 0 ] || { echo "kinds export failed ($status); job folder kept: $dir"; exit $status; }
# Every picture the export listed as saved, the shapes of slides 3 and 4 alone included.
wait_written "$dir/kinds.pdf" "$dir"/kinds-png/group-{1,2}.png "$dir"/kinds-png/*.png || { echo "job folder kept: $dir"; exit 1; }
cat "$dir/kinds-export.txt"
cp "$dir/kinds.pdf" "$dir/kinds-export.txt" "$out/"
rm -rf "$out/kinds-png"
cp -R "$dir/kinds-png" "$out/kinds-png" || exit 1
for n in 1 2; do
  [ -s "$out/kinds-png/group-$n.png" ] || { echo "no picture of kinds slide $n"; exit 1; }
done
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked kinds.pptx || exit 3
  typeslides_ppt_watch kinds.pptx
  osascript "$1" "$2/kinds.pptx" "$3" 3 100 >/dev/null
  status=$?
  sleep 2
  id=$("$2/window-id" kinds | head -1)
  if [ $status -eq 0 ] && [ -n "$id" ]; then screencapture -l"$id" -x -o "$5/kinds-screen-3.png" || status=1; else status=1; fi
  [ $status -eq 0 ] || osascript "$4" kinds.pptx
  typeslides_ppt_close_left || status=4
  exit $status
' _ "$here/show.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}" "$out"
[ $? -eq 0 ] && [ -s "$out/kinds-screen-3.png" ] || echo "no window capture of kinds.pptx (PowerPoint shows no window on screen)"
rm -rf "$dir"
python3 -I "$here/read.py" "$out" "$here/readings.json"
python3 -I "$here/read_kinds.py" "$out" "$here/kinds-readings.json"
