#!/bin/bash
# Usage: run_show.sh <deck.pptx> <out.wav> <capture tool> [all]. With `all` the capture takes the whole
# display's sound instead of PowerPoint's alone. The deck is inside PowerPoint's container.
# Holds the PowerPoint lock (../lib/powerpoint.sh, which also closes the deck, a repaired copy too,
# on every way out): opens the deck, starts recording PowerPoint's own sound through
# ScreenCaptureKit (capture_audio.swift, compiled by the caller), runs the slide show from the
# first slide, ends it after 18 s, and closes the deck by name. Writes the capture tool's frame and
# audio log to <out.wav>.start and prints it.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
deck="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
out="$2"
capture="$3"
if [ "${4:-}" = all ]; then source=all; else source=com.microsoft.Powerpoint; fi
name="$(basename "$deck")"
typeslides_ppt_watch "$deck"

show() {
  osascript -e 'on run argv
  tell application "Microsoft PowerPoint"
    with timeout of 120 seconds
      open (POSIX file (item 1 of argv))
    end timeout
  end tell
end run' "$deck" >/dev/null || { echo "OPEN FAILED"; return 1; }
  sleep 3
  "$capture" "$source" 24 "$out" > "$out.start" &
  local cap=$!
  sleep 2
  osascript -e 'on run argv
  tell application "Microsoft PowerPoint" to run slide show slide show settings of presentation (item 1 of argv)
end run' "$name" >/dev/null
  sleep 18
  osascript -e 'tell application "Microsoft PowerPoint"
  if (count of slide show windows) > 0 then exit slide show slide show view of slide show window 1
end tell' >/dev/null 2>&1
  for _ in $(seq 1 30); do kill -0 $cap 2>/dev/null || break; sleep 1; done
  kill $cap 2>/dev/null
  osascript -e 'on run argv
  tell application "Microsoft PowerPoint"
    if (name of every presentation) contains (item 1 of argv) then close presentation (item 1 of argv) saving no
    return (name of every presentation) as text
  end tell
end run' "$name"
  osascript -e 'tell application "System Events" to set visible of process "Microsoft PowerPoint" to false' >/dev/null 2>&1
  cat "$out.start"
}

show
