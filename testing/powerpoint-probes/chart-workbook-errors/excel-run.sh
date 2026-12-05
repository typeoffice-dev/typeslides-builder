#!/bin/bash
# Usage: excel-run.sh <workbook> <copy> <rows> <columns>
# Has a running Excel (launched hidden when it is not running) open <workbook>, a workbook this
# probe wrote, print its cells and save a computed copy at <copy>, through excel-read.applescript.
# When Excel stops at a dialog instead (its repair prompt for a workbook it cannot read as
# written), prints REPAIR with the dialog's text, answers it No (the second button) and exits 1.
# A dialog that is already up before the open prints BLOCKED and exits 3.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
dialog_text() {
  osascript -e 'tell application "System Events" to tell process "Microsoft Excel"
  repeat with w in windows
    if subrole of w is "AXDialog" then return (value of every static text of w) as text
  end repeat
end tell
return ""' 2>/dev/null
}
if [ "$(osascript -e 'return application "Microsoft Excel" is running')" != "true" ]; then
  open -g -j -a "Microsoft Excel"
  for _ in $(seq 1 90); do
    osascript -e 'if application "Microsoft Excel" is running then
  tell application "Microsoft Excel" to return version
end if
error "not running" number 1' >/dev/null 2>&1 && break
    sleep 1
  done
fi
if [ -n "$(dialog_text)" ]; then
  echo "BLOCKED: a dialog was already up before the open"
  exit 3
fi
out=$(mktemp)
osascript "$here/excel-read.applescript" "$@" > "$out" 2>&1 &
pid=$!
status=124
seen=""
# The open blocks while a dialog is up, so the dialog is looked for every second rather than after
# the AppleEvent times out.
for _ in $(seq 1 120); do
  if ! kill -0 $pid 2>/dev/null; then
    wait $pid
    status=$?
    break
  fi
  seen=$(dialog_text)
  [ -n "$seen" ] && break
  sleep 1
done
[ -z "$seen" ] && seen=$(dialog_text)
if [ -n "$seen" ]; then
  kill $pid 2>/dev/null
  echo "REPAIR: $seen"
  osascript -e 'tell application "System Events" to tell process "Microsoft Excel" to click button 2 of window 1' >/dev/null 2>&1
  rm -f "$out"
  exit 1
fi
if kill -0 $pid 2>/dev/null; then
  kill $pid
  echo "TIMEOUT"
  rm -f "$out"
  exit 124
fi
cat "$out"
rm -f "$out"
exit $status
