#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the decks, has PowerPoint
# draw them as PDF through testing/reference render (which takes the PowerPoint lock itself; do
# not wrap this in lockf; $REFERENCE names a built binary) and reads them into readings.json.
set -eu
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
mkdir -p "$dir/decks"
python3 -I "$here/make_decks.py" "$dir/decks"
if [ -n "${REFERENCE:-}" ]; then reference=("$REFERENCE"); else
  reference=(cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" --); fi
"${reference[@]}" render "$dir/decks/origins.pptx" "$dir/decks/sweep.pptx" --out "$dir/out" --repo-root "$dir/decks"
python3 -I "$here/read.py" "$dir/decks" "$dir/out" "$here/readings.json"
