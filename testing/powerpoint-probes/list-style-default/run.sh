#!/bin/bash
# Usage: run.sh <out-dir>. Writes the decks and reads each in PowerPoint, stopping a read after
# 90 s. The run holds the PowerPoint lock and closes each deck on every way out
# (../lib/powerpoint.sh).
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
dir="$1"
mkdir -p "$dir"
python3 -I "$here/make_cases.py" "$dir/list-style-default.pptx" "$dir/list-style-chain.pptx"
typeslides_ppt_launch
for name in list-style-default list-style-chain; do
  typeslides_ppt_refuse_if_blocked "$name.pptx" || exit 3
  typeslides_ppt_watch "$name.pptx"
  typeslides_ppt_osascript 90 "$dir/$name.txt" "$here/read_paragraphs.applescript" "$dir/$name.pptx" "$name.pptx"
  if [ $? -eq 124 ]; then echo "$name: TIMEOUT (a dialog may be open in PowerPoint)"; exit 1; fi
  typeslides_ppt_close_left || exit 4
  echo "== $name"; cat "$dir/$name.txt"
done
