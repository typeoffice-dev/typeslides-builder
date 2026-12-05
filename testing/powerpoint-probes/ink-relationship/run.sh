#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the two decks, has
# PowerPoint draw them through testing/reference render (which takes the PowerPoint lock
# itself; do not wrap this in lockf) and counts the inked pixels into readings.json.
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
mkdir -p "$dir"
python3 -I "$here/make_decks.py" "$dir" || exit 1
start=$(date +%s)
cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- render \
  "$dir/ink-inkxml.pptx" "$dir/ink-customxml.pptx" --out "$dir/out" --repo-root "$dir" || exit 1
echo "ink-relationship: $(( $(date +%s) - start )) s in PowerPoint"
python3 -I "$here/read.py" "$dir/manifest.json" "$dir/out" "$here/readings.json"
