#!/bin/bash
# Usage: run.sh <deck.pptx>
# Opens the deck in PowerPoint through open.applescript and prints its slide count.
# When PowerPoint stops at a dialog instead (the repair prompt for a deck it cannot read
# as written), prints REPAIR with the dialog's text, cancels the dialog so the next deck
# can open, and exits 1. A dialog left open makes every later open fail, so the check
# runs whatever the open reported, and a dialog that is already up before the open
# prints BLOCKED and exits 3 rather than being taken for this deck's prompt.
# The whole run holds the PowerPoint lock (../lib/powerpoint.sh), and on every way out it closes
# each presentation the deck left open (its own name, or the repaired copy PowerPoint titles
# "<deck>  -  복구됨") without saving and checks that no window of the deck is left: one that stays
# prints STUCK and exits 4.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
deck="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
# A dialog window: its text, or EMBEDDED when the repair prompt is drawn inside a document window
# and exposes no text to accessibility, or PowerPoint 16.114 draws it on screen without listing
# any window to accessibility (the on-screen window list still holds it).
dialog_text() {
  local seen
  seen="$(typeslides_ppt_dialog)"
  [ "$seen" = "UNREADABLE" ] && seen=""
  printf '%s' "$seen"
}
# An AppleEvent to a PowerPoint that is not running launches it in front of the person's
# work; the helper launches it hidden and without activating it.
typeslides_ppt_launch
typeslides_ppt_refuse_if_blocked "$deck" || exit 3
typeslides_ppt_watch "$deck"
# Closes what the deck left open; a repaired copy found there is reported as the open's answer
# (an open that failed because PowerPoint opened the deck repaired, under another name).
finish() {
  if ! typeslides_ppt_close_left; then
    echo "STUCK: a window of $(basename "$deck") is still open in PowerPoint"
    exit 4
  fi
  local repaired
  repaired="$(typeslides_ppt_closed_repaired)"
  if [ -n "$repaired" ]; then
    echo "REPAIR: PowerPoint opened the deck repaired as $repaired, closed without saving"
    exit 1
  fi
}
out=$(mktemp)
osascript "$here/open.applescript" "$deck" "$(basename "$deck")" > "$out" 2>&1 &
pid=$!
status=124
embedded=0
for i in $(seq 1 60); do
  if ! kill -0 $pid 2>/dev/null; then
    wait $pid
    status=$?
    break
  fi
  # The open blocks while a dialog is up, so the dialog is looked for every two seconds
  # rather than after the AppleEvent times out. A dialog with text seen twice in a row is
  # taken as the open's answer; a window seen once may be a sheet in passing. A dialog
  # without text is also how PowerPoint 16.114 reports a document window while a long deck
  # opens, so it is taken as the repair prompt only once it has stood for 20 s.
  if [ $((i % 2)) -eq 0 ]; then
    seen=$(dialog_text)
    if [ "$seen" = "EMBEDDED" ]; then
      embedded=$((embedded + 2))
      [ $embedded -ge 20 ] && break
    else
      embedded=0
      if [ -n "$seen" ]; then
        sleep 1
        [ -n "$(dialog_text)" ] && break
      fi
    fi
  fi
  sleep 1
done
if kill -0 $pid 2>/dev/null; then
  kill $pid 2>/dev/null
  # The open goes on in PowerPoint after osascript is stopped: the exit path waits for it.
  typeslides_ppt_pending
fi
grep -q -e '-1712' "$out" && typeslides_ppt_pending
dialog=$(dialog_text)
# A deck PowerPoint repairs opens under another name, so the open fails before the prompt
# is drawn, which on 16.114 came up to several seconds later: a failed open waits up to 15 s
# for a dialog. A dialog with text answers at once; one without text must stand for 5 s in a
# row, since accessibility also loses PowerPoint's windows for a moment while a deck opens.
if [ "$dialog" = "EMBEDDED" ] && [ $status -ne 124 ]; then dialog=""; fi
if [ -z "$dialog" ] && [ $status -ne 0 ] && [ $status -ne 124 ]; then
  standing=0
  for _ in $(seq 1 15); do
    sleep 1
    seen=$(dialog_text)
    if [ "$seen" = "EMBEDDED" ]; then
      standing=$((standing + 1))
      [ $standing -ge 5 ] && { dialog=EMBEDDED; break; }
    elif [ -n "$seen" ]; then
      dialog="$seen"; break
    else
      standing=0
    fi
  done
fi
if [ -n "$dialog" ]; then
  [ "$dialog" = "EMBEDDED" ] && dialog="PowerPoint asked to repair the deck (prompt inside a document window)"
  cancelled=$(osascript "$here/../cancel-dialog.applescript" 2>/dev/null)
  # A prompt accessibility does not list is cancelled with Escape posted to PowerPoint's pid as
  # it is now, never Return, which would choose its default button (repair).
  if [ "$cancelled" != "cleared" ] && [ -n "$(typeslides_ppt_screen)" ]; then
    typeslides_ppt_escape >/dev/null 2>&1
    sleep 2
    if [ -n "$(typeslides_ppt_screen)" ]; then cancelled=stuck; else cancelled=cleared; fi
  fi
  [ "$cancelled" = "stuck" ] && dialog="$dialog (the dialog could not be cancelled)"
  echo "REPAIR: $dialog$( [ -s "$out" ] && printf ' (open said: %s)' "$(tr '\n' ' ' < "$out")" )"
  rm -f -- "$out"
  if ! typeslides_ppt_close_left; then
    echo "STUCK: a window of $(basename "$deck") is still open in PowerPoint"
    exit 4
  fi
  exit 1
fi
finish
if [ $status -eq 124 ]; then
  echo "TIMEOUT after 60s: $(cat "$out")"
else
  echo "exit=$status: $(cat "$out")"
fi
rm -f -- "$out"
exit $status
