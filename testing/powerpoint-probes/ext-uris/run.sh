#!/bin/bash
# Usage: ./run.sh <work-dir> [<deck>...]
# <work-dir> is inside PowerPoint's container (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...).
# Writes the decks, has PowerPoint open each named deck (every deck when none is named) and save a
# copy into <work-dir>/saved, one deck per hold of the PowerPoint lock (a save still running after
# 120 s is stopped and its dialog cancelled; the deck is closed on every way out,
# ../lib/powerpoint.sh), then reads what each copy kept into readings.json.
set -u
dir="$1"
shift
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
mkdir -p "$dir/decks" "$dir/saved"
python3 -I "$here/make_decks.py" "$dir/decks" || exit 1
decks=()
if [ $# -eq 0 ]; then
  decks=("$dir"/decks/*.pptx)
else
  for name in "$@"; do decks+=("$dir/decks/$name.pptx"); done
fi
start=$(date +%s)
for deck in "${decks[@]}"; do
  name="$(basename "$deck")"
  typeslides_ppt_locked /bin/bash -c '
    . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
    typeslides_ppt_lock
    typeslides_ppt_launch
    typeslides_ppt_refuse_if_blocked "$4" || exit 3
    typeslides_ppt_watch "$4"
    TYPESLIDES_PPT_PENDING_OUTPUT="$3/saved/$4" typeslides_ppt_osascript 120 "$3/$4.out" \
      "$1/../smartart-drawing/save_copy.applescript" "$2" "$3/saved/$4" "$4" "$4"
    if [ $? -eq 124 ]; then echo "TIMEOUT on $4: $(osascript "$1/../cancel-dialog.applescript" "$4")"
    fi
    typeslides_ppt_close_left || exit 4
  ' _ "$here" "$deck" "$dir" "$name" || { echo "ext-uris: $name stopped"; exit 3; }
done
echo "ext-uris: $(( $(date +%s) - start )) s in PowerPoint"
python3 -I "$here/read.py" "$dir/decks" "$dir/saved" "$here/readings.json"
