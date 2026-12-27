#!/bin/bash
# Takes the PowerPoint lock (../lib/powerpoint.sh): opens target/probes/flip-locks/flip-locks.pptx hidden, selects the shape of each slide
# and prints the selection and the enabled state of the rotate and flip menu items, then closes it.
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
for i in 1 2 3 4 5 6 7 8 9 10 11 12; do
  osascript -e "tell application \"Microsoft PowerPoint\"
    set p to presentation \"$deck\"
    go to slide (view of document window 1 of p) number $i
    try
      select shape \"Locked\" of slide $i of p
    end try
    set s to selection of document window 1 of p
    set r to (selection type of s) as text
    try
      set r to r & \"|\" & ((name of shape range of s) as text)
    end try
    return r
  end tell" 2>&1 | tr '\n' ' '
  printf ' :: '
  osascript -e 'tell application "System Events" to tell process "Microsoft PowerPoint"
set r to ""
repeat with m in menu items of menu 1 of menu item "회전 또는 대칭" of menu 1 of menu bar item "정렬" of menu bar 1
set r to r & (name of m) & "=" & (enabled of m) & "|"
end repeat
return r
end tell' 2>&1
  echo " (slide $i)"
done
osascript -e "tell application \"Microsoft PowerPoint\" to close presentation \"$deck\" saving no"
typeslides_ppt_close_left || exit 4
osascript -e 'tell application "Microsoft PowerPoint" to return name of every presentation'
osascript -e 'tell application "System Events" to tell process "Microsoft PowerPoint" to return name of every window'
