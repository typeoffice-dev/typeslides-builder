#!/bin/bash
# Usage: run.sh <job-dir>. <job-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<job>). Writes base.pptx,
# deck.json and tone.wav there (make_deck.py), records tone.m4a from the tone (afconvert, AAC mono
# 48 kHz), narrates both slides with the builder's `narrate` example (slide 1 over 5000 ms with
# clicks at 1500 and 3100 ms, slide 2 over 4000 ms with a click at 1200 ms) into narrated.pptx,
# then, under the PowerPoint lock, has PowerPoint open it, save a copy into saved/ and save it as a
# movie into movies/. A dialog the deck brings up (a repair prompt among them) prints DIALOG with
# its text, gets Escape and exits 1; a repaired copy PowerPoint opened instead prints REPAIRED and
# exits 1; a missing output prints FAILED and exits 2.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
typeslides_ppt_lock "$@"
job="$(cd "${1:?job dir}" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
mkdir -p "$job/saved" "$job/movies"

python3 -I "$here/make_deck.py" "$job" || exit 2
afconvert -f m4af -d aac -c 1 -r 48000 "$job/tone.wav" "$job/tone.m4a" || exit 2
narrate="$repo/target/release/examples/narrate"
(cd "$repo" && cargo build -q --release -p typeslides-doc --example narrate) || exit 2
"$narrate" "$job/base.pptx" "$job/one.pptx" 0 "$job/tone.m4a" 5000 1500,3100 || exit 2
"$narrate" "$job/one.pptx" "$job/narrated.pptx" 1 "$job/tone.m4a" 4000 1200 || exit 2
rm -f -- "$job/one.pptx"

typeslides_ppt_launch
typeslides_ppt_refuse_if_blocked narrated.pptx || exit 3
typeslides_ppt_watch narrated.pptx saved-narrated.pptx narrated.mp4

# One mode of ../narration/deck.applescript over narrated.pptx into <out>.
step() {
  local mode="$1" out="$2" log status state
  log="$(mktemp)"
  rm -f -- "$out"
  TYPESLIDES_PPT_PENDING_OUTPUT="$out" typeslides_ppt_osascript 300 "$log" "$here/../narration/deck.applescript" \
    "$job/narrated.pptx" narrated.pptx "$mode" "$out"
  status=$?
  state="$(typeslides_ppt_dialog)"
  if [ -n "$state" ]; then
    typeslides_ppt_escape
    echo "DIALOG: $mode, status $status: $state; $(cat "$log")"
    rm -f -- "$log"
    return 1
  fi
  # The output is done when its size holds for one poll.
  local size=0 last=-1
  for _ in $(seq 1 120); do
    size=$(stat -f %z "$out" 2>/dev/null || echo 0)
    [ "$size" -gt 0 ] && [ "$size" -eq "$last" ] && break
    last=$size
    sleep 3
  done
  typeslides_ppt_close_left || return 4
  if [ -n "$(typeslides_ppt_closed_repaired)" ]; then
    echo "REPAIRED: $mode: PowerPoint opened a repaired copy"
    rm -f -- "$log"
    return 1
  fi
  typeslides_ppt_watch narrated.pptx
  if [ ! -s "$out" ]; then
    echo "FAILED: $mode wrote no $out; $(cat "$log")"
    rm -f -- "$log"
    return 2
  fi
  echo "$mode: status $status, $(tr '\n' ' ' < "$log")-> $(basename "$out") $(stat -f %z "$out") bytes"
  rm -f -- "$log"
}

step read-save "$job/saved/saved-narrated.pptx" || exit $?
step movie "$job/movies/narrated.mp4" || exit $?
typeslides_ppt_close_left || exit 4
