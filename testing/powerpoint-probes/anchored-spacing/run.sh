#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the deck, has PowerPoint
# save it as PDF through testing/reference render (which takes the PowerPoint lock itself; do not
# wrap this in lockf) and reads each box's baselines into readings.json.
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
mkdir -p "$dir/decks"
python3 -I "$here/make_decks.py" "$dir/decks" || exit 1
start=$(date +%s)
CARGO_INCREMENTAL=0 cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- render "$dir/decks/spacing.pptx" \
  --out "$dir/out" --repo-root "$dir/decks" || exit 1
echo "anchored-spacing: $(( $(date +%s) - start )) s in PowerPoint"
python3 -I "$here/read.py" "$dir/decks" "$dir/out" "$here/readings.json"
