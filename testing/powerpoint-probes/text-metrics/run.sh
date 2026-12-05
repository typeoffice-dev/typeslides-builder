#!/bin/bash
# Usage: ./run.sh <work-dir> [deck ...]. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the decks, has PowerPoint
# save the named ones (all of them when none is named) as PDF through testing/reference render
# (which takes the PowerPoint lock itself; do not wrap this in lockf) and reads the glyph origins
# into readings.json, leaving the readings of the decks not drawn as they are.
set -u
dir="$1"
shift
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
mkdir -p "$dir/decks"
python3 -I "$here/make_decks.py" "$dir/decks" || exit 1
decks=()
if [ $# -eq 0 ]; then
  decks=("$dir"/decks/*.pptx)
else
  for name in "$@"; do decks+=("$dir/decks/$name.pptx"); done
fi
start=$(date +%s)
CARGO_INCREMENTAL=0 cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- render "${decks[@]}" \
  --out "$dir/out" --repo-root "$dir/decks" || exit 1
echo "text-metrics: $(( $(date +%s) - start )) s in PowerPoint"
python3 -I "$here/read.py" "$dir/decks" "$dir/out" "$here/readings.json"
