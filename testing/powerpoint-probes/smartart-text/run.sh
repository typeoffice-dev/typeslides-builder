#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the variants of
# ../diagram-cache/saved.pptx, has PowerPoint save a copy of each (laying the diagram out again)
# under the PowerPoint lock, writes text boxes holding the bodies it saved, has PowerPoint draw the
# copies and the text boxes as PDF through testing/reference render (which takes the lock itself),
# and reads both into readings.json.
set -eu
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
repo="$(cd "$here/../../.." && pwd)"
job="$(basename "$dir")"
mkdir -p "$dir/saved"
python3 -I "$here/make_decks.py" "$here/../diagram-cache/saved.pptx" "$dir/variants"
for deck in "$dir"/variants/*.pptx; do
  typeslides_ppt_locked /bin/bash -c '
    . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
    typeslides_ppt_lock
    typeslides_ppt_launch
    typeslides_ppt_refuse_if_blocked "$(basename "$2")" "$(basename "$3")" || exit 3
    typeslides_ppt_watch "$(basename "$2")" "$(basename "$3")"
    out=$(mktemp)
    TYPESLIDES_PPT_PENDING_OUTPUT="$3" typeslides_ppt_osascript 120 "$out" "$1" "$2" "$3" "$4"
    status=$?
    cat "$out"
    rm -f -- "$out"
    exit $status
  ' _ "$here/../diagram-cache/save_copy.applescript" \
    "$deck" "$dir/saved/$(basename "$deck")" "$job"
done
python3 -I "$here/copies.py" "$dir/saved" "$dir"
cp "$dir/copies.pptx" "$dir/saved/copies.pptx"
CARGO_INCREMENTAL=0 cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- render "$dir"/saved/*.pptx \
  --out "$dir/out" --repo-root "$dir/saved"
python3 -I "$here/read.py" "$dir" "$here/readings.json"
