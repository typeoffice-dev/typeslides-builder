#!/bin/bash
# Usage: run.sh <job-dir> [recorded]. <job-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<job>) and holds the decks
# make_deck.py wrote. Holds the PowerPoint lock for the whole batch. For each deck PowerPoint reads
# `show with narration` and saves a copy into <job-dir>/saved; the unset and the on decks are saved
# once more with the setting turned over; each deck is saved as a movie into <job-dir>/movies.
# With `recorded`, the recorded deck is saved once and saved as a movie instead.
# Every deck is closed by name. A dialog up before the batch prints BLOCKED and exits 3; one a deck
# brought up prints DIALOG with its text, gets Escape posted to PowerPoint (never Return) and
# exits 1; a missing or empty output prints FAILED and exits 2. The lock and the closing of every
# deck of the batch on any way out, PowerPoint's repaired copies among them, are
# ../lib/powerpoint.sh's.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
probes="$(cd "$here/.." && pwd)"
job="$(cd "$1" && pwd)"
set="${2:-narration}"
mkdir -p "$job/saved" "$job/movies"

# A dialog's text, EMBEDDED for a text-less dialog whose title is none of the decks given, or
# nothing. PowerPoint started hidden lists each document window as a text-less AXDialog titled
# with its deck's name, so those are the probe's own windows.
modal_state() {
  osascript -e 'on run argv
  tell application "System Events" to tell process "Microsoft PowerPoint"
    repeat with w in windows
      try
        if subrole of w is "AXDialog" then
          set t to (value of every static text of w) as text
          if t is not "" then return t
          if argv does not contain (name of w as text) then return "EMBEDDED"
        end if
      end try
    end repeat
  end tell
  return ""
end run' "$@" 2>/dev/null || echo "UNREADABLE"
}

escape_key() {
  local pid
  pid=$(pgrep -x "Microsoft PowerPoint" | head -1)
  [ -n "$pid" ] && osascript -l JavaScript -e 'ObjC.import("CoreGraphics"); function run(argv) { var pid = parseInt(argv[0]); [true, false].forEach(function (down) { $.CGEventPostToPid(pid, $.CGEventCreateKeyboardEvent(null, 53, down)); delay(0.03); }); }' "$pid"
}

close_named() {
  local n
  for n in "$@"; do
    osascript -e 'on run argv
  tell application "Microsoft PowerPoint"
    if (name of every presentation) contains (item 1 of argv) then close presentation (item 1 of argv) saving no
  end tell
end run' "$n" >/dev/null 2>&1
  done
}

wait_size() {
  local f="$1" last=-1 size=0
  for _ in $(seq 1 120); do
    size=$(stat -f %z "$f" 2>/dev/null || echo 0)
    [ "$size" -gt 0 ] && [ "$size" -eq "$last" ] && return 0
    last=$size
    sleep 3
  done
  return 1
}

# One deck, one mode: deck name, mode, output path.
step() {
  local deck="$1" mode="$2" out="$3" name out_name pid status=124 log
  name="$(basename "$deck")"
  out_name="$(basename "$out")"
  rm -f -- "$out"
  log=$(mktemp)
  osascript "$here/deck.applescript" "$deck" "$name" "$mode" "$out" > "$log" 2>&1 &
  pid=$!
  for _ in $(seq 1 150); do
    if ! kill -0 $pid 2>/dev/null; then
      wait $pid
      status=$?
      break
    fi
    if [ -n "$(modal_state "$name" "$out_name")" ]; then
      sleep 1
      [ -n "$(modal_state "$name" "$out_name")" ] && break
    fi
    sleep 1
  done
  kill $pid 2>/dev/null
  local state
  state=$(modal_state "$name" "$out_name")
  if [ -n "$state" ] || [ "$status" -ne 0 ]; then
    escape_key
    sleep 2
    close_named "$name" "$out_name"
    echo "DIALOG: $name $mode, status $status, ${state:-no dialog}; $(cat "$log")"
    rm -f -- "$log"
    return 1
  fi
  if ! wait_size "$out"; then
    close_named "$name" "$out_name"
    echo "FAILED: $name $mode wrote no $out; $(cat "$log")"
    rm -f -- "$log"
    return 2
  fi
  close_named "$name" "$out_name"
  echo "$name $mode: $(tr '\n' ' ' < "$log")-> $out_name $(stat -f %z "$out") bytes"
  rm -f -- "$log"
}

batch() {
  if [ "$(osascript -e 'return application "Microsoft PowerPoint" is running')" != "true" ]; then
    open -g -j -a "Microsoft PowerPoint"
    for _ in $(seq 1 90); do
      osascript -e 'tell application "Microsoft PowerPoint" to return version' >/dev/null 2>&1 && break
      sleep 1
    done
  fi
  local state
  state=$(modal_state)
  if [ -n "$state" ]; then
    echo "BLOCKED: $state was already up"
    return 3
  fi
  local d
  if [ "$set" = recorded ]; then
    step "$job/recorded.pptx" read-save "$job/saved/recorded.pptx" || return $?
    step "$job/recorded.pptx" movie "$job/movies/recorded.mp4" || return $?
    report_left
    return 0
  fi
  for d in narration-on narration-off narration-unset; do
    step "$job/$d.pptx" read-save "$job/saved/$d.pptx" || return $?
  done
  for d in narration-unset narration-on; do
    step "$job/$d.pptx" toggle-save "$job/saved/toggled-$d.pptx" || return $?
  done
  for d in narration-on narration-off narration-unset; do
    step "$job/$d.pptx" movie "$job/movies/$d.mp4" || return $?
  done
  report_left
}

report_left() {
  sleep 2
  local left
  left=$(osascript -e 'tell application "Microsoft PowerPoint" to return name of every presentation' 2>/dev/null)
  echo "open after the batch: ${left:-none}"
  local screen="$here/../../../target/probes/screen-windows"
  if [ ! -x "$screen" ]; then
    mkdir -p "$(dirname "$screen")" && swiftc -O -o "$screen" "$probes/screen-windows.swift" >/dev/null 2>&1
  fi
  echo "PowerPoint windows on screen: $("$screen" 2>/dev/null | wc -l | tr -d ' ')"
}

typeslides_ppt_watch narration-on.pptx narration-off.pptx narration-unset.pptx recorded.pptx
batch
status=$?
typeslides_ppt_close_left || exit 4
exit $status
