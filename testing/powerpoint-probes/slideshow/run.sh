#!/bin/bash
# Usage: run.sh <deck.pptx> <plan.json> <out-dir>. Copies the deck into PowerPoint's container (a
# job folder needs no file-access grant) under a name of its own, holds the PowerPoint lock for the
# whole burst (../lib/powerpoint.sh) and drives the deck as a slide show on the main display
# (drive.py), then removes the job folder once no window of the deck is left. It brings PowerPoint
# to the front for the burst and hides it after.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
job="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/slideshow-$$"
deck="show-$$.pptx"
mkdir -p "$job" "$3" || exit 1
cp "$1" "$job/$deck" || exit 1
typeslides_ppt_watch "$deck"
python3 -I "$here/drive.py" "$job/$deck" "$2" "$3"
status=$?
# drive.py closes the deck; the folder goes once PowerPoint holds no window of it.
if typeslides_ppt_close_left; then
  rm -rf -- "${job:?}"
else
  status=4
fi
exit $status
