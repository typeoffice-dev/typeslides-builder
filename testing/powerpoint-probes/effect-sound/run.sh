#!/bin/bash
# Usage: run.sh <in.pptx> <out.pptx> <sound.wav>, all inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir>).
# Holds the PowerPoint lock (../lib/powerpoint.sh) for the one deck: has PowerPoint give effects of it a sound and save it
# (add_sounds.applescript), then checks that the deck is closed and no prompt is left. Prints
# SAVED and exits 0 when the output exists and is not empty; BLOCKED (exit 3) when a dialog was
# already up; DIALOG (exit 1) when one came up, after cancelling it; FAILED (exit 2) otherwise.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
deck="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
out_deck="$2"
sound="$3"
screen="$here/../../../target/probes/screen-windows"
if [ ! -x "$screen" ]; then
  mkdir -p "$(dirname "$screen")" && swiftc -O -o "$screen" "$here/../screen-windows.swift" >/dev/null 2>&1
fi
name="$(basename "$deck")"

modal_state() {
  osascript -e 'on run argv
  tell application "System Events" to tell process "Microsoft PowerPoint"
    repeat with w in windows
      try
        if subrole of w is "AXDialog" then
          set t to (value of every static text of w) as text
          if t is not "" then return t
          if (name of w as text) is not (item 1 of argv) then return "EMBEDDED"
        end if
      end try
    end repeat
  end tell
  return ""
end run' "$name" 2>/dev/null || echo "UNREADABLE"
}

close_deck() {
  osascript -e 'on run argv
  tell application "Microsoft PowerPoint"
    if (name of every presentation) contains (item 1 of argv) then close presentation (item 1 of argv) saving no
  end tell
end run' "$name" >/dev/null 2>&1
}

run_locked() {
  if [ "$(osascript -e 'return application "Microsoft PowerPoint" is running')" != "true" ]; then
    open -g -j -a "Microsoft PowerPoint"
    for _ in $(seq 1 90); do
      osascript -e 'if application "Microsoft PowerPoint" is running then
  tell application "Microsoft PowerPoint" to return version
end if
error "not running" number 1' >/dev/null 2>&1 && break
      sleep 1
    done
  fi
  local state
  state=$(modal_state)
  if [ -n "$state" ]; then
    echo "BLOCKED: $state was already up before the open"
    return 3
  fi
  local shown
  shown=$("$screen" 2>/dev/null | wc -l | tr -d ' ')
  rm -f -- "$out_deck"
  local log pid status=124
  log=$(mktemp)
  osascript "$here/add_sounds.applescript" "$deck" "$out_deck" "$sound" > "$log" 2>&1 &
  pid=$!
  for i in $(seq 1 150); do
    if ! kill -0 $pid 2>/dev/null; then
      wait $pid
      status=$?
      break
    fi
    if [ $((i % 2)) -eq 0 ] && [ -n "$(modal_state)" ]; then
      sleep 1
      [ -n "$(modal_state)" ] && break
    fi
    sleep 1
  done
  kill $pid 2>/dev/null
  state=$(modal_state)
  if [ -n "$state" ] || [ "$status" -ne 0 ]; then
    osascript "$here/../cancel-dialog.applescript" "$name" >/dev/null 2>&1
    close_deck
    echo "DIALOG: status $status, ${state:-no dialog}; $(cat "$log")"
    rm -f -- "$log"
    return 1
  fi
  close_deck
  sleep 2
  local now
  now=$("$screen" 2>/dev/null | wc -l | tr -d ' ')
  if [ "$now" -gt "$shown" ]; then
    echo "ON SCREEN: $now PowerPoint windows after the close, $shown before the open (a prompt may be up)"
  fi
  if [ ! -s "$out_deck" ]; then
    echo "FAILED: $(cat "$log")"
    rm -f -- "$log"
    return 2
  fi
  echo "SAVED: $(tr '\n' ' ' < "$log")"
  rm -f -- "$log"
}

run_locked
