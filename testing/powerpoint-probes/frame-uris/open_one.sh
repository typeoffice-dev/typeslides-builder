#!/bin/bash
# Usage: ./open_one.sh <deck.pptx> <capture dir>
# Opens one deck under the PowerPoint lock and answers CLEAN when it opens as written, PROMPT when
# PowerPoint stops at its repair prompt, or STUCK when the prompt could not be cleared.
# PowerPoint 16.114 started hidden draws the repair prompt for these decks inside the document
# window, where accessibility lists neither its text nor its buttons, and holds the open's
# AppleEvent until the prompt is answered; Escape does not close it. So the open is sent without
# waiting, PowerPoint's modal state is read every second, and for SETTLED seconds more once the
# presentation has a name, since the prompt can come after it; a prompt is answered with
# ../cancel-dialog.applescript, then, if PowerPoint is still modal, with its 취소 button: PowerPoint
# is shown for that moment, the screen is captured, and the button is clicked where
# cancel_place.py finds it on the capture (a display of 2 pixels a point). The deck is closed and
# PowerPoint hidden again on every way out (../lib/powerpoint.sh).
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
deck="$1"
captures="$2"
name="$(basename "$deck")"
mkdir -p "$captures"
typeslides_ppt_launch
typeslides_ppt_refuse_if_blocked "$name" || exit 3
typeslides_ppt_watch "$name"
modal() { osascript "$here/../hidden-modal.applescript" 2>/dev/null; }
# The same of a presentation that has opened: a PowerPoint busy drawing it may be slow to answer.
prompting() { modal | grep -v "does not answer"; }
# How long an opened presentation is watched for a prompt.
SETTLED=12
osascript -e "tell application \"Microsoft PowerPoint\" to ignoring application responses
open POSIX file \"$deck\"
end ignoring" >/dev/null 2>&1
answer=""
named=
for _ in $(seq 1 40); do
  sleep 1
  names="$(osascript -e 'tell application "Microsoft PowerPoint" to return name of every presentation' 2>/dev/null)"
  case "$names" in *"${name%.pptx}"*) named=$(date +%s); break;; esac
  if [ -n "$(modal)" ]; then sleep 2; [ -n "$(modal)" ] && { answer=PROMPT; break; }; fi
done
while [ -n "$named" ] && [ -z "$answer" ]; do
  if [ -n "$(prompting)" ]; then sleep 2; [ -n "$(prompting)" ] && { answer=PROMPT; break; }; fi
  [ $(( $(date +%s) - named )) -ge "$SETTLED" ] && answer=CLEAN
  sleep 1
done
if [ "$answer" = PROMPT ]; then
  osascript "$here/../cancel-dialog.applescript" "$name" >/dev/null 2>&1
  sleep 2
  if [ -n "$(modal)" ]; then
    osascript -e 'tell application "System Events" to tell process "Microsoft PowerPoint" to set visible to true'
    osascript -e 'tell application "Microsoft PowerPoint" to activate'
    sleep 1
    capture="$captures/${name%.pptx}-prompt.png"
    screencapture -x "$capture"
    place="$(python3 -I "$here/cancel_place.py" "$capture" 2)"
    [ -n "$place" ] && osascript -e "tell application \"System Events\" to tell process \"Microsoft PowerPoint\" to click at {${place% *}, ${place#* }}" >/dev/null
    sleep 3
    osascript -e 'tell application "System Events" to tell process "Microsoft PowerPoint" to set visible to false'
  fi
  [ -n "$(modal)" ] && answer=STUCK
fi
[ -z "$answer" ] && answer=TIMEOUT
typeslides_ppt_close_left || answer="$answer (a window of the deck is still open)"
# The lock is released only once PowerPoint is clear: no dialog or modal state
# (`powerpoint.py blocked`) and no window on screen (`powerpoint.py screen`); a window left after
# a prompt is answered blocks the next open as the prompt does.
for _ in 1 2 3 4 5; do
  left="$(python3 -I "$here/../lib/powerpoint.py" blocked 2>&1)$(python3 -I "$here/../lib/powerpoint.py" screen 2>&1)"
  [ -z "$left" ] && break
  osascript "$here/../cancel-dialog.applescript" "$name" >/dev/null 2>&1
  sleep 3
done
[ -n "$left" ] && answer="$answer (PowerPoint not clear: $left)"
echo "$name $answer"
