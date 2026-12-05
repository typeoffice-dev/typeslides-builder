#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the deck, has
# PowerPoint draw it through testing/reference render (which takes the PowerPoint lock
# itself; do not wrap this in lockf) and reads the result into readings.json.
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
mkdir -p "$dir"
python3 -I "$here/make_deck.py" "$dir" || exit 1
start=$(date +%s)
cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- render "$dir/blip-fill-effects.pptx" \
  --out "$dir/out" --repo-root "$dir" || exit 1
echo "blip-fill-effects: $(( $(date +%s) - start )) s in PowerPoint"
python3 -I "$here/read.py" "$dir/manifest.json" "$dir/out/blip-fill-effects" "$here/readings.json"
