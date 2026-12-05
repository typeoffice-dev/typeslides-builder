#!/bin/bash
# Usage: run.sh <work-dir> [all|bisect|grow|grow2|fit]. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...), which the sandboxed app can write.
# Writes the probe deck with `typeslides export` (TYPECORE_FONTS set, `typeslides` on PATH or in $SG), swaps
# each diagram's parts for its case's (rewrite.py), has PowerPoint open and save a copy, and
# extracts every saved drawing into readings/. The run holds the PowerPoint lock and closes the
# deck on every way out (../lib/powerpoint.sh).
set -u
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
typeslides_ppt_lock "$@"
dir="$1"
set="${2:-all}"
readings="$here/readings"
[ "$set" = all ] || readings="$here/readings-$set"
# The built-in layouts' readings carry those definitions, so they stay outside the repository.
[ "$set" = builtin ] && readings="${TYPESLIDES_SMARTART_READINGS:?set TYPESLIDES_SMARTART_READINGS outside the repository}"
. "$probes/wait-written.sh"
cli="${TYPESLIDES_CLI:-typeslides}"
mkdir -p "$dir/saved"
python3 -I "$here/make_decks.py" "$dir" "$set" || exit 1
"$cli" export "$dir/algorithms" "$dir/exported.pptx" || exit 1
python3 -I "$here/rewrite.py" "$dir/cases.json" "$dir/exported.pptx" "$dir/algorithms.pptx" || exit 1
typeslides_ppt_launch
typeslides_ppt_refuse_if_blocked "algorithms.pptx" || exit 3
typeslides_ppt_watch "algorithms.pptx"
TYPESLIDES_PPT_PENDING_OUTPUT="$dir/saved/algorithms.pptx" typeslides_ppt_osascript 300 "$dir/algorithms.out" \
  "$probes/smartart-drawing/save_copy.applescript" "$dir/algorithms.pptx" "$dir/saved/algorithms.pptx" \
  "algorithms.pptx" "algorithms.pptx"
if [ $? -eq 124 ]; then
  echo "TIMEOUT (a dialog may be open in PowerPoint)"
  exit 1
fi
wait_written "$dir/saved/algorithms.pptx" || { echo "saved copy not written; job folder kept: $dir"; exit 1; }
typeslides_ppt_close_left || exit 4
python3 -I "$here/extract.py" "$dir/cases.json" "$dir/saved/algorithms.pptx" "$readings"
