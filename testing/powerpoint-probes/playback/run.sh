#!/bin/bash
# Usage: run.sh <deck.pptx> <movie path> [<width> <height> [<pdf path>]]. Paths inside
# PowerPoint's container (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir>).
# Holds the PowerPoint lock for the one deck (../lib/powerpoint.sh): has PowerPoint save it as a
# movie (export_movie.applescript, which addresses the presentation by the deck's file name, so
# the deck's name must be one no other open presentation has), waits until the movie's size holds
# across two reads, and closes the deck by name. PowerPoint fills a working file of its own first
# (videx-<id>.mov in its container's temporary folder) and the movie's path only at the end: the
# wait goes on while the working file grows, and ends after 300 s without a working file, 900 s
# without growth or 5400 s in all. With $TYPESLIDES_POWERPOINT_AWAKE set (by a caller that holds the
# screen lock too) PowerPoint keeps its usual speed meanwhile (`typeslides_ppt_keep_awake`).
# Prints EXPORTED and exits 0 when the movie exists and is not empty. A deck that does not exist
# prints NO DECK and exits 5. A dialog already up prints BLOCKED and exits 3; one the deck brought up
# prints DIALOG with its text, is cancelled (../cancel-dialog.applescript) and exits 1, a dialog
# without text only when no movie file grows meanwhile (`read_dialog`); a missing or
# empty movie prints FAILED and exits 2; an export still running after 600 s prints TIMEOUT and exits
# 124. After a timeout (osascript stopped, or -1712) the export goes on in PowerPoint: the run
# waits until the movie stops growing or the deck closes, then closes the deck, before the lock is
# released; a movie it then writes counts as exported. A deck that cannot be closed prints LEFT
# OPEN and exits 4.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
if [ ! -f "$1" ]; then
  echo "NO DECK: $1"
  exit 5
fi
deck="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
shift
args=("$@")
name="$(basename "$deck")"
movie="${args[0]}"

typeslides_ppt_launch
typeslides_ppt_refuse_if_blocked "$deck" || exit 3
typeslides_ppt_keep_awake
# PowerPoint's on-screen windows before the open: a prompt accessibility does not list still
# shows there.
shown=$(typeslides_ppt_screen | grep -c .)
rm -f -- "$movie"
typeslides_ppt_watch "$deck"
out=$(mktemp)
# PowerPoint's folder for the working file it fills before the movie's path.
working="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp"
working_bytes() {
  find "$working" -maxdepth 1 -name 'videx-*.mov' -exec stat -f %z {} + 2>/dev/null | awk '{ s += $1 } END { print s + 0 }'
}
said=
since=
bytes=
grew=
# Reads the dialog that is up into `said`, nothing for none that asks for something. A deck with sound
# shows a panel without text while its movie is made, which goes by itself; the repair prompt, which
# can come after the deck has a name, reads the same. The panel stands while a movie file grows, the
# prompt while none does: it is the prompt after 120 s in which none has grown at all, and after 900 s
# without growth on a busy machine.
read_dialog() {
  local now made
  said=$(typeslides_ppt_dialog)
  [ "$said" = EMBEDDED ] || { since=; bytes=; grew=; return; }
  now=$(date +%s)
  made=$(( $(working_bytes) + $(stat -f %z "$movie" 2>/dev/null || echo 0) ))
  if [ -z "$since" ]; then
    since=$now
  elif [ "$made" -ne "$bytes" ]; then
    since=$now
    grew=1
  fi
  bytes=$made
  panel=1
  [ $((now - since)) -lt $([ -n "$grew" ] && echo 900 || echo 120) ] && said=
}
start=$(date +%s)
osascript "$here/export_movie.applescript" "$deck" "$movie" "$name" "${args[@]:1}" > "$out" 2>&1 &
pid=$!
status=124
i=0
while [ $(( $(date +%s) - start )) -lt 600 ]; do
  i=$((i + 1))
  if ! kill -0 $pid 2>/dev/null; then
    wait $pid
    status=$?
    break
  fi
  # A dialog seen twice in a row is the deck's answer; the deck's own window, a text-less dialog
  # titled with its name in a PowerPoint started hidden, is not one.
  if [ $((i % 2)) -eq 0 ]; then
    read_dialog
    if [ -n "$said" ]; then
      sleep 1
      read_dialog
      [ -n "$said" ] && break
    fi
  fi
  sleep 1
done
if kill -0 $pid 2>/dev/null; then
  kill $pid 2>/dev/null
  typeslides_ppt_pending "$movie"
fi
grep -q -e '-1712' "$out" && typeslides_ppt_pending "$movie"
# The panel of a deck with sound stands no longer than the movie is being made.
state=$said
while [ -z "$state" ]; do
  panel=
  read_dialog
  state=$said
  [ -n "$panel" ] || break
  [ -n "$state" ] || sleep 2
done
if [ -n "$state" ]; then
  osascript "$here/../cancel-dialog.applescript" "$name" >/dev/null 2>&1
  echo "DIALOG: status $status, $state; $(tr '\n' ' ' < "$out")"
  rm -f -- "$out"
  typeslides_ppt_close_left || { echo "LEFT OPEN: $name could not be closed"; exit 4; }
  exit 1
fi
# An AppleEvent timeout (-1712) leaves the export running in PowerPoint: the movie is then
# waited for as after a save that returned.
if [ "$status" -ne 0 ] && ! grep -q -e '-1712' "$out"; then
  typeslides_ppt_close_left || { echo "LEFT OPEN: $name could not be closed"; exit 4; }
  if [ "$status" -eq 124 ]; then
    echo "TIMEOUT after 600 s: $(tr '\n' ' ' < "$out")"
  else
    echo "DIALOG: status $status, no dialog; $(tr '\n' ' ' < "$out")"
    status=1
  fi
  rm -f -- "$out"
  exit "$status"
fi
# The movie is written after the save returns: wait for the size to hold across two reads, for as
# long as PowerPoint's working file still grows.
last=-1
size=0
written=-1
begun=$(date +%s)
grown=$begun
while [ $(( $(date +%s) - begun )) -lt 5400 ]; do
  size=$(stat -f %z "$movie" 2>/dev/null || echo 0)
  [ "$size" -gt 0 ] && [ "$size" -eq "$last" ] && break
  last=$size
  sum=$(working_bytes)
  if [ "$sum" != "$written" ]; then
    written=$sum
    grown=$(date +%s)
  fi
  [ $(( $(date +%s) - grown )) -ge $([ "$sum" -gt 0 ] && echo 900 || echo 300) ] && break
  sleep 3
done
if ! typeslides_ppt_close_left; then
  echo "LEFT OPEN: $name could not be closed"
  rm -f -- "$out"
  exit 4
fi
now=$(typeslides_ppt_screen | grep -c .)
if [ "$now" -gt "$shown" ]; then
  echo "ON SCREEN: $now PowerPoint windows after the close, $shown before the open (a prompt may be up)"
fi
if [ "$size" -eq 0 ]; then
  echo "FAILED: $(cat "$out")"
  rm -f -- "$out"
  exit 2
fi
echo "EXPORTED $size bytes in $(( $(date +%s) - start )) s: $(tr '\n' ' ' < "$out")"
rm -f -- "$out"
