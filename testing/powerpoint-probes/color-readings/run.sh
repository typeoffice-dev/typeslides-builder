#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside
# PowerPoint's container (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...), which
# the sandboxed app can write. Writes the decks, has PowerPoint save each as PDF and as a
# PPTX copy (a repair dialog keeps the save from returning, so a deck saved within 120 s
# opened without repair), and reads the colours every PDF draws and the fills every copy
# holds into readings.json. The run holds the PowerPoint lock and closes each deck on every way
# out (../lib/powerpoint.sh).
set -u
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
typeslides_ppt_lock "$@"
dir="$1"
. "$probes/wait-written.sh"
mkdir -p "$dir/saved"
python3 -I "$here/make_decks.py" "$dir" || exit 1
typeslides_ppt_launch
for deck in transforms default-text system-colors; do
  start=$(date +%s)
  typeslides_ppt_refuse_if_blocked "$deck.pptx" || exit 3
  typeslides_ppt_watch "$deck.pptx"
  TYPESLIDES_PPT_PENDING_OUTPUT="$dir/saved/$deck.pptx" typeslides_ppt_osascript 120 "$dir/$deck.out" \
    "$here/save_outputs.applescript" "$dir/$deck.pptx" "$dir/saved/$deck.pdf" \
    "$dir/saved/$deck.pptx" "$deck.pptx" "$deck.pptx"
  status=$?
  cat "$dir/$deck.out"
  if [ $status -eq 124 ]; then
    echo "TIMEOUT on $deck (a dialog may be open in PowerPoint)"
    exit 1
  fi
  [ $status -eq 0 ] || exit 1
  wait_written "$dir/saved/$deck.pdf" "$dir/saved/$deck.pptx" || { echo "outputs of $deck not written; job folder kept: $dir"; exit 1; }
  typeslides_ppt_close_left || exit 4
  echo "$deck: $(( $(date +%s) - start )) s in PowerPoint"
done
python3 -I "$here/read_outputs.py" "$dir/manifest.json" "$dir/saved" "$here/readings.json"
