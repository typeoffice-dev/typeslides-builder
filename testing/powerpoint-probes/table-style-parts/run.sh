#!/bin/bash
# Usage: run.sh <out-dir>. Writes the decks and reads each in PowerPoint, stopping a read after
# 60 s. The run holds the PowerPoint lock and closes each deck on every way out
# (../lib/powerpoint.sh).
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
dir="$1"
python3 -I "$here/make_cases.py" "$dir"
typeslides_ppt_launch
for deck in "$dir"/*.pptx; do
  name="$(basename "$deck")"
  typeslides_ppt_refuse_if_blocked "$name" || exit 3
  typeslides_ppt_watch "$name"
  typeslides_ppt_osascript 60 "$deck.cells.txt" "$here/read_cells.applescript" "$deck" "$name"
  [ $? -eq 124 ] && echo "$name: TIMEOUT (a dialog may be open in PowerPoint)"
  typeslides_ppt_close_left || exit 4
  echo "== $name"; cat "$deck.cells.txt"
done
