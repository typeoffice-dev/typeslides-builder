#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the deck, has PowerPoint
# draw it through testing/reference render (which takes the PowerPoint lock itself; do not wrap
# this in lockf) and report its text ranges through caret-places/read_places.applescript under the
# lock, then writes readings.json. `$REFERENCE` names a built reference binary. Needs pdftotext and
# pdftoppm (PATH=$HOME/.local/opt/typeslides-tools/bin:$PATH).
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
repo="$(cd "$here/../../.." && pwd)"
places="$here/../caret-places"
mkdir -p "$dir/decks"
python3 -I "$here/make_deck.py" "$dir/decks/bottom-clip.pptx" "$dir/cases.json" || exit 1
start=$(date +%s)
if [ -n "${REFERENCE:-}" ]; then
  "$REFERENCE" render "$dir/decks/bottom-clip.pptx" --out "$dir/out" --repo-root "$dir/decks" || exit 1
else
  cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- render "$dir/decks/bottom-clip.pptx" \
    --out "$dir/out" --repo-root "$dir/decks" || exit 1
fi
echo "bottom-clip: drawn $(( $(date +%s) - start )) s in PowerPoint"
start=$(date +%s)
typeslides_ppt_locked /bin/bash -c '
  here="$1"; places="$2"; dir="$3"
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_launch
  typeslides_ppt_refuse_if_blocked bottom-clip.pptx || exit 3
  typeslides_ppt_watch bottom-clip.pptx
  osascript "$places/read_places.applescript" "$dir/decks/bottom-clip.pptx" bottom-clip.pptx \
    > "$dir/raw.txt" 2> "$dir/error.txt" &
  pid=$!
  for i in $(seq 1 120); do
    kill -0 $pid 2>/dev/null || break
    sleep 1
  done
  if kill -0 $pid 2>/dev/null; then
    kill $pid
    typeslides_ppt_pending
    echo "TIMEOUT: $(osascript "$places/../cancel-dialog.applescript" bottom-clip.pptx)"
  fi
  wait $pid 2>/dev/null
  status=$?
  grep -q -e -1712 "$dir/error.txt" && typeslides_ppt_pending
  if [ $status -ne 0 ]; then
    echo "read failed ($status): $(cat "$dir/error.txt")"
    osascript "$places/../cancel-dialog.applescript" bottom-clip.pptx >/dev/null 2>&1
  fi
  typeslides_ppt_close_left || echo "STUCK: a window of bottom-clip.pptx is still open in PowerPoint"
  # A repair prompt can stand on the screen with no window accessibility lists.
  shown="$(typeslides_ppt_screen)"
  [ -n "$shown" ] && echo "WINDOWS ON SCREEN: $shown"
' _ "$here" "$places" "$dir"
echo "bottom-clip: ranges $(( $(date +%s) - start )) s with the lock"
[ -s "$dir/raw.txt" ] || { echo "no readings"; exit 1; }
python3 -I "$places/read.py" "$dir/cases.json" "$dir/raw.txt" "$dir/ranges.json" || exit 1
pdf="$(ls "$dir"/out/*/deck.pdf | head -1)"
python3 -I "$here/read.py" "$dir/cases.json" "$dir/ranges.json" "$pdf" "$here/readings.json"
