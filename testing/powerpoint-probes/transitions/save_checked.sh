#!/bin/bash
# Usage: save_checked.sh <deck.pptx> <copy.pptx>. Takes the PowerPoint lock unless its caller
# holds it, and closes the deck and the copy on every way out (../lib/powerpoint.sh). Has PowerPoint
# open the deck and save a copy (../smartart-drawing/save_copy.applescript), and checks for a
# dialog or an untitled window before the open and while and after it runs, as ../open/run.sh
# does. Prints SAVED and exits 0 only when the copy exists and is not empty. A dialog or untitled
# window already up prints BLOCKED and exits 3; one the deck brought up prints REPAIR with its
# text, is cancelled (../cancel-dialog.applescript), names what is still up after the cancel
# and exits 1; a missing or empty copy prints
# FAILED and exits 2; a save still running after 240 s prints TIMEOUT and exits 124; a dialog or
# untitled window that comes up within 10 s of a clean save prints LEFT and exits 4.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
typeslides_ppt_lock "$@"
. "$probes/wait-written.sh"
deck="$1"
copy="$2"
# A dialog's text (EMBEDDED for the repair prompt drawn inside a document window), UNTITLED for
# a standard window with no title (what a repair prompt leaves), UNREADABLE when System Events
# does not answer (never taken for a clear screen), or nothing.
modal_state() {
  osascript -e 'tell application "System Events" to tell process "Microsoft PowerPoint"
  repeat with w in windows
    try
      if subrole of w is "AXDialog" then
        set t to (value of every static text of w) as text
        if t is "" then return "EMBEDDED"
        return t
      end if
    end try
  end repeat
  repeat with w in windows
    try
      if subrole of w is "AXStandardWindow" and (name of w as text) is "" then return "UNTITLED"
    end try
  end repeat
end tell
return ""' 2>/dev/null || echo "UNREADABLE (System Events did not answer)"
}
state=$(modal_state)
if [ -n "$state" ]; then
  echo "BLOCKED: $state was already up before the open"
  exit 3
fi
typeslides_ppt_refuse_if_blocked "$deck" "$(basename "$copy")" || exit 3
typeslides_ppt_watch "$deck" "$copy"
rm -f -- "$copy"
out=$(mktemp)
osascript "$here/../smartart-drawing/save_copy.applescript" "$deck" "$copy" \
  "$(basename "$deck")" "$(basename "$copy")" > "$out" 2>&1 &
pid=$!
status=124
for i in $(seq 1 240); do
  if ! kill -0 $pid 2>/dev/null; then
    wait $pid
    status=$?
    break
  fi
  # A dialog seen twice in a row is the deck's answer; a window seen once may be a sheet.
  if [ $((i % 2)) -eq 0 ] && [ -n "$(modal_state)" ]; then
    sleep 1
    [ -n "$(modal_state)" ] && break
  fi
  sleep 1
done
if kill -0 $pid 2>/dev/null; then
  kill $pid 2>/dev/null
  # The save goes on in PowerPoint: the exit path waits for the copy before closing the deck.
  typeslides_ppt_pending "$copy"
fi
grep -q -e '-1712' "$out" && typeslides_ppt_pending "$copy"
# A save reported done may still leave its prompt behind: look once more after a pause.
sleep 2
state=$(modal_state)
if [ -n "$state" ]; then
  [ "$state" = "EMBEDDED" ] && state="PowerPoint asked to repair the deck (prompt inside a document window)"
  cancelled=$(osascript "$here/../cancel-dialog.applescript" 2>/dev/null)
  [ "$cancelled" = "stuck" ] && state="$state (the dialog could not be cancelled)"
  # What the cancel left: the next user of PowerPoint needs a clear screen.
  sleep 2
  left=$(modal_state)
  [ -n "$left" ] && state="$state; still up after the cancel: $left"
  echo "REPAIR: $(basename "$deck"): $state; $(cat "$out")"
  rm -f "$out"
  exit 1
fi
if [ $status -eq 124 ]; then
  echo "TIMEOUT: $(basename "$deck") after 240 s: $(cat "$out")"
  rm -f "$out"
  exit 124
fi
if ! wait_written "$copy"; then
  echo "FAILED: $(basename "$deck"): exit=$status, the copy is missing or empty: $(cat "$out")"
  rm -f "$out"
  exit 2
fi
if ! typeslides_ppt_close_left; then
  echo "STUCK: $(basename "$deck") saved, then a window of it stayed open: $(cat "$out")"
  rm -f -- "$out"
  exit 4
fi
# PowerPoint can show an untitled window seconds after it closes a deck: watch for one.
for _ in $(seq 1 10); do
  sleep 1
  state=$(modal_state)
  if [ -n "$state" ]; then
    echo "LEFT: $(basename "$deck") saved, then $state came up: $(cat "$out")"
    rm -f "$out"
    exit 4
  fi
done
echo "SAVED: $(basename "$deck"): $(cat "$out")"
rm -f "$out"
