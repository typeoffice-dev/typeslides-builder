#!/bin/bash
# Usage: run.sh <work-dir> [drawing|cycle|cycle-boundary]. <work-dir> is inside PowerPoint's
# container (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...), which the sandboxed app can
# write. Writes the probe decks with `typeslides export` (TYPECORE_FONTS set, `typeslides` on PATH or in
# $TYPESLIDES_CLI), has PowerPoint open and save a copy of each, stops a save after 120 s, and extracts
# every saved copy's dsp:drawing parts into readings/ (the `cycle` sets into readings-<set>/).
# The run holds the PowerPoint lock and closes each deck on every way out (../lib/powerpoint.sh).
set -u
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
typeslides_ppt_lock "$@"
dir="$1"
set="${2:-drawing}"
. "$probes/wait-written.sh"
readings="$here/readings"
case "$set" in cycle*) readings="$here/readings-$set" ;; esac
cli="${TYPESLIDES_CLI:-typeslides}"
mkdir -p "$dir/saved"
python3 -I "$here/make_decks.py" "$dir" "$set"
layouts=$(python3 -I -c 'import json, sys; print(" ".join(sorted({c["layout"] for c in json.load(open(sys.argv[1]))})))' "$dir/cases.json")
typeslides_ppt_launch
for layout in $layouts; do
  "$cli" export "$dir/$layout" "$dir/$layout.pptx" || exit 1
  typeslides_ppt_refuse_if_blocked "$layout.pptx" || exit 3
  typeslides_ppt_watch "$layout.pptx"
  TYPESLIDES_PPT_PENDING_OUTPUT="$dir/saved/$layout.pptx" typeslides_ppt_osascript 120 "$dir/$layout.out" \
    "$here/save_copy.applescript" "$dir/$layout.pptx" "$dir/saved/$layout.pptx" "$layout.pptx" "$layout.pptx"
  if [ $? -eq 124 ]; then
    echo "TIMEOUT on $layout (a dialog may be open in PowerPoint)"
    exit 1
  fi
  wait_written "$dir/saved/$layout.pptx" || { echo "saved copy of $layout not written; job folder kept: $dir"; exit 1; }
  typeslides_ppt_close_left || exit 4
done
python3 -I "$here/extract.py" "$dir/cases.json" "$dir/saved" "$readings"
