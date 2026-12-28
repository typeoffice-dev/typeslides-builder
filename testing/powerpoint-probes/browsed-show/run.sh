#!/bin/bash
# Usage: run.sh <out-dir>. Writes the deck (make_deck.py) into PowerPoint's container (a job folder
# needs no file-access grant), holds the PowerPoint lock for the whole run (../lib/powerpoint.sh) and
# reads the browsed show (read_show.py), then removes the job folder once no window of the deck is left.
# It brings PowerPoint to the front for the run and hides it after.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
job="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/browsed-$$"
deck="browsed-$$.pptx"
mkdir -p "$job" "$1" || exit 1
python3 -I "$here/make_deck.py" "$job/$deck" || exit 1
typeslides_ppt_watch "$deck"
python3 -I "$here/read_show.py" "$job/$deck" "$1"
status=$?
if typeslides_ppt_close_left; then
  rm -rf -- "${job:?}"
else
  status=4
fi
exit $status
