#!/bin/bash
# Takes the PowerPoint lock (../lib/powerpoint.sh): opens target/probes/flip-locks/flip-locks.pptx hidden; on slides 13 to 15 selects both
# shapes, reads the flip menu items' enabled state, presses 수평 뒤집기 through accessibility and
# reads each shape's horizontal flip; closes the deck without saving.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
probes="$here/.."
. "$probes/lib/powerpoint.sh"
typeslides_ppt_lock "$@"
out="$(cd "$here/../../.." && pwd)/target/probes/flip-locks"
deck="flip-locks.pptx"
[ "$(osascript -e 'return application "Microsoft PowerPoint" is running')" = "true" ] || exit 2
typeslides_ppt_refuse_if_blocked "$out/$deck" || exit 3
typeslides_ppt_watch "$deck"
osascript -e "tell application \"Microsoft PowerPoint\" to open POSIX file \"$out/$deck\"" || { osascript "$probes/cancel-dialog.applescript"; exit 1; }
for _ in $(seq 1 40); do
  osascript -e 'tell application "Microsoft PowerPoint" to return name of every presentation' | grep -q "$deck" && break
  sleep 0.5
done
menu='menu 1 of menu item "회전 또는 대칭" of menu 1 of menu bar item "정렬" of menu bar 1'
for i in 13 14 15; do
  osascript -e "tell application \"Microsoft PowerPoint\"
    set p to presentation \"$deck\"
    go to slide (view of document window 1 of p) number $i
    set sl to slide $i of p
    select {shape \"Locked\" of sl, shape \"Plain\" of sl}
    set s to selection of document window 1 of p
    return ((selection type of s) as text) & \"|count=\" & (count of shapes of shape range of s)
  end tell" 2>&1 | tr '\n' ' '
  printf ' :: '
  osascript -e "tell application \"System Events\" to tell process \"Microsoft PowerPoint\"
    return (enabled of menu item \"수평 뒤집기\" of $menu as text) & \"/\" & (enabled of menu item \"수직 뒤집기\" of $menu as text)
  end tell" 2>&1 | tr '\n' ' '
  osascript -e "tell application \"System Events\" to tell process \"Microsoft PowerPoint\"
    if enabled of menu item \"수평 뒤집기\" of $menu then perform action \"AXPress\" of menu item \"수평 뒤집기\" of $menu
  end tell" >/dev/null 2>&1
  sleep 1
  printf ' :: after press '
  osascript -e "tell application \"Microsoft PowerPoint\"
    set sl to slide $i of presentation \"$deck\"
    return \"Locked=\" & (horizontal flip of shape \"Locked\" of sl as text) & \" Plain=\" & (horizontal flip of shape \"Plain\" of sl as text)
  end tell" 2>&1 | tr '\n' ' '
  echo " (slide $i)"
done
osascript -e "tell application \"Microsoft PowerPoint\" to close presentation \"$deck\" saving no"
typeslides_ppt_close_left || exit 4
osascript -e 'tell application "Microsoft PowerPoint" to return name of every presentation'
osascript -e 'tell application "System Events" to tell process "Microsoft PowerPoint" to return name of every window'
