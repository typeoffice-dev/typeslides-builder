#!/bin/bash
# Usage: ./run.sh <work-dir> [deck...]. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the decks, has PowerPoint
# save a copy of each (one deck per hold of the PowerPoint lock, a save still running after 120 s
# stopped and its dialog cancelled, the deck closed by name on every way out,
# ../lib/powerpoint.sh), and reads the copies into
# readings.json. Runs in the background: PowerPoint is never brought to the front.
set -u
dir="$1"
shift
decks=("$@")
[ ${#decks[@]} -gt 0 ] || decks=(written-custgeom crop)
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
mkdir -p "$dir/decks" "$dir/saved"
python3 -I "$here/make_decks.py" "$dir/decks" || exit 1
start=$(date +%s)
for deck in "${decks[@]}"; do
  typeslides_ppt_locked /bin/bash -c '
    here="$1"; dir="$2"; name="$3"
    . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
    typeslides_ppt_lock
    typeslides_ppt_launch
    typeslides_ppt_refuse_if_blocked "$name.pptx" || exit 3
    typeslides_ppt_watch "$name.pptx"
    if [ "$name" = crop ]; then
      script="$here/crop.applescript"
    else
      script="$here/../smartart-drawing/save_copy.applescript"
    fi
    TYPESLIDES_PPT_PENDING_OUTPUT="$dir/saved/$name.pptx" typeslides_ppt_osascript 120 "$dir/saved/$name.out" \
      "$script" "$dir/decks/$name.pptx" "$dir/saved/$name.pptx" "$name.pptx" "$name.pptx"
    [ $? -eq 124 ] && echo "TIMEOUT on $name"
    cleared=$(osascript "$here/../cancel-dialog.applescript" "$name.pptx")
    [ "$cleared" = "none" ] || echo "DIALOG on $name: $cleared"
    typeslides_ppt_close_left || echo "STUCK: a window of $name is still open in PowerPoint"
    [ -s "$dir/saved/$name.pptx" ] || echo "NO COPY of $name (missing or 0 bytes)"
  ' _ "$here" "$dir" "$deck"
done
echo "shape-editing: $(( $(date +%s) - start )) s in PowerPoint"
version=$(defaults read "/Applications/Microsoft PowerPoint.app/Contents/Info.plist" CFBundleShortVersionString)
build=$(defaults read "/Applications/Microsoft PowerPoint.app/Contents/Info.plist" CFBundleVersion)
python3 -I "$here/read.py" "$dir/decks/manifest.json" "$dir/saved" "$here/readings.json" "$version ($build)"
