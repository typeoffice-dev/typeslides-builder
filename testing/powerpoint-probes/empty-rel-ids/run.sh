#!/bin/bash
# Usage: ./run.sh <out-dir> <deck>. Writes the probe decks, has PowerPoint open the one named
# (showjump, showjump-no-id or empty-no-action) under the PowerPoint lock in a job folder inside its
# container, save it as PDF and as a presentation, and copies the PDF, the deck PowerPoint saves
# and the names it opened the deck under (opened.txt) into <out-dir>/<deck>/.
set -u
out="$1"
deck="$2"
export deck
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
job="empty-rel-ids-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
mkdir -p "$dir" "$out/$deck"
python3 -I "$here/make_decks.py" "$dir" || exit 1
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_refuse_if_blocked "$deck.pptx" || exit 3
  typeslides_ppt_watch "$deck.pptx"
  osascript "$1" "$2/$deck.pptx" "$2/$deck.pdf" "$3" "$2/saved.pptx" > "$2/opened.txt" 2> "$2/export.err" && exit 0
  status=$?
  cat "$2/export.err" >&2
  grep -q -e -1712 "$2/export.err" && typeslides_ppt_pending "$2/$deck.pdf"
  osascript "$4" "$deck.pptx"
  exit $status
' _ "$here/export.applescript" "$dir" "$job" "${TYPESLIDES_CANCEL_DIALOG:-$probes/cancel-dialog.applescript}"
status=$?
[ $status -eq 0 ] || { echo "export failed ($status); job folder kept: $dir"; exit $status; }
. "$probes/wait-written.sh"
wait_written "$dir/$deck.pdf" || { echo "job folder kept: $dir"; exit 1; }
cp "$dir/$deck.pdf" "$dir/saved.pptx" "$dir/opened.txt" "$out/$deck/"
rm -rf "${dir:?}"
