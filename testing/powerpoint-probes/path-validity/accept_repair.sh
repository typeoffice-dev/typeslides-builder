#!/bin/bash
# Usage: ./accept_repair.sh <job folder in PowerPoint's container> <deck name without .pptx>
# Opens the deck (refusing to run while a presentation is open), accepts the repair prompt and the notice after it by
# screen clicks (the points are those of the 2048 by 1280 point display the readings were made on: 복구 and 확인 buttons),
# saves the repaired copy as saved-<deck>.pptx, closes it without saving and hides PowerPoint. Screens are kept as
# prompt-<deck>.png, notice-<deck>.png and repaired-<deck>.png beside the deck.
JOB="$1"; DECK="$2"
HERE="$(cd "$(dirname "$0")" && pwd)"
. "$HERE/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
typeslides_ppt_watch "$DECK.pptx"
cd "$JOB" || exit 1
names=$(osascript -e 'tell application "Microsoft PowerPoint" to return name of every presentation')
case "$names" in ""|"missing value") ;; *) echo "REFUSED: a presentation is open: $names"; exit 3;; esac
( osascript -e "tell application \"Microsoft PowerPoint\"
with timeout 120 seconds
open POSIX file \"$JOB/$DECK.pptx\"
end timeout
end tell" > open-$DECK.out 2>&1 & )
sleep 8
osascript -e 'tell application "System Events" to tell process "Microsoft PowerPoint" to set visible to true'
osascript -e 'tell application "Microsoft PowerPoint" to activate'
sleep 2
screencapture -x prompt-$DECK.png
osascript -e 'tell application "System Events" to tell process "Microsoft PowerPoint" to click at {871, 819}'
sleep 9
screencapture -x notice-$DECK.png
osascript -e 'tell application "System Events" to tell process "Microsoft PowerPoint" to click at {1024, 505}'
sleep 4
screencapture -x repaired-$DECK.png
osascript -e "tell application \"Microsoft PowerPoint\"
with timeout 60 seconds
save presentation 1 in POSIX file \"$JOB/saved-$DECK.pptx\" as save as Open XML presentation
end timeout
end tell" > save-$DECK.out 2>&1
sleep 3
osascript -e 'tell application "Microsoft PowerPoint"
with timeout 60 seconds
close every presentation saving no
end timeout
end tell'
sleep 3
osascript -e 'tell application "Microsoft PowerPoint" to return name of every presentation'
osascript -e 'tell application "System Events" to tell process "Microsoft PowerPoint" to set visible to false'
