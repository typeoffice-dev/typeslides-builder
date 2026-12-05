#!/bin/bash
# Usage: ./run.sh <work-dir> [<deck>...]
# <work-dir> is inside PowerPoint's container (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...).
# Writes the decks and has PowerPoint save each named deck (choices, picks, rand twice by default)
# as a movie through ../playback/run.sh, one deck per hold of the PowerPoint lock. A name
# `picks-<n>`, `choices-again` or `rand-again` exports another movie of `picks.pptx`,
# `choices.pptx` or `rand.pptx`. Each
# hold ends only once PowerPoint shows no dialog, modal state or window on screen
# (`powerpoint.py blocked` and `screen` silent), cancelling what is left with
# ../cancel-dialog.applescript.
set -u
dir="$1"
shift
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
python3 -I "$here/make_decks.py" "$dir" || exit 1
decks=("$@")
[ ${#decks[@]} -eq 0 ] && decks=(choices picks rand rand-again)
for deck in "${decks[@]}"; do
  case "$deck" in
    picks-*) source="$dir/picks.pptx" ;;
    *) source="$dir/${deck%-again}.pptx" ;;
  esac
  copy="$dir/$deck-movie.pptx"
  cp -- "$source" "$copy"
  typeslides_ppt_locked /bin/bash -c '
    . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
    typeslides_ppt_lock
    here="$1"; copy="$2"; movie="$3"
    "$here/../playback/run.sh" "$copy" "$movie" 640 360
    for _ in 1 2 3 4 5; do
      left="$(python3 -I "$here/../lib/powerpoint.py" blocked 2>&1)$(python3 -I "$here/../lib/powerpoint.py" screen 2>&1)"
      [ -z "$left" ] && exit 0
      osascript "$here/../cancel-dialog.applescript" "$(basename "$copy")" >/dev/null 2>&1
      sleep 3
    done
    echo "NOT CLEAR: $left"
    exit 3
  ' _ "$here" "$copy" "$dir/$deck.mp4" || { echo "random-transition: $deck stopped"; exit 3; }
done
