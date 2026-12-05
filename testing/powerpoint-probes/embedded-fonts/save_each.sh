#!/bin/bash
# Usage: ./save_each.sh <work-dir> <deck>...
# Saves each named deck of <work-dir> (inside PowerPoint's container) from PowerPoint's File menu
# (save.applescript), one deck per hold of the PowerPoint lock, refusing to start while any
# presentation is open (the menu acts on the front window). Each hold ends only once PowerPoint
# shows no dialog, modal state or window on screen (`powerpoint.py blocked` and `screen` silent),
# cancelling what is left with ../cancel-dialog.applescript.
set -u
dir="$1"
shift
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
for name in "$@"; do
  typeslides_ppt_locked /bin/bash -c '
    . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
    typeslides_ppt_lock
    here="$1"; deck="$2"
    typeslides_ppt_launch
    open=$(osascript -e "tell application \"Microsoft PowerPoint\" to return name of every presentation")
    case "$open" in ""|"missing value") ;; *) echo "REFUSED: open presentations: $open"; exit 3;; esac
    typeslides_ppt_refuse_if_blocked "$(basename "$deck")" || exit 3
    typeslides_ppt_watch "$(basename "$deck")"
    typeslides_ppt_osascript 150 "$deck.out" "$here/save.applescript" "$deck"
    cat "$deck.out"
    typeslides_ppt_close_left || exit 4
    for _ in 1 2 3 4 5; do
      left="$(python3 -I "$TYPESLIDES_PPT_LIB/powerpoint.py" blocked 2>&1)$(python3 -I "$TYPESLIDES_PPT_LIB/powerpoint.py" screen 2>&1)"
      [ -z "$left" ] && exit 0
      echo "left up: $left"
      osascript "$here/../cancel-dialog.applescript" "$(basename "$deck")" >/dev/null 2>&1
      sleep 3
    done
    echo "NOT CLEAR: $left"
    exit 3
  ' _ "$here" "$dir/$name.pptx" || { echo "save_each: $name stopped"; exit 3; }
done
