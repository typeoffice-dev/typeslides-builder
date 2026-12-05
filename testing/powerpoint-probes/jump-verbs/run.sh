#!/bin/bash
# Usage: ./run.sh <work-dir>
# <work-dir> is inside PowerPoint's container (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...).
# Writes the deck and has PowerPoint save it as a PowerPoint 97-2003 presentation (verbs.ppt)
# under the PowerPoint lock, the deck closed on every way out (../lib/powerpoint.sh).
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
python3 -I "$here/make_deck.py" "$dir" || exit 1
typeslides_ppt_locked /bin/bash -c '
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_launch
  typeslides_ppt_refuse_if_blocked verbs.pptx verbs.ppt || exit 3
  typeslides_ppt_watch verbs.pptx
  typeslides_ppt_watch verbs.ppt
  TYPESLIDES_PPT_PENDING_OUTPUT="$2/verbs.ppt" typeslides_ppt_osascript 120 "$2/verbs.out" \
    "$1/save_ppt.applescript" "$2/verbs.pptx" "$2/verbs.ppt" verbs.pptx verbs.ppt
  if [ $? -eq 124 ]; then echo "TIMEOUT: $(osascript "$1/../cancel-dialog.applescript" verbs.pptx)"; fi
  typeslides_ppt_close_left || exit 4
' _ "$here" "$dir"
cat "$dir/verbs.out"
